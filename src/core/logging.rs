use serde::{Deserialize, Serialize};
use std::{path::Path, time::{Duration, SystemTime}};

use tokio::{
    fs::{self, OpenOptions}, io::{AsyncWriteExt, BufWriter}, sync::mpsc, time
};
use tokio_util::sync::CancellationToken;

use crate::core::{config::Config, error::SilError};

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

pub struct LoggingService {
    writeLocation       : String,

    logRx   : mpsc::Receiver<LogEntry>,

    flush   : time::Interval,

    sdToken : CancellationToken,
}
impl LoggingService {
    pub async fn new(
        config: Config,
        sdToken: CancellationToken,
    ) -> Result<(Self, mpsc::Sender<LogEntry>), std::io::Error> {
        let writeLocation = format!("{}/logs", config.paths.saves);
        if !Path::new(&writeLocation).exists() {
            fs::create_dir(writeLocation).await?;
        } else if Path::new(&format!("{}/silima.log", &writeLocation)).exists() {
            if Path::new(&format!("{}/silima.previous.log", &writeLocation)).exists() {
                fs::remove_file(&format!("{}/silima.previous.log", &writeLocation)).await?;
            }
            fs::rename(
                &format!("{}/silima.log", &writeLocation),
                &format!("{}/silima.previous.log", &writeLocation)
            ).await?;
        }

        let (tx, mut rx) = mpsc::channel::<LogEntry>(128);
        Ok((Self {
            writeLocation: format!("{}/logs/silima.log", config.paths.saves),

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
                };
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
        serde_json::to_string(&entry).unwrap()
    }
}
