//! # Gamemodes
//!
//! - **Anarchy**: Inputs are executed immediately without vote aggregation.
//! 
//! - **Democracy**: The input receiving the most votes is selected.
//! 
//! - **Hegemony**: Inputs are randomly selected, weighted by the square of their vote count.
//! 
//! - **Heterodoxy**: The input receiving the fewest nonzero votes is selected.
//! 
//! - **Isocracy**: Individual voting power doubles following a loss and is
//!   divided by three following a win, with a minimum weight of one.
//!   The input with the greatest cumulative weight is selected.
//! 
//! - **Meritocracy**: Players earn input opportunities by completing typing
//!   exercises meeting specified speed and accuracy requirements.
//! 
//! - **Paused**: All gameplay inputs are ignored.
//! 
//! - **Polyarchy**: Inputs are randomly selected, weighted inversely
//!   proportional to their nonzero vote count.
//! 
//! - **Sortition**: Inputs are randomly selected, weighted proportionally
//!   to their vote count.
//!
//! Ties in deterministic voting systems are resolved randomly.

pub mod anarchy;
pub mod hegemony;
pub mod heterodoxy;
pub mod polyarchy;
pub mod sortition;
pub mod democracy;
pub mod isocracy;
pub mod meritocracy;
pub mod paused;

use std::{collections::HashMap, hash::Hash, time::Duration};

use tokio::{sync::{broadcast, watch}, time::{self, Interval}};
use tokio_util::sync::CancellationToken;

use crate::core::{config::{self, GamemodeDefaults}, events::{Gamemode, SilEvent}};

use u32 as powerType;

#[derive(serde::Deserialize, Clone)]
#[serde(rename_all = "kebab-case")]
pub(super) struct Config {
    #[serde(rename = "gamemode-defaults")]
    gamemodeDefaults: GamemodeDefaults
}
pub(super) struct Voter {
    uid     : u16,
    vote    : i32,
    power   : powerType,
}
#[derive(Copy, Clone, Debug)]
pub(super) struct Vote {
    input   : i32,
    power   : powerType,
}
impl Vote {
    pub fn new_user()  -> Self { Self { input: -1, power: 1 } }
    pub fn null_vote() -> Self { Self { input: -1, power: 1 } }
    pub fn new(input: i32, power: powerType) -> Self { Self { input, power } }
}
pub(super) struct Gamestate {
    address     : String,                           // broadcast address
    config      : Config,                           // init state
    state       : Gamemode,                         // curr game state

    pub bcTx        : broadcast::Sender<SilEvent>,  // broadcast channel
    pub bcRx        : broadcast::Receiver<SilEvent>,//
    pub waRx        : watch::Receiver<Gamemode>,    // watch channel

    pub sdToken     : CancellationToken,            // application token
    pub gmToken     : CancellationToken,            // gamestate token

    pub interval    : time::Interval,               // voting period
    pub voteMap     : HashMap<u16, Vote>,           // hashmap of all votes
    pub clientMap   : HashMap<u16, Voter>,
    
    votingPower     : usize,
    pendingVote     : i32,                          // I don't remember
}

impl Gamestate {
    pub fn new(
        udpAddress  : String,
        bcTx        : broadcast::Sender<SilEvent>,
        mut waRx    : watch::Receiver<Gamemode>,
        sdToken     : CancellationToken,
        config      : Config,
    ) -> Self {
        let mut state = *waRx.borrow_and_update();
        let interval = Self::calculateInterval(&config, state);

        let mut instance = Self {
            address     : udpAddress,
            state       : state,

            bcTx        : bcTx.clone(),
            bcRx        : bcTx.subscribe(),
            waRx,

            sdToken     : sdToken.clone(),
            gmToken     : sdToken.child_token(),

            config      : config,

            voteMap     : HashMap::new(),
            clientMap   : HashMap::new(),
            pendingVote : -1,

            interval    : interval,

            votingPower : 1,    // TODO
        };

        instance
    }
    // pub fn set_state()
    pub async fn selfGovern (&mut self) {
        while !self.sdToken.is_cancelled() {
            if self.waRx.has_changed().is_err() { break; }  // something has gone horribly wrong

            self.state = *self.waRx.borrow_and_update();

            self.selfGovernance().await;
        }

        self.gmToken.cancel();
    }
    async fn selfGovernance(&mut self) {
        if self.sdToken.is_cancelled() { return; }

        self.gmToken.cancel();
        self.gmToken = self.sdToken.child_token();

        self.interval = Self::calculateInterval(&self.config, self.state);

        // log state change TODO
        
        match self.state {
            Gamemode::Anarchy       => anarchy::governance(self).await,
            Gamemode::Democracy     => democracy::governance(self).await,
            Gamemode::Hegemony      => hegemony::governance(self).await,
            Gamemode::Heterodoxy    => heterodoxy::governance(self).await,
            Gamemode::Isocracy      => isocracy::governance(self).await,
            Gamemode::Meritocracy   => meritocracy::governance(self).await,
            Gamemode::Polyarchy     => polyarchy::governance(self).await,
            Gamemode::Sortition     => sortition::governance(self).await,

            Gamemode::Paused        => paused::governance(self).await,
        }
    }
    fn calculateInterval(config: &Config, mode: Gamemode) -> Interval {
        time::interval(
            Duration::from_millis( match mode {
                Gamemode::Anarchy => 
                    { config.gamemodeDefaults.anarchy_defaults.voting_period }
                Gamemode::Democracy => 
                    { config.gamemodeDefaults.democracy_defaults.voting_period }
                Gamemode::Hegemony =>
                    { config.gamemodeDefaults.hegemony_defaults.voting_period }
                Gamemode::Heterodoxy =>
                    { config.gamemodeDefaults.heterodoxy_defaults.voting_period }
                Gamemode::Isocracy =>
                    { config.gamemodeDefaults.isocracy_defaults.voting_period }
                Gamemode::Meritocracy =>
                    { config.gamemodeDefaults.meritocracy_defaults.voting_period }
                Gamemode::Polyarchy =>
                    { config.gamemodeDefaults.polyarchy_defaults.voting_period }
                Gamemode::Sortition => 
                    { config.gamemodeDefaults.sortition_defaults.voting_period }
                
                Gamemode::Paused => 
                    { 1 } // paused
            })
        )
    }

}
