//! Reverse plurality voting: choose the button receiving the fewest nonzero votes.
//!
//! Buttons that receive no votes are not candidates. Ties between the least popular inputs are
//! resolved uniformly at random.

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

/// Reserved baseline voting power; not used by this selection algorithm.
const POWER: u32 = 1;
/// Reserved mode-specific offset for gameplay error codes. Shared helpers currently generate the
/// codes.
const   ERROR_ADDER: u16 = (curr_state as u16) * 10;

/// Returns a uniformly random input among the lowest nonzero raw vote counts, or `None` when
/// there are no votes.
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

/// Processes session events and positive voting-period updates until the mode changes or a
/// cancellation token is triggered. On each nonempty cycle, reports the poll before clearing
/// votes and submits the selected input. A closed broadcast channel cancels the application.
pub(super) async fn governance(state: &mut Gamestate) {
    // Process votes and resolve the least-supported input each cycle.
    while !state.sdToken.is_cancelled() && !state.gmToken.is_cancelled() { 
        tokio::select! {
            // input received
            result = state.bcRx.recv() => { match result {
                Ok(event) => { 
                    if state.handleCommonEvent(&event) { continue; }
                    match event {
                        SilEvent::AdminMessage(AdminAction::VotePeriod(period)) => {
                            state.logVotePeriod(period);
                            if period == 0 { continue; }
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
                    state.logMissedMessages(count);
                }
                Err(broadcast::error::RecvError::Closed) => {
                    state.logClosedBroadcast();
                    state.sdToken.cancel();
                    break;
                }
            }}
            // voting period comes due
        _ = state.interval.tick() => {
            // Skip cycles without registered voters or valid votes.
            if state.if_idle() {
                continue;
            }
            // Select the least-supported input, breaking any tie randomly.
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
