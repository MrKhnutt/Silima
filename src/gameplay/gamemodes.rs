//! Shared gameplay state and mode dispatch.
//!
//! Implemented modes:
//!
//! - **Anarchy:** The latest valid input is submitted on each interval tick.
//! - **Democracy:** The input with the most votes wins.
//! - **Heterodoxy:** The input with the fewest nonzero votes wins.
//! - **Sortition:** A uniformly random cast vote wins, so inputs are selected in proportion to
//! their vote counts.
//! - **Paused:** No gameplay inputs are submitted; the voter registry remains active.
//!
//! Hegemony (squared vote counts), Isocracy (adaptive individual voting power), Polyarchy
//! (inverse vote counts), and Meritocracy (typing-based input opportunities) are planned modes
//! that currently delegate to Paused. Ties in Democracy and Heterodoxy are resolved randomly.
//!
//! The watch channel provides the current mode; broadcast events carry inputs, membership
//! changes, administrative requests, and selected actions.

/// Latest-input mode.
pub mod anarchy;
/// Planned squared-weight selection.
pub mod hegemony;
/// Least-voted input selection.
pub mod heterodoxy;
/// Planned inverse-weight selection.
pub mod polyarchy;
/// Random selection of a cast vote.
pub mod sortition;
/// Most-voted input selection.
pub mod democracy;
/// Planned adaptive voter weighting.
pub mod isocracy;
/// Planned typing-based mode.
pub mod meritocracy;
/// Inactive gameplay with continued event handling.
pub mod paused;
/// Shared voter management, reporting, and event handling.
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

// This imports u32 under another name, not a new type with its own methods or storage.
use u32 as powerType;

// #[derive(serde::Deserialize, Clone)]
// #[serde(rename_all = "kebab-case")]
// pub struct Config {
//     #[serde(rename = "gamemode-defaults")]
//     gamemodeDefaults: GamemodeDefaults
// }

/// A registered client's current input and retained voting power.
#[derive(Copy, Clone, Debug)]
pub struct Vote {
    /// Button ID, or `-1` when the client has not cast a vote.
    input   : i32,
    /// Individual voting weight, reserved for weighted modes.
    power   : powerType,

    // TODO isocracy/merits/whatever? Sub struct?
}
impl Vote {
    /// Creates a new voter with no input and a baseline power of one.
    pub fn new_user()  -> Self { Self { input: -1, power: 1 } }
    /// Creates an empty vote with baseline power, rather than retaining an existing voter's
    /// power.
    pub fn null_vote() -> Self { Self { input: -1, power: 1 } }
    /// Constructs a vote from the supplied input and weight without validating either value.
    pub fn new(input: i32, power: powerType) -> Self { Self { input, power } }
}
/// Authoritative in-memory state for the gameplay service.
///
/// One service owns this state across mode transitions. Individual governance routines borrow it
/// mutably so that membership and voting data remain available between modes.
pub struct Gamestate {
    /// Per-mode defaults used when switching modes.
    config      : config::GamemodeDefaults, 
    /// Session-wide gameplay settings.
    settings    : config::Gamestate,
    /// Currently active mode.
    state       : Gamemode,                         // curr game state
    stateID     : u32,

    /// Publishes gameplay results and status.
    pub bcTx        : broadcast::Sender<SilEvent>,  // broadcast channel
    /// Receives session events.
    pub bcRx        : broadcast::Receiver<SilEvent>,//
    /// Observes the latest administrator-selected mode.
    pub waRx        : watch::Receiver<(Gamemode, u32)>,    // watch channel
    /// Sends structured log entries to the logging service.
    logTx           : LogSender,

    /// Application-wide shutdown token.
    pub sdToken     : CancellationToken,            // application token
    /// Child token for the current governance routine.
    pub gmToken     : CancellationToken,            // gamestate token

    /// Timer that defines the active voting period.
    pub interval    : time::Interval,               // voting period
    /// Registry keyed by client ID; retains each client's latest vote and voting power.
    pub voteMap     : HashMap<u16, Vote>,           // hashmap of all votes
    
    /// Reserved general voting-power value; currently initialized to one.
    votingPower     : usize,
    /// Reserved pending input, initialized to the no-vote sentinel.
    pendingVote     : i32,                          // I don't remember
}

