//! Isocracy mode placeholder.
//!
//! Individual voting power is intended to double after a loss and be divided by three after a
//! win, with a minimum weight of one. The greatest combined weight wins.
//!
//! The algorithm is not implemented yet; this mode currently delegates to Paused.

use crate::gameplay::gamemodes::Gamestate;

/// Runs the Paused governance routine until cancellation or a mode change. No mode-specific
/// selection or power updates are performed.
pub(super) async fn governance(state: &mut Gamestate)
    { super::paused::governance(state).await; }
