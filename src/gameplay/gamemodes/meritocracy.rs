#![allow(clippy::single_match)]
//! Meritocracy mode placeholder.
//!
//! Students are intended to earn input opportunities by completing typing exercises that satisfy
//! speed and accuracy requirements.
//!
//! The algorithm is not implemented yet; this mode currently delegates to Paused.

use crate::gameplay::gamemodes::Gamestate;

/// Runs the Paused governance routine until cancellation or a mode change. No mode-specific
/// selection or power updates are performed.
pub(super) async fn governance(state: &mut Gamestate)
    { super::paused::governance(state).await; }
