# Changelog

All notable changes to **Chorus** are recorded here.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
The project is pre-release and not yet versioned, so everything to date lives
under **Unreleased**; it will be split into a tagged `0.1.0` at the first release.

## [Unreleased](https://github.com/arihant-jain8/chorus) — 2026-12-27

### Added
- **Multi-output audio engine.** WASAPI loopback capture (`CaptureSource`) of the
  default output device, fanned out into one ring buffer per sink and played on
  every other device (`OutputSink`), conducted by `Router`.
- **Actor / headless core (`Chorus`).** A dedicated audio thread owns the `!Send`
  `Router`; the UI holds a `Send + Sync + Clone` handle built from an mpsc `Command`
  channel plus an `Arc<Mutex<State>>` snapshot.
- **Tauri v2 desktop app.** `get_state` command plus `set_sink_volume`, `set_sink_mute`,
  `set_source_volume`, `set_source_mute`; Control view rendering the source card
  and one card per sink.
- **Per-sink software volume and mute**, applied in the output callback via
  `Arc<AtomicU32>` (f32 bits) and `Arc<AtomicBool>` — lock-free, instant.
- **Source volume and mute** on the default device through the OS endpoint
  (`volumecontrol`).
- **Source-follower.** The audio thread re-taps automatically when the Windows
  default output device changes.
- **Events rung (push UI updates).** The audio thread announces changes over a
  second `Event` channel; a Tauri `.setup` bridge thread `emit`s `state-changed`
  to the webview, which `listen`s and repaints. Replaces the old 1.5 s polling.
  `launch()` now returns `(Self, Receiver<Event>)`.
- **Dark color palette** matching the UI mockup.
- **Architecture map** at `docs/architecture.html` — a self-contained, expandable
  page documenting every struct, its fields and methods, and the audio, control,
  and event flows.
- **Roadmap** at `docs/ROADMAP.md`.
- **Theory notes** at `docs/THEORY.md` — every concept the project uses (audio,
  ownership, threads, errors, actor pattern, Tauri IPC, networking, async, axum),
  explained from scratch with collapsible details and pointers into the code.
- **This changelog.**

- **NET-1 step 1: web server for phones.** An axum server (`desktop/src-tauri/src/server.rs`)
  starts from Tauri's `.setup` on `0.0.0.0:7878` and serves the frontend folder with
  `ServeDir`, so a phone on the same Wi-Fi can open `http://<pc-ip>:7878` and load the
  page. A failed bind logs an error instead of crashing. Controls don't work in the
  browser yet (no `window.__TAURI__`); that's NET-1 steps 2–4.
- **NET-1 step 2: WebSocket commands.** A `/ws` route upgrades to a WebSocket; each
  connection gets its own task that parses JSON messages (e.g.
  `{"cmd":"set_sink_volume","index":0,"volume":0.3}`) into an internally tagged
  `ClientCmd` enum and calls the same `Chorus` methods as the Tauri commands. The
  server gets its own `Chorus` clone via axum's `.with_state`. Bad messages are logged
  and ignored. The desktop sliders don't follow phone changes yet (step 3).
- **NET-1 step 3: live State to the window and every phone.** The announcer thread
  now sends each new `State` both to the webview (`emit`) and into a
  `tokio::sync::broadcast` channel. Every WebSocket connection `subscribe()`s, gets
  the current State as soon as it connects, and then uses `tokio::select!` to
  wait for the phone's message *and* the next broadcast at the same time. Messages
  look like `{"event":"state-changed","payload":{...}}`. A phone that falls behind
  skips old States (`Lagged`), which is fine because each one is a full snapshot.
- **OS volume polling.** Once a second the engine reads the default device's
  volume and mute; if either differs from State (compared in whole percents, so
  rounding never looks like a change), it updates State and announces it. Volume
  keys and the taskbar/Control Center now show up in Chorus within about 1 s.
- **Smooth repaint in the desktop UI.** Sink cards are rebuilt only when the list
  of devices changes; otherwise sliders, percentages and mute buttons are updated
  in place. A slider being dragged is never overwritten, and mute buttons send
  `!current.muted` from the latest engine State instead of flipping a local
  variable, so a rejected change no longer looks applied.
- **NET-1 step 4: the page works in a phone browser.** New `desktop/src/transport.js`
  exposes `send(cmd, args)` and `onState(fn)`. Inside Tauri they use `invoke` /
  `listen`; in a plain browser they use a WebSocket to `ws://<location.host>/ws`
  (no hardcoded IP), reconnect a second after the connection drops, and rely on the
  server's on-connect State for the first paint. `main.js` only calls `send` and
  `onState`, so the same page runs on desktop and phone. **NET-1 is complete.**
- **No rubber-banding while dragging over Wi-Fi.** Phone sends are throttled to one
  message per 50 ms per control, with a trailing send so the final position always
  arrives. Sliders ignore engine updates for 500 ms after the last touch, so late
  echoes of older values can't drag them back.
- **Visitable URLs at startup.** The server log now prints `http://localhost:7878`
  for this PC and `http://<LAN IP>:7878` for phones (detected with the
  `local-ip-address` crate; falls back to an `ipconfig` hint). The port is one
  `PORT` constant instead of two literals.
