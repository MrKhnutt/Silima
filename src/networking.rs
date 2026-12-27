#![allow(non_snake_case)]

pub mod admin;
pub mod mdns;
pub mod students;
pub mod protocol;
pub mod setup;

// dependencies
use axum::{
    extract::ws::{WebSocket, WebSocketUpgrade},
    response::Response,
};
use tokio::sync::{broadcast, watch};
use tokio_util::sync::CancellationToken;
use argon2::{
    Argon2,
    password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash},
};

use crate::core::{
    events::{Gamemode, MessageType, SilEvent},
    error::ErrorCode,
    logging::{LogSender, LogEntry, Task, Severity},
};
// use serde_json::{Value};

pub enum WatchEndpoint {
    Sender(watch::Sender<Gamemode>),
    Receiver(watch::Receiver<Gamemode>),
}

/// A simple function that takes in a handler in the style of ```AdminWebsocket::handleClient``` as 
/// it's main argument, the websocket is created and handed off to the functional parameter
pub async fn websocketHandler<FN, FUT>(
    ws: WebSocketUpgrade, 
    bcTx    : broadcast::Sender<SilEvent>,
    token   : CancellationToken,
    handles : FN,
    logTx   : LogSender,
    watchOption : Option<WatchEndpoint>
) -> Response 
    where
        FN: Fn(
            WebSocket,
            CancellationToken,
            broadcast::Sender<SilEvent>,
            LogSender,
            Option<WatchEndpoint>
) -> FUT + Send + 'static, 
     FUT: Future<Output = ()> + Send + 'static, {
    LogEntry::new(Task::Networking, Severity::Info, ErrorCode::ConnectionRequested,
        "WebSocket connection requested", None).emit(&logTx);
    bcTx.send(SilEvent::ServerMessage(MessageType::Info("Connection Request Received".to_string())));
    // HTTP request
    ws.on_upgrade(move |ws: WebSocket| {
        handles(
            ws,         // websocket
            token,      // cancellation token
            bcTx,       // broadcast channel
            logTx,      // logging channel
            watchOption
        )
    })
}
pub fn hashPassword(shaPassword: &str) -> Result<String, argon2::password_hash::Error> {
    let passwordHash = Argon2::default()
        .hash_password(shaPassword.as_bytes())?
        .to_string();
    Ok(passwordHash)
}

pub fn verifyPassword(
    receivedHash: &str,
    storedHash: &str
) -> bool {
    let Ok(parsedHash) = PasswordHash::new(storedHash) else {
        return false;
    };

    Argon2::default()
        .verify_password(
            receivedHash.as_bytes(),
            &parsedHash,
        )
        .is_ok()
}
