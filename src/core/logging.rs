use std::{path::Path, time::SystemTime};

use tokio::{
    fs::{self, OpenOptions}, io::{AsyncWriteExt, BufWriter}, sync::mpsc
};
use tokio_util::sync::CancellationToken;

use crate::core::{config::Config, error::SilError};
#[derive(Debug)]
pub enum Task {
    Startup,
    Logging,
    Configuration,
    Core,
    Emulation,
    Gameplay,
    Networking,
}
#[derive(Debug)]
pub enum Severity {
    Info,
    Warning,
    Error,
    Critical
}
#[derive(Debug)]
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

    logTx   : mpsc::Sender<LogEntry>,
    logRx   : mpsc::Receiver<LogEntry>,

    sdToken : CancellationToken,
}
impl LoggingService {
    pub async fn new(
        config: Config,
        sdToken: CancellationToken,
    ) -> Result<Self, std::io::Error> {
        let writeLocation = format!("{}/logs", config.paths.saves);
        if !Path::new(&writeLocation).exists() {
            fs::create_dir(writeLocation).await?;
        } else if Path::new(&format!("{}/silima.log", &writeLocation)).exists() {
            if Path::new(&format!("{}/silima.previous.log", &writeLocation)).exists() {
                fs::remove_file(&format!("{}/silima.previous.log", &writeLocation)).await?;
                fs::rename(
                    &format!("{}/silima.log", &writeLocation),
                    &format!("{}/silima.previous.log", &writeLocation)
                ).await?;
            }
        }

        let (tx, mut rx) = mpsc::channel::<LogEntry>(128);
        Ok(Self {
            writeLocation: format!("{}/logs/silima.log", config.paths.saves),

            logTx   : tx,
            logRx   : rx,
            sdToken,
        })
    }
    pub fn subscribe(&self) -> mpsc::Sender<LogEntry> {
        self.logTx.clone()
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
                    writer.write_all(entry.as_bytes()).await?;
                    writer.flush().await?;
                };
            }
            _ = self.sdToken.cancelled() => { break; }
        }}
        Ok(())
    }
    pub async fn run(&mut self) {
        self.scribe();
    }
}
