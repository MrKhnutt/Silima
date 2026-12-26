use thiserror::Error;

use crate::core::events::Gamemode;
use std::borrow::Cow;

#[derive(Debug, Error)]
#[error("{code}: {description}")]
pub struct SilError {
    pub code: u16,
    pub description: Cow<'static, str>,

    #[source]
    pub source: Option<Box<dyn std::error::Error + Send + Sync>>,
}

#[repr(u16)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ErrorCode {
    CredentialsIncomplete = 000,
    ConfigGenerated     = 001,
    ConfigCorrupted     = 002,

    // #--YAML IMPORT CODES
    YAMLFind            = 500,
    YAMLParse           = 501,
    YAMLMerge           = 502,
    YAMLConfig          = 503,

    YAMLSerialize       = 520,
    YAMLWrite           = 521,

    YAMLNoGenerate      = 530,
    YAMLNoRename        = 531,

    // GAMEMODE ERRORS
    NoAction            = 600,
    NoUsers             = 601,
    MissedMessages      = 602,
    RecvClosed          = 603,
    PollingUpdated      = 604,
    VoteCast            = 609,
    PollUpdate          = 605,

    ReservedGm1         = 606,
    ReservedGm2         = 607,
    ReservedGm3         = 608,

    //
    InvalidOperation    = 666,

    // Emulation Errors
    InputOutOfRange     = 700,
    InputInvalid        = 701,
    PressStateInvalid   = 702,

    // Network Errors
    UdpSendFailed       = 730,
    TcpSendFailed       = 731,
    UdpBindFailed       = 732,
    TcpBindFailed       = 733,
}
impl std::fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", *self as u16)
    }
}
impl ErrorCode {
    pub const fn forGamemode(self, mode: Gamemode) -> u16 {
        (self as u16) + (mode as u16) * 10
    }
}
impl From<ErrorCode> for u16 {
    fn from(code: ErrorCode) -> Self {
        code as u16
    }
}
