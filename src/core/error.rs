#![allow(clippy::zero_prefixed_literal)]

use thiserror::Error;

#[derive(Debug, Error)]
#[error("{code}: {description}")]
pub struct SilError {
    pub code: ErrorCode,
    pub description: &'static str,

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

    //
    InvalidOperation    = 666,
}
impl std::fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", *self as u16)
    }
}