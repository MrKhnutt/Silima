#![allow(non_snake_case)]

use serde_json;
use serde::{Deserialize, Serialize};
use strum::IntoEnumIterator;

use crate::SILIMA_BUILD_VER;

#[derive(Deserialize, Serialize, Debug)]
struct JsonPackage<'a, T> { r#type: &'a str, msg: &'a str, value: T }

/// This function creates a json parsable string that returns a transmittable message
/// for the client-side websocket that will recieve an updated poll value. The string
/// takes the following form:
/// 
/// ```{type: "pollUpdate", msg:"", value:[(buttonID, voteCount)]}```
pub fn createPollingJson(votes: Vec<(i32,i32)>) -> Result<std::string::String, serde_json::Error> {
    #[derive(Deserialize, Serialize, Debug)]
    struct Vote { id: i32, count:i32 }

    serde_json::to_string( &JsonPackage { 
        r#type: "pollUpdate",
        msg:"",
        value: votes.iter()
            .map(|(id, count)| Vote { 
                id: *id, 
                count: *count
            })
            .collect::<Vec<Vote>>(),
    })
}
/// creates a ```JsonPackage``` of type "UserID" for transmitting, value is already
/// unwrapped
pub fn assignUserID(userID: u16) -> std::string::String {
    serde_json::to_string( &JsonPackage {
        r#type: "userID",
        msg: "",
        value: userID
    }).unwrap()
}
pub fn sendVersion() -> std::string::String {
    serde_json::to_string( &JsonPackage {
        r#type: "version",
        msg: "",
        value: SILIMA_BUILD_VER
    }).unwrap()
}
pub fn passwordResponse(status: bool) -> std::string::String {
    serde_json::to_string( &JsonPackage {
        r#type: "password-response",
        msg: "",
        value: status
    }).unwrap()
}

pub fn gamemodesPackage() -> std::string::String {
    use crate::core::events::Gamemode;
    let modes: Vec<_> = Gamemode::iter()
        // Reserved until the typing trainer is implemented.
        .filter(|mode| *mode != Gamemode::Meritocracy)
        .map(|mode| serde_json::json!({
            "id" : mode as u16,
            "name" : format!("{mode:?}"),
        }))
        .collect();
    serde_json::to_string( &JsonPackage {
        r#type: "gamemodes",
        msg: "",
        value: modes
    }).unwrap()
}



// Server-to-administrator messages never include credentials.
pub(crate) fn adminMessage<T: Serialize>(kind: &str, value: T) -> String {
    serde_json::to_string(&JsonPackage {
        r#type: kind,
        msg: "",
        value,
    }).expect("admin message is serializable")
}
