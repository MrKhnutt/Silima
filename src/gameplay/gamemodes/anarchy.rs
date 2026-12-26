//! - **Anarchy:** Inputs are processed as they are received,
//!   without vote aggregation.

use crate::gameplay::gamemodes::Gamestate;

pub(super) async fn governance(state: &mut Gamestate) 
    { super::paused::governance(state).await; }
