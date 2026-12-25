pub mod anarchy;
pub mod hegemony;
pub mod heterodoxy;
pub mod polyarchy;
pub mod sortition;
pub mod democracy;
pub mod isocracy;
pub mod meritocracy;

use std::{collections::HashMap, hash::Hash, time::Duration};

use tokio::{sync::{broadcast, watch}, time::{self, Interval}};
use tokio_util::sync::CancellationToken;

use crate::core::{config::{self, GamemodeDefaults}, events::{Gamemode, SilEvent}};

#[derive(serde::Deserialize, Clone)]
#[serde(rename_all = "kebab-case")]
pub(super) struct Config {
    #[serde(rename = "gamemode-defaults")]
    gamemodeDefaults: GamemodeDefaults
}
pub(super) struct Gamestate {
    address     : String,                       // broadcast address
    config      : Config,                       // init state
    state       : Gamemode,                     // curr game state

    bcTx        : broadcast::Sender<SilEvent>,  // broadcast channel
    bcRx        : broadcast::Receiver<SilEvent>,//
    waRx        : watch::Receiver<Gamemode>,    // watch channel

    pub sdToken     : CancellationToken,        // application token
    pub gmToken     : CancellationToken,        // gamestate token

    interval    : time::Interval,               // voting period
    voteMap     : HashMap<u16, i32>,            // hashmap of all votes
    
    pendingVote : i32,                          // I don't remember
}

impl Gamestate {
    pub fn new(
        udpAddress  : String,
        bcTx        : broadcast::Sender<SilEvent>,
        waRx        : watch::Receiver<Gamemode>,
        sdToken     : CancellationToken,
        config      : Config,
    ) -> Self {
        let mut state = config.gamemodeDefaults.initial_state.into();
        let interval = time::interval(
            Duration::from_millis( match state {
                Gamemode::Democracy => 
                    { config.gamemodeDefaults.democracy_defaults.voting_period }
                Gamemode::Anarchy => 
                    { config.gamemodeDefaults.anarchy_defaults.voting_period }
                Gamemode::Paused => 
                    { 0 } // paused
                Gamemode::Sortition => 
                    { config.gamemodeDefaults.sortition_defaults.voting_period }
                Gamemode::Hegemony =>
                    { config.gamemodeDefaults.hegemony_defaults.voting_period }
                Gamemode::Heterodoxy =>
                    { config.gamemodeDefaults.heterodoxy_defaults.voting_period }
                Gamemode::Polyarchy =>
                    { config.gamemodeDefaults.polyarchy_defaults.voting_period }
                // unknown value, log error, reset to paused
                _ => { 
                    state = Gamemode::Paused;
                    0
                }
            })
        );

        let mut instance = Self {
            address     : udpAddress,
            state       : state,

            bcTx        : bcTx.clone(),
            bcRx        : bcTx.subscribe(),
            waRx        : waRx.clone(),

            sdToken     : sdToken.clone(),
            gmToken     : sdToken.child_token(),

            config      : config,

            voteMap     : HashMap::new(),
            pendingVote : -1,

            interval    : interval,
        };

        instance
    }
    // pub fn set_state()
}
