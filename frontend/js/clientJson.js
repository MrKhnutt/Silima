/**
 * @file Shared student WebSocket message serialization.
 * Uses the connection ID assigned by the server and the controller asset fingerprint produced by
 * hashing.js.
 */

/**
 * Serializes the client message envelope with the current ID and asynchronous build fingerprint.
 * @param {string} type - Protocol message discriminator.
 * @param {*} value - JSON-serializable payload, such as a button label.
 * @param {string} [msg] - Optional diagnostic text; omitted by JSON serialization when undefined.
 * @returns {Promise<string>} Serialized client message.
 * @throws {string} If the server has not assigned a user ID.
 */
async function createClientJsonStr(type, value, msg) {

    // Attempt to default the message; an undefined property is omitted by JSON.stringify.
    var msg = (typeof msg !== undefined) ? msg : "";

    if (userID === 0) 
        { console.error("No UserID Assigned from Server"); throw "No ID"; }

    return JSON.stringify({
        "id"    : userID,
        "type"  : type,
        "msg"   : msg,
        "hash"  : await CLIENT_HASH_PROMISE,
        "value" : value,
    });
}
