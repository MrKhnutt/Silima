/**
 * @file Administrator WebSocket transport and command bindings.
 * This module owns the connection and authentication state, while AdminView owns DOM rendering.
 * The server remains authoritative for mode, voting period, voter registry, and selected inputs.
 */

import { AdminView } from "./admin-view.js";
import { checkForUpdate } from "./admin-update.js";

const $ = id => document.getElementById(id);
const view = new AdminView();
const login = $("password-dialog");
const password = $("admin-password");
const error = $("password-error");
const unlock = $("unlock");
const wsProtocol = location.protocol === "https:" ? "wss:" : "ws:";
let socket;
// Authentication is scoped to the current connection and must be repeated after reconnecting.
let authenticated = false;
let reconnectTimer;
let refreshTimer;
let shuttingDown = false;
// Invalidate asynchronous results when the connection changes or update checks are disabled.
let updateCheckGeneration = 0;

/**
 * Handles the update-check preference sent only after successful authentication.
 * The browser check runs independently of the connection and never delays the dashboard.
 */
async function handleUpdateCheck(preference) {
    const generation = ++updateCheckGeneration;
    view.showUpdate(null);
    if (preference?.enabled !== true || typeof preference.version !== "string") return;

    const newer = await checkForUpdate(preference.version);
    if (authenticated && generation === updateCheckGeneration) view.showUpdate(newer);
}

/**
 * Sends a command envelope only when the socket is open and the client is authenticated, except
 * for the login request.
 * @param {string} type - Protocol command discriminator.
 * @param {*} [value] - Optional command payload.
 * @returns {boolean} Whether the message was submitted to the socket. This is not confirmation that the server accepted the command.
 */
function send(type, value) {
    if (socket?.readyState !== WebSocket.OPEN || (!authenticated && type !== "password-request")) {
        view.notice("The administrator connection is not available.", true);
        return false;
    }
    socket.send(JSON.stringify({ type, value }));
    return true;
}

/**
 * Clears the password field and opens the authentication dialog if needed.
 * @param {string} [message=''] - Optional status or error message.
 */
function openLogin(message = "") {
    password.value = "";
    error.textContent = message;
    if (!login.open) login.showModal();
}

/**
 * Starts an administrator WebSocket connection to the current host.
 * Prompts for authentication on connection, routes authenticated server events to the view, and
 * reconnects after disconnection unless shutdown was explicitly requested.
 */
function connect() {
    if (shuttingDown) return;
    clearTimeout(reconnectTimer);
    view.setConnection("connecting", "Connecting");
    unlock.disabled = true;
    socket = new WebSocket(wsProtocol + "//" + location.host + "/ws");
    socket.addEventListener("open", () => {
        view.setConnection("online", "Connected");
        unlock.disabled = false;
        openLogin();
        password.focus();
    });
    // Reset local session state and stop the refresh timer before scheduling reconnect.
    socket.addEventListener("close", () => {
        authenticated = false;
        updateCheckGeneration++;
        view.setAuthenticated(false);
        view.setConnection("offline", shuttingDown ? "Server stopped" : "Disconnected");
        clearInterval(refreshTimer);
        unlock.disabled = true;
        if (!shuttingDown) {
            openLogin("Connection lost. Reconnecting…");
            reconnectTimer = setTimeout(connect, 2000);
        }
    });
    socket.addEventListener("error", () => {
        view.setConnection("offline", "Connection error");
    });
    socket.addEventListener("message", event => {
        let message;
        try { message = JSON.parse(event.data); }
        catch { view.addLog("warning", "Unrecognized message from server."); return; }
        if (!message || typeof message.type !== "string") return;
        // Handle the authentication response before the normal authenticated-message gate.
        if (message.type === "password-response") {
            unlock.disabled = false;
            if (message.value === true) {
                authenticated = true;
                view.setAuthenticated(true);
                password.value = "";
                login.close();
                send("request-state");
                clearInterval(refreshTimer);
                // Recover a lost state snapshot; commands and connection changes also request updates.
                refreshTimer = setInterval(() => send("request-state"), 3000);
            } else {
                error.textContent = "Incorrect password or authentication unavailable.";
                password.select();
            }
            return;
        }
        if (!authenticated) return;
        // Dispatch authoritative server messages to the rendering layer.
        switch (message.type) {
            case "gamemodes": view.setModes(message.value); break;
            case "admin-state": view.renderSnapshot(message.value); break;
            case "selected-input": view.renderInput(message.value); break;
            case "pollUpdate": view.renderPoll(message.value); break;
            case "version": view.showVersion(message.value); break;
            case "update-check": void handleUpdateCheck(message.value); break;
            case "admin-log": view.addLog(message.value?.level, message.value?.message); break;
            case "admin-error": view.notice(String(message.value), true); break;
            default: break;
        }
    });
}

// Submit a SHA-256 digest rather than logging or sending the plaintext password.
$("password-form").addEventListener("submit", event => {
    event.preventDefault();
    if (unlock.disabled) return;
    // Matches the existing setup hashPassword() function; no password or hash is logged.
    const digest = sha256.create().update(new TextEncoder().encode(password.value)).hex();
    unlock.disabled = send("password-request", digest);
});
login.addEventListener("cancel", event => event.preventDefault());

// Request a mode change; the next state snapshot determines the displayed active mode.
$("mode-form").addEventListener("submit", event => {
    event.preventDefault();
    if (view.selectedMode.value === "") return;
    const mode = Number(view.selectedMode.value);
    if (Number.isInteger(mode) && view.modes.has(mode) && send("vote-state", mode)) {
        send("request-state");
        view.notice("Gamemode change requested.");
    }
});
// Validate the requested period against the server's positive millisecond range.
$("period-form").addEventListener("submit", event => {
    event.preventDefault();
    const period = Number(view.periodInput.value);
    if (!Number.isSafeInteger(period) || period < 1 || period > 86400000) {
        view.notice("Enter a positive whole number of milliseconds.", true);
        return;
    }
    if (send("set-voting-period", period)) {
        send("request-state");
        view.notice("Voting period change requested.");
    }
});
// Toggle between the server's Paused mode and the last available active selection.
$("pause-toggle").addEventListener("click", () => {
    const paused = view.snapshot?.modeName === "Paused";
    const pauseMode = [...view.modes].find(([, name]) => name === "Paused")?.[0];
    const mode = paused ? view.resumeMode() : pauseMode;
    if (mode === null || mode === undefined) return;
    if (send("vote-state", mode)) send("request-state");
});
// Only disable reconnects after a confirmed shutdown request has been submitted.
$("shutdown-server").addEventListener("click", () => {
    if (window.confirm("Shut down Silima and disconnect all students?") && send("shutdown")) {
        shuttingDown = true;
        clearInterval(refreshTimer);
        view.notice("Shutdown requested.");
    }
});

openLogin("Connecting to Silima…");
connect();
