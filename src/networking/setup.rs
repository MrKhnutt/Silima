//! Temporary first-time configuration server.
//!
//! The setup interface binds to loopback, collects the room name, save directory, and password
//! digest, and writes the configuration before the normal services start. Because the save
//! directory is not yet known, failures here use standard error output rather than the session
//! logger.

use axum::{
    extract::ws::{WebSocketUpgrade, Message, WebSocket},
    response::Response,
    routing::any,
    Router,
};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value};
use tokio::{
    net::{TcpListener, UdpSocket},
    sync::{broadcast,},
};
use tokio_util::sync::CancellationToken;
// use serde_json::{json, Value};
use local_ip_address::local_ip;
use tower_http::services::ServeDir;

use std::sync::atomic::AtomicU16;

use super::protocol;

use crate::{
    config::{Config, readYaml, writeYaml}, core::{config::YamlReader, events}, networking,
};

/// Build-time fingerprint of the Rust source.
pub const SILIMA_BUILD_RS_HASH: &str = env!("BUILD_SRC_HASH");
/// Build-time fingerprint of the student controller script.
pub const SILIMA_BUILD_JS_HASH: &str = env!("BUILD_CLIENT-CONTROLLER_HASH");
/// Package version embedded by Cargo.
pub const SILIMA_BUILD_VER: &str = env!("CARGO_PKG_VERSION");

/// Capacity of the setup server's broadcast channel.
const CAPACITY      : usize     = 32;

/// Serves the setup page at `127.0.0.1:42699`, attempts to open it in the default browser, and
/// awaits graceful shutdown when the setup token is cancelled.
///
/// # Panics
///
/// Panics if the temporary TCP listener cannot be bound.
pub async fn initial_Startup() 
{
    let sdToken = CancellationToken::new();
    // Both handles refer to the same cancellation state. The router owns one and the server's
    // graceful-shutdown future owns the other.
    let wsToken = sdToken.clone();
    let (bcTx, _bcRx) = broadcast::channel(CAPACITY);
    
    let ft_controller =
        Router::new()
            .route(
                "/ws", 
                any(
                    move |wsu: WebSocketUpgrade| {
                        websocketHandler(
                            wsu,
                            bcTx,
                            sdToken,
                            handleClient
            )}))
            .nest_service("/media", ServeDir::new("media"))
            .nest_service("/frontend", ServeDir::new("frontend"))
            .fallback_service(ServeDir::new("static/first-time-setup"));

    // await resolves the bind Result; unwrap assumes it succeeded and will panic if the address is
    // unavailable.
    let ft_listener = TcpListener::bind("127.0.0.1:42699")
        .await
        .unwrap();

    if let Err(error) = webbrowser::open("http://127.0.0.1:42699") {
        eprintln!("Could not open startup page: {error}");
    };

    let ft_Service = 
        axum::serve(ft_listener, ft_controller)
            .with_graceful_shutdown(wsToken.cancelled_owned())
            .await;
}
// -> Result<Config, Box<dyn std::error::Error>>

/// Upgrades a setup WebSocket request and invokes the supplied handler with the configuration
/// channel and shutdown token.
async fn websocketHandler<FN, FUT>(
    ws: WebSocketUpgrade, 
    bcTx    : broadcast::Sender<Config>,
    sdToken : CancellationToken,
    handles : FN
) -> Response 
    where
        FN: Fn(
            WebSocket,
            broadcast::Sender<Config>,
            CancellationToken
) -> FUT + Send + 'static, 
     FUT: Future<Output = ()> + Send + 'static, {
    // HTTP request
    // The generic callback is moved into the upgrade closure, so its captured channels remain
    // available after this function returns.
    ws.on_upgrade(move |ws: WebSocket| {
        handles(
            ws,         // websocket
            bcTx,       // broadcast channel
            sdToken.clone()     // cancellation token
        )
    })
}

/// Receives a `config-set` message, reads the existing YAML configuration, applies the room name
/// and save location, hashes the password digest, and attempts to persist the changes.
///
/// The setup token is cancelled when the client handler exits, including on disconnect or a
/// configuration-write failure reported to standard error.
///
/// # Panics
///
/// Panics if configuration loading or password hashing fails, or if required room-name or
/// save-location fields are not strings.
pub async fn handleClient(
    socket: WebSocket, 
    bcTx    : broadcast::Sender<Config>,
    sdToken : CancellationToken
){
    let mut bcRx = bcTx.subscribe();

    let (
        mut wsSender, // Messages TO the student
        mut wsReceiver    // Messages FROM the student
    ) = socket.split();
    // begin process loop
    loop{ tokio::select! {
        result = wsReceiver.next() => {
            match result {
                Some(Ok(Message::Text(text))) => {
                    let recvJson: Value = match serde_json::from_str(&text) {
                        Ok(text)    => { text }
                        Err(_)      => {
                            // log error TODO
                            continue;
                        }
                    };
                    if recvJson["type"] != "config-set" { continue; }
                    
                    // Use YamlReader rather than readYaml here because the latter requires the
                    // credentials that setup is about to fill in. unwrap panics on a load failure.
                    let mut setConfig: Config = YamlReader().unwrap();
                    // let mut setConfig: Config = match readYaml() {
                    //     Ok(cfg) => { cfg }
                    //     _ => {
                    //         // alert client, generate new config, etc.
                    //         // TODO
                    //         continue;
                    //     }
                    // };
                    // The JSON strings are borrowed by as_str(). to_owned() makes independent
                    // String values for the config; unwrap assumes required fields contain valid
                    // strings.
                    setConfig.administration.name   
                        = recvJson["room-name"].as_str().unwrap().to_owned();
                    setConfig.paths.saves           
                        = recvJson["save-location"].as_str().unwrap().to_owned();
                    setConfig.administration.password 
                        = networking::hashPassword(
                            recvJson["password"]
                                .as_str()
                                .unwrap_or("")
                            ).unwrap();

                    if let Err(e) = writeYaml(&setConfig) {
                        eprintln!("config failed: {e}");
                    }
                    break;
                }
                Some(Ok(Message::Close(_))) => { break; }
                Some(Ok(_)) => { continue; }
                Some(Err(_)) => { break; }
                None => { break; }
            }
        }
        // nothing should be received here
        _ = bcRx.recv() => { continue; }
    }}
    sdToken.cancel();
}

