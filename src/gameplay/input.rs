#![allow(non_snake_case)]

use crate::{SilEvent, broadcast, CancellationToken, Config};
use tokio::sync::watch;
use crate::core::events::{Gamemode, AdminAction, MessageType};

pub(super) fn ra_packet(id: i32, state: u16) -> [u8; 20] {
    let mut packet = [0u8; 20];

    let port: i32 = 0;
    let device: i32 = 1; // RETRO_DEVICE_JOYPAD
    let index: i32 = 0;

    packet[0..4].copy_from_slice(&port.to_ne_bytes());
    packet[4..8].copy_from_slice(&device.to_ne_bytes());
    packet[8..12].copy_from_slice(&index.to_ne_bytes());
    packet[12..16].copy_from_slice(&id.to_ne_bytes());
    packet[16..18].copy_from_slice(&state.to_ne_bytes());

    // bytes 18 and 19 remain zero padding

    packet
}

pub async fn GamemodeParser(
    bcTx        : broadcast::Sender<SilEvent>,
    waTx        : watch::Sender<Gamemode>,
    token       : CancellationToken,
    cfg         : Config,
){
    let mut bcRx = bcTx.subscribe();

    let mut pauseToggle: bool = false;
    let mut stateList = [Gamemode::Paused, Gamemode::Paused];

    loop { tokio::select! {
        // message recieved received
        Ok(result) = bcRx.recv() => {
            match result {
                SilEvent::AdminMessage(action)       => {
                    match action {
                        AdminAction::GamemodeChange(gm) => {
                            if gm == Gamemode::Paused && !pauseToggle {
                                pauseToggle = true;
                                stateList[1] = stateList[0];
                                stateList[0] = gm;
                                waTx.send(gm);
                            } else if gm == Gamemode::Paused && pauseToggle {
                                pauseToggle = false;
                                // resume previous state
                                let tempGamestate = stateList[1];
                                stateList[1] = stateList[0];
                                stateList[0] = tempGamestate;
                                waTx.send(tempGamestate);
                            } else {
                                stateList[1] = stateList[0];
                                stateList[0] = gm;
                                waTx.send(gm);
                            }
                            bcTx.send(SilEvent::ServerMessage(MessageType::Info(
                                format!("gamestate set to {:?}", stateList[0])
                                .to_string())));
                        }
                        _ => {}
                    }
                }
                _ => {} // we don't care
            }
        }
        _ = token.cancelled() => {
            break;
        }
    }}
}