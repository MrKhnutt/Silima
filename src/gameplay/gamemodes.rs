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
mod common;

use std::{collections::HashMap, hash::Hash, time::Duration};

use tokio::{sync::{broadcast, watch}, time::{self, Interval}};
use tokio_util::sync::CancellationToken;

use crate::core::{
    config::{self, GamemodeDefaults, ServerOptions},
    events::{Gamemode, SilEvent},
    error::ErrorCode,
    logging::{LogSender, LogEntry, Task, Severity},
};

use u32 as powerType;

// #[derive(serde::Deserialize, Clone)]
// #[serde(rename_all = "kebab-case")]
// pub struct Config {
//     #[serde(rename = "gamemode-defaults")]
//     gamemodeDefaults: GamemodeDefaults
// }

#[derive(Copy, Clone, Debug)]
pub struct Vote {
    input   : i32,
    power   : powerType,

    // TODO isocracy/merits/whatever? Sub struct?
}
impl Vote {
    pub fn new_user()  -> Self { Self { input: -1, power: 1 } }
    pub fn null_vote() -> Self { Self { input: -1, power: 1 } }
    pub fn new(input: i32, power: powerType) -> Self { Self { input, power } }
}
pub struct Gamestate {
    config      : config::GamemodeDefaults, 
    settings    : config::Gamestate,
    state       : Gamemode,                         // curr game state

    pub bcTx        : broadcast::Sender<SilEvent>,  // broadcast channel
    pub bcRx        : broadcast::Receiver<SilEvent>,//
    pub waRx        : watch::Receiver<Gamemode>,    // watch channel
    logTx           : LogSender,

    pub sdToken     : CancellationToken,            // application token
    pub gmToken     : CancellationToken,            // gamestate token

    pub interval    : time::Interval,               // voting period
    pub voteMap     : HashMap<u16, Vote>,           // hashmap of all votes
    
    votingPower     : usize,
    pendingVote     : i32,                          // I don't remember
}

impl Gamestate {
    pub fn new(
        bcTx        : broadcast::Sender<SilEvent>,
        mut waRx    : watch::Receiver<Gamemode>,
        sdToken     : CancellationToken,
        config      : config::Config,
        logTx       : LogSender,
    ) -> Self {
        let mut state = *waRx.borrow_and_update();
        let interval = Self::calculateInterval(&config.gamemodeDefaults, state);

        let mut instance = Self {
            state       : state,

            bcTx        : bcTx.clone(),
            bcRx        : bcTx.subscribe(),
            waRx,
            logTx,

            sdToken     : sdToken.clone(),
            gmToken     : sdToken.child_token(),

            config      : config.gamemodeDefaults,
            settings    : config.gamestate,

            voteMap     : HashMap::new(),
            pendingVote : -1,

            interval    : interval,

            votingPower : 1,    // TODO
        };

        instance
    }
    // pub fn set_state()
    pub async fn selfGovern (&mut self) {
        while !self.sdToken.is_cancelled() {
            if self.waRx.has_changed().is_err() {
                LogEntry::new(Task::Gameplay, Severity::Error, ErrorCode::ServiceFailed,
                    "Gamemode watch channel closed", None).emit(&self.logTx);
                self.sdToken.cancel();
                break;
            }

            self.state = *self.waRx.borrow_and_update();

            self.selfGovernance().await;
        }

        self.gmToken.cancel();
        LogEntry::new(Task::Gameplay, Severity::Info, ErrorCode::ServiceStopped,
            "Gameplay service stopped", None).emit(&self.logTx);
    }
    async fn selfGovernance(&mut self) {
        if self.sdToken.is_cancelled() { return; }

        self.gmToken.cancel();
        self.gmToken = self.sdToken.child_token();

        self.interval = Self::calculateInterval(&self.config, self.state);
        self.clearVotes();
        self.publishAdminState();

        LogEntry::new(Task::Gameplay, Severity::Info, ErrorCode::GamemodeChanged,
            format!("Gamemode set to {:?}", self.state), None).emit(&self.logTx);
        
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
    fn calculateInterval(config: &GamemodeDefaults, mode: Gamemode) -> Interval {
        time::interval(
            Duration::from_millis( match mode {
                Gamemode::Anarchy => 
                    { config.anarchy_defaults.voting_period }
                Gamemode::Democracy => 
                    { config.democracy_defaults.voting_period }
                Gamemode::Hegemony =>
                    { config.hegemony_defaults.voting_period }
                Gamemode::Heterodoxy =>
                    { config.heterodoxy_defaults.voting_period }
                Gamemode::Isocracy =>
                    { config.isocracy_defaults.voting_period }
                Gamemode::Meritocracy =>
                    { config.meritocracy_defaults.voting_period }
                Gamemode::Polyarchy =>
                    { config.polyarchy_defaults.voting_period }
                Gamemode::Sortition => 
                    { config.sortition_defaults.voting_period }
                
                Gamemode::Paused => 
                    { 1 } // paused
            })
        )
    }
    fn currentModeOptions(&self) -> &ServerOptions {
        match self.state {
            Gamemode::Anarchy => 
                { &self.config.anarchy_defaults }
            Gamemode::Democracy => 
                { &self.config.democracy_defaults }
            Gamemode::Hegemony =>
                { &self.config.hegemony_defaults }
            Gamemode::Heterodoxy =>
                { &self.config.heterodoxy_defaults }
            Gamemode::Isocracy =>
                { &self.config.isocracy_defaults }
            Gamemode::Meritocracy =>
                { &self.config.meritocracy_defaults }
            Gamemode::Polyarchy =>
                { &self.config.polyarchy_defaults }
            Gamemode::Sortition => 
                { &self.config.sortition_defaults }
            
            Gamemode::Paused => 
                { &self.config.pause_defaults } // paused
        }
    }

}

