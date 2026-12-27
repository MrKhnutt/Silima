//! RetroArch Network RetroPad integration.
//!
//! The service subscribes to selected gameplay inputs and sends a UDP press/release pair for each
//! button, holding the button for the configured duration. It uses an already-running RetroArch
//! instance: this module does not manage the emulator process or distribute game content. Inputs
//! are transmitted sequentially by the service and UDP delivery is not acknowledged.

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
        logging::{LogSender, LogEntry, Task, Severity},
    }, networking::protocol,
};
use crate::emulation::button::Button;

/// Owns the local UDP socket, remote controller destination, event subscription, configuration,
/// logger, and shutdown token.
pub struct RetroArchService {
    /// Destination address including RetroArch's UDP port.
    udpAddress  : String,
    /// Bound UDP socket used to send controller packets.
    udpSocket   : UdpSocket,

    /// Shared producer handle retained by the service.
    bcTx        : broadcast::Sender<SilEvent>,
    /// Subscription to application events, including selected inputs.
    bcRx        : broadcast::Receiver<SilEvent>,

    /// Loaded configuration, including the button hold duration.
    config      : config::Config,
    /// Structured log sender for transmission and service diagnostics.
    logTx       : LogSender,

    /// Session cancellation token.
    token       : CancellationToken
}
impl RetroArchService {
    /// Local port string; zero asks the operating system to allocate an ephemeral port.
    const SOCKET: &'static str = "0";

