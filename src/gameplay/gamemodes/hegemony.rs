//! Hegemony mode placeholder.
//!
//! Inputs are intended to be randomly selected with weights proportional to the square of their
//! vote counts.
//!
//! The algorithm is not implemented yet; this mode currently delegates to Paused.

use crate::gameplay::gamemodes::Gamestate;

/// Runs the Paused governance routine until cancellation or a mode change. No mode-specific
/// selection or power updates are performed.
pub(super) async fn governance(state: &mut Gamestate)
    { super::paused::governance(state).await; }
