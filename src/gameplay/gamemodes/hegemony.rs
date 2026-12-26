//! - **Hegemony:** Inputs are randomly selected with weights
//!   proportional to the square of their vote counts.

use crate::gameplay::gamemodes::Gamestate;

pub(super) async fn governance(state: &mut Gamestate)
    { super::paused::governance(state).await; }
