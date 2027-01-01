/**
 * @file Controller view, including button handling, input buffering and poll messages.
 * The shared client supplies the connection and message sender.
 */

// Use the nominal frame duration to compute a randomized broadcast interval of
// approximately two to three frames each time the controller is mounted.
const FRAME_RATE = 30;
const FRAME_TIME = 1000 / FRAME_RATE;

/**
 * Maps a numeric RetroPad button ID to its uppercase protocol label.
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
 * Handles controller-specific messages forwarded by the shared client.
 */
function handleMessage(message) {
    if (message.type !== "pollUpdate") { return false; }

    let line = "";
    for (const vote of message.value) {
        line += `${getButtonFromID(vote.id)}:${vote.count} `;
    }
    console.log(line);
    return true;
}

/**
 * Bind the view's buttons and start its rate limiter. Unmounting discards the pending
 * input and stops the timer, allowing the same module to be mounted again later.
 */
export function mount(root, sendMessage) {
    let buttonPressed = null;
    const buttons = root.querySelectorAll("[data-input]");

    for (const button of buttons) {
        button.onclick = () => {
            buttonPressed = button.dataset.input.toUpperCase();
        };
    }

    const broadcastInterval = setInterval(() => {
        if (buttonPressed === null) { return; }
        const input = buttonPressed;
        buttonPressed = null;
        sendMessage("input", input);
    }, Math.floor(FRAME_TIME * (2 + Math.random())));

    return {
        handleMessage,
        unmount() {
            clearInterval(broadcastInterval);
            buttonPressed = null;
            for (const button of buttons) {
                button.onclick = null;
            }
        },
    };
}
