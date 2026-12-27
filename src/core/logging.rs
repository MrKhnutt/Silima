//! Single-consumer, asynchronous session logging.
//!
//! Services clone a bounded MPSC sender and emit structured entries without awaiting disk I/O.
//! The logging service owns the buffered file writer and rotates the current log to the previous
//! session at startup. On normal channel closure it drains the queue and flushes the file. A full
//! or closed channel falls back to terminal diagnostics; the resulting logs are diagnostic
//! records, not a guaranteed audit trail.

use serde::Serialize;
use std::{io, path::Path, time::{Duration, SystemTime}};

use tokio::{
    fs::{self, OpenOptions}, io::{AsyncWriteExt, BufWriter}, sync::mpsc, time
};
use tokio_util::sync::CancellationToken;

use super::error::{ErrorCode, SilError};

/// Buffered writer flush interval in milliseconds.
const FLUSH_INT: u64 = 1357;
/// Maximum number of queued log entries.
const CAPACITY: usize = 2048;

// A type alias is another name for this concrete channel type, not a new class. MPSC means multiple
// producers can send to one receiver.
/// Cloneable producer handle for the application's structured log queue.
pub type LogSender = mpsc::Sender<LogEntry>;

/// Subsystem associated with a log entry.
#[derive(Debug, Clone, Copy, Serialize)]
pub enum Task {
    /// Application initialization.
    Startup,
    /// Logging service.
    Logging,
    /// Configuration loading or management.
    Configuration,
    /// Application lifecycle and coordination.
    Core,
    /// RetroArch controller service.
    Emulation,
    /// Governance and vote processing.
    Gameplay,
    /// HTTP, WebSocket, and local discovery services.
    Networking,
}
/// Severity of a structured log entry.
#[derive(Debug, Clone, Copy, Serialize)]
pub enum Severity {
    /// Routine or informational event.
    Info,
    /// Unexpected condition that may be recoverable.
    Warning,
    /// Failed operation or service error.
    Error,
    /// Serious failure, such as an unsuccessful application startup.
    Critical
}
/// Serializable diagnostic record written as one JSON line.
#[derive(Debug, Serialize)]
pub struct LogEntry {
    /// System time at entry creation, rather than when written.
    pub timestamp       : SystemTime,
    /// Originating subsystem.
    pub task            : Task,
    /// Severity of the event.
    pub severity        : Severity,
    /// Numeric event or error code.
    pub code            : u16,
    /// Human-readable event description.
    pub description     : String,
    /// Optional string representation of an underlying error.
    pub source          : Option<String>
}
impl LogEntry {
    /// Creates an entry with the current system time and supplied event details.
    ///
    /// The numeric code and description accept values convertible to `u16` and `String`,
    /// respectively.
    pub fn new(
        task: Task,
        severity: Severity,
        // impl Into<T> accepts any type with a conversion to T, such as ErrorCode or u16. The
        // constructor below normalizes these inputs with .into().
        code: impl Into<u16>,
        description: impl Into<String>,
        source: Option<String>,
    ) -> Self { Self {
        timestamp: SystemTime::now(),
        task,
        severity,
        code: code.into(),
        description: description.into(),
        source,
    }}

    /// Converts a `SilError` into a log entry, preserving its code and description and formatting
    /// any underlying cause.
    pub fn fromError(task: Task, severity: Severity, error: SilError) -> Self {
        Self::new(
            task, severity, error.code, error.description.into_owned(),
            // Option::map invokes its closure only for Some; None stays None. It turns an optional
            // underlying error into optional text.
            error.source.map(|source| source.to_string()),
        )
    }

    /// Attempts to enqueue the entry without waiting for channel capacity or disk I/O.
    ///
    /// If the bounded channel is full or closed, writes a diagnostic including the rejected entry
    /// to standard error instead.
    pub fn emit(self, logTx: &LogSender) {
        // self (without &) moves the LogEntry into the channel. try_send never waits for space; if
        // it fails, the error contains the original entry, recovered with into_inner().
        if let Err(error) = logTx.try_send(self) {
            eprintln!("Logging channel {}: {:?}", match &error {
                mpsc::error::TrySendError::Full(_) => "full",
                mpsc::error::TrySendError::Closed(_) => "closed",
            }, error.into_inner());
        }
    }
}

