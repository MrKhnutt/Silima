//! - **Sortition:** A random vote is selected, giving each input
//!   a probability proportional to its vote count.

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

const SORTITION_POWER: u32 = 1;
use SORTITION_POWER as power;

const   SORTITION_CODE: u16 = (Gamemode::Sortition as u16) * 10;
use     SORTITION_CODE as error_adder;

pub(super) async fn governance(state: &mut Gamestate) {
    // sortition gamemode
    while !state.sdToken.is_cancelled() && !state.gmToken.is_cancelled() { 
        tokio::select! {
            // input received
            result = state.bcRx.recv() => { match result {
            Ok(event) => { match event {
                SilEvent::ClientConnected(uid)          => {
                    state.registerVoter(uid);
                }
                SilEvent::ClientDisconnected(uid)       => {
                    state.removeVoter(uid);
                }
                SilEvent::Input(input)                  => {
                    // parse the input and add it to the map
                    state.castVote(input.clientId, input.input.into());
                }
                SilEvent::AdminMessage(AdminAction::VotePeriod(period)) => {
                    // bcTx.send(SilEvent::ServerError(
                    state.bcTx.send(SilEvent::ServerMessage(MessageType::Info(
                        format!("Sortition polling period updated to {}", period))
                    ));
                    state.interval = time::interval(
                        Duration::from_millis(period as u64)
                    );
                }
                _ =>{}
            }}
            Err(broadcast::error::RecvError::Lagged(count)) => {
                SilError{
                    code: ErrorCode::MissedMessages.forGamemode(Gamemode::Sortition),
                    description: format!("Missed {count} broadcast messages").into(),
                    source: None,
                };
                eprintln!("Missed {count} broadcast messages");
            }
            Err(broadcast::error::RecvError::Closed) => {
                break;
            }
            }
        }
            // voting period comes due
        _ = state.interval.tick() => {
            // check if participation
            if state.if_idle() {
                continue;
            }
            // Select a random valid vote from sortition
            let Some(selectedInput) = state.voteMap
                .values()
                .map(|vote| vote.input)
                .filter(|&input| input != -1)
                .choose(&mut rand::rng()) else {
                    let _ = state.bcTx.send(SilEvent::ServerMessage(
                        MessageType::Info("No action selected, idling".to_string())
                    ));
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
