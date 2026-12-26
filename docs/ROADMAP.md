# Chorus Roadmap

Where the project is and where it's going. Shipped work is tracked in
`../CHANGELOG.md`; this file is the forward-looking plan with design notes. For a
quick checklist of every feature and its status, open `FEATURES.md`. The concepts
behind it all are explained in `THEORY.md`.

_Last updated: 2026-12-12_

**Reference app:** Elgato Sound Capture (discontinued, Windows-only). Its Advanced
tab ("send all PC audio to several outputs") is what Chorus already does, except
that the **user picks** the outputs from a list; nothing is mirrored automatically.
Its task tabs (Team Chat, Music, PC Gaming) are preset routings, which map to
per-app routing (Track C). It also had level meters, and checkboxes to make itself
the default playback/recording device, because it *is* a virtual device (see
Track V).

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

Chosen by the user on 2026-12-12. The checklist with status for every item is
`FEATURES.md`.

1. **NET** (phone over LAN), starting with NET-1 (phone as a remote). NET-2
   introduces the sink abstraction that Track C also needs.
2. **Track C** (per-app routing).
3. **Track A** (app & UI), starting with the setup screen.
4. Then Track B (audio quality), settings, Track V, Track D. Pull an item forward
   when a feature above needs it (e.g. NET-5 needs RES-2; PAR-3 is easier after
   RES-1). Track V step 0 is a no-code experiment that can happen any time.

## Robustness

- **Orphaned producers.** After a sink is removed, the capture callback still pushes
  into its ring buffer (nobody reads it; it fills and drops samples). Harmless until
  the next full rebuild; removing it properly is part of the live-add work.
- **Identify sinks by name/ID, not position.** Removing a sink shifts later
  positions; a click in the instant before the repaint could hit the wrong sink.
- **Live add/remove of a single sink (later).** The setup screen applies changes by
  rebuilding the router, which briefly interrupts every mirrored device. To avoid
  that, build only the new `OutputSink` and hand its producer to the running capture
  callback through a lock-free channel (the "sealed closure" problem).
- **macOS source volume doesn't work.** `volumecontrol` (macOS backend) only reads and
  writes `kAudioDevicePropertyVolumeScalar` on the *main* element. Many devices
  (Bluetooth headsets like TOBIII, some built-in speakers) only have per-channel
  volume, so `get_vol`/`set_vol` fail with `'who?'` (unknown property). macOS itself
  uses the *virtual main volume* (`kAudioHardwareServiceDeviceProperty_VirtualMainVolume`).
  Fix: call that property directly through `coreaudio-sys` (already in the tree via
  cpal), or fall back to per-channel elements. Also affects OS-volume polling on Mac.
  Also: detect "no software volume" at build time, put a flag in State, and grey out
  the source slider (some HDMI/USB devices have none at all). **Decided 2026-12-25:**
  do this as a mini-project (FFI + `unsafe`) right after NET-1 step 3. **Postponed
  2026-12-26:** NET-1 step 4 went first; this is still open.
- **macOS capture permission.** Loopback needs "System Audio Recording Only"
  permission; without it the tap silently delivers zeros. For a bundled app, add
  `NSAudioCaptureUsageDescription` to the Tauri `Info.plist`. Consider a startup
  self-check that warns in the UI when the captured signal stays exactly zero.
- **Tick starvation.** The engine loop runs its once-a-second checks (dead-sink sweep,
  default-device check) only when `recv_timeout` times out, so a steady stream of
  commands (a slider drag, a chatty phone) postpones them indefinitely. Fix: track the
  last tick with `Instant` and run the checks whenever ≥ 1 s has passed, after any
  message. **Done 2026-12-26** (NET-1 step 3).
- **Outside changes: poll now, notifications later.** Chorus reads the OS volume and
  mute only in `build()`, so volume keys and Control Center changes go unnoticed. v1:
  re-read them in the tick and send an `Event` only if they differ from State (compare
  as whole percents, since the OS stores 0–100). Later: subscribe to OS notifications
  (Core Audio property listeners on macOS; `IAudioEndpointVolumeCallback` and
  `IMMNotificationClient` on Windows) and forward them into the engine's channel, for
  instant updates of volume, default device, and the device list. Rule of thumb:
  changes Chorus makes itself are announced immediately as events; the tick is only a
  detector for changes made elsewhere.
