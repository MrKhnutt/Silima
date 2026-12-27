#![allow(non_snake_case)]

use serde_json::Value::Null;
// dependencies
use tokio::{
    net::UdpSocket, sync::{broadcast, watch}, time,
};
use tokio_util::sync::CancellationToken;
use std::{
    clone, collections::HashMap, ops::Add, time::Duration,
};
use rand::{
        seq::SliceRandom,
        // thread_rng,
};

use crate::{
    core::{
        config::{self, Config, GamemodeDefaults}, error::{ErrorCode, SilError}, events::{
            AdminAction::{self, GamemodeChange},
            Gamemode,
            Input,
            MessageType,
            ServerError,
            SilEvent,
        },
    }, networking::protocol,
};
use crate::emulation::button::Button;

pub struct RetroArchService {
    udpAddress  : String,
    udpSocket   : UdpSocket,

    bcTx        : broadcast::Sender<SilEvent>,
    bcRx        : broadcast::Receiver<SilEvent>,

    config      : config::Config,

    token       : CancellationToken
}
impl RetroArchService {
    const SOCKET: &'static str = "0";

    pub async fn new(
        udpIP       : String,
        udpAddress  : String,
        bcTx        : broadcast::Sender<SilEvent>,
        token       : CancellationToken,
        config      : config::Config
    ) -> Self {
        // create comms channels
        let mut bcRx = bcTx.subscribe();
        let socket = Self::SOCKET;

        // TODO propogate error using result
        Self {
            udpAddress,
            udpSocket : 
                UdpSocket::bind(format!("{}:{}", udpIP, socket))
                    .await
                    .expect("failed to bind UDP socket"),
            bcTx,
            bcRx,

            config,
            token,
        }
        
    }
    pub async fn run(mut self) {
        loop { tokio::select! {
            result = self.bcRx.recv() => {
                match result {
                    Ok(SilEvent::SelectedInput(button)) => {
                        if let Err(e) = self.sendInput(button).await {
                            // TODO log error
                        } else {
                            // TODO log info
                        }
                    }
                    Ok(_) => {}
                    Err(e) => {
                        // TODO handle error
                    }
                }
            }
            _ = self.token.cancelled() => { break; }
        }}
    } 
    pub async fn sendInput(&self, button  : impl Into<i32> + Copy) -> Result<(), SilError> {
        self.press(button).await?;
        time::sleep(Duration::from_millis(self.config.gamestate.ms_input)).await;
        self.release(button).await?;

        Ok(())
    }
    async fn press(&self, button  : impl Into<i32> + Copy) -> Result<(), SilError> {
        let packet = Self::raPacker(button, true)?;

        self.udpSocket.send_to(
            &packet,
            &self.udpAddress
        ).await.map_err(|e| SilError {
            code: ErrorCode::UdpSendFailed.into(),
            description: format!("Failed to transmit RetroArch input: {e}").into(),
            source: Some(Box::new(e)),
        })?;

        Ok(())
    }
    async fn release(&self, button  : impl Into<i32> + Copy) -> Result<(), SilError> {
        let packet = Self::raPacker(button, false)?;

        self.udpSocket.send_to(
            &packet,
            &self.udpAddress
        ).await.map_err(|e| SilError {
            code: ErrorCode::UdpSendFailed.into(),
            description: format!("Failed to transmit RetroArch input: {e}").into(),
            source: Some(Box::new(e)),
        })?;

        Ok(())
    }
    fn raPacker(
        button  : impl Into<i32>,   
        press   : impl Into<i32>,   // true or false
    ) -> Result<[u8; 20], SilError> {
        let mut packet = [0u8; 20];

        let port: i32   = 0;
        let device: i32 = 1; // RETRO_DEVICE_JOYPAD
        let index: i32  = 0;

        let button: i32 = button.into();
        let press: i32 = press.into();

        if button == Button::Invalid as i32 {
            return Err(SilError {
                code: ErrorCode::InputInvalid.into(),
                description: format!("Invalid button passed into raPacker").into(),
                source: None
            });
        }
        if !(0..=11).contains(&button) {
            return Err(SilError {
                code: ErrorCode::InputOutOfRange.into(),
                description: format!("Invalid button passed: {}", button).into(),
                source: None
            });
        }
        if !(0..=1).contains(&press) {
            return Err(SilError {
                code: ErrorCode::PressStateInvalid.into(),
                description: format!("Invalid state passed: {}", press).into(),
                source: None
            });
        }

        packet[0..4].copy_from_slice(   &port.to_ne_bytes());
        packet[4..8].copy_from_slice(   &device.to_ne_bytes());
        packet[8..12].copy_from_slice(  &index.to_ne_bytes());
        packet[12..16].copy_from_slice( &button.to_ne_bytes());
        packet[16..18].copy_from_slice( &(press as i16).to_ne_bytes());

        // bytes 18 and 19 remain zero padding

        Ok(packet)
    }
}