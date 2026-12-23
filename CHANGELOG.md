# Changelog

All notable changes to **Chorus** are recorded here.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
The project is pre-release and not yet versioned, so everything to date lives
under **Unreleased**; it will be split into a tagged `0.1.0` at the first release.

## [Unreleased](https://github.com/arihant-jain8/chorus) — 2026-12-24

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

### Changed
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
