# Chorus Roadmap

Where the project is and where it's going. Shipped work is tracked in
`../CHANGELOG.md`; this file is the forward-looking plan.

_Last updated: 2026-12-12_

**Reference app:** Elgato Sound Capture. Its core ("send all PC audio to several
outputs") is what Chorus already does; its per-source tabs map to per-app routing
(Track C).

## Done

- **Engine:** system-audio loopback capture, fanned out through one ring buffer per
  sink into every other output device, conducted by `Router`.
- **Actor core (`Chorus`):** a dedicated audio thread owns the `!Send` `Router`; the
  UI holds a `Send + Sync + Clone` handle (command channel + shared `State`).
- **Tauri v2 control view:** source and per-sink **volume** and **mute**.
- **Source-follower:** re-taps automatically when the default output device changes.
- **Events:** Rust→JS `emit`/`listen` pushes state changes; no UI polling.
- **Error recovery:** a sink that fails to open is skipped instead of crashing the
  app; a failed router build is logged and retried every second.
- **Startup race:** the initial build announces itself, so the UI can't stay empty.
- **Disconnect detection:** an unplugged sink raises a `dead` flag from its error
  callback; the 1 s tick removes it from `Router` and `State` and the UI repaints.
  The other sinks keep playing.

## Recommended order

1. Robustness: device-list change detection (disconnects are done).
2. Track A polish: smooth repaint, then Start/Stop + device picker.
3. Track A: tray icon + pop-up panel.
4. Track B: RES-1 and RES-2 (fixes an audible quality problem; the per-app mixer
   needs it anyway).
5. Track C (per-app routing), then NET.

## Robustness

- **Orphaned producers.** After a sink is removed, the capture callback still pushes
  into its ring buffer (nobody reads it; it fills and drops samples). Harmless until
  the next full rebuild; removing it properly is part of the live-add work.
- **Identify sinks by name/ID, not position.** Removing a sink shifts later
  positions; a click in the instant before the repaint could hit the wrong sink.
- **Device-list change detection.** The 1 s tick only watches the *default* device,
  so a speaker plugged in or unplugged without changing the default goes unnoticed.
  Step 1: compare the full device-name list each tick and rebuild on change (reuses
  `build()`, retry, and the event). Step 2: add/remove a single sink without a full
  rebuild.
- **Open decision: fixed sinks vs live add.** The August 2026 plan froze the sink
  list at Start (it only shrinks on disconnect). Live *adding* reverses that. Pick
  one before building step 2 above.
- **Volume ramping.** Gain jumps to the new value in one callback, which can click
  ("zipper noise"). Step the gain toward the target over a few samples.

## Track A — Tauri app

- **Smooth the UI repaint.** `renderState` wipes and rebuilds every card
  (`sinksEl.innerHTML = ""`), so an event causes a visible flash and resets a slider
  mid-drag. Update cards in place: diff the new `State` against what's drawn.
- **Start / Stop.** `Command::Stop` drops the `Router` (killing all streams),
  `Command::Start` rebuilds it; wire `State.running` to the UI. On stop, restore the
  original OS volume.
- **Device picker.** Choose which outputs to mirror instead of "all non-default".
  `State.devices` already exists; add UI selection + a `Command` to rebuild with the
  chosen sink set.
- **TAURI-3: tray icon + pop-up panel.** Borderless window positioned near the tray,
  shown on click, hidden on blur; launch at login; global hotkeys.
- **TAURI-4: VU meters.** Compute RMS in each callback, push levels to the UI as
  throttled, batched events.
- **Learning goal:** move the frontend to React once the vanilla-JS version is
  complete.

## Settings

- **Config persistence.** Save the setup to TOML (serde); on restart, re-match
  devices by a stable identity rather than the display name.
- **Presets / profiles.** Named setups you can switch between.

## Track B — Audio quality (RES)

Today every mirrored sink runs at the *default device's* format, converted by Windows
shared mode, and each device's clock drifts against the source. That's why a second
earphone can sound worse than the first.

- **RES-1:** build each sink at its own native format and resample into it with
  `rubato`.
- **RES-2:** drift correction. Nudge each sink's resample ratio to hold its ring
  buffer about half full, so it never starves or overflows.
- **RES-3:** choose the capture point (capture quality is capped by the default
  device's format today).
- **Bluetooth delay compensation:** Bluetooth outputs lag wired ones by about
  100–200 ms; delay the wired sinks to line them up.

## Track C — Per-app routing (PAR)

Route one app to one device and another app elsewhere (e.g. Spotify → DAC, Discord →
Bluetooth). cpal can't capture a single app on Windows, so this needs raw WASAPI
process loopback. (On macOS, Core Audio process taps can target specific processes;
cpal uses them internally, so a Mac prototype may be easier.)

- **PAR-0:** proof of concept — capture one hardcoded process, play or save it.
- **PAR-1:** `AudioSource` trait; move system loopback behind it; add a
  process-loopback source.
- **PAR-2:** discover apps currently making sound (name, PID, icon); poll ~1/s first.
- **PAR-3:** mixer — sum sources per output, soft-clip; common 48 kHz stereo f32.
- **PAR-4:** routing matrix replaces the flat sink list:
  `routes[source][sink] = { enabled, volume, mute }`.
- **PAR-5:** lifecycle — when an app closes, mark its route dormant and re-attach
  when it returns; match by executable name, not PID (Windows reuses PIDs).
- **PAR-6:** Tauri matrix UI (apps × devices grid, live app list via events).
- **PAR-7:** persist routes to TOML.
- **Design note:** routing both "System" and "Spotify" plays Spotify twice (it's in
  the system mix). Fix later with process-loopback *exclude* mode.

**Target use case:** play music into a game or voice chat while still hearing it.
Voice apps read from a microphone, so route the music app to a virtual cable
(VB-Cable) and set the cable as the voice app's mic. Mixing in your own voice needs
per-app capture plus the PAR-3 mixer.

## NET — Phone over LAN

- **NET-1:** phone as a remote: serve the web UI plus a WebSocket command/event
  channel over the LAN (reuses the existing bridge).
- **NET-2:** `NetworkSink` — a sink backed by a network pipe.
- **NET-3:** transport: WebSocket carrying PCM or Opus to a browser player.
- **Gotchas:** Wi-Fi jitter on top of clock drift, browser autoplay rules, iOS
  Safari stopping audio when the screen locks, bandwidth (raw PCM vs Opus).

## Track D — Wishlist

DSP chain (stereo split, EQ, bass, compressor, limiter, reverb, karaoke), automation
of presets/zones, REST API, Android, party mode, A/B comparison, themes.
