#![allow(non_snake_case)]
#![allow(unused)]

// dependencies
use axum::{
    extract::ws::WebSocketUpgrade,
    routing::any,
    Router,
};
use tokio::{
    net::{TcpListener, UdpSocket}, sync::{broadcast, watch,},
};
use tokio_util::sync::CancellationToken;
// use serde_json::{json, Value};
use local_ip_address::local_ip;
use tower_http::services::ServeDir;

use std::sync::atomic::AtomicU16;

mod emulation;
mod gameplay;
mod networking;
mod core;

use crate::{core::{
    config::{Config, readYaml}, error::{ErrorCode, SilError},
    events::{Gamemode, Input, SilEvent}, logging::{LoggingService, LogSender, LogEntry, Task, Severity},
}, emulation::retroarch::RetroArchService, networking::WatchEndpoint};
use crate::core::config;
use crate::networking::{
    admin,
    students,
    setup,
};
use crate::gameplay::gamemodes::Gamestate;
use crate::emulation::retroarch;

pub const SILIMA_BUILD_RS_HASH: &str = env!("BUILD_SRC_HASH");
pub const SILIMA_BUILD_JS_HASH: &str = env!("BUILD_CLIENT-CONTROLLER_HASH");
pub const SILIMA_BUILD_VER: &str = env!("CARGO_PKG_VERSION");

const CAPACITY      : usize     = 2048;

pub static ATOMIC_ID: AtomicU16 = AtomicU16::new(1);

/// Transmits a signal to begin the shutdown process for all threads and websockets
async fn shutdownSignal(
    sdToken: CancellationToken,
    logTx: LogSender,
) {
    tokio::select! {
        result = tokio::signal::ctrl_c() => {
            match result {
                Ok(()) => LogEntry::new(Task::Core, Severity::Info, ErrorCode::ShutdownRequested,
                    "Ctrl+C requested shutdown", None).emit(&logTx),
                Err(e) => LogEntry::new(Task::Core, Severity::Error, ErrorCode::ServiceFailed,
                    "Unable to listen for Ctrl+C", Some(e.to_string())).emit(&logTx),
            }
            sdToken.cancel();
        }
        _ = sdToken.cancelled() => {}
    }
}

#[tokio::main] // miso framework
async fn main() {

    println!("♦Silima ver {SILIMA_BUILD_VER}:{SILIMA_BUILD_RS_HASH}{SILIMA_BUILD_JS_HASH}");

    // Configuration determines where the logger can write. Setup errors
    // before this point necessarily go to the console.
    let config = match config::initializeConfig().await {
        Ok(config) => config,
        Err(e) => {
            eprintln!("Unable to initialize configuration: {e}");
            return;
        }
    };

    // Do not share the session's cancellation token with the logger.
    // On normal shutdown it finishes when all producer senders are dropped.
    let logSd = CancellationToken::new();
    let (mut loggingService, logTx) = match LoggingService::new(
        &config.paths.saves, logSd,
    ).await {
        Ok(result) => result,
        Err(e) => {
            eprintln!("Unable to initialize logging: {e}");
            return;
        }
    };

    let logger = tokio::spawn(async move {
        if let Err(e) = loggingService.run().await {
            eprintln!("Logging service failed: {e}");
        }
    });

    LogEntry::new(Task::Startup, Severity::Info, ErrorCode::SessionStarted,
        format!("Silima ver {SILIMA_BUILD_VER}:{SILIMA_BUILD_RS_HASH}{SILIMA_BUILD_JS_HASH}"), None
    ).emit(&logTx);
    LogEntry::new(Task::Configuration, Severity::Info, ErrorCode::ConfigLoaded,
        "Configuration initialized", None).emit(&logTx);

    match runSession(config, logTx.clone()).await {
        Ok(()) => LogEntry::new(Task::Core, Severity::Info, ErrorCode::SessionStopped,
            "Session stopped", None).emit(&logTx),
        Err(e) => LogEntry::fromError(Task::Core, Severity::Critical, e).emit(&logTx),
    }

    // Drop main's sender. The receiver closes after the remaining upgraded
    // websocket handlers also drop their senders.
    drop(logTx);
    if let Err(e) = logger.await {
        eprintln!("Logging task failed: {e}");
    }
}