/// Owns the receiver, buffered writer, flush timer, and cancellation token for a session log.
pub struct LoggingService {
    /// Buffered file writer for the current session.
    writer  : BufWriter<fs::File>,
    /// Single receiver for entries submitted by all producer services.
    logRx   : mpsc::Receiver<LogEntry>,
    /// Periodic flush timer for buffered writes.
    flush   : time::Interval,
    /// Logger-specific cancellation token; normally channel closure controls shutdown.
    sdToken : CancellationToken,
}
impl LoggingService {
    /// Creates the log directory, rotates any current log, and opens the new session log.
    ///
    /// Returns the logging service and its producer sender. Paths are relative to `saveLocation`,
    /// with `logs/silima.log` and `logs/silima.previous.log` retaining the current and prior
    /// session.
    ///
    /// # Errors
    ///
    /// Returns an I/O error if the directory cannot be created, an existing log cannot be
    /// rotated, or the current log cannot be opened.
    pub async fn new(
        saveLocation: impl AsRef<Path>,
        sdToken: CancellationToken,
    ) -> Result<(Self, LogSender), io::Error> {
        // AsRef<Path> accepts types such as String, &str, and PathBuf through a borrowed path view.
        // join appends a path component using the platform's path rules.
        let logDir = saveLocation.as_ref().join("logs");
        let current = logDir.join("silima.log");
        let previous = logDir.join("silima.previous.log");

        // await yields control while Tokio performs I/O. ? then extracts a successful Result or
        // exits this constructor with the error.
        fs::create_dir_all(&logDir).await?;
        if fs::try_exists(&current).await? {
            if fs::try_exists(&previous).await? {
                fs::remove_file(&previous).await?;
            }
            fs::rename(&current, &previous).await?;
        }

        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&current)
            .await?;

        let (tx, rx) = mpsc::channel(CAPACITY);
        Ok((Self {
            writer: BufWriter::new(file),
            logRx: rx,
            sdToken,
            flush: time::interval(Duration::from_millis(FLUSH_INT)),
        }, tx))
    }

    /// Serializes and appends one newline-delimited JSON entry to the buffer, then emits
    /// appropriate terminal output.
    ///
    /// High-frequency informational gameplay and transmission events are retained in the file
    /// without printing to the terminal.
    ///
    /// # Errors
    ///
    /// Returns serialization or write failures as I/O errors.
    async fn writeEntry(&mut self, entry: LogEntry) -> Result<(), io::Error> {
        // map_err converts serialization errors into the I/O error type required by writeEntry.
        // Borrow entry so it remains available for terminal output below.
        let mut line = serde_json::to_string(&entry).map_err(io::Error::other)?;
        line.push('\n');
        self.writer.write_all(line.as_bytes()).await?;

        // High-frequency gameplay information belongs in the file, not the terminal.
        // An if after a match pattern is a guard, so only selected Info codes are suppressed. _
        // catches the remaining severities.
        match entry.severity {
            Severity::Info if entry.code == ErrorCode::InputTransmitted as u16
                || entry.code == ErrorCode::SessionStarted as u16
                || (600..=689).contains(&entry.code) => {}
            Severity::Info => println!("{}", entry.description),
            _ => eprintln!("[{:?} {}] {}{}", entry.severity, entry.code,
                entry.description, entry.source.as_ref()
                    .map(|s| format!(": {s}")).unwrap_or_default()),
        }
        Ok(())
    }

    /// Receives entries, periodically flushes the writer, and finishes when the producer channel
    /// closes or cancellation is requested.
    ///
    /// On normal termination, closes the receiver, drains pending entries, writes a
    /// service-stopped entry, and flushes the buffer.
    ///
    /// # Errors
    ///
    /// Returns an I/O error if entry serialization, writing, or flushing fails.
    pub async fn run(&mut self) -> Result<(), io::Error> {
        // Wait on the log queue, flush timer, and cancellation token concurrently. MPSC recv
        // returns Option<LogEntry>: None means no more entries can arrive.
        loop { tokio::select! {
            result = self.logRx.recv() => {
                match result {
                    Some(entry) => self.writeEntry(entry).await?,
                    None => break,
                }
            }
            _ = self.flush.tick() => {
                self.writer.flush().await?;
            }
            _ = self.sdToken.cancelled() => { break; }
        }}

        // Stop accepting new entries and finish all queued writes.
        self.logRx.close();
        // while let combines a loop and pattern match; it extracts each queued entry until recv
        // returns None, rather than testing for a separate sentinel.
        while let Some(entry) = self.logRx.recv().await {
            self.writeEntry(entry).await?;
        }
        self.writeEntry(LogEntry::new(Task::Logging, Severity::Info, ErrorCode::ServiceStopped,
            "Logging service stopped", None)).await?;
        self.writer.flush().await?;
        Ok(())
    }
}
