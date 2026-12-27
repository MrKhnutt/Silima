//! - **Anarchy:** Inputs are processed as they are received,
//!   without vote aggregation.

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

const POWER: u32 = 1;
const   ERROR_ADDER: u16 = (curr_state as u16) * 10;

pub(super) async fn governance(state: &mut Gamestate) {
    let mut activeInput: Button = Button::Invalid;
    // sortition gamemode
    while !state.sdToken.is_cancelled() && !state.gmToken.is_cancelled() { 
        tokio::select! {
            // input received
            result = state.bcRx.recv() => { match result {
                Ok(event) => { 
                    if let SilEvent::Input(input) = &event {
                        let button = Button::from(input.input.as_str());

                        if button != Button::Invalid
                            && state.voteMap.contains_key(&input.clientId)
                        {
                            activeInput = button;
                        }
                    }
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
            if activeInput == Button::Invalid { continue; }
            // transmit poll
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
