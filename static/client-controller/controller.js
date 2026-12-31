/**
 * @file Student controller input and connection handling.
 * The page connects to the server on its own origin and receives a connection ID. Button
 * callbacks record one pending input, which is sent on a periodic timer rather than transmitting
 * every click immediately. Governance and emulator control occur server-side.
 */

// Map the controller element's data-input values to button callbacks.
const listeners = {
    a: pressA,
    b: pressB,
    x: pressX,
    y: pressY,
    start: pressStart,
    select: pressSelect,
    l: pressL,
    r: pressR,
    up: pressUp,
    left: pressLeft,
    down: pressDown,
    right: pressRight,
};

const wsProtocol = window.location.protocol === "https:" ? "wss:" : "ws:";
const wsAddress = `${wsProtocol}//${window.location.host}/ws`;
const ws = new WebSocket(wsAddress);

// Use the nominal frame duration to compute a per-page randomized broadcast interval of
// approximately two to three frames.
const FRAME_RATE = 30;
const FRAME_TIME = 1000 / FRAME_RATE;
const BRODCAST_INTERVAL = Math.floor(FRAME_TIME * (2 + Math.random()));

// Zero means the server has not assigned an ID; null means there is no buffered input.
let userID          = 0;
let buttonPressed   = null;

const statusLight   = document.getElementById("status-light");
const statusText    = document.getElementById("status-text");
const serverAddress = document.getElementById("server-address");

serverAddress.textContent = window.location.host;

ws.addEventListener("open", () => {
    statusText.textContent = "Connected";
    statusLight.classList.remove("disconnected");
    statusLight.classList.add("connected");
    console.log(`Connected to ${wsAddress}`);
});

ws.addEventListener("close", () => {
    statusText.textContent = "Disconnected";
    statusLight.classList.remove("connected");
    statusLight.classList.add("disconnected");
    console.log("WebSocket disconnected");
});

ws.addEventListener("error", (event) => {
    statusText.textContent = "Connection error";
    statusLight.classList.remove("connected");
    statusLight.classList.add("disconnected");
    console.error("WebSocket error:", event);
});

// Process the server handshake and version, and log any poll results received. Student poll
// delivery is not currently implemented on the server.
ws.addEventListener("message", (event) => {
    let data = JSON.parse(event.data);
    if (data.msg != "") { console.log(data.msg); }
    switch(data.type) {
        case "pollUpdate":
            let votes = data.value;
            let line = "";
            for (var i = 0; i < votes.length; i++) {
                line += `${getButtonFromID(votes[i].id)}:${votes[i].count} `
            }
            console.log(line);
            break;
        case "userID":
            if (userID == 0) {
                userID = Number(data.value);
                console.log("User ID", userID, "Recieved from Server");
                break;
            } else {
                // We should panic here, something fishy is going on
            }
        case "version":
             versionUpdate(data.value, CLIENT_HASH_PROMISE);
             break;

        default:
            console.log("JSON not recognized:", data);
    }
});

// Send at most the latest buffered input on each timer tick, then clear the pending value.
const broadcastInterval = setInterval(() => {
    if (buttonPressed == null) 
        { return; };
    sendInput(buttonPressed);
    buttonPressed = null;
    return;
}, BRODCAST_INTERVAL);

/**
 * Maps a numeric RetroPad button ID to its uppercase protocol label.
 * @param {number} id - Button ID from a poll result.
 * @returns {string|undefined} Button label, or undefined for an unrecognized ID other than -1.
 * @throws {Error} If the no-vote sentinel (-1) is received.
 */
function getButtonFromID(id) {
    switch (id) {
        case 8: return "A";
        case 0: return "B";
        case 9: return "X";
        case 1: return "Y";

        case 3: return "START";
        case 2: return "SELECT";

        case 4: return "UP";
        case 5: return "DOWN";
        case 6: return "LEFT";
        case 7: return "RIGHT";

        case 10: return "L";
        case 11: return "R";

        case -1: throw Error("Invalid Button Recieved from pollUpdate J01");
    }
}

/**
 * Submits a pending button to the server when the client has an assigned ID and the WebSocket is
 * open.
 * Uses createClientJsonStr to include the identity and client fingerprint. Unavailable
 * connections are not queued for retry.
 * @param {string} input - Uppercase controller button label.
 * @returns {Promise<void>}
 */
async function sendInput(input) {
    // console.log(input);

    if (userID == 0) { return; };
    if (ws.readyState === WebSocket.OPEN) {
    //     const value = await Promise.all(
    //         input.map(async (nest) => {
    //             return await readFile(nest);
    //     }));
        ws.send(await createClientJsonStr("input", input));
    } else {
        console.warn(`Cannot send ${input}: WebSocket is not connected`);
    }
};

// Button callbacks replace the single pending input; they do not send network messages
// directly.
function pressA()       { buttonPressed = "A"; }
function pressB()       { buttonPressed = "B"; }
function pressX()       { buttonPressed = "X"; }
function pressY()       { buttonPressed = "Y"; }
function pressStart()   { buttonPressed = "START"; }
function pressSelect()  { buttonPressed = "SELECT"; }
function pressL()       { buttonPressed = "L"; }
function pressR()       { buttonPressed = "R"; }
function pressUp()      { buttonPressed = "UP"; }
function pressLeft()    { buttonPressed = "LEFT"; }
function pressDown()    { buttonPressed = "DOWN"; }
function pressRight()   { buttonPressed = "RIGHT"; }

/**
 * Binds each controller element's data-input attribute to its corresponding button callback.
 */
async function setup() {
    const view = document.getElementById("client-view");
    const response = await fetch("/views/controller/controller.html");
    if (!response.ok) {
        throw new Error(`Controller view request failed: ${response.status}`);
    }
    view.innerHTML = await response.text();

    const buttons = view.querySelectorAll("[data-input]");

    for (let i = 0; i < buttons.length; i++) {
        buttons[i].onclick = listeners[buttons[i].dataset.input];
    }
}

setup().catch(error => console.error("Unable to load controller view:", error));

// document.addEventListener("DOMContentLoaded", async () => {
//     versionUpdate("0.0.0", checkHash());
// });
