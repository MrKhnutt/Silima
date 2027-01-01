/**
 * @file Shared student connection, protocol handling, and view lifecycle.
 * A single WebSocket remains open while individual views are mounted and unmounted.
 */

const wsProtocol = window.location.protocol === "https:" ? "wss:" : "ws:";
const wsAddress = `${wsProtocol}//${window.location.host}/ws`;
const ws = new WebSocket(wsAddress);

// Zero means the server has not assigned a connection ID.
let userID = 0;

const statusLight   = document.getElementById("status-light");
const statusText    = document.getElementById("status-text");
const serverAddress = document.getElementById("server-address");
const clientShell   = document.getElementById("client-shell");
const clientView    = document.getElementById("client-view");

let activeView = null;
let viewRequest = 0;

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

ws.addEventListener("message", (event) => {
    let data;
    try {
        data = JSON.parse(event.data);
    } catch (error) {
        console.error("Invalid server message:", event.data);
        return;
    }

    if (data.msg) { console.log(data.msg); }
    switch (data.type) {
        case "userID":
            if (userID === 0) {
                userID = Number(data.value);
                console.log("User ID", userID, "Recieved from Server");
            }
            break;

        case "version":
            versionUpdate(data.value, CLIENT_HASH_PROMISE);
            break;

        default:
            if (!activeView?.handlers?.handleMessage?.(data)) {
                console.log("JSON not recognized:", data);
            }
    }
});

/**
 * Send a message on the existing connection. The owning view is checked again after
 * serialization so a message still waiting for the asset hash cannot outlive that view.
 */
async function sendMessage(type, value, msg, owner) {
    if (userID === 0 || activeView !== owner) { return; }
    if (ws.readyState !== WebSocket.OPEN) {
        console.warn(`Cannot send ${type}: WebSocket is not connected`);
        return;
    }

    try {
        const packet = await createClientJsonStr(type, value, msg);
        if (activeView === owner && ws.readyState === WebSocket.OPEN) {
            ws.send(packet);
        }
    } catch (error) {
        console.error(`Unable to send ${type}:`, error);
    }
}

/**
 * Load a view's stylesheet without applying it to the current view.
 */
function loadViewStyles(href) {
    return new Promise((resolve, reject) => {
        const stylesheet = document.createElement("link");
        stylesheet.rel = "stylesheet";
        stylesheet.href = href;
        stylesheet.media = "not all";
        stylesheet.onload = () => resolve(stylesheet);
        stylesheet.onerror = () => {
            stylesheet.remove();
            reject(new Error(`Unable to load stylesheet: ${href}`));
        };
        document.head.appendChild(stylesheet);
    });
}

/**
 * Mount the selected view from views/<name>/<name>.{html,css,js}.
 * View modules export mount(root, sendMessage) and may return unmount and handleMessage
 * callbacks. Only the most recent load request can replace the active view.
 */
async function loadView(name) {
    const request = ++viewRequest;
    const base = `/views/${name}/${name}`;
    const [response, viewModule] = await Promise.all([
        fetch(`${base}.html`),
        import(`${base}.js`),
    ]);

    if (!response.ok) {
        throw new Error(`View request failed: ${response.status}`);
    }
    const markup = await response.text();
    if (typeof viewModule.mount !== "function") {
        throw new Error(`View ${name} does not export mount()`);
    }
    if (request !== viewRequest) { return; }

    const stylesheet = await loadViewStyles(`${base}.css`);
    if (request !== viewRequest) {
        stylesheet.remove();
        return;
    }

    const previous = activeView;
    activeView = null;
    previous?.handlers?.unmount?.();
    previous?.stylesheet.remove();

    clientShell.dataset.view = name;
    clientView.innerHTML = markup;
    stylesheet.media = "all";

    const nextView = { stylesheet, handlers: null };
    activeView = nextView;
    try {
        nextView.handlers = viewModule.mount(clientView, (type, value, msg) =>
            sendMessage(type, value, msg, nextView));
    } catch (error) {
        activeView = null;
        stylesheet.remove();
        clientView.innerHTML = "";
        delete clientShell.dataset.view;
        throw error;
    }
}

// The controller is the default view until the server supports view selection.
loadView("controller").catch(error => console.error("Unable to load student view:", error));
