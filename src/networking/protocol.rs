//! JSON serialization for the WebSocket protocol.
//!
//! Messages created here share a `type`, `msg`, and `value` envelope. Callers select the message
//! type and supply the appropriate payload.

#![allow(non_snake_case)]

use serde_json;
use serde::{Deserialize, Serialize};
use strum::IntoEnumIterator;

use crate::SILIMA_BUILD_VER;

/// Generic wire envelope containing the message discriminator, optional message text, and typed
/// value.
#[derive(Deserialize, Serialize, Debug)]
struct JsonPackage<'a, T> { r#type: &'a str, msg: &'a str, value: T }

/// Serializes a poll update while preserving the supplied ordering of `(button ID, vote count)`
/// pairs.
///
/// The `pollUpdate` message's value is an array of objects with numeric `id` and `count` fields.
///
/// # Errors
///
/// Returns a JSON serialization error if the package cannot be serialized.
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
/// Serializes a `userID` message containing the assigned numeric client ID.
pub fn assignUserID(userID: u16) -> std::string::String {
    serde_json::to_string( &JsonPackage {
        r#type: "userID",
        msg: "",
        value: userID
    }).unwrap()
}
/// Serializes the server's Cargo package version in a `version` message.
pub fn sendVersion() -> std::string::String {
    serde_json::to_string( &JsonPackage {
        r#type: "version",
        msg: "",
        value: SILIMA_BUILD_VER
    }).unwrap()
}
/// Serializes the Boolean authentication result in a `password-response` message.
pub fn passwordResponse(status: bool) -> std::string::String {
    serde_json::to_string( &JsonPackage {
        r#type: "password-response",
        msg: "",
        value: status
    }).unwrap()
}

/// Serializes mode IDs and display names for the administrator. Meritocracy is omitted until its
/// typing trainer is available; other placeholder modes are still listed.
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



// Callers are responsible for excluding credentials from administrator messages.
/// Serializes a server-to-administrator message with the given discriminator and payload. Callers
/// must ensure the payload does not contain credentials or other sensitive data.
///
/// # Panics
///
/// Panics if the supplied payload cannot be serialized.
pub(crate) fn adminMessage<T: Serialize>(kind: &str, value: T) -> String {
    serde_json::to_string(&JsonPackage {
        r#type: kind,
        msg: "",
        value,
    }).expect("admin message is serializable")
}
