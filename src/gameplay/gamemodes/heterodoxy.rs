//! - **Heterodoxy:** The input receiving the fewest nonzero
//!   votes wins.

use crate::gameplay::gamemodes::Gamestate;

pub(super) async fn governance(state: &mut Gamestate)
    { super::paused::governance(state).await; }
