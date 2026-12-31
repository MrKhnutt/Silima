#![allow(clippy::single_match)]
//! Latest-input gameplay mode.
//!
//! Unlike the planned immediate-input behavior, the current implementation retains the most
//! recent valid input from a registered client and submits it when the interval ticks. Other
//! votes still feed poll reporting.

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

use Gamemode::Anarchy as curr_state;

/// Reserved baseline voting power; currently unused.
const POWER: u32 = 1;
/// Reserved mode-specific offset for gameplay error codes.
const   ERROR_ADDER: u16 = (curr_state as u16) * 10;

/// Receives inputs and remembers the most recent valid button. On each timer tick with an active
/// input, publishes the poll, clears votes, submits the remembered button, and resets it.
///
/// Returns when the mode changes, either token is cancelled, or the event channel closes.
/// Positive administrator period updates replace the interval.
pub(super) async fn governance(state: &mut Gamestate) {
    let mut activeInput: Button = Button::Invalid;
    // Keep the most recent registered input until the next timer tick.
    while !state.sdToken.is_cancelled() && !state.gmToken.is_cancelled() { 
        // Wait for one ready event, timer, watch update, or cancellation future per iteration
        // rather than blocking on a single receive.
        tokio::select! {
            // Receive a session event.
            result = state.bcRx.recv() => { match result {
                Ok(event) => { 
                    // if let matches just this enum variant and extracts its payload. Matching
                    // &event borrows it, letting the common handler and subsequent match still use
                    // the original event.
                    if let SilEvent::Input(input) = &event {
                        let button = Button::from(input.input.as_str());

                        if button != Button::Invalid
                            && state.voteMap.contains_key(&input.clientId)
                        {
                            if input.stateID != state.stateID { continue; }
                            
                            activeInput = button;
                        }
                    }
                    // The shared handler also updates the voter registry and poll data. The most
                    // recent valid input was recorded above before this early continue.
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
            // Submit at most one input per interval.
        _ = state.interval.tick() => {
            if activeInput == Button::Invalid { continue; }
            // transmit poll
            // Into converts Button to the numeric i32 expected by publishPoll. Report the existing
            // vote totals before clearing them.
            state.publishPoll(activeInput.into());

            // reset votes
            state.clearVotes();

            // send request for input to service
            state.submitInput(activeInput.into());

            activeInput = Button::Invalid;
        }
        _ = state.waRx.changed() => { break; }
        _ = state.sdToken.cancelled() => { break; }
        _ = state.gmToken.cancelled() => { break; }
    }}
}