- **Volume ramping.** Gain jumps to the new value in one callback, which can click
  ("zipper noise"). Step the gain toward the target over a few samples.

## Track A — Tauri app

- **Smooth the UI repaint.** `renderState` wipes and rebuilds every card
  (`sinksEl.innerHTML = ""`), so an event causes a visible flash and resets a slider
  mid-drag. Update cards in place: diff the new `State` against what's drawn.
- **Setup screen (next feature).** Decided 2026-12-12: the user chooses which devices
  to mirror, Elgato-style; newly plugged devices are *offered*, never auto-mirrored.
  - **Case 1 — launch:** Chorus opens on a list of output devices (the default is
    shown as the source, not selectable). Tick devices → **Start** → routing begins
    and the control view opens. Nothing is built before Start.
  - **Case 2 — while running:** a button returns to the list, with the current sinks
    already ticked. Change the ticks → **Start/Apply** → the router is rebuilt with the
    new set → back to the control view.
  - **New-device detection:** the 1 s tick compares the full device list with
    `State.devices`; on change it updates the list and sends `DevicesChanged`, so the
    setup screen shows new devices live (unticked).
  - **Engine pieces:** `launch()` no longer builds immediately; the thread holds a
    `selected` set of device names; `Command::Start { sinks }` (and later
    `Command::Stop`) replace "mirror everything except the default"; `build()` takes
    the selected set; `State.running` drives which screen the UI shows.
  - **Keep volumes across rebuilds:** remember each device's volume and mute by name,
    and restore them in `build()`. Today every rebuild resets sinks to 0.5, unmuted.
  - **Recommended default:** in case 2, audio keeps playing on the current sinks
    while you're on the setup screen; only Start/Apply rebuilds.
  - **Later (Settings):** remember the last selection, so case 1 is one click.
  - **Stop:** drops the `Router` (killing all streams) and restores the original OS
    volume.
  - The old egui GUI had this setup/running two-screen flow; this brings it to Tauri.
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

## Track V — Chorus as a virtual device

Today Chorus *listens in* on the real default device, so that device plays the
original while every mirror gets a converted, slightly delayed copy. Elgato instead
*is* the default device (a virtual one) and plays to every selected output, so all
outputs are equal. Doing that splits Chorus in two: a small **driver** that is just
a cable (what apps play into its output side comes out of its input side), and the
existing **app**, which reads that input like a microphone instead of using loopback.
Routing, sinks, events, and UI are unchanged; only the capture side changes.

- **Step 0 — experiment, no code:** set an existing cable (BlackHole on macOS,
  VB-Cable on Windows) as the default output and let Chorus mirror to every real
  device. Same architecture as a custom driver. Capture quality is capped by the
  cable's format.
- **Step 1 — macOS driver:** an Audio Server plug-in, loaded by `coreaudiod` in user
  space (a bug crashes the audio service, not the machine). C function-table API,
  implementable from Rust via FFI. References: Apple's sample drivers; BlackHole
  (GPL — read it, don't copy it unless Chorus is GPL). Installing needs admin;
  distributing needs a Developer ID + notarization.
- **Step 2 — Windows driver (if ever):** a kernel-mode audio driver (reference:
  Microsoft's SYSVAD sample). Bugs crash the whole machine; develop in a VM with a
  kernel debugger. Personal use works in test-signing mode; distribution needs
  Microsoft signing with a paid EV certificate. Rust support (`windows-drivers-rs`)
  is early-stage. Many apps skip this and ask users to install VB-Cable.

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

- **NET-1 ✅ (2026-12-26):** phone as a remote: serve the web UI plus a WebSocket
  command/event channel over the LAN (reuses the existing bridge).
  Follow-ups: a pairing code or token (no auth today), a QR code in the desktop
  window (the visitable URL is printed since 2026-12-26), serve embedded
  frontend files in release builds, and a phone-friendly layout.
- **NET-2:** ✅ done (2026-12-27) `NetworkSink` — a sink backed by a network pipe.
- **NET-3:** transport: WebSocket carrying PCM or Opus to a browser player.
- **Gotchas:** Wi-Fi jitter on top of clock drift, browser autoplay rules, iOS
  Safari stopping audio when the screen locks, bandwidth (raw PCM vs Opus).

## Track D — Wishlist

DSP chain (stereo split, EQ, bass, compressor, limiter, reverb, karaoke), automation
of presets/zones, REST API, Android, party mode, A/B comparison, themes.
