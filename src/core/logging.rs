use serde::Serialize;
use std::{io, path::Path, time::{Duration, SystemTime}};
use chrono::{DateTime, Utc};

use tokio::{
    fs::{self, OpenOptions}, io::{AsyncWriteExt, BufWriter}, sync::mpsc, time
};
use tokio_util::sync::CancellationToken;

use super::error::{ErrorCode, SilError};

const FLUSH_INT: u64 = 1357;
const CAPACITY: usize = 2048;

pub type LogSender = mpsc::Sender<LogEntry>;

#[derive(Debug, Clone, Copy, Serialize)]
pub enum Task {
    Startup,
    Logging,
    Configuration,
    Core,
    Emulation,
    Gameplay,
    Networking,
}
#[derive(Debug, Clone, Copy, Serialize)]
pub enum Severity {
    Info,
    Warning,
    Error,
    Critical
}
#[derive(Debug, Serialize)]
pub struct LogEntry {
    pub timestamp       :DateTime<Utc>,
    pub task            : Task,
    pub severity        : Severity,
    pub code            : u16,
    pub description     : String,
    pub source          : Option<String>
}
impl LogEntry {
    pub fn new(
        task: Task,
        severity: Severity,
        code: impl Into<u16>,
        description: impl Into<String>,
        source: Option<String>,
    ) -> Self { Self {
        timestamp: Utc::now(),
        task,
        severity,
        code: code.into(),
        description: description.into(),
        source,
    }}

    pub fn fromError(task: Task, severity: Severity, error: SilError) -> Self {
        Self::new(
            task, severity, error.code, error.description.into_owned(),
            error.source.map(|source| source.to_string()),
        )
    }

    /// Send without blocking input handling or governance on disk I/O.
    /// If the logger cannot accept the entry, retain a console diagnostic.
    pub fn emit(self, logTx: &LogSender) {
        if let Err(error) = logTx.try_send(self) {
            eprintln!("Logging channel {}: {:?}", match &error {
                mpsc::error::TrySendError::Full(_) => "full",
                mpsc::error::TrySendError::Closed(_) => "closed",
            }, error.into_inner());
        }
    }
}

pub struct LoggingService {
    writer  : BufWriter<fs::File>,
    logRx   : mpsc::Receiver<LogEntry>,
    flush   : time::Interval,
    sdToken : CancellationToken,
}
impl LoggingService {
    pub async fn new(
        saveLocation: impl AsRef<Path>,
        sdToken: CancellationToken,
    ) -> Result<(Self, LogSender), io::Error> {
        let logDir = saveLocation.as_ref().join("logs");
        let current = logDir.join("silima.log");
        let previous = logDir.join("silima.previous.log");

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

    async fn writeEntry(&mut self, entry: LogEntry) -> Result<(), io::Error> {
        let mut line = serde_json::to_string(&entry).map_err(io::Error::other)?;
        line.push('\n');
        self.writer.write_all(line.as_bytes()).await?;

        // High-frequency gameplay information belongs in the file, not the terminal.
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

    pub async fn run(&mut self) -> Result<(), io::Error> {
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
        while let Some(entry) = self.logRx.recv().await {
            self.writeEntry(entry).await?;
        }
        self.writeEntry(LogEntry::new(Task::Logging, Severity::Info, ErrorCode::ServiceStopped,
            "Logging service stopped", None)).await?;
        self.writer.flush().await?;
        Ok(())
    }
}
