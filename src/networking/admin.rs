//! Administrator WebSocket service.
//!
//! Each connection must authenticate before issuing session commands or receiving live state.
//! Commands are translated into watch updates or broadcast events. The live browser log is
//! assembled from session events rather than reading the persistent log file.

#![allow(non_snake_case)]

use axum::extract::ws::{Message, WebSocket};
use futures_util::{SinkExt, StreamExt};
use serde_json::Value;
use tokio::sync::broadcast;
use tokio_util::sync::CancellationToken;

use super::protocol;
use crate::{
    core::{
        config, events::{AdminAction, Gamemode, MessageType, SilEvent},
        error::ErrorCode,
        logging::{LogSender, LogEntry, Task, Severity},
    },
    networking::{self, WatchEndpoint},
};

/// Converts a server message into the browser's severity label and text. Ping messages use the
/// informational level.
fn logMessage(message: MessageType) -> (&'static str, String) {
    match message {
        MessageType::Critical(msg) => ("critical", msg),
        MessageType::Error(msg) => ("error", msg),
        MessageType::Warning(msg) => ("warning", msg),
        MessageType::Info(msg) => ("info", msg),
        MessageType::Ping(msg) => ("info", msg),
    }
}

/// Builds an `admin-log` envelope with a severity label and message.
fn logPackage(level: &str, message: String) -> String {
    protocol::adminMessage("admin-log", serde_json::json!({
        "level": level,
        "message": message,
    }))
}

/// Builds an `admin-error` response containing the supplied message.
fn adminError(message: &str) -> String {
    protocol::adminMessage("admin-error", message)
}

/// Logs a rejected administrator command and returns its serialized error response.
fn rejectCommand(logTx: &LogSender, message: &str) -> String {
    LogEntry::new(Task::Networking, Severity::Warning, ErrorCode::AdminCommandRejected,
        message, None).emit(logTx);
    adminError(message)
}

/// Sends one JSON text frame while observing cancellation. Returns `false` on cancellation or a
/// logged send failure.
async fn sendAdmin(
    sender: &mut futures_util::stream::SplitSink<WebSocket, Message>,
    token: &CancellationToken,
    logTx: &LogSender,
    json: String,
) -> bool {
    let result = tokio::select! {
        _ = token.cancelled() => return false,
        result = sender.send(Message::Text(json.into())) => result,
    };
    if let Err(e) = result {
        LogEntry::new(Task::Networking, Severity::Warning, ErrorCode::WebsocketError,
            "Unable to send administrator websocket message", Some(e.to_string())).emit(logTx);
        return false;
    }
    true
}

