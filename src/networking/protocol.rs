//! JSON serialization for the WebSocket protocol.
//!
//! Messages created here share a `type`, `msg`, and `value` envelope. Callers select the message
//! type and supply the appropriate payload.

#![allow(non_snake_case)]

use serde_json;
use serde::{Deserialize, Serialize};
use strum::IntoEnumIterator;

use crate::SILIMA_BUILD_VER;

// T is the generic payload type. The lifetime 'a ties the borrowed type/msg strings to their
// source; r#type is a raw identifier allowing a Rust keyword as a field name.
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
        // iter yields borrowed tuples, so *id and *count copy the numeric fields into a
        // serializable Vote. map transforms each item; collect::<Vec<Vote>>() chooses the concrete
        // output collection.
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
/// Sends the authenticated administrator the configured update-check preference and installed
/// version. The browser handles the optional request; the server never contacts GitHub.
pub(crate) fn updateCheckPackage(enabled: bool) -> String {
    adminMessage("update-check", serde_json::json!({
        "enabled": enabled,
        "version": SILIMA_BUILD_VER,
    }))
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
    // EnumIter provides an iterator over the gamemode variants; filter removes the reserved mode,
    // map forms each JSON object, and collect builds the array.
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
    // The T: Serialize bound guarantees that the generic payload can be passed to Serde. expect
    // unwraps a successful value or panics with the supplied message on error.
    serde_json::to_string(&JsonPackage {
        r#type: kind,
        msg: "",
        value,
    }).expect("admin message is serializable")
}
