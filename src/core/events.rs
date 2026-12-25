use axum::extract::ws::Message;

#[derive(Clone)]
pub struct Input {
    pub clientId    : u16,      ////// Atomic Client Id
    pub input       : String    ////// The Input
}

#[derive(Clone)]
pub enum SilEvent {
    ClientConnected(u16),       // u16 of the Client Connection
    ClientDisconnected(u16),    // u16 of the Client Disconnection
    Input(Input),               // Controller Input
    PollUpdate(String),         // JSON string of poll updates
    AdminMessage(AdminAction),  // 
    ClientError(u16, String),   // Client transmitted error from connection
    ClientMessage(u16, MessageType),
    ServerError(String),        // Server transmitted error
    ServerMessage(MessageType),
    ShutdownSignal(bool),       // access token canceled
}

#[derive(Clone, Debug)]
pub enum MessageType {
    Critical(String),
    Error(String),
    Warning(String),
    Info(String),
    Ping(String),
}

#[repr(u16)]
#[derive(PartialEq, Clone, Copy, Debug)]
pub enum Gamemode {
    Democracy   = 0,
    Anarchy     = 1,
    Paused      = 2,
    Sortition   = 3,
    Hegemony    = 4,
    Heterodoxy  = 5,
    Polyarchy   = 6,
    Isocracy    = 7,
    Meritocracy = 8,
}
impl From<Gamemode> for u16 {
    fn from(mode: Gamemode) -> Self {
        mode as u16
    }
}
impl From<Gamemode> for usize {
    fn from(mode: Gamemode) -> Self {
        mode as usize
    }
}
impl From<usize> for Gamemode {
    fn from(num: usize) -> Self {
        match num  {
            x if x == Self::Democracy as usize => 
                {Self::Democracy}
            x if x == Self::Anarchy as usize => 
                {Self::Anarchy}
            x if x == Self::Paused as usize => 
                {Self::Paused}
            x if x == Self::Sortition as usize => 
                {Self::Sortition}
            x if x == Self::Hegemony as usize => 
                {Self::Hegemony}
            x if x == Self::Heterodoxy as usize => 
                {Self::Heterodoxy}
            x if x == Self::Polyarchy as usize => 
                {Self::Polyarchy}
            // defaults to paused if incorrect
            // TODO log error?
            _ =>
                {Self::Paused}
        }
    }
}
impl From<u16> for Gamemode {
    fn from(num: u16) -> Self {
        match num  {
            x if x == Self::Democracy as u16 => 
                {Self::Democracy}
            x if x == Self::Anarchy as u16 => 
                {Self::Anarchy}
            x if x == Self::Paused as u16 => 
                {Self::Paused}
            x if x == Self::Sortition as u16 => 
                {Self::Sortition}
            x if x == Self::Hegemony as u16 => 
                {Self::Hegemony}
            x if x == Self::Heterodoxy as u16 => 
                {Self::Heterodoxy}
            x if x == Self::Polyarchy as u16 => 
                {Self::Polyarchy}
            // defaults to paused if incorrect
            // TODO log error?
            _ =>
                {Self::Paused}
        }
    }
}

#[derive(Clone)]
pub enum AdminAction {
    GamemodeChange(Gamemode),
    Trivia(u16, usize),
    DemocracyVotingPeriod(usize),
    VotePeriod(usize),
}

pub enum ServerError {
    Io(std::io::Error),
    Yaml(yaml_serde::Error),
}
impl From<std::io::Error> for ServerError {
    fn from(err: std::io::Error) -> Self {
        ServerError::Io(err)
    }
}
impl From<yaml_serde::Error> for ServerError {
    fn from(err: yaml_serde::Error) -> Self {
        ServerError::Yaml(err)
    }
}