#![allow(clippy::single_match)]
//! Inactive gameplay mode.
//!
//! The service continues receiving session events and updating the voter registry while no
//! emulator input is selected or submitted. The same routine currently backs the unfinished
//! modes.

use std::time::Duration;

use tokio::{sync::broadcast, time};

use crate::{core::{error::{ErrorCode, SilError}, events::{AdminAction, Gamemode, MessageType, SilEvent}}, gameplay::gamemodes::Gamestate};

use Gamemode::Paused as curr_state;

/// Keeps shared membership, votes, administrative state requests, and period changes responsive
/// without consuming interval ticks or submitting an input.
///
/// Returns on mode changes or cancellation; closure of the event channel triggers application
/// shutdown.
pub(super) async fn governance(state: &mut Gamestate) {
    // Unlike active modes, this select! has no timer tick branch. It still waits for events and
    // either cancellation token; the watch branch returns to the mode dispatcher when the selection
    // changes.
    while !state.sdToken.is_cancelled() && !state.gmToken.is_cancelled() { tokio::select! {
        _ = state.sdToken.cancelled() => { break; }
        _ = state.waRx.changed() => { break; }
        _ = state.gmToken.cancelled() => { break; }
        result = state.bcRx.recv() => { match result {
                Ok(event) => { 
                    // Passing &event borrows it so common membership and input handling can use it
                    // without consuming the event needed for the match below.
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
    }}
}
