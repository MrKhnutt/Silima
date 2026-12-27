//! Controller input representation and emulation integration.
//!
//! Gameplay selects a button and publishes it through the application event bus. The RetroArch
//! service translates that button into UDP Network RetroPad packets, leaving game execution to
//! the external emulator.

/// UDP controller input service.
pub mod retroarch;
/// RetroPad button IDs and label conversions.
pub mod button;
