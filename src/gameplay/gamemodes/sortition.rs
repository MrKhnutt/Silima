//! - **Sortition:** A random vote is selected, giving each input
//!   a probability proportional to its vote count.

use crate::SilEvent;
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
                    state.voteMap.insert(uid, Vote::new_user());
                }
                SilEvent::ClientDisconnected(uid)       => {
                    state.voteMap.remove(&uid);
                }
                SilEvent::Input(input)                  => {
                    // parse the input and add it to the map
                    let id: i32 = match input.input.replace("\"", "").as_str() {
                        "A" => 8,
                        "B" => 0,
                        "X" => 9,
                        "Y" => 1,

                        "START" => 3,
                        "SELECT" => 2,

                        "UP" => 4,
                        "DOWN" => 5,
                        "LEFT" => 6,
                        "RIGHT" => 7,

                        "L" => 10,
                        "R" => 11,

                        _ => -1,
                    };
                    if let Some(vote) = state.voteMap.get_mut(&input.clientId) {
                        vote.input = id;
                    }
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
            // no users connected
            if state.voteMap.is_empty() {
                state.bcTx.send(SilEvent::ServerMessage(MessageType::Info(
                            format!("There are no detected users connected for this cycle")
                            .to_string())));
                continue;
            }

            

            // Select a random valid vote
            let selectedInput = state.voteMap
                .values()
                .map(|vote| vote.input)
                .filter(|&input| input != -1)
                .choose(&mut rand::rng());

            // Count and reset votes
            let mut voteCount: HashMap<i32, i32> = HashMap::new();

            for vote in state.voteMap.values_mut() {
                if vote.input != -1 {
                    *voteCount.entry(vote.input).or_insert(0) += 1;
                }
                vote.input = -1;
            }

            // Check for valid inputs
            let Some(id) = selectedInput else {
                let _ = state.bcTx.send(SilEvent::ServerMessage(
                    MessageType::Info("No action selected, idling".to_string())
                ));
                continue;
            };

            let count = voteCount[&id];

            // Prepare polling statistics
            let mut v: Vec<(i32, i32)> = voteCount.into_iter().collect();

            // Place selected input first, then sort remaining inputs by popularity
            v.sort_by_key(|&(input, count)| (input != id, Reverse(count)));

            let pollcount = state.config.gamemodeDefaults
                .sortition_defaults.poll_actions;

            v.truncate(pollcount);

            let _ = state.bcTx.send(SilEvent::ServerMessage(
                MessageType::Info(format!("Voted {} at {} times", id, count))
            ));

            // Send polling statistics
            match protocol::createPollingJson(v) {
                Ok(json) => {
                    let _ = state.bcTx.send(
                        SilEvent::PollUpdate(json.to_string())
                    );
                },
                Err(e) => println!("{e}"),
            }
            // we're refactoring input.rs to take a broadcast, yes?
            // TODO
            // ra_packet builds the byte collection through shifting to send via UDP

            // TODO
            // let _ = state.udp.send_to(&ra_packet(id, 1), &udpAddress).await;  // press
            // time::sleep(Duration::from_millis(1)).await;
            // let _ = udp.send_to(&ra_packet(id, 0), &udpAddress).await;  // unpress
        }
        _ = state.waRx.changed() => { break; }
        _ = state.sdToken.cancelled() => { break; }
        _ = state.gmToken.cancelled() => { break; }
    }}
}
