#![allow(clippy::single_match)]
//! Isocracy
//!
//! Individual voting power is intended to double after a loss and be divided by three after a
//! win, with a minimum weight of one. The greatest combined weight wins.

use crate::SilEvent;
use crate::emulation::button::Button;
use crate::networking::protocol;
use crate::gameplay::gamemodes::{Gamestate, Vote};
use crate::core::{
    events::{AdminAction, Gamemode, MessageType},
    error::{ErrorCode, SilError}
};

use std::cmp;
use std::{time::Duration, collections::HashMap, cmp::Reverse};
use rand::seq::IteratorRandom;
use tokio::{time, sync::broadcast};

use Gamemode::Isocracy as curr_state;

/// Reserved baseline voting power; not used by this selection algorithm.
const POWER: u32 = 1;
/// Reserved mode-specific offset for gameplay error codes. Shared helpers currently generate the
/// codes.
const ERROR_ADDER: u16 = (curr_state as u16) * 10;

fn selectVote(state: &mut Gamestate) -> Option<i32> {
    // voteCount = empty HashMap<input, u64>
    let mut voteCount: HashMap<i32, u64> = HashMap::new();
    // // Tally weighted votes
    for vote in &state.voteMap {
        if vote.1.input == -1 { continue; } // disregard vote

        // increment by the users power
        *voteCount.entry(vote.1.input).or_insert(0) += vote.1.power as u64;
    }

    let maxCount = voteCount.values().copied().max()?;
    // // Select winning input, randomly breaking ties
    // winningInput = randomly choose from candidates
    let winningInput = 
            voteCount
            .into_iter()
            // filter receives a reference to each tuple; |&(_, count)| destructures it and ignores
            // the button ID. The next map extracts the ID from the surviving owned tuples.
            .filter(|&(_, count)| count == maxCount)
            .map(|(input, _)| input)
            .choose(&mut rand::rng())?;

    // // Redistribute individual voting power
    for vote in state.voteMap.values_mut() {
        if vote.input == -1 { continue; }
        if vote.input == winningInput { 
            vote.power = (vote.power / state.settings.user_scale_down).max(1);
        } else {
            vote.power = vote.power.saturating_mul(state.settings.user_scale_up);
        }
    }
    Some(winningInput)
}

/// Processes session events and positive voting-period updates until the mode changes or a
/// cancellation token is triggered. On each nonempty cycle, reports the poll before clearing
/// votes and submits the selected input. A closed broadcast channel cancels the application.
pub(super) async fn governance(state: &mut Gamestate) {
    // Process votes and resolve the most-supported input each cycle.
    while !state.sdToken.is_cancelled() && !state.gmToken.is_cancelled() { 
        // select! waits on the broadcast receiver, timer, mode watch, and cancellation futures
        // concurrently. One ready branch runs per iteration; the other futures are dropped and
        // recreated next time.
        tokio::select! {
            // input received
            result = state.bcRx.recv() => { match result {
                Ok(event) => { 
                    // Borrow the event for common handling first, then skip the rest of this
                    // iteration if it was handled. Otherwise the mode can still consume it in its
                    // own match.
                    if state.handleCommonEvent(&event) { continue; }
                    match event {
                        SilEvent::AdminMessage(AdminAction::VotePeriod(period)) => {
                            state.logVotePeriod(period);
                            // Tokio intervals cannot have zero duration. Replacing the interval
                            // also restarts its tick schedule.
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
            // Select the most-supported input, breaking any tie randomly.
            // When selection returns None, continue skips the rest of the current voting cycle. On
            // Some, selectedInput is available below.
            let Some(selectedInput) = selectVote(state) else {
                    continue;
                };
            
            // transmit poll
            // Read the poll totals before clearing the votes, otherwise the selected input would
            // not be found.
            state.publishPoll(selectedInput);

            // reset votes
            state.clearVotes();

            // send request for input to service
            state.submitInput(selectedInput);
        }
        // The watch change exits only this governance loop. Gamestate's outer dispatcher then reads
        // the latest mode and starts the corresponding routine.
        _ = state.waRx.changed() => { break; }
        _ = state.sdToken.cancelled() => { break; }
        _ = state.gmToken.cancelled() => { break; }
    }}
}
