//! Network-facing services and shared WebSocket authentication helpers.
//!
//! Student and administrator connections exchange JSON over WebSockets. First-time setup uses its
//! own temporary server, while mDNS advertises the normal session on the local network.

#![allow(non_snake_case)]

/// Administrator connection handling and command routing.
pub mod admin;
/// mDNS service announcements and monitoring.
pub mod mdns;
/// Student controller connections and input forwarding.
pub mod students;
/// JSON message construction.
pub mod protocol;
/// Temporary first-time configuration server.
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

/// An optional, direction-specific endpoint for a gamemode watch channel.
pub enum WatchEndpoint {
    /// Allows a handler to publish a new gamemode.
    Sender(watch::Sender<(Gamemode, u32)>),
    /// Allows a handler to observe the current gamemode.
    Receiver(watch::Receiver<(Gamemode, u32)>),
}

/// Upgrades an HTTP request to a WebSocket and transfers the socket, session channels,
/// cancellation token, and optional watch endpoint to the supplied asynchronous handler.
///
/// Logs the upgrade request; authentication and message validation are the handler's
/// responsibility.
pub async fn websocketHandler<FN, FUT>(
    ws: WebSocketUpgrade, 
    bcTx    : broadcast::Sender<SilEvent>,
    token   : CancellationToken,
    handles : FN,
    logTx   : LogSender,
    watchOption : Option<WatchEndpoint>
) -> Response 
    // Generic bounds describe the supplied handler: FN must be a callable that returns FUT, and FUT
    // must be an async Future producing (). Send allows scheduling across threads; 'static means
    // neither value may depend on short-lived borrowed data, not that it lives forever.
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
    // on_upgrade registers a callback for after the HTTP upgrade completes. move transfers the
    // channel handles and token into it so they remain valid when the function returns.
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
/// Hashes the browser-provided password digest with Argon2 for storage as the configured
/// credential verifier.
///
/// # Errors
///
/// Returns the password-hashing error if the verifier cannot be generated.
pub fn hashPassword(shaPassword: &str) -> Result<String, argon2::password_hash::Error> {
    // Method chaining passes successive results along. ? extracts the successful password hash or
    // returns the hashing error before converting it to String.
    let passwordHash = Argon2::default()
        .hash_password(shaPassword.as_bytes())?
        .to_string();
    Ok(passwordHash)
}

/// Verifies a received password digest against an Argon2 verifier. Returns `false` for malformed
/// stored hashes or verification failures.
///
/// This verifies credentials; it does not encrypt the WebSocket connection.
pub fn verifyPassword(
    receivedHash: &str,
    storedHash: &str
) -> bool {
    // let-else extracts the Ok payload or takes the early-return path. A malformed stored hash
    // produces false rather than a panic.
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
