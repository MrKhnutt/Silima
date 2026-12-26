//! - **Meritocracy:** Students earn input opportunities by
//!   completing typing exercises that meet speed and accuracy
//!   requirements.

use crate::gameplay::gamemodes::Gamestate;

pub(super) async fn governance(state: &mut Gamestate)
    { super::paused::governance(state).await; }
