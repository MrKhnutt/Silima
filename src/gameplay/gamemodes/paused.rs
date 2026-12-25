use crate::gameplay::gamemodes::Gamestate;

pub(super) async fn governance(state: &mut Gamestate) {
    tokio::select! {
        _ = state.sdToken.cancelled() => {},
        _ = state.waRx.changed() => {},
    }
}