- **NET-2: `NetworkSink`, a sink with no sound card.** `crates/chorus/src/network.rs`.
  A pump thread empties the sink's ring buffer about every 20 ms, applies volume and
  mute, and `try_send`s an `AudioChunk` (samples plus their sample rate and channel
  count) into a bounded channel of 8 chunks (about 160 ms). A full channel drops the
  chunk; a closed one marks the sink dead. `Drop` stops and joins the thread.
- **"Phone" output in the app.** `Router::new` takes an optional audio sender and adds
  the sink as "Phone", with its own volume and mute. `Chorus::launch()` creates the
  channel once and now returns `(Self, Receiver<Event>, Receiver<AudioChunk>)`, so the
  same pipe survives router rebuilds. Until NET-3, the desktop app only prints the peak
  level about once a second.
- **`Sink::is_hardware()`**, a default trait method. The startup "set the OS volume to
  100%" step skips sinks that return `false`: device names match partially, so "Phone"
  could have matched "Headphones".
- **First automated test** (`network::tests::volume_is_applied`), and a `network_wav`
  example that records 5 seconds of system audio through a `NetworkSink` to a `.wav`.

### Changed
- **NET-2 step 1: `Sink` trait.** `Router` now holds `Vec<Box<dyn Sink>>` instead of
  `Vec<OutputSink>`, so sound card sinks and the coming `NetworkSink` can share one
  list. `Sink` (`crates/chorus/src/sink.rs`) covers name, volume, mute and `is_dead`;
  `OutputSink` implements it and its `device_name` field is private (use `name()`).
  No behavior change.
- `Event::DevicesChanged` → `Event::StateChanged`. Every successful command (sink
  and source volume/mute) now announces it, not just device changes.
- The engine's maintenance tick (disconnect sweep, default-device check, OS volume
  poll) now runs on an `Instant` timer checked after every loop turn, instead of
  only when `recv_timeout` times out, so a stream of slider commands can no longer
  starve it.
- Events are sent only after the `State` lock is released (lock scoped in its own
  block), so no thread ever waits on a lock while another is announcing.
- Renamed `Router::set_volume` → `Router::set_sink_volume` (and updated callers).
- Renamed the Tauri command `set_volume` → `set_sink_volume` (command, handler
  list, and JS `invoke`), `Chorus::state()` → `Chorus::get_state()`, and the
  command parameter `state` → `chorus` to avoid clashing with the `State` type.
- `serde` dependency now enables the `derive` feature explicitly, so the `chorus`
  crate builds standalone (previously relied on workspace feature unification).

### Removed
- The legacy egui frontend (`crates/chorus-egui`) and `legacy/gui.rs`; the Tauri
  app is now the only frontend.

### Fixed
- Sink volume had no upper limit, so a WebSocket message with `volume: 50` would
  have amplified the audio 50 times. `Router::set_sink_volume` and the value stored
  in `State` are now clamped to 0.0-1.0.
- The phone's 50 ms send throttle never took effect: missing parentheses in
  `transport.js` made the wait time always negative, so every message was sent
  immediately.
- Section labels ignored their muted color (`columns:` instead of `color:` in
  `styles.css`).
- A sink device that failed to open crashed the app (or silently killed the audio
  thread in debug builds). `OutputSink::new` and `CaptureSource::new` used
  `.expect()` on stream construction; they now propagate the error with `?`, so
  `Router::new` skips the failing sink and keeps the rest.
- A failed router build (no default device, device enumeration error, or source
  stream failure) panicked the audio thread, which was most likely during a
  re-tap while devices were changing. `build()` now returns
  `Result<_, Box<dyn Error>>`, the audio thread holds an `Option<Router>`, and the
  1 s tick rebuilds when the router is missing or the default changed. On
  failure it keeps the current router and retries on the next tick.
- UI could start empty: if the webview's first `get_state` ran before the initial
  `build()` finished, it got the default (empty) `State`, and nothing repainted it
  because only rebuilds sent an event. The initial build now sends
  `Event::DevicesChanged` too.
- Removed the unused `tauri::Manager` import (compiler warning).
- Unplugging a mirrored device left a dead card in the UI whose controls did
  nothing. Each `OutputSink` now carries a `dead` flag that its error callback
  raises on `DeviceNotAvailable`; the audio thread's 1 s tick removes flagged
  sinks from the `Router` and `State` (by position, so both lists stay aligned)
  and sends `DevicesChanged` so the UI repaints. Other sinks keep playing.
  Tested with real hardware for both a sink disconnect and a default-device change.
- Tauri window not appearing — the engine loop ran inline in `launch()` so it
  never returned; moved `build()` + loop into a spawned thread.
- Several `main.js` render bugs in the sink loop (event-handler casing, element
  variable names, missing `appendChild` calls).
- Command registration / name mismatches between the frontend `invoke` names and
  the registered `#[tauri::command]` functions.

### Planned
See `docs/ROADMAP.md` for the full list. Next up:
- Device-list change detection (new devices; disconnects are done).
- Smooth the UI repaint (update cards in place instead of a full rebuild).
- Start/Stop control and a device picker.
- Tray icon with a pop-up panel.

[Unreleased]: https://github.com/arihant-jain8/chorus