async fn runSession(config: Config, logTx: LogSender) -> Result<(), SilError> {
    let localIp = local_ip().map_err(|e| SilError {
        code: ErrorCode::ServiceFailed.into(),
        description: format!("Unable to determine local IP: {e}").into(),
        source: None,
    })?;
    let clientAddr = "0.0.0.0";
    let clientPort = 42699u16;
    let adminAddr = "0.0.0.0";
    let adminPort = 42614u16;

    let sdToken = CancellationToken::new();
    let (bcTx, _bcRx) = broadcast::channel(CAPACITY);
    let (waTx, waRx) = watch::channel(config.gamemodeDefaults.initial_state.into());

    let (clTx, clSd, clLog) = (bcTx.clone(), sdToken.clone(), logTx.clone());
    let clientController =
        Router::new()
            .route(
                "/ws", 
                any(
                    move |wsu: WebSocketUpgrade| {
                        networking::websocketHandler(
                            wsu,
                            clTx,
                            clSd,
                            students::handleClient,
                            clLog,
                            None
            )}))
            .nest_service("/media", ServeDir::new("media"))
            .nest_service("/frontend", ServeDir::new("frontend"))
            .fallback_service(ServeDir::new("static/client-controller"));

    let (adTx, adSd, adLog) = (bcTx.clone(), sdToken.clone(), logTx.clone());
    let adminApp =
        Router::new()
            .route(
                "/ws", 
                any(
                    move |wsu: WebSocketUpgrade| {
                        networking::websocketHandler(
                            wsu,
                            adTx,
                            adSd,
                            admin::handleClient,
                            adLog,
                            Some(WatchEndpoint::Sender(waTx))
            )}))
            .nest_service("/media", ServeDir::new("media"))
            .nest_service("/frontend", ServeDir::new("frontend"))
            .fallback_service(ServeDir::new("static/admin"));

    let clientListener = TcpListener::bind(format!("{clientAddr}:{clientPort}"))
        .await.map_err(|e| SilError {
            code: ErrorCode::TcpBindFailed.into(),
            description: format!("Unable to bind client listener on {clientAddr}:{clientPort}").into(),
            source: Some(Box::new(e)),
        })?;
    let adminListener = TcpListener::bind(format!("{adminAddr}:{adminPort}"))
        .await.map_err(|e| SilError {
            code: ErrorCode::TcpBindFailed.into(),
            description: format!("Unable to bind admin listener on {adminAddr}:{adminPort}").into(),
            source: Some(Box::new(e)),
        })?;

    // Bind services before launching discovery and serving connections.
    let raAddr = "127.0.0.1";
    let raPort = "55400";
    let raService = RetroArchService::new(
        raAddr.to_string(),
        format!("{raAddr}:{raPort}"),
        bcTx.clone(),
        sdToken.clone(),
        config.clone(),
        logTx.clone(),
    ).await?;

    let mut gamestateService = Gamestate::new(
        bcTx.clone(),
        waRx,
        sdToken.clone(),
        config.clone(),
        logTx.clone(),
    );

    // Name resolution through mDNS (IP-based connections remain available
    // if discovery cannot be initialized).
    let client_mdns = networking::mdns::mdnsService(
        &config.administration.name,
        clientPort,
        sdToken.clone(),
        logTx.clone(),
    );
    let admin_mdns = networking::mdns::mdnsService(
        &config.administration.name,
        adminPort,
        sdToken.clone(),
        logTx.clone(),
    );

    LogEntry::new(Task::Startup, Severity::Info, ErrorCode::ServiceStarted,
        format!("Students connect to http://{localIp}:{clientPort}"), None).emit(&logTx);
    LogEntry::new(Task::Startup, Severity::Info, ErrorCode::ServiceStarted,
        format!("Admin connect to http://{localIp}:{adminPort}"), None).emit(&logTx);

    if let Err(error) = webbrowser::open(&format!("http://silima-{}.local:{clientPort}", config.administration.name)) {
        LogEntry::new(Task::Startup, Severity::Warning, ErrorCode::BrowserOpenFailed,
            "Could not open client page", Some(error.to_string())).emit(&logTx);
    }
    if let Err(error) = webbrowser::open(&format!("http://silima-{}.local:{adminPort}", config.administration.name)) {
        LogEntry::new(Task::Startup, Severity::Warning, ErrorCode::BrowserOpenFailed,
            "Could not open admin page", Some(error.to_string())).emit(&logTx);
    }

    // Admin and Client Webpage routers and Services
    let (raTx, raSd) = (bcTx.clone(), sdToken.clone());
    let adminCommandParser = tokio::spawn(admin::adminMessageParser(
        raTx, raSd, logTx.clone(),
    ));

    let clientService = 
        axum::serve(clientListener, clientController)
            .with_graceful_shutdown(
                sdToken.clone().cancelled_owned());

    let adminService = 
        axum::serve(adminListener, adminApp)
            .with_graceful_shutdown(
                sdToken.clone().cancelled_owned());

    LogEntry::new(Task::Core, Severity::Info, ErrorCode::ServiceStarted,
        "Press Ctrl+c to exit...", None).emit(&logTx);

    // If either HTTP service ends unexpectedly, cancel the rest of the session.
    let clientTask = async {
        let result = clientService.await;
        sdToken.cancel();
        result
    };
    let adminTask = async {
        let result = adminService.await;
        sdToken.cancel();
        result
    };

    let (adminResult, clientResult, _, _, parserResult, _) = tokio::join!(
        adminTask,
        clientTask,
        raService.run(),
        gamestateService.selfGovern(),
        adminCommandParser,
        shutdownSignal(sdToken.clone(), logTx.clone()),
    );

    for (name, result) in [("Admin", adminResult), ("Client", clientResult)] {
        if let Err(e) = result {
            LogEntry::new(Task::Networking, Severity::Error, ErrorCode::ServiceFailed,
                format!("{name} HTTP service failed"), Some(e.to_string())).emit(&logTx);
        }
    }
    if let Err(e) = parserResult {
        LogEntry::new(Task::Core, Severity::Error, ErrorCode::ServiceFailed,
            "Admin command parser failed", Some(e.to_string())).emit(&logTx);
    }

    for service in [client_mdns, admin_mdns].into_iter().flatten() {
        networking::mdns::shutdownMdns(service, &logTx).await;
    }
    Ok(())
}
