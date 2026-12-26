//! - **Isocracy:** Votes are weighted by each voter's previous
//!   success. Unsuccessful voters have their weight doubled,
//!   while successful voters have their weight divided by
//!   three, to a minimum of one. The highest weighted total wins.

use crate::gameplay::gamemodes::Gamestate;

pub(super) async fn governance(state: &mut Gamestate)
    { super::paused::governance(state).await; }
