//! Event and command types shared by Silima services.
//!
//! The broadcast channel carries student connection/input events, selected controller inputs,
//! diagnostics, polling results, and administrative requests. The active gamemode is conveyed
//! separately over a watch channel. Numeric gamemode identifiers are shared by YAML configuration
//! and the administrator protocol.

use axum::extract::ws::Message;
use strum::IntoEnumIterator;

pub enum ClientView {
    Controller      = 0,
    Challenge       = 1,

}
pub enum ChallengeType {
    Typing,
    Mathematics(Math),
    Programming,

    Trivia(Trivia),

    UnknownType,
}
pub struct Math {
    pub Addition        : bool,
    pub Subtraction     : bool,
    pub Division        : bool,
    pub Multiplication  : bool,

    pub Algebra1        : bool,
    pub Algebra2        : bool,
    pub Geometry        : bool,
}
pub struct Trivia {
    pub Biology     : bool,
    pub Chemisty    : bool,
    pub Astronomy   : bool,
    pub Physics     : bool,
    
    pub History     : bool,

    pub gradeLevel  : usize,
}
impl Trivia {
    pub fn new() -> Self { Self {
        Biology     : false,
        Chemisty    : false,
        Astronomy   : false,
        Physics     : false,

        History     : false,

        gradeLevel  : 0,
    }}
    pub fn verifyTrivia(&self) -> Result<(), SilError> {
        // TODO for later, verify that trivia parameters match
        Err(SilError{
            code : 200,
            description: "validation failed".into(),
            source: None
        })
    }
}

use crate::{core::error::SilError, emulation::button::Button};

/// Raw controller input associated with the connection that submitted it.
#[derive(Clone)]
pub struct Input {
    /// Numeric identifier assigned to this connection.
    pub clientId    : u16,      ////// Atomic Client Id
    /// Controller label received from the client, not yet validated as a `Button`.
    pub input       : String,   ////// The Input
    pub gamemode    : Gamemode,
    pub stateID     : u32,
}

// Unlike a C enum, variants can carry values of different types (e.g. ClientConnected holds an ID).
// Deriving Clone allows the broadcast channel to duplicate events for its receivers.
/// Cloneable event sent through the application's broadcast channel.
#[derive(Clone)]
pub enum SilEvent {
    /// Registers the given student connection with the governance service.
    ClientConnected(u16),       // u16 of the Client Connection
    /// Removes the given student connection and its vote.
    ClientDisconnected(u16),    // u16 of the Client Disconnection
    /// Raw student input awaiting vote registration and selection.
    Input(Input),               // Controller Input
    /// Winning or otherwise selected controller button for the emulation service.
    SelectedInput((Button, u32)),      // Verified Input
    /// Serialized administrator state snapshot.
    AdminSnapshot(String),      // Authenticated admin state snapshot
    /// Serialized poll result, ordered with the selected input first.
    PollUpdate(String),         // JSON string of poll updates
    /// Administrative request for the relevant service.
    AdminMessage(AdminAction),  // 
    /// Error message associated with a student connection.
    ClientError(u16, String),   // Client transmitted error from connection
    /// Diagnostic message associated with a student connection.
    ClientMessage(u16, MessageType),
    /// Application-level error message.
    ServerError(String),        // Server transmitted error
    /// Application-level diagnostic message for broadcast consumers.
    ServerMessage(MessageType),
    /// Request to cancel the session; consumers act on the event regardless of its Boolean
    /// payload.
    ShutdownSignal(bool),       // access token canceled
}

/// Severity-like classification for live diagnostic messages, separate from persistent log
/// entries.
#[derive(Clone, Debug)]
pub enum MessageType {
    /// Critical diagnostic message.
    Critical(String),
    /// Error diagnostic message.
    Error(String),
    /// Warning diagnostic message.
    Warning(String),
    /// Informational diagnostic message.
    Info(String),
    /// Ping or informational diagnostic message.
    Ping(String),
}

