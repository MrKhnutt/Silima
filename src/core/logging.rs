use serde::{Deserialize, Serialize};
use std::{alloc::System, path::{Path, PathBuf}, time::{Duration, SystemTime}};

use tokio::{
    fs::{self, OpenOptions}, io::{AsyncWriteExt, BufWriter}, sync::mpsc, time
};
use tokio_util::sync::CancellationToken;

const FLUSH_INT: u64 = 1357;

#[derive(Debug, Serialize)]
pub enum Task {
    Startup,
    Logging,
    Configuration,
    Core,
    Emulation,
    Gameplay,
    Networking,
}
#[derive(Debug, Serialize)]
pub enum Severity {
    Info,
    Warning,
    Error,
    Critical
}
#[derive(Debug, Serialize)]
pub struct LogEntry {
    pub timestamp       : SystemTime,
    pub task            : Task,
    pub severity        : Severity,
    pub code            : u16,
    pub description     : String,
    pub source          : Option<String>
}
impl LogEntry {
    pub fn new(
        task: Task,
        severity : Severity,
        code: u16,
        description: String,
        source: Option<String>
    ) -> Self { Self {
        timestamp: SystemTime::now(),
        task,
        severity,
        code,
        description,
        source,
    }}
}
pub struct LoggingService {
    writeLocation       : PathBuf,

    logRx   : mpsc::Receiver<LogEntry>,

    flush   : time::Interval,

    sdToken : CancellationToken,
}
impl LoggingService {
    pub async fn new(
        saveLocation: impl AsRef<Path>,
        sdToken: CancellationToken,
    ) -> Result<(Self, mpsc::Sender<LogEntry>), std::io::Error> {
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

        let (tx, mut rx) = mpsc::channel::<LogEntry>(128);
        Ok((Self {
            writeLocation: current,

            logRx   : rx,
            sdToken,
            flush   : time::interval(Duration::from_millis(FLUSH_INT)),
        }, tx))
    }
    async fn scribe(&mut self) -> Result<(), std::io::Error> {
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.writeLocation)
            .await?;
        let mut writer = BufWriter::new(file);

        loop { tokio::select! {
            result = self.logRx.recv() => {
                if let Some(entry) = result {
                    writer.write_all(self.seraializeEntry(entry).as_bytes()).await?;
                } else { break; };
            }
            _ = self.flush.tick() => {
                writer.flush().await?;
            }
            
            _ = self.sdToken.cancelled() => { break; }
        }}
        self.logRx.close();

        while let Some(entry) = self.logRx.recv().await {
            writer.write_all(self.seraializeEntry(entry).as_bytes()).await?;
        }

        writer.flush().await?;
        Ok(())
    }
    pub async fn run(&mut self) -> Result<(), std::io::Error> {
        self.scribe().await
    }
    pub fn seraializeEntry(&self, entry: LogEntry) -> String {
        format!("{}\n", serde_json::to_string(&entry).unwrap())
    }
}