    /// Binds a UDP socket on `udpIP` and subscribes to application events.
    ///
    /// The `udpAddress` is the remote RetroArch destination; the socket's local port is chosen
    /// automatically.
    ///
    /// # Errors
    ///
    /// Returns a `SilError` with `UdpBindFailed` if the local socket cannot be bound.
    pub async fn new(
        udpIP       : String,
        udpAddress  : String,
        bcTx        : broadcast::Sender<SilEvent>,
        token       : CancellationToken,
        config      : config::Config,
        logTx       : LogSender,
    ) -> Result<Self, SilError> {
        // create comms channels
        let bcRx = bcTx.subscribe();
        let socket = Self::SOCKET;

        // await waits for binding; map_err wraps an I/O failure in SilError; ? then returns that
        // error immediately. On success the value is the bound socket.
        let udpSocket = UdpSocket::bind(format!("{}:{}", udpIP, socket))
            .await.map_err(|e| SilError {
                code: ErrorCode::UdpBindFailed.into(),
                description: "Failed to bind RetroArch UDP socket".into(),
                source: Some(Box::new(e)),
            })?;

        // Self constructs the service type. For fields whose names and local variables match, Rust
        // allows shorthand such as udpAddress instead of udpAddress: udpAddress.
        Ok(Self {
            udpAddress,
            udpSocket,
            bcTx,
            bcRx,
            config,
            token,
            logTx,
        })
        
    }
    /// Consumes the service and transmits each selected button until the session is cancelled.
    ///
    /// Transmission failures and lagged event messages are logged. A closed broadcast channel
    /// cancels the session and terminates the loop. The press/release pair is processed before
    /// the next event is received.
    pub async fn run(mut self) {
        LogEntry::new(Task::Emulation, Severity::Info, ErrorCode::ServiceStarted,
            format!("RetroArch service targeting {}", self.udpAddress), None).emit(&self.logTx);
        // The receiver and cancellation future compete to become ready. Each received SelectedInput
        // is handled before the next loop iteration; other events are ignored.
        loop { tokio::select! {
            result = self.bcRx.recv() => {
                match result {
                    Ok(SilEvent::SelectedInput(button)) => {
                        if let Err(e) = self.sendInput(button).await {
                            LogEntry::fromError(Task::Emulation, Severity::Error, e).emit(&self.logTx);
                        } else {
                            LogEntry::new(Task::Emulation, Severity::Info, ErrorCode::InputTransmitted,
                                format!("Transmitted RetroArch input {}", button.asStr()), None).emit(&self.logTx);
                        }
                    }
                    Ok(_) => {}
                    Err(broadcast::error::RecvError::Lagged(count)) => {
                        LogEntry::new(Task::Emulation, Severity::Warning, ErrorCode::NetworkLagged,
                            format!("RetroArch missed {count} broadcast messages"), None).emit(&self.logTx);
                    }
                    Err(broadcast::error::RecvError::Closed) => {
                        LogEntry::new(Task::Emulation, Severity::Error, ErrorCode::ServiceFailed,
                            "RetroArch broadcast channel closed", None).emit(&self.logTx);
                        self.token.cancel();
                        break;
                    }
                }
            }
            _ = self.token.cancelled() => { break; }
        }}
        LogEntry::new(Task::Emulation, Severity::Info, ErrorCode::ServiceStopped,
            "RetroArch service stopped", None).emit(&self.logTx);
    }
    /// Sends a button press, waits for the configured hold time, and sends the release.
    ///
    /// The hold duration is `config.gamestate.ms_input` in milliseconds.
    ///
    /// # Errors
    ///
    /// Returns a `SilError` if packet construction or either UDP transmission fails.
    pub async fn sendInput(&self, button  : impl Into<i32> + Copy) -> Result<(), SilError> {
        // The Copy bound permits using button both here and in release without moving it on the
        // first call. Into<i32> permits both numbers and Button values.
        self.press(button).await?;
        // This async sleep yields the runtime instead of blocking its thread; the release is sent
        // only after the configured hold duration.
        time::sleep(Duration::from_millis(self.config.gamestate.ms_input)).await;
        self.release(button).await?;

        Ok(())
    }
    /// Encodes and sends the pressed state for the supplied button.
    ///
    /// # Errors
    ///
    /// Returns invalid-input or UDP transmission errors.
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
    /// Encodes and sends the released state for the supplied button.
    ///
    /// # Errors
    ///
    /// Returns invalid-input or UDP transmission errors.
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
    /// Encodes a button and press state into a 20-byte RetroPad packet.
    ///
    /// The native-endian fields are four 32-bit integers (port, device, index, button), followed
    /// by a 16-bit press state and two zero padding bytes. Port and index are zero; device is the
    /// RetroPad joypad identifier one.
    ///
    /// # Errors
    ///
    /// Returns a `SilError` for the invalid button sentinel, button IDs outside 0–11, or a press
    /// state other than zero or one.
    fn raPacker(
        button  : impl Into<i32>,   
        press   : impl Into<i32>,   // true or false
    ) -> Result<[u8; 20], SilError> {
        // Allocate a fixed-size array of twenty zeroed bytes. The last two bytes remain padding
        // after the fields are copied in.
        let mut packet = [0u8; 20];

        let port: i32   = 0;
        let device: i32 = 1; // RETRO_DEVICE_JOYPAD
        let index: i32  = 0;

        // This shadows the generic button parameter with its concrete i32 representation. Rust
        // allows a new let binding to reuse a name with a different type.
        let button: i32 = button.into();
        let press: i32 = press.into();

        if button == Button::Invalid as i32 {
            return Err(SilError {
                code: ErrorCode::InputInvalid.into(),
                description: format!("Invalid button passed into raPacker").into(),
                source: None
            });
        }
        // ..= includes both bounds, so 0 and 11 are accepted. contains takes a borrowed value
        // (&button), unlike a direct Python membership test.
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

        // Slice ranges are end-exclusive. to_ne_bytes() returns the integer's native-endian bytes;
        // the packet layout expects these four-byte fields and a two-byte press value, not textual
        // numbers.
        packet[0..4].copy_from_slice(   &port.to_ne_bytes());
        packet[4..8].copy_from_slice(   &device.to_ne_bytes());
        packet[8..12].copy_from_slice(  &index.to_ne_bytes());
        packet[12..16].copy_from_slice( &button.to_ne_bytes());
        packet[16..18].copy_from_slice( &(press as i16).to_ne_bytes());

        // bytes 18 and 19 remain zero padding

        Ok(packet)
    }
}