use std::time::Duration;

use tokio::{sync::broadcast, time};

use crate::{core::{error::{ErrorCode, SilError}, events::{AdminAction, Gamemode, MessageType, SilEvent}}, gameplay::gamemodes::Gamestate};

use Gamemode::Paused as curr_state;

pub(super) async fn governance(state: &mut Gamestate) {
    while !state.sdToken.is_cancelled() && !state.gmToken.is_cancelled() { tokio::select! {
        _ = state.sdToken.cancelled() => { break; }
        _ = state.waRx.changed() => { break; }
        _ = state.gmToken.cancelled() => { break; }
        result = state.bcRx.recv() => { match result {
                Ok(event) => { 
                    if state.handleCommonEvent(&event) { continue; }
                    match event {
                        SilEvent::AdminMessage(AdminAction::VotePeriod(period)) => {
                            if period <= 0 { continue; } // TODO log error
                            state.bcTx.send(SilEvent::ServerMessage(MessageType::Info(
                                format!("{curr_state:?} polling period updated to {}", period))
                            ));
                            state.interval = time::interval(
                                Duration::from_millis(period as u64)
                            );
                        }
                        _ =>{}
                }}
                Err(broadcast::error::RecvError::Lagged(count)) => {
                    SilError{
                        code: ErrorCode::MissedMessages.forGamemode(curr_state),
                        description: format!("Missed {count} broadcast messages").into(),
                        source: None,
                    };
                    eprintln!("Missed {count} broadcast messages");
                }
                Err(broadcast::error::RecvError::Closed) => {
                    break;
                }
            }}
    }}
}
