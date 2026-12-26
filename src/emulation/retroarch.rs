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
        config::GamemodeDefaults, error::{ErrorCode, SilError}, events::{
            AdminAction::{self, GamemodeChange},
            Gamemode,
            Input,
            MessageType,
            ServerError,
            SilEvent,
        },
    }, networking::protocol,
};

#[derive(serde::Deserialize, Clone)]
#[serde(rename_all = "kebab-case")]
struct Config {
    #[serde(rename = "gamemode-defaults")]
    gamemodeDefaults: GamemodeDefaults
}

// const MS_PER_FRAME      : u64 = 17;
// const VOTING_PERIOD     : u64 = 2000;
// const POLL_ACTIONS_SENT : usize = 4;

/// Takes in an id of the button being pressed, and the state of that
/// button in the fuction of state. For current purposes, ```state```
/// acts functionally as a *bool*, but can act as a scaling factor
/// 
/// This function returns a transmitable byte string.
fn ra_packet(id: i32, state: u16) -> [u8; 20] {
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

/// parser for gamemode commands from broadcast
async fn GamemodeParser(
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
/// central gamemode function
/// 
async fn gamemode(
    udp         : UdpSocket,
    udpAddress  : String,
    bcTx        : broadcast::Sender<SilEvent>,
    mut waRx    : watch::Receiver<Gamemode>,
    token       : CancellationToken,
    cfg         : Config,
){
    let mut clientVote = HashMap::new();
    let mut deInterval = time::interval(Duration::from_millis(
        cfg.gamemodeDefaults.democracy_defaults.voting_period
    ));
    let mut anInterval = time::interval(Duration::from_millis(
        cfg.gamemodeDefaults.anarchy_defaults.voting_period
    ));
    let mut bcRx = bcTx.subscribe();
    let mut vote = -1;

    let mut state = match cfg.gamemodeDefaults.initial_state {
        0 => { Gamemode::Democracy }
        1 => { Gamemode::Anarchy }
        2 => { Gamemode::Paused }
        _ => {
            bcTx.send(SilEvent::ServerMessage(MessageType::Critical(
                format!(
                    "unknown initial playstate in YAML file {}", 
                    cfg.gamemodeDefaults.initial_state
                ).to_string()
            )));
            Gamemode::Paused
        }
    };
    // bcTx.send(SilEvent::ServerError(
    bcTx.send(SilEvent::ServerMessage(MessageType::Info(
        format!(
            "initial playstate: {}", 
            cfg.gamemodeDefaults.initial_state
        ).to_string()
    )));
    
    bcTx.send(SilEvent::AdminMessage(GamemodeChange(state)));

    loop {
    // pause state awaiting gamemode set
        while state == Gamemode::Paused { tokio::select! {
            Ok(result) = bcRx.recv() => { match result {
                SilEvent::ClientConnected(uid)      => {
                    clientVote.insert(uid, -1);
                }
                SilEvent::ClientDisconnected(uid)   => {
                    clientVote.remove(&uid);
                }
                SilEvent::AdminMessage(AdminAction::VotePeriod(period)) => {
                    // bcTx.send(SilEvent::ServerError(
                    bcTx.send(SilEvent::ServerMessage(MessageType::Warning(
                        format!("Unable to update to {} period in Pause state", period))
                    ));
                }
                _ => {}
            }}
            _ = waRx.changed() => {
                state = *waRx.borrow();
            }
            _ = token.cancelled()        => {
                break;
            }
        }}
        // democracy gamemode
        while state == Gamemode::Democracy  { tokio::select! {
                // input received
                Ok(result) = bcRx.recv() => {
                match result {
                    SilEvent::ClientConnected(uid)          => {
                        clientVote.insert(uid, -1);
                    }
                    SilEvent::ClientDisconnected(uid)       => {
                        clientVote.remove(&uid);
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
                        // TODO: check if user is in scope, if not disconnect
                        clientVote.insert(input.clientId, id);
                    }
                    SilEvent::AdminMessage(AdminAction::VotePeriod(period)) => {
                        // bcTx.send(SilEvent::ServerError(
                        bcTx.send(SilEvent::ServerMessage(MessageType::Info(
                            format!("Democracy polling period updated to {}", period))
                        ));
                        deInterval = time::interval(
                            Duration::from_millis(period as u64)
                        );
                    }
                    _ =>{}
                }
            }
                // voting period comes due
            _ = deInterval.tick() => {
                // no users connected
                if clientVote.is_empty() {
                    bcTx.send(SilEvent::ServerMessage(MessageType::Info(
                                format!("There are no detected users connected for this cycle")
                                .to_string())));
                    continue;
                }
                // collect most voted
                let mut voteCount = HashMap::new();
                let mut v = clientVote
                    .values()
                    .copied()
                    // we now have a collection of inputs from all users
                    .collect::<Vec<i32>>()
                    .iter()
                    .map(|id| (
                        *id, voteCount.entry(id)
                        .or_insert(0)
                        .add(1)
                    )).collect::<Vec<(i32,i32)>>();
                    // we have an array where we have (input, count) in v
                // client vote can be reset
                for value in clientVote.values_mut() {
                    *value = -1
                }
                // randomize then sort to tie break
                v.shuffle(&mut rand::rng());
                v.sort_by_key(|(_,count)| *count * -1);
                
                // check for valid inputs
                while !v.is_empty() && v[0].0 == -1 {
                    // nothing collected at index 0
                    v.remove(0);
                }
                if v.is_empty() {
                    bcTx.send(SilEvent::ServerMessage(MessageType::Info(
                        format!("No action selected, idling")
                        .to_string())));
                    continue;
                }
                // serialize to proper length
                let pollcount = cfg.gamemodeDefaults.democracy_defaults.poll_actions;
                v = v[0..pollcount.min(v.len())].to_vec();
                let (id, count) = v[0];
                bcTx.send(SilEvent::ServerMessage(MessageType::Info(
                    format!("Voted {} at {} times", id, count)
                    .to_string())));
                // send out poll stats
                match protocol::createPollingJson(v.clone()) {
                    Ok(json)    => {
                        let _ = bcTx.send(
                            SilEvent::PollUpdate(
                                json.to_string()
                        )); 
                    },
                    Err(e)      => { println!("{e}"); },
                }
                // ra_packet builds the byte collection through shifting to send via UDP
                let _ = udp.send_to(&ra_packet(id, 1), &udpAddress).await;  // press
                time::sleep(Duration::from_millis(1)).await;
                let _ = udp.send_to(&ra_packet(id, 0), &udpAddress).await;  // unpress
            }
            _ = waRx.changed() => {
                state = *waRx.borrow();
            }
            _ = token.cancelled() => {
                break;
            }
        }}
        // anarchy gamemode
        while state == Gamemode::Anarchy    { tokio::select! {
                // input received
                Ok(result) = bcRx.recv() => {
                match result {
                    SilEvent::ClientConnected(uid)          => {
                        clientVote.insert(uid, -1);
                    }
                    SilEvent::ClientDisconnected(uid)       => {
                        clientVote.remove(&uid);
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
                        if id != -1 {
                            vote = id;
                    }}
                    SilEvent::AdminMessage(AdminAction::VotePeriod(period)) => {
                    // bcTx.send(SilEvent::ServerError(
                    bcTx.send(SilEvent::ServerMessage(MessageType::Warning(
                        format!("Unable to update to {} period in Anarchy state", period))
                    ));
                }
                    _ =>{}

                }
            }
                // voting period comes due
            _ = anInterval.tick() => {
                // no users submitted an input for this frame
                let selectedVote = vote.clone();
                vote = -1;

                if selectedVote == -1 {
                    continue;
                }
                
                // ra_packet builds the byte collection through shifting to send via UDP
                let _ = udp.send_to(&ra_packet(selectedVote, 1), &udpAddress).await;  // press
                time::sleep(Duration::from_millis(1)).await;
                let _ = udp.send_to(&ra_packet(selectedVote, 0), &udpAddress).await;  // unpress
            }
            _ = waRx.changed() => {
                state = *waRx.borrow();
            }
            _ = token.cancelled() => {
                break;
            }
        }}
    if token.is_cancelled() 
        { break; }
    }
}

/// setup for gamemode and for the parser, joining the threads
pub async fn handleRa (
    udpIP       : String,
    udpAddress  : String,
    bcTx        : broadcast::Sender<SilEvent>,
    token       : CancellationToken
) -> Result<bool,ServerError> {
    let mut bcRx = bcTx.subscribe();
    let (mut modeTx, mut modeRx) = watch::channel(Gamemode::Paused);

    let configText = std::fs::read_to_string("./config.yaml")
    .map_err(|e| {
        let msg = format!("YAML find error: {e}");
        // let _ = bcTx.send(SilEvent::ServerError(msg.clone()));
        bcTx.send(SilEvent::ServerMessage(MessageType::Critical(msg.to_string())));
        eprintln!("{msg}");
        e
    })?;

    let mut yamlValue: yaml_serde::Value =
        yaml_serde::from_str(&configText)
            .map_err(|e| {
                let msg = format!("YAML parse error: {e}");
                // let _ = bcTx.send(SilEvent::ServerError(msg.clone()));
                bcTx.send(SilEvent::ServerMessage(MessageType::Critical(msg.clone())));
                eprintln!("{msg}");
                e
            })?;

    yamlValue.apply_merge()
        .map_err(|e| {
            let msg = format!("YAML merge error: {e}");
            // let _ = bcTx.send(SilEvent::ServerError(msg.clone()));
            bcTx.send(SilEvent::ServerMessage(MessageType::Critical(msg.clone())));
            eprintln!("{msg}");
            e
        })?;

    let serverConfig: Config =
        yaml_serde::from_value(yamlValue)
            .map_err(|e| {
                let msg = format!("YAML config error: {e}");
                // let _ = bcTx.send(SilEvent::ServerError(msg.clone()));
                bcTx.send(SilEvent::ServerMessage(MessageType::Critical(msg.clone())));
                eprintln!("{msg}");
                e
            })?;

    let (deTx, deSd) = (bcTx.clone(), token.clone());
    let (deUdpAdd, deIP) = (udpAddress.clone(), udpIP.clone());
    let (deWa, cfg) = (modeRx.clone(), serverConfig.clone());
    let gamemode = tokio::spawn(async move {
        gamemode(
            UdpSocket::bind(format!("{deIP}:0"))
                .await
                .expect("failed to bind UDP socket"), 
            deUdpAdd, 
            deTx,
            deWa,
            deSd,
            cfg
        ).await
    });

    let (gmTx, cfg) = (bcTx.clone(), serverConfig.clone());
    let GamemodeHandler = tokio::spawn(async move {
        GamemodeParser(
            bcTx,
            modeTx,
            token,
            cfg
        ).await
    });

    let _ = tokio::join!(
        gamemode,
        // democracyGamemode,
        // anarchyGamemode,
        GamemodeHandler,
    );
    Ok(true)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Button {
    A = 8,
    B = 0,
    X = 9,
    Y = 1,

    Start = 3,
    Select = 2,

    Up = 4,
    Down = 5,
    Left = 6,
    Right = 7,

    L = 10,
    R = 11,

    Invalid = 255,
}
impl Button {
    pub const fn asStr(self) -> &'static str {
        match self {
            Self::A => "A",
            Self::B => "B",
            Self::X => "X",
            Self::Y => "Y",

            Self::Start => "START",
            Self:: Select => "SELECT",

            Self::Up => "UP",
            Self::Down => "DOWN",
            Self::Left => "LEFT",
            Self::Right => "RIGHT",

            Self::L => "L",
            Self::R => "R",

            Self::Invalid => "Invalid",
        }
    }
}
impl From<&str> for Button {
    fn from(input: &str) -> Self {
        match input {
            "A"      => Self::A,
            "B"      => Self::B,
            "X"      => Self::X,
            "Y"      => Self::Y,
            "START"  => Self::Start,
            "SELECT" => Self::Select,
            "UP"     => Self::Up,
            "DOWN"   => Self::Down,
            "LEFT"   => Self::Left,
            "RIGHT"  => Self::Right,
            "L"      => Self::L,
            "R"      => Self::R,
            _        => Self::Invalid,
        }
    }
}

impl From<String> for Button {
    fn from(input: String) -> Self {
        Self::from(input.as_str())
    }
}
impl From<Button> for i32 {
    fn from(button: Button) -> Self {
        button as i32
    }
}

impl From<u8> for Button {
    fn from(input: u8) -> Self {
        match input {
            x if x == Self::A      as u8 => Self::A,
            x if x == Self::B      as u8 => Self::B,
            x if x == Self::X      as u8 => Self::X,
            x if x == Self::Y      as u8 => Self::Y,
            x if x == Self::Start  as u8 => Self::Start,
            x if x == Self::Select as u8 => Self::Select,
            x if x == Self::Up     as u8 => Self::Up,
            x if x == Self::Down   as u8 => Self::Down,
            x if x == Self::Left   as u8 => Self::Left,
            x if x == Self::Right  as u8 => Self::Right,
            x if x == Self::L      as u8 => Self::L,
            x if x == Self::R      as u8 => Self::R,
            _                                => Self::Invalid,
        }
    }
}
pub struct RetroArchService {
    udpAddress  : String,
    udpSocket   : UdpSocket,

    bcTx        : broadcast::Sender<SilEvent>,
    bcRx        : broadcast::Receiver<SilEvent>,

    token       : CancellationToken
}
impl RetroArchService {
    const SOCKET: &'static str = "0";

    pub async fn new(
        udpIP       : String,
        udpAddress  : String,
        bcTx        : broadcast::Sender<SilEvent>,
        token       : CancellationToken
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

            token,
        }
        
    }
    pub async fn run(&mut self) {
        loop { tokio::select! {
            result = self.bcRx.recv() => {
            }
            _ = self.token.cancelled() => { break; }
        }}
    } 
    pub async fn sendInput(&self, button  : impl Into<i32> + Copy) {
        // TODO Logging
        self.press(button).await;
        time::sleep(Duration::from_millis(40)).await;
        self.release(button).await;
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