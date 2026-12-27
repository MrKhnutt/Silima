//! - **Heterodoxy:** The input receiving the fewest nonzero
//!   votes wins.

use crate::SilEvent;
use crate::emulation::button::Button;
use crate::networking::protocol;
use crate::gameplay::gamemodes::{Gamestate, Vote};
use crate::core::{
    events::{AdminAction, Gamemode, MessageType},
    error::{ErrorCode, SilError}
};

use std::{time::Duration, collections::HashMap, cmp::Reverse};
use rand::seq::IteratorRandom;
use tokio::{time, sync::broadcast};

use Gamemode::Heterodoxy as curr_state;

const POWER: u32 = 1;
const   ERROR_ADDER: u16 = (curr_state as u16) * 10;

fn selectVote(state: &mut Gamestate) -> Option<i32> {
    let voteCount = state.countVotes();

    let maxCount = voteCount.values().copied().min()?;

    let Some(winningInput) = 
        voteCount
            .into_iter()
            .filter(|&(_, count)| count == maxCount)
            .map(|(input, _)| input)
            .choose(&mut rand::rng())
    else {
        let _ = state.bcTx.send(SilEvent::ServerMessage(
            MessageType::Info("No action selected, idling".to_string())
        ));
        return None;
    };

    Some(winningInput)
}

pub(super) async fn governance(state: &mut Gamestate) {
    // sortition gamemode
    while !state.sdToken.is_cancelled() && !state.gmToken.is_cancelled() { 
        tokio::select! {
            // input received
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
            // voting period comes due
        _ = state.interval.tick() => {
            // check if participation
            if state.if_idle() {
                continue;
            }
            // Select a random valid vote from sortition
            let Some(selectedInput) = selectVote(state) else {
                    continue;
                };
            
            // transmit poll
            state.publishPoll(selectedInput);

            // reset votes
            state.clearVotes();

            // send request for input to service
            state.submitInput(selectedInput);
        }
        _ = state.waRx.changed() => { break; }
        _ = state.sdToken.cancelled() => { break; }
        _ = state.gmToken.cancelled() => { break; }
    }}
}
