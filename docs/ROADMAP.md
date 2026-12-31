# Chorus Roadmap

Where the project is and where it's going. Shipped work is tracked in
`../CHANGELOG.md`; this file is the forward-looking plan with design notes. For a
quick checklist of every feature and its status, open `FEATURES.md`. The concepts
behind it all are explained in `THEORY.md`.

_Last updated: 2026-12-28_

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
- **Capture recovery:** a capture stream that dies (e.g. the default device's format was
  changed) raises the same kind of flag, and the tick rebuilds the router.
- **Maintenance tick on an `Instant` timer:** the once-a-second checks run even while a
  stream of commands (a slider drag, a chatty phone) keeps the engine busy.
- **OS volume polling:** the tick re-reads the default device's volume and mute, so
  volume keys show up in Chorus within about a second.
- **Smooth repaint:** cards update in place, and a slider the user just touched ignores
  engine updates for 500 ms.
- **`Sink` trait:** `Router` holds `Vec<Box<dyn Sink>>`, so sound card and network sinks
  share one list.
- **NET-1 to NET-3:** the phone is a remote control and a speaker (see NET below).

## Recommended order

Chosen by the user on 2026-12-12. The checklist with status for every item is
`FEATURES.md`.

1. **NET** (phone over LAN). NET-1, NET-2 and NET-3 are done; **NET-4 is next**. The
   `Sink` trait from NET-2 is the pattern for Track C's `AudioSource` trait.
2. **Ship v0.1.0** (chosen 2026-12-28, right after NET-4): embed the phone page, show the
   address in the window, pairing code, name/icon/license, test the installer on a clean
   PC, publish on GitHub Releases (unsigned Windows build first).
3. **Track C** (per-app routing).
4. **Track A** (app & UI), starting with the setup screen.
5. Then Track B (audio quality), settings, Track V, Track D. Pull an item forward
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
  the source slider (some HDMI/USB devices have none at all). This is a
  mini-project (FFI + `unsafe`), postponed on 2026-12-26 in favor of NET and still open.
- **macOS capture permission.** Loopback needs "System Audio Recording Only"
  permission; without it the tap silently delivers zeros. For a bundled app, add
  `NSAudioCaptureUsageDescription` to the Tauri `Info.plist`. Consider a startup
  self-check that warns in the UI when the captured signal stays exactly zero.
- **OS notifications instead of polling.** Chorus notices outside changes (volume keys,
  default device) by checking once a second. Later: subscribe to OS notifications (Core
  Audio property listeners on macOS; `IAudioEndpointVolumeCallback` and
  `IMMNotificationClient` on Windows) and forward them into the engine's channel, for
  instant updates of volume, default device, and the device list. Rule of thumb:
  changes Chorus makes itself are announced immediately as events; the tick is only a
  detector for changes made elsewhere.
- **Quiet capture during calls.** Windows (Communications → "reduce the volume of other
  sounds") and Discord (Attenuation) can turn other apps down before Chorus captures
  them, so every output gets quiet music. Likely seen on 2026-12-28. Idea: show a capture
  level meter (A-5) so a quiet source is visible.
- **A sink whose format changes.** It probably dies like the capture did, but a dead sink is
  removed, not reopened, so it would stay gone until the next rebuild. Untested; belongs
  with the setup screen's device detection.
- **Volume ramping.** Gain jumps to the new value in one callback, which can click
  ("zipper noise"). Step the gain toward the target over a few samples.

## Track A — Tauri app

- **Setup screen (next feature).** Decided 2026-12-12: the user chooses which devices
  to mirror, Elgato-style; newly plugged devices are *offered*, never auto-mirrored.
  - **Case 1 — launch:** Chorus opens on a list of output devices (the default is
    shown as the source, not selectable). Tick devices → **Start** → routing begins
    and the control view opens. Nothing is built before Start.
  - **Case 2 — while running:** a button returns to the list, with the current sinks
    already ticked. Change the ticks → **Start/Apply** → the router is rebuilt with the
    new set → back to the control view.
  - **New-device detection:** the 1 s tick compares the full device list with
    `State.devices`; on change it updates the list and sends `StateChanged`, so the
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

- **NET-1 ✅ (2026-12-26): phone as a remote.** An axum server serves the web UI plus a
  `/ws` WebSocket for commands and live State.
- **NET-2 ✅ (2026-12-27): `NetworkSink`.** A sink backed by a pump thread and a bounded
  channel. It always exists, because the capture callback's list of outputs is fixed when
  the router is built, and its channel outlives router rebuilds.
- **NET-3 ✅ (2026-12-28): phone as a speaker.** Raw PCM over an `/audio` WebSocket into a
  Web Audio player with a 100 ms cushion.
- **NET-4 (in progress): WebRTC + Opus.** Built for low delay, and Opus needs a small fraction of
  raw PCM's bandwidth. Signaling (exchanging the connection details) can reuse `/ws`.
  Checked 2026-12-28 in desktop Chrome: a receive-only connection works from a plain
  `http` page. It works on a Pixel 6a too (2027-01-01); Safari is untested. The browser hides its IP behind a `.local`
  name, so the PC must learn the address from incoming packets. Opus takes 48 kHz at
  most and not 44.1 kHz, so the phone's copy needs resampling (`rubato`) first. The same
  resampler cut `/audio` from about 25 Mbit/s per phone (384 kHz source) to about 3. **Three modes
  (decided 2026-12-30 and 2027-01-01):** "Low delay" (Opus over WebRTC), "Uncompressed"
  (48 kHz samples over `/audio`) and "Original" (samples at the device's own rate, not
  converted; about 25 Mbit/s at 384 kHz). Uncompressed works since 2026-12-30: `Converter`
  runs in `NetworkSink`'s pump thread. Low delay and the Mode button work since
  2027-01-01. Next: Original mode. To cut the delay further: 10 ms pieces instead of 20,
  at the price of twice as many packets.
- **NET-5: tight sync with local speakers.** Timestamped frames, a shared clock, and
  scheduling to a target delay; reuses RES-2 drift correction. The hardest item here.
- **NET-6: several phones.** Each with its own sink and volume (today they all share the
  one "Phone" sink), joining by QR code.
- **Follow-ups for what's shipped:**
  - **A pairing code or token.** Nothing checks who connects, so anyone on the network can
    control Chorus and, through `/audio`, listen to the PC.
  - Serve embedded frontend files, so the phone page works in release builds.
  - A phone-friendly layout, and a QR code for the address in the desktop window.
  - Tune the delay (`LEAD` in `player.js`).
- **Gotchas:** Wi-Fi jitter on top of clock drift, browser autoplay rules, iOS Safari
  stopping audio when the screen locks, and AudioWorklet being unavailable over plain
  `http`.

## Track D — Wishlist

DSP chain (stereo split, EQ, bass, compressor, limiter, reverb, karaoke), automation
of presets/zones, REST API, Android, party mode, A/B comparison, themes.