// Copy allows this small enum to be copied without moving ownership. EnumIter generates iter(),
// used below for checking numeric IDs.
/// Numeric identifiers for governance modes.
///
/// Discriminants are part of the configuration and network protocol. Some variants identify
/// planned modes that presently delegate to Paused.
#[repr(u16)]
#[derive(PartialEq, Clone, Copy, Debug, strum::EnumIter)]
pub enum Gamemode {
    /// Selects the input with the greatest vote count, breaking ties randomly.
    Democracy   = 0,
    /// Processes the latest valid registered input on each interval tick.
    Anarchy     = 1,
    /// Maintains connection state without transmitting gameplay inputs.
    Paused      = 2,
    /// Selects one individual valid vote uniformly at random.
    Sortition   = 3,
    /// Planned squared-weight random selection; currently delegates to Paused.
    Hegemony    = 4,
    /// Selects the least-supported nonzero input, breaking ties randomly.
    Heterodoxy  = 5,
    /// Planned inverse-weight random selection; currently delegates to Paused.
    Polyarchy   = 6,
    /// Planned adaptive individual voting weights; currently delegates to Paused.
    Isocracy    = 7,
    /// Planned typing-based input opportunities; currently delegates to Paused.
    Meritocracy = 8,
}
impl Gamemode {
    /// Returns the matching gamemode for an exact numeric ID, or `None` if it is unrecognized.
    ///
    /// Unlike the `From` implementations, this lookup does not silently fall back to Paused.
    pub fn fromId(id: u64) -> Option<Self> {
        // find evaluates the closure until an ID matches and returns Some(mode), or None. The
        // closure receives a reference, so *mode copies the enum value for comparison.
        Self::iter().find(|mode| *mode as u64 == id)
    }
}
/// Converts the gamemode to its protocol identifier.
impl From<Gamemode> for u16 {
    fn from(mode: Gamemode) -> Self {
        mode as u16
    }
}
/// Converts the gamemode to its numeric configuration identifier.
impl From<Gamemode> for usize {
    fn from(mode: Gamemode) -> Self {
        mode as usize
    }
}
/// Converts the gamemode to a numeric JSON-compatible identifier.
impl From<Gamemode> for u64 {
    fn from(mode: Gamemode) -> Self {
        mode as u64
    }
}
/// Converts a configuration ID to a gamemode, defaulting to Paused for unknown values.
impl From<usize> for Gamemode {
    fn from(num: usize) -> Self {
        // A pattern such as x if x == ... binds the input to x, then checks the guard. Unlike
        // ordinary numeric equality tests, an as-cast is not directly a match pattern.
        match num  {
            x if x == Self::Democracy as usize => 
                {Self::Democracy}
            x if x == Self::Anarchy as usize => 
                {Self::Anarchy}
            x if x == Self::Paused as usize => 
                {Self::Paused}
            x if x == Self::Sortition as usize => 
                {Self::Sortition}
            x if x == Self::Hegemony as usize => 
                {Self::Hegemony}
            x if x == Self::Heterodoxy as usize => 
                {Self::Heterodoxy}
            x if x == Self::Polyarchy as usize => 
                {Self::Polyarchy}
            x if x == Self::Isocracy as usize => 
                {Self::Isocracy}
            x if x == Self::Meritocracy as usize => 
                {Self::Meritocracy}
            // defaults to paused if incorrect
            // TODO log error?
            _ =>
                {Self::Paused}
        }
    }
}
/// Converts a numeric ID to a gamemode using the `usize` conversion.
impl From<u16> for Gamemode {
    fn from(num: u16) -> Self {
        Self::from(num as usize)
    }
}
/// Converts a numeric ID through a `usize` cast and its fallback behavior. On platforms where
/// `usize` is narrower than `u64`, the cast can truncate; use `fromId` for exact validation.
impl From<u64> for Gamemode {
    fn from(num: u64) -> Self {
        Self::from(num as usize)
    }
}

/// Administrative requests carried on the broadcast channel.
#[derive(Clone)]
pub enum AdminAction {
    /// Mode-change event variant; current administrator mode changes use the watch channel.
    GamemodeChange(Gamemode, u64),
    /// Reserved event for future trivia functionality.
    Trivia(u16, usize),
    /// Legacy Democracy-specific voting-period request.
    DemocracyVotingPeriod(usize),
    /// Changes the active mode's voting period in milliseconds.
    VotePeriod(usize),
    /// Requests the authoritative runtime state snapshot.
    RequestState,
}

/// Wrapper for filesystem and YAML errors.
pub enum ServerError {
    /// Filesystem or other I/O error.
    Io(std::io::Error),
    /// YAML processing error.
    Yaml(yaml_serde::Error),
}
/// Wraps an I/O error without discarding its original type.
impl From<std::io::Error> for ServerError {
    fn from(err: std::io::Error) -> Self {
        ServerError::Io(err)
    }
}
/// Wraps a YAML error.
impl From<yaml_serde::Error> for ServerError {
    fn from(err: yaml_serde::Error) -> Self {
        ServerError::Yaml(err)
    }
}
