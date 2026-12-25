const tauri = window.__TAURI__;

let send;
let onState;

if (tauri) {
    /// ------------- desktop: Tauri IPC --------------
    send = (cmd, args) => tauri.core.invoke(cmd, args);

    onState = (fn) => {
        tauri.core.invoke("get_state").then(fn); // first paint
        tauri.event.listen("state-changed", (event) => fn(event.payload)); // event updates
    };
} else {
    // -------------- phone: WebSocket ----------------
    let ws = null;
    let stateHandler = () => {};

    function connect() {
        ws = new WebSocket(`ws://${location.host}/ws`);

        ws.onmessage = (e) => {
            const msg = JSON.parse(e.data);
            if (msg.event == "state-changed") stateHandler(msg.payload);
        }

        // Phone locked, WiFi blip, Chorus restarted... try again in a second
        // The server sends a fresh State on connect, so the page catches up.
        ws.onclose = () => setTimeout(connect, 1000);
    }

    // Throttle: at most one message per 50ms for each control (e.g. "set_sink_volume: 0"),
    // and always send the latest value at the end so the final position is never lost.
    const THROTTLE_MS = 50;
    const lastSent = {}; // key -> time of last send
    const pending = {}; // key -> timer for the trailing send

    function sendNow (cmd, args) {
        if (ws && ws.readyState === WebSocket.OPEN) {
            ws.send(JSON.stringify({ cmd, ...args }));
        }
    }

    send = (cmd, args) => {
        const key = cmd + ":" + (args.index ?? "");
        const wait = THROTTLE_MS - (Date.now() - (lastSent[key] || 0));

        clearTimeout(pending[key]);
        if (wait <= 0) {
            lastSent[key] = Date.now();
            sendNow(cmd, args);
        } else {
            pending[key] = setTimeout(() => {
                lastSent[key] = Date.now();
                sendNow(cmd, args);
            }, wait);
        }
    };

    onState = (fn) => {
        stateHandler = fn;
        connect();
    };
}

export { send, onState };