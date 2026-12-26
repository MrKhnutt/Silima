//! - **Democracy:** The input receiving the most votes wins.

use crate::gameplay::gamemodes::Gamestate;

pub(super) async fn governance(state: &mut Gamestate)
    { super::paused::governance(state).await; }
