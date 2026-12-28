#![allow(clippy::single_match)]
//! Random selection of a cast vote.
//!
//! Every registered voter with a nonempty vote has an equal chance of selection, making each
//! button's probability proportional to its raw vote count.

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

use Gamemode::Sortition as curr_state;

/// Reserved baseline voting power; not used by this selection algorithm.
const POWER: u32 = 1;
/// Reserved mode-specific offset for gameplay error codes. Shared helpers currently generate the
/// codes.
const   ERROR_ADDER: u16 = (curr_state as u16) * 10;

/// Samples one valid cast vote uniformly from the voter registry. Returns `None` and reports an
/// idle cycle if no votes are available.
fn selectVote(state: &mut Gamestate) -> Option<i32> {
    // values() borrows each Vote, map copies its input into an integer, filter excludes the no-vote
    // sentinel, and choose returns one random remaining element as an Option.
    let Some(winningInput) = state.voteMap
        .values()
        .map(|vote| vote.input)
        // filter passes a reference to each iterator item; |&input| destructures that reference so
        // the predicate can compare the copied integer.
        .filter(|&input| input != -1)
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
    // Process votes and sample one cast vote each cycle.
    while !state.sdToken.is_cancelled() && !state.gmToken.is_cancelled() { 
        // This event loop follows the same pattern as Democracy: receive session events or resolve
        // a vote at the next timer tick; return to the dispatcher on a mode change or cancellation.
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
            // Sample one cast vote, rather than one distinct button.
            // let-else unwraps Some without panicking; the else block skips the cycle when no vote
            // was selected.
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
