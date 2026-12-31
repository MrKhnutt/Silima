//! Student controller WebSocket service.
//!
//! Each live connection is assigned a numeric client ID and forwards controller button labels
//! into the session event bus. The gameplay service owns the voter registry and validates the
//! buttons; emulator transmission is handled separately.

#![allow(non_snake_case)]

// dependencies
use axum::{
    extract::ws::{Message, WebSocket},
};
use tokio::sync::{broadcast};
use serde_json::{Value};
use futures_util::{SinkExt, StreamExt};
use tokio_util::sync::CancellationToken;
use std::sync::atomic::Ordering;

use super::protocol;
use crate::emulation::button::Button;

use crate::{core::{
    events::{Input, MessageType},
    error::ErrorCode,
    logging::{LogSender, LogEntry, Task, Severity},
}, networking::WatchEndpoint};
use crate::{
    ATOMIC_ID, 
    SILIMA_BUILD_JS_HASH, 
    SilEvent,
};

/// Allocates a client ID, sends the ID and server version to the controller, then publishes a
/// connection event to register the voter.
///
/// Receives JSON input messages and forwards their button labels with the server-assigned client
/// ID. A missing or non-string label uses the invalid-button sentinel. A controller fingerprint
/// mismatch is logged once per connection but does not prevent voting.
///
/// Publishes a disconnection event after the initialized connection ends. A normal disconnect
/// does not cancel the session; a shutdown signal cancels the shared token. The optional watch
/// endpoint is unused, and poll events are not forwarded to the student socket.
pub async fn handleClient(
    socket: WebSocket, 
    token   : CancellationToken,
    bcTx    : broadcast::Sender<SilEvent>,
    logTx   : LogSender,
    wa      : Option<WatchEndpoint>
){
    // fetch_add increments the counter atomically and returns its previous value, so concurrent
    // connections can claim IDs without a mutex. Relaxed ordering is sufficient for this counter
    // alone; u16 can eventually wrap.
    let userID = ATOMIC_ID.fetch_add(1, Ordering::Relaxed);
    let mut bcRx = bcTx.subscribe();
    let mut waRx = match wa {
        Some(WatchEndpoint::Receiver(wa)) => {
            //Todo: log successful handoff to client
            wa
        }
        _ => {
            //Todo: log failure
            // notify client of failure
            // disconnect
            return;
        }
    };

    // Destructure the WebSocket into a mutable outgoing sink and incoming stream. Each half can be
    // advanced independently.
    let (
        mut wsSender, // Messages TO the student
        mut wsReceiver    // Messages FROM the student
    ) = socket.split();

    // Establish websocket; a failed send is not recoverable by retrying
    // indefinitely on the same connection.
    for package in [protocol::assignUserID(userID), protocol::sendVersion()] {
        // Wait on either cancellation or sending this handshake package. The send branch yields a
        // Result; cancellation returns from the handler immediately.
        let result = tokio::select! {
            _ = token.cancelled() => return,
            result = wsSender.send(Message::Text(package.into())) => result,
        };
        if let Err(e) = result {
            LogEntry::new(Task::Networking, Severity::Warning, ErrorCode::WebsocketError,
                format!("Failed to initialize client {userID}"), Some(e.to_string())).emit(&logTx);
            return;
        }
    }
    LogEntry::new(Task::Networking, Severity::Info, ErrorCode::ClientConnected,
        format!("Client {userID} connected"), None).emit(&logTx);
    let _ = bcTx.send(SilEvent::ServerMessage(MessageType::Info(
        format!("Client {userID} connected"))));
    let _ = bcTx.send(SilEvent::ClientConnected(userID));
    let (mut state, mut stateID) = *waRx.borrow_and_update();

    let mut versionWarning = false;

    // begin process loop
    // select! handles incoming frames, broadcast events, and shutdown concurrently. One ready
    // branch executes for each iteration.
    loop{ tokio::select! {
        result = wsReceiver.next() => {
            // decode input from websocket
            match result {
                // The stream yields Option<Result<Message, _>>. This nested pattern handles only a
                // successful text frame and binds its text; None and errors are handled below.
                Some(Ok(Message::Text(text))) => {
                    let recvJson: Value = match serde_json::from_str(&text) {
                        Ok(text)    => { text }
                        Err(e)      => {
                            LogEntry::new(Task::Networking, Severity::Warning, ErrorCode::InvalidClientMessage,
                                format!("Input received from {userID} could not be recognized"), Some(e.to_string())).emit(&logTx);
                            // received input could not be recognized
                            bcTx.send(SilEvent::ClientMessage(userID, MessageType::Warning(
                                format!("Input received from {userID} could not be recognized")
                                .to_string())));
                            continue;
                        }
                    };
                    // as_str returns Option<&str>; unwrap_or supplies a default for a missing or
                    // non-string JSON field, unlike unwrap which would panic.
                    let recvHash = recvJson["hash"].as_str().unwrap_or("");
                    if SILIMA_BUILD_JS_HASH != recvHash && !versionWarning {
                        versionWarning = true;
                        LogEntry::new(Task::Networking, Severity::Warning, ErrorCode::ClientVersionMismatch,
                            format!("Console {userID} is out of date"), None).emit(&logTx);
                        // TODO, inform user client is out of date and dc
                        bcTx.send(SilEvent::ClientMessage(userID, MessageType::Warning(
                            format!("Console {userID} is out of date")
                            .to_string())));
                        // continue;
                    }

                    // match type of received information and process
                    // match produces a Result indicating whether the message type was handled. Some
                    // binds a present string; None also covers missing and incorrectly typed
                    // fields.
                    let error = match recvJson["type"].as_str() {
                        Some("input") => {
                            let _ = bcTx.send(SilEvent::Input(Input{
                                clientId : userID,
                                // as_str borrows the label, unwrap_or substitutes the
                                // invalid-button label when absent, and into() converts it into the
                                // owned String required by Input.
                                input    : recvJson["value"]
                                                .as_str()
                                                .unwrap_or(Button::Invalid.asStr())
                                                .into(),
                                gamemode : state,
                                stateID,
                            }));
                            Ok("Ok")
                        }
                        // other input goes here...
                        Some(_) => {
                            let e = format!("Unrecognized message type from client {userID}");
                            Err(e)
                        }
                        None =>{
                            let e = format!("No type decoded from client {userID}");
                            Err(e)
                        }
                    };
                    match error {
                        Ok(_) => {}
                        Err(e) => {
                            LogEntry::new(Task::Networking, Severity::Warning, ErrorCode::InvalidClientMessage,
                                e.clone(), None).emit(&logTx);
                            let _ = bcTx.send(SilEvent::ClientMessage(userID, MessageType::Error(e)));
                        }
                    }
                }

                Some(Ok(Message::Close(_))) => {
                    break;
                }

                // Any other result
                Some(Ok(msg)) => {
                    // Ping and pong are normal websocket control frames.
                    // matches! evaluates a pattern and yields a bool. | accepts either control
                    // frame, and _ ignores its payload.
                    if matches!(msg, Message::Ping(_) | Message::Pong(_)) { continue; }
                    LogEntry::new(Task::Networking, Severity::Warning, ErrorCode::InvalidClientMessage,
                        format!("Unexpected message from {userID}"), None).emit(&logTx);
                    bcTx.send(SilEvent::ClientMessage(
                        userID, 
                        MessageType::Warning(format!("Unexpected message from {userID}")))
                    );
                    // break;
                }
                Some(Err(error)) => {
                    LogEntry::new(Task::Networking, Severity::Warning, ErrorCode::WebsocketError,
                        format!("WebSocket error from client {userID}"), Some(error.to_string())).emit(&logTx);
                    bcTx.send(SilEvent::ClientMessage(
                        userID, 
                        MessageType::Error(format!("WebSocket error: {error} from {userID}")))
                    );
                    break;
                }
                None => { break; }
            }
        }
        result = waRx.changed() => {
            if let Ok(gamestate) = result {
                (state, stateID) = *waRx.borrow_and_update();
            };
        }
        result = bcRx.recv() => {
            match result {
                Ok(SilEvent::ShutdownSignal(_)) => {
                    token.cancel();
                    break;
                }
                // Lagged means this receiver fell behind the bounded broadcast buffer and skipped
                // entries. It can continue; Closed instead means no further events can arrive.
                Err(broadcast::error::RecvError::Lagged(count)) => {
                    LogEntry::new(Task::Networking, Severity::Warning, ErrorCode::NetworkLagged,
                        format!("Client {userID} missed {count} broadcast messages"), None).emit(&logTx);
                }
                Err(broadcast::error::RecvError::Closed) => break,
                _ => {}
            }
        }
        // shutdown signal recieved
        _ = token.cancelled() => {
            break;
        }
    }}
    LogEntry::new(Task::Networking, Severity::Info, ErrorCode::ClientDisconnected,
        format!("Client {userID} disconnected"), None).emit(&logTx);
    let _ = bcTx.send(SilEvent::ClientDisconnected(userID));
}