/// Authenticates the administrator using the stored credential verifier, then forwards accepted
/// commands and live session events.
///
/// Upon authentication, discards the pre-authentication event backlog, sends mode and version
/// information, and requests fresh state. Vote periods must be whole milliseconds between one and
/// 86,400,000; mode changes reject unknown IDs and Meritocracy.
///
/// Closing this connection does not shut down the classroom session. An explicit shutdown command
/// or shutdown event cancels the shared token.
pub async fn handleClient(
    socket: WebSocket,
    token: CancellationToken,
    bcTx: broadcast::Sender<SilEvent>,
    logTx: LogSender,
    waTx: Option<WatchEndpoint>,
) {
    let (mut wsSender, mut wsReceiver) = socket.split();
    let mut bcRx = bcTx.subscribe();
    let mut verified = false;

    LogEntry::new(Task::Networking, Severity::Info, ErrorCode::ClientConnected,
        "Admin connected", None).emit(&logTx);
    let _ = bcTx.send(SilEvent::ServerMessage(MessageType::Info("Admin connected".into())));

    'connection: loop {
        let response = tokio::select! {
            _ = token.cancelled() => break,
            result = wsReceiver.next() => {
                let text = match result {
                    Some(Ok(Message::Text(text))) => text,
                    Some(Err(e)) => {
                        LogEntry::new(Task::Networking, Severity::Warning, ErrorCode::WebsocketError,
                            "Administrator websocket receive error", Some(e.to_string())).emit(&logTx);
                        break;
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    _ => continue,
                };
                let msg: Value = match serde_json::from_str(&text) {
                    Ok(value) => value,
                    Err(_) if verified => {
                        let response = rejectCommand(&logTx, "Invalid administrator JSON");
                        if !sendAdmin(&mut wsSender, &token, &logTx, response).await {
                            break;
                        }
                        continue;
                    }
                    Err(_) => {
                        LogEntry::new(Task::Networking, Severity::Warning, ErrorCode::InvalidClientMessage,
                            "Invalid JSON received from unauthenticated administrator connection", None).emit(&logTx);
                        continue;
                    },
                };
                let kind = msg.get("type").and_then(Value::as_str);
                let value = msg.get("value");

                if !verified {
                    if kind != Some("password-request") { continue; }
                    verified = match (value.and_then(Value::as_str), config::readYaml().await) {
                        (Some(sha), Ok(cfg)) => networking::verifyPassword(sha, &cfg.administration.password),
                        (_, Err(e)) => {
                            // Do not log config contents, credential hashes, or raw login payloads.
                            LogEntry::new(Task::Configuration, Severity::Error, e.code,
                                "Unable to read configuration for administrator authentication", None).emit(&logTx);
                            false
                        }
                        _ => false,
                    };
                    if verified {
                        LogEntry::new(Task::Networking, Severity::Info, ErrorCode::AdminAuthenticated,
                            "Administrator authenticated", None).emit(&logTx);
                    } else {
                        LogEntry::new(Task::Networking, Severity::Warning, ErrorCode::AdminAuthFailed,
                            "Administrator authentication failed", None).emit(&logTx);
                    }
                    if !sendAdmin(&mut wsSender, &token, &logTx, protocol::passwordResponse(verified)).await {
                        break;
                    }
                    if verified {
                        // Drop events predating authentication and request the current registry.
                        bcRx = bcTx.subscribe();
                        for package in [protocol::gamemodesPackage(), protocol::sendVersion()] {
                            if !sendAdmin(&mut wsSender, &token, &logTx, package).await {
                                break 'connection;
                            }
                        }
                        let _ = bcTx.send(SilEvent::AdminMessage(AdminAction::RequestState));
                    }
                    continue;
                }

                match kind {
                    Some("shutdown") => {
                        LogEntry::new(Task::Core, Severity::Info, ErrorCode::ShutdownRequested,
                            "Administrator requested shutdown", None).emit(&logTx);
                        token.cancel();
                        break;
                    }
                    Some("request-state") => {
                        let _ = bcTx.send(SilEvent::AdminMessage(AdminAction::RequestState));
                        None
                    }
                    Some("vote-state") => {
                        let mode = value.and_then(Value::as_u64)
                            .and_then(Gamemode::fromId)
                            .filter(|mode| *mode != Gamemode::Meritocracy);
                        match (mode, &waTx) {
                            (Some(mode), Some(WatchEndpoint::Sender(tx))) => {
                                if tx.send(mode).is_ok() {
                                    LogEntry::new(Task::Networking, Severity::Info, ErrorCode::AdminCommand,
                                        format!("Administrator requested gamemode {mode:?}"), None).emit(&logTx);
                                    let _ = bcTx.send(SilEvent::ServerMessage(MessageType::Info(
                                        format!("Setting gamemode to {mode:?}")
                                    )));
                                    None
                                } else {
                                    Some(rejectCommand(&logTx, "Gamemode service is unavailable."))
                                }
                            }
                            _ => Some(rejectCommand(&logTx, "Invalid gamemode.")),
                        }
                    }
                    Some("set-voting-period") => {
                        match value.and_then(Value::as_u64) {
                            Some(period) if (1..=86_400_000).contains(&period) => {
                                LogEntry::new(Task::Networking, Severity::Info, ErrorCode::AdminCommand,
                                    format!("Administrator requested voting period {period} ms"), None).emit(&logTx);
                                let _ = bcTx.send(SilEvent::AdminMessage(AdminAction::VotePeriod(period as usize)));
                                None
                            }
                            _ => Some(rejectCommand(&logTx, "Voting period must be a positive whole number of milliseconds (at most one day).")),
                        }
                    }
                    _ => Some(rejectCommand(&logTx, "Unrecognized administrator command.")),
                }
            }
            event = bcRx.recv(), if verified => {
                match event {
                    Ok(SilEvent::AdminSnapshot(json)) | Ok(SilEvent::PollUpdate(json)) => Some(json),
                    Ok(SilEvent::SelectedInput(button)) => {
                        Some(protocol::adminMessage("selected-input", button.asStr()))
                    }
                    Ok(SilEvent::ServerError(msg)) => {
                        Some(logPackage("error", msg))
                    }
                    Ok(SilEvent::ServerMessage(message)) => {
                        let (level, msg) = logMessage(message);
                        Some(logPackage(level, msg))
                    }
                    Ok(SilEvent::ClientError(uid, msg)) => {
                        Some(logPackage("error", format!("Client {uid}: {msg}")))
                    }
                    Ok(SilEvent::ClientMessage(uid, message)) => {
                        let (level, msg) = logMessage(message);
                        // Avoid streaming per-input informational traffic to the browser.
                        if level == "info" {
                            None
                        } else {
                            Some(logPackage(level, format!("Client {uid}: {msg}")))
                        }
                    }
                    Ok(SilEvent::ShutdownSignal(_)) => {
                        token.cancel();
                        break;
                    }
                    Ok(_) => None,
                    Err(broadcast::error::RecvError::Lagged(count)) => {
                        LogEntry::new(Task::Networking, Severity::Warning, ErrorCode::NetworkLagged,
                            format!("Administrator missed {count} broadcast messages"), None).emit(&logTx);
                        let _ = bcTx.send(SilEvent::AdminMessage(AdminAction::RequestState));
                        Some(logPackage("warning", format!("Missed {count} broadcast messages; requesting current state.")))
                    }
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
        };

        if let Some(json) = response {
            if !sendAdmin(&mut wsSender, &token, &logTx, json).await {
                break;
            }
        }
    }

    LogEntry::new(Task::Networking, Severity::Info, ErrorCode::ClientDisconnected,
        "Admin disconnected", None).emit(&logTx);
    let _ = bcTx.send(SilEvent::ServerMessage(MessageType::Info("Admin disconnected".into())));
}

/// Listens for broadcast shutdown signals independently of administrator connections. Cancels the
/// application on a shutdown signal, logs lagged events, and returns on cancellation or channel
/// closure.
pub async fn adminMessageParser(
    bcTx: broadcast::Sender<SilEvent>,
    token: CancellationToken,
    logTx: LogSender,
) {
    let mut bcRx = bcTx.subscribe();
    loop {
        tokio::select! {
            _ = token.cancelled() => break,
            event = bcRx.recv() => {
                match event {
                    Ok(SilEvent::ShutdownSignal(_)) => {
                        token.cancel();
                        break;
                    }
                    Err(broadcast::error::RecvError::Closed) => break,
                    Err(broadcast::error::RecvError::Lagged(count)) => {
                        LogEntry::new(Task::Core, Severity::Warning, ErrorCode::NetworkLagged,
                            format!("Admin command parser missed {count} broadcast messages"), None).emit(&logTx);
                    }
                    _ => {}
                }
            }
        }
    }
}
