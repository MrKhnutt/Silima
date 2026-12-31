//! Structured application errors and numeric event codes.
//!
//! `SilError` carries a numeric code, a human-readable description, and an optional underlying
//! error. `ErrorCode` also names informational and lifecycle events used by the logging service.
//! Gameplay-specific codes are derived from an offset based on the active gamemode.

#![allow(clippy::zero_prefixed_literal)]

use thiserror::Error;

use crate::core::events::Gamemode;
use std::borrow::Cow;

// thiserror generates the standard Error and Display implementations using the format specified by
// the error attribute below.
/// Application error with a numeric code and optional chained cause.
#[derive(Debug, Error)]
#[error("{code}: {description}")]
pub struct SilError {
    /// Stable numeric identifier for error reporting or logging.
    pub code: u16,
    /// Human-readable description, borrowed or owned.
    // Cow (copy-on-write) can hold either a borrowed static string literal or an owned String, so
    // errors can use fixed text or dynamic format! output.
    pub description: Cow<'static, str>,

    // Option represents the possible absence of a cause. Box<dyn Error + Send + Sync> owns a
    // heap-allocated error of any compatible concrete type that can be shared across threads.
    /// Optional underlying error, suitable for propagation across threads.
    #[source]
    pub source: Option<Box<dyn std::error::Error + Send + Sync>>,
}

// repr fixes the enum's representation to u16. The explicit numeric discriminants are the
// diagnostic codes, so renumbering them changes the log protocol.
/// Numeric codes for configuration, lifecycle, governance, emulation, and networking events.
///
/// Not every variant represents a failure; informational events use the same code namespace.
#[repr(u16)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ErrorCode {
    /// Required startup credentials or save directory are missing.
    CredentialsIncomplete = 000,
    /// Default configuration generated.
    ConfigGenerated     = 001,
    /// Existing configuration is invalid.
    ConfigCorrupted     = 002,

    // Service lifecycle
    /// Application session started.
    SessionStarted      = 100,
    /// Application session stopped.
    SessionStopped      = 101,
    /// Configuration loaded successfully.
    ConfigLoaded        = 102,
    /// Service started.
    ServiceStarted      = 103,
    /// Service stopped.
    ServiceStopped      = 104,
    /// Application shutdown requested.
    ShutdownRequested   = 105,
    /// Service failed or became unavailable.
    ServiceFailed       = 106,
    /// Opening a local web interface failed.
    BrowserOpenFailed   = 107,

    // Meritocracy Challenges
    /// validation failed, placeholder
    InvalidTriviaFound  = 200,
    /// 
    /// 

    // #--YAML IMPORT CODES
    /// Reading the configuration file failed.
    YAMLFind            = 500,
    /// Parsing YAML failed.
    YAMLParse           = 501,
    /// Resolving YAML merge keys failed.
    YAMLMerge           = 502,
    /// Deserializing YAML into the configuration schema failed.
    YAMLConfig          = 503,

    /// Serializing the configuration failed.
    YAMLSerialize       = 520,
    /// Writing the configuration failed.
    YAMLWrite           = 521,

    /// Generating default configuration failed.
    YAMLNoGenerate      = 530,
    /// Replacing an invalid configuration failed.
    YAMLNoRename        = 531,

    // GAMEMODE ERRORS
    /// No valid action was selected.
    NoAction            = 600,
    /// No connected voters were detected.
    NoUsers             = 601,
    /// A governance broadcast receiver lagged.
    MissedMessages      = 602,
    /// A governance broadcast receiver closed.
    RecvClosed          = 603,
    /// Voting period updated.
    PollingUpdated      = 604,
    /// Winning input and its vote count reported.
    VoteCast            = 609,
    /// Poll update event.
    PollUpdate          = 605,

    /// Reserved base code for future gamemode use.
    ReservedGm1         = 606,
    /// Reserved base code for future gamemode use.
    ReservedGm2         = 607,
    /// Reserved base code for future gamemode use.
    ReservedGm3         = 608,

    //
    /// Unsupported or unrecognized operation.
    InvalidOperation    = 666,

    // Shared gameplay events (not mode-offset codes)
    /// Active gamemode changed.
    GamemodeChanged     = 690,
    /// An invalid voting period was rejected.
    InvalidVotePeriod   = 691,
    /// A vote or removal referenced an unregistered client.
    UnknownVoter        = 692,
    /// Serializing a poll report failed.
    PollSerializeFailed = 693,

    // Emulation Errors
    /// Controller button identifier is outside the supported range.
    InputOutOfRange     = 700,
    /// Controller input is invalid.
    InputInvalid        = 701,
    /// Controller press state is not zero or one.
    PressStateInvalid   = 702,
    /// RetroArch press and release completed successfully.
    InputTransmitted    = 703,

    // Network Errors
    /// Sending a UDP packet failed.
    UdpSendFailed       = 730,
    /// Sending a TCP message failed.
    TcpSendFailed       = 731,
    /// Binding a UDP socket failed.
    UdpBindFailed       = 732,
    /// Binding a TCP listener failed.
    TcpBindFailed       = 733,

    // Websocket and discovery events
    /// WebSocket client connected.
    ClientConnected     = 740,
    /// WebSocket client disconnected.
    ClientDisconnected  = 741,
    /// Administrator authentication succeeded.
    AdminAuthenticated  = 742,
    /// Administrator authentication failed.
    AdminAuthFailed     = 743,
    /// Client message is malformed or unsupported.
    InvalidClientMessage = 744,
    /// Client build fingerprint differs from the server's expectation.
    ClientVersionMismatch = 745,
    /// WebSocket send or receive failed.
    WebsocketError      = 746,
    /// A networking or other service broadcast receiver lagged.
    NetworkLagged       = 747,
    /// mDNS service registration was requested.
    MdnsRegistration    = 748,
    /// mDNS initialization, monitoring, or shutdown failed.
    MdnsError           = 749,
    /// Administrator command was rejected.
    AdminCommandRejected = 750,
    /// Administrator command was accepted for dispatch.
    AdminCommand        = 751,
    /// A WebSocket upgrade was requested.
    ConnectionRequested = 752,
}
/// Formats an event code as its numeric value.
impl std::fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", *self as u16)
    }
}
impl ErrorCode {
    /// Offsets a base gameplay code by ten times the numeric gamemode identifier.
    ///
    /// Intended for base codes in the 600–609 range. Shared or non-gameplay codes should not
    /// receive this offset.
    pub const fn forGamemode(self, mode: Gamemode) -> u16 {
        (self as u16) + (mode as u16) * 10
    }
}
/// Converts an event code into its numeric representation.
impl From<ErrorCode> for u16 {
    // From defines a standard conversion; Rust supplies the corresponding Into conversion
    // automatically. That is why callers can use .into() on an ErrorCode where a u16 is expected.
    fn from(code: ErrorCode) -> Self {
        code as u16
    }
}
