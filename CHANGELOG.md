# Changelog

All notable changes to **Chorus** are recorded here.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
The project is pre-release and not yet versioned, so everything to date lives
under **Unreleased**; it will be split into a tagged `0.1.0` at the first release.

## [Unreleased](https://github.com/arihant-jain8/chorus) — 2026-12-28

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
- **Dark color palette** matching the UI mockup.
- **Architecture map** at `docs/architecture.html` — a self-contained, expandable
  page documenting every struct, its fields and methods, and the audio, control,
  and event flows.
- **Roadmap** at `docs/ROADMAP.md`.
- **Theory notes** at `docs/THEORY.md` — every concept the project uses (audio,
  ownership, threads, errors, actor pattern, Tauri IPC, networking, async, axum),
  explained from scratch with collapsible details and pointers into the code.
- **This changelog.**
- **NET-1: the phone is a remote control.**
  - An axum server (`desktop/src-tauri/src/server.rs`) starts from Tauri's `.setup` on
    `0.0.0.0:7878` and serves the frontend folder with `ServeDir`. A failed bind logs an
    error instead of crashing.
  - A `/ws` WebSocket route gives each connection its own task, which parses JSON such as
    `{"cmd":"set_sink_volume","index":0,"volume":0.3}` into an internally tagged
    `ClientCmd` enum and calls the same `Chorus` methods as the Tauri commands. Bad
    messages are logged and ignored.
  - The announcer thread sends each new `State` both to the webview (`emit`) and into a
    `tokio::sync::broadcast` channel. Every connection gets the current State as soon as
    it connects, then uses `tokio::select!` to wait for the phone's message *and* the next
    broadcast. A phone that falls behind skips old States (`Lagged`), which is fine
    because each one is a full snapshot.
  - `desktop/src/transport.js` exposes `send(cmd, args)` and `onState(fn)`: `invoke` /
    `listen` inside Tauri, a WebSocket to `ws://<location.host>/ws` in a browser, with a
    reconnect one second after a drop. The same page runs on desktop and phone.
- **OS volume polling.** Once a second the engine reads the default device's
  volume and mute; if either differs from State (compared in whole percents, so
  rounding never looks like a change), it updates State and announces it. Volume
  keys and the taskbar/Control Center now show up in Chorus within about 1 s.
- **Smooth repaint in the desktop UI.** Sink cards are rebuilt only when the list
  of devices changes; otherwise sliders, percentages and mute buttons are updated
  in place. A slider being dragged is never overwritten, and mute buttons send
  `!current.muted` from the latest engine State instead of flipping a local
  variable, so a rejected change no longer looks applied.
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
  same pipe survives router rebuilds.
- **`Sink::is_hardware()`**, a default trait method. The startup "set the OS volume to
  100%" step skips sinks that return `false`: device names match partially, so "Phone"
  could have matched "Headphones".
- **First automated test** (`network::tests::volume_is_applied`), and a `network_wav`
  example that records 5 seconds of system audio through a `NetworkSink` to a `.wav`.
- **NET-3: the phone is a speaker.** A "Tap to listen" button on the phone page plays
  Chorus audio through the phone, with the "Phone" slider and mute controlling it.
  - `AudioChunk::to_bytes()` packs a chunk as little-endian bytes: sample rate (u32),
    channels (u32), then f32 samples. Covered by a unit test.
  - A forwarder thread sends each packed chunk into a second `broadcast` channel, and a
    new `/audio` WebSocket route streams it as binary messages to each listening phone.
  - `desktop/src/player.js` schedules chunks end to end with Web Audio, starting 100 ms
    late to absorb Wi-Fi jitter and dropping chunks once more than 300 ms are queued.
  - A "Boost: 1x / 2x / 4x / 8x" button raises quiet music on the phone, with a limiter
    so loud parts don't crackle. The choice is remembered.
  - The buttons are hidden in the desktop window and on `localhost`, where Chorus would
    capture its own playback and echo.

- **NET-4, Uncompressed mode** (first called Lossless). The phone now always gets exact 20 ms chunks at 48 kHz,
  whatever the default device runs at. `Framer` cuts uneven chunks, `To48k` resamples them
  (`rubato`), and `Converter` joins the two inside `NetworkSink`'s pump thread. With a
  384 kHz device that cut the traffic from about 25 to 3.08 Mbit/s per phone. Tested by
  switching the device's format several times during playback.
- **NET-4, Low delay mode (2027-01-01).** The phone can now listen over WebRTC with Opus
  at 256 kbit/s: about 0.26 Mbit/s instead of 3, and a lost packet is skipped rather than
  waited for.
  - The pump thread adds an Opus packet (`Encoder`, `opus-rs`) to every chunk, and a second
    broadcast channel carries the packets to the calls.
  - `rtc.rs` answers the page's offer, which arrives over `/ws`, and keeps the call alive
    (`str0m`). `rtc.js` is the page's side of the call.
  - A **Mode** button on the phone switches between Uncompressed and Low delay, also while
    playing. The choice is remembered, and Boost works in both.
  - A small readout shows how much sound the browser holds back and the phone's own delay.
- **`bun run dev` from the repo root** starts the app.
- **Diagrams in the theory notes** (`docs/images/`): eight pictures covering sound waves,
  sampling, aliasing, stereo, resampling and Opus, plus a new NET-4 section.

### Changed
- **The phone's pump thread wakes every 5 ms instead of 20 (2027-01-01).** Pieces now
  leave evenly: jitter fell from 16 to 3 ms on the PC, and a Pixel 6a's browser holds
  back 30 ms of sound instead of 62.
- **Documentation refresh (2026-12-28).** The architecture map now covers the web
  server, the phone page, the `Sink` trait and `NetworkSink`; README explains phone
  use; outdated sections in FEATURES, ROADMAP and THEORY were rewritten.
- **NET-2 step 1: `Sink` trait.** `Router` now holds `Vec<Box<dyn Sink>>` instead of
  `Vec<OutputSink>`, so sound card sinks and `NetworkSink` share one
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
- Changing the default device's format (e.g. 48 to 384 kHz) while Chorus ran left every
  output silent until a restart: the capture stream died, but the router was only rebuilt
  when the default device's *name* changed. `CaptureSource` now carries a `dead` flag,
  raised by its error callback for every error except `Xrun`, `RealtimeDenied` and
  `DeviceChanged` (the stream survives those), and the 1 s tick rebuilds when it is set.
  Tested on real hardware by switching the format during playback.
- The source volume stored in `State` is now clamped to 0.0-1.0, like the sinks'.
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
  an event too.
- Removed the unused `tauri::Manager` import (compiler warning).
- Unplugging a mirrored device left a dead card in the UI whose controls did
  nothing. Each `OutputSink` now carries a `dead` flag that its error callback
  raises on `DeviceNotAvailable`; the audio thread's 1 s tick removes flagged
  sinks from the `Router` and `State` (by position, so both lists stay aligned)
  and sends an event so the UI repaints. Other sinks keep playing.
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
- NET-4: WebRTC + Opus for the phone (lower delay, less Wi-Fi traffic).
- A pairing code for phones, and the phone page in release builds.
- Start/Stop control and a device picker.
- Tray icon with a pop-up panel.

[Unreleased]: https://github.com/arihant-jain8/chorus
