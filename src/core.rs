//! Shared application infrastructure: persistent configuration, event definitions, numeric error
//! codes, and asynchronous structured logging.
//!
//! These modules provide the types and services used by networking, gameplay, and emulation.

/// Configuration schema, persistence, and startup recovery.
pub mod config;
/// Application errors and numeric diagnostic codes.
pub mod error;
/// Session events, mode identifiers, and administrative commands.
pub mod events;
/// Structured, buffered session logging.
pub mod logging;
