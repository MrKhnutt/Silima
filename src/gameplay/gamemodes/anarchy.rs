//! - **Anarchy:** Inputs are processed as they are received,
//!   without vote aggregation.

use crate::gameplay::gamemodes::{Gamestate, paused};

pub(super) async fn governance(state: &mut Gamestate) 
    { paused::governance(state); }
