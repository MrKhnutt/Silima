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
    config::{Config, readYaml}, events::{Gamemode, Input, SilEvent},
}, emulation::retroarch::RetroArchService, networking::WatchEndpoint};
use crate::core::config;
use crate::networking::{
    admin,
    students,
    setup,
};
use crate::emulation::retroarch;

pub const SILIMA_BUILD_RS_HASH: &str = env!("BUILD_SRC_HASH");
pub const SILIMA_BUILD_JS_HASH: &str = env!("BUILD_CLIENT-CONTROLLER_HASH");
pub const SILIMA_BUILD_VER: &str = env!("CARGO_PKG_VERSION");

const CAPACITY      : usize     = 32;

pub static ATOMIC_ID: AtomicU16 = AtomicU16::new(1);

/// Transmits a signal to begin the shutdown process for all threads and websockets
async fn shutdownSignal(
    sdToken         :   CancellationToken
) {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => { sdToken.cancel(); }
            _ = sdToken.cancelled()     => { sdToken.cancel(); }
    }
}

#[tokio::main] // miso framework
async fn main() {

    println!("♦Silima ver {SILIMA_BUILD_VER}:{SILIMA_BUILD_RS_HASH}{SILIMA_BUILD_JS_HASH}");

    // **IP ADDRESSES**
    let localIp = local_ip().unwrap();
    let clientAddr = "0.0.0.0";
    let clientPort = "42699";

    let adminAddr = "0.0.0.0";
    let adminPort = "42614";

    // first time setup
    let mut config: Config;
    // loop {
    //     match readYaml() {
    //         Ok(config) => {
    //             if (
    //                 config.administration.name.is_empty()       ||
    //                 config.administration.password.is_empty()   ||
    //                 config.paths.saves.is_empty()
    //             ) {
    //                 Initial::initial_Startup().await;
    //             } else {
    //                 break;
    //             }
    //         }
    //         Err(e) => {
    //             ConfigYaml::remakeYaml();
    //             println!("{e}");
    //         }
    //     }
    // }

    // I don't know what I was doing here but it sucks, redo this
    readYaml().await;
    {
        let mut i = 0;
        loop {
            match readYaml().await {
                Ok(config) => { break; }
                Err(e) => {
                    //todo log error
                    //todo limit tries
                    let _ = config::yamlCodeReader(e);
                    setup::initial_Startup().await;
                }
            }
            if (i > 10) {
                panic!("too many attempts");
            }
            i += 1;
        }
    }
    let config = readYaml().await.unwrap();
    // end mess

    println!("Students connect to http://{localIp}:{clientPort}");
    println!("Admin connect to http://{localIp}:{adminPort}");

    let sdToken = CancellationToken::new();
    let (bcTx, _bcRx) = broadcast::channel(CAPACITY);
    // T is send, R is receive
    let (waTx, waRx) = watch::channel(config.gamemodeDefaults.initial_state.into());

    let (clTx, clSd) = (bcTx.clone(), sdToken.clone());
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
                            None
            )}))
            .nest_service("/media", ServeDir::new("media"))
            .nest_service("/frontend", ServeDir::new("frontend"))
            .fallback_service(ServeDir::new("static/client-controller"));

    let (adTx, adSd) = (bcTx.clone(), sdToken.clone());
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
                            Some(WatchEndpoint::Sender(waTx))
            )}))
            .nest_service("/media", ServeDir::new("media"))
            .nest_service("/frontend", ServeDir::new("frontend"))
            .fallback_service(ServeDir::new("static/admin"));

    let clientListener = TcpListener::bind(format!("{clientAddr}:{clientPort}"))
        .await
        .unwrap();
    let adminListener = TcpListener::bind(format!("{adminAddr}:{adminPort}"))
        .await
        .unwrap();

    // name resolution through mdns
    let client_mdns = networking::mdns::mdnsService(
        &config.administration.name,
        clientListener.local_addr().unwrap().port(),
    );
    let admin_mdns = networking::mdns::mdnsService(
        &config.administration.name,
        adminListener.local_addr().unwrap().port(),
    );

    // if let Err(error) = webbrowser::open(&format!("http://{localIp}:{adminPort}")) {
    //     eprintln!("Could not open admin page: {error}");
    // } 
    // if let Err(error) = webbrowser::open(&format!("http://{localIp}:{clientPort}")) {
    //     eprintln!("Could not open client page: {error}");
    // }
    if let Err(error) = webbrowser::open(&format!("http://silima-{}.local:{clientPort}", config.administration.name)) {
        eprintln!("Could not open client page: {error}");
    }
    if let Err(error) = webbrowser::open(&format!("http://silima-{}.local:{adminPort}", config.administration.name)) {
        eprintln!("Could not open admin page: {error}");
    } 
        
    println!("{}", format!("Listening on ws://{clientAddr}:{clientPort}/ws"));

    //retroarch network controllerreadYaml
    let raAddr = "127.0.0.1";
    let raPort = "55400";
    println!("{}", format!("Talking on {raAddr}:0"));

    let (raTx, raSd) = (bcTx.clone(), sdToken.clone());
    
    let mut raService = RetroArchService::new(
        raAddr.to_string(), 
        format!("{raAddr}:{raPort}"), 
        raTx, 
        raSd
    ).await.run();
    
    // let raControllerParser = tokio::spawn(async move {
    //     retroarch::handleRa(
    //         raAddr.to_string(), 
    //         format!("{raAddr}:{raPort}"), 
    //         raTx,
    //         raSd
    //     ).await
    // });
    let (raTx, raSd) = (bcTx.clone(), sdToken.clone());
    let adminCommandParser = tokio::spawn(async move {
        admin::adminMessageParser(
            raTx,
            raSd
        ).await
    });

    let clientService = 
        axum::serve(clientListener, clientController)
            .with_graceful_shutdown(
                shutdownSignal(sdToken.clone()));

    let adminService = 
        axum::serve(adminListener, adminApp)
            .with_graceful_shutdown(
                shutdownSignal(sdToken.clone()));

    println!("Press Ctrl+c to exit...");

    let _ = tokio::join!(
        adminService,           // Admin served webpage
        clientService,          // Client Controller
        // raControllerParser,     // Parser for Controller Echoing
        raService,
        adminCommandParser,     // Parser for Admin input? Redundant?
    );
}
