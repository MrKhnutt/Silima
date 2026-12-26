//! - **Polyarchy:** Inputs are randomly selected with weights
//!   inversely proportional to their nonzero vote counts.

use crate::gameplay::gamemodes::Gamestate;

pub(super) async fn governance(state: &mut Gamestate)
    { super::paused::governance(state).await; }