impl Gamestate {
    /// Subscribes to the session event bus, reads the initial watched mode, and initializes the
    /// corresponding timer and an empty voter registry.
    ///
    /// # Panics
    ///
    /// Panics if the selected mode has a zero voting period or no Tokio timer is available.
    pub fn new(
        bcTx        : broadcast::Sender<SilEvent>,
        mut waRx    : watch::Receiver<(Gamemode, u32)>,
        sdToken     : CancellationToken,
        config      : config::Config,
        logTx       : LogSender,
    ) -> Self {
        // Watch keeps the latest mode. borrow_and_update returns a temporary reference guard and
        // marks that value seen; * copies the Gamemode out before the guard is dropped.
        let (state, stateID) = *waRx.borrow_and_update();
        let interval = Self::calculateInterval(&config.gamemodeDefaults, state);

        // Self refers to the type being constructed (Gamestate). A field name used alone is
        // shorthand for field: field, moving its local value into the struct.
        Self {
            state,
            stateID,

            // clone shares the broadcast sender's underlying channel; subscribe creates a new
            // receiver with its own position in the event stream.
            bcTx        : bcTx.clone(),
            bcRx        : bcTx.subscribe(),
            waRx,
            logTx,

            sdToken     : sdToken.clone(),
            // A child token is cancelled when its parent is cancelled, but cancelling the child
            // leaves the parent active. This lets mode changes end governance without ending the
            // application.
            gmToken     : sdToken.child_token(),

            // Move only the two needed fields out of the owned Config, rather than cloning the
            // entire configuration.
            config      : config.gamemodeDefaults,
            settings    : config.gamestate,

            voteMap     : HashMap::new(),
            pendingVote : -1,

            interval,

            votingPower : 1,    // TODO
        }
    }
    // pub fn set_state()
    /// Runs the governance service until shutdown or closure of the mode watch channel.
    ///
    /// Each iteration reads the latest mode and dispatches its governance routine. A closed watch
    /// channel triggers application shutdown.
    pub async fn selfGovern (&mut self) {
        while !self.sdToken.is_cancelled() {
            // has_changed returns a Result<bool, _>. This only tests whether the watch sender has
            // closed; it does not require a new value before dispatching.
            if self.waRx.has_changed().is_err() {
                LogEntry::new(Task::Gameplay, Severity::Error, ErrorCode::ServiceFailed,
                    "Gamemode watch channel closed", None).emit(&self.logTx);
                self.sdToken.cancel();
                break;
            }

            (self.state, self.stateID) = *self.waRx.borrow_and_update();

            // The mutable borrow of self lasts through the awaited governance routine. When that
            // mode returns, the outer loop can read the next mode and dispatch again.
            self.selfGovernance().await;
        }

        self.gmToken.cancel();
        LogEntry::new(Task::Gameplay, Severity::Info, ErrorCode::ServiceStopped,
            "Gameplay service stopped", None).emit(&self.logTx);
    }
    /// Replaces the mode-specific cancellation token and timer, clears current votes without
    /// removing registered voters, publishes the state, and runs the selected mode.
    async fn selfGovernance(&mut self) {
        if self.sdToken.is_cancelled() { return; }

        self.gmToken.cancel();
        self.gmToken = self.sdToken.child_token();

        // Every transition starts with a fresh timer and clears pending inputs while keeping
        // registered clients and retained voting power.
        self.interval = Self::calculateInterval(&self.config, self.state);
        self.clearVotes();
        self.publishAdminState();

        LogEntry::new(Task::Gameplay, Severity::Info, ErrorCode::GamemodeChanged,
            format!("Gamemode set to {:?}", self.state), None).emit(&self.logTx);
        
        // Each asynchronous branch receives the same &mut Gamestate, so its state changes persist
        // after the routine returns. Rust checks that every enum variant is covered.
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
    /// Constructs an interval using the configured period in milliseconds. Paused uses a
    /// one-millisecond placeholder because its routine does not consume timer ticks.
    ///
    /// # Panics
    ///
    /// Panics for a zero duration or if a Tokio timer is unavailable.
    fn calculateInterval(config: &GamemodeDefaults, mode: Gamemode) -> Interval {
        time::interval(
            // match produces the numeric duration directly. Its branch expressions are the values
            // passed to from_millis.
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
    /// Returns the configuration options belonging to the active mode.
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
    pub fn incrementState(stateID: &mut u32) -> &u32{
        // golden ratio number to obsfiscuate
        *stateID = stateID.wrapping_add(2_654_435_761);
        stateID
    }
}

