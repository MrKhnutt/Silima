//! Gameplay service and voting algorithms.
//!
//! The gameplay service owns the voter registry, consumes student and administrator events, and
//! publishes the selected input for the emulator.

/// Mode dispatch, session state, and voting implementations.
pub mod gamemodes;
