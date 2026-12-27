//! Polyarchy mode placeholder.
//!
//! Inputs are intended to be randomly selected with weights inversely proportional to their
//! nonzero vote counts.
//!
//! The algorithm is not implemented yet; this mode currently delegates to Paused.

use crate::gameplay::gamemodes::Gamestate;

/// Runs the Paused governance routine until cancellation or a mode change. No mode-specific
/// selection or power updates are performed.
pub(super) async fn governance(state: &mut Gamestate)
    { super::paused::governance(state).await; }
