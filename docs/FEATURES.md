# Chorus Feature Tracker

Every feature on the roadmap, with its status. **Tick a box in the same commit that
ships the feature.** Details and design notes for each item live in `ROADMAP.md`;
shipped changes are described in `../CHANGELOG.md`.

_Last updated: 2026-12-12_

**Status:** ✅ done · 🚧 in progress · ⬜ not started
**Size:** Tiny (no code) · Small (an evening) · Medium (a few sessions) · Large · Very large · Huge

**Chosen order (2026-12-12):** NET → Track C (per-app routing) → Track A (app & UI).
The other tracks follow, or get pulled in when a feature above needs them.

---

## ✅ Done so far

| Status | Feature | What it gives you |
|:---:|---|---|
| ✅ | Multi-output engine | Capture system audio, mirror it to every other output device |
| ✅ | Actor core (`Chorus` handle + audio thread) | The UI can control the engine without touching audio objects |
| ✅ | Tauri control view | Source + per-sink volume and mute |
| ✅ | Source-follower | Re-taps automatically when the default device changes |
| ✅ | Events (`emit` / `listen`) | UI repaints when the engine changes; no polling |
| ✅ | Remove the old egui frontend | One frontend (Tauri) |
| ✅ | Error recovery | A failing device is skipped; a failed build retries every 1 s |
| ✅ | Startup race fix | UI can't get stuck empty at launch |
| ✅ | Disconnect detection | An unplugged sink disappears; the others keep playing |

---

## 1 · NET — Phone over LAN

| Status | # | Feature | Size | What it gives you | Notes |
|:---:|---|---|---|---|---|
| ✅ | NET-1 | Phone as a remote | Medium | Open `http://<pc-ip>:<port>` on your phone and control Chorus | **Done 2026-12-26.** An axum server on `0.0.0.0:7878` serves the page, a `/ws` WebSocket route turns JSON commands into `Chorus` calls, every State change is broadcast live to the desktop window and all connected phones, and `transport.js` lets the same page talk over `invoke` (desktop) or the WebSocket (phone), with reconnect, send throttling and a post-drag hold. Tested on Windows with PC and phone browsers. Known gaps: no authentication, and release builds need the frontend served from embedded files. Needs an HTTP + WebSocket server inside Chorus (async Rust). The page can't use Tauri `invoke` on a phone, so the frontend sends commands through a small layer: `invoke` on desktop, WebSocket on the phone |
| ✅ | NET-2 | `NetworkSink` | Large | A sink that sends audio over the network instead of to a sound card | **Done (2026-12-27):** ring buffer → pump thread (~20 ms) → bounded channel of `AudioChunk`s; shows up as the "Phone" output. Nothing reaches a phone yet: that's NET-3 |
| ⬜ | NET-3 | Phone as a speaker, casual sync | Large | Your phone plays Chorus audio (about 100–300 ms behind) | WebSocket carrying PCM or Opus → browser Web Audio (scheduled `AudioBufferSourceNode`s; AudioWorklet needs https) + small jitter buffer + "Tap to listen" button (browsers block autoplay) |
| ⬜ | NET-4 | Better transport (WebRTC + Opus) | Large | Lower, steadier latency | Signaling is simple on a LAN |
| ⬜ | NET-5 | Tight sync with local speakers | Huge | Phone and PC speakers play in step (multi-room) | Hardest item on the roadmap. Timestamped frames + shared clock; reuses RES-2 drift correction |
| ⬜ | NET-6 | Multiple phones + discovery | Medium | Several phones, each its own sink and volume; join by QR code | |

Gotchas: Wi-Fi jitter, browser autoplay rules, iOS Safari stops audio on screen lock,
bandwidth (raw PCM ~1.5–3 Mbit/s is fine on a LAN), a PIN or token for LAN security.
Prior art: Snapcast.

---

## 2 · Track C — Per-app routing

| Status | # | Feature | Size | What it gives you | Notes |
|:---:|---|---|---|---|---|
| ⬜ | PAR-0 | Proof of concept | Medium | Capture one hardcoded app's audio | cpal can't do this. macOS: Core Audio process tap for one process. Windows: raw WASAPI process loopback |
| ⬜ | PAR-1 | `AudioSource` trait | Medium | System loopback and per-app capture become interchangeable sources | |
| ⬜ | PAR-2 | App discovery | Medium | List apps currently making sound (name, PID, icon) | Poll ~1/s first |
| ⬜ | PAR-3 | Mixer | Large | Several sources summed into one output | Soft-clip; common 48 kHz stereo f32. Easier after RES-1 |
| ⬜ | PAR-4 | Routing matrix | Large | `routes[source][sink] = { enabled, volume, mute }` replaces the flat sink list | The new keystone |
| ⬜ | PAR-5 | App lifecycle | Medium | An app closing and reopening re-attaches its route | Match by executable name, not PID |
| ⬜ | PAR-6 | Matrix UI | Large | Apps × devices grid in the app | |
| ⬜ | PAR-7 | Save routes | Small | Routes survive a restart | TOML via serde |

Target use case: music into Discord/game chat while still hearing it (route the app to
a virtual cable used as the chat mic). Design note: routing both "System" and an app
plays that app twice; fix later with exclude mode.

---

## 3 · Track A — App & UI

| Status | # | Feature | Size | What it gives you | Notes |
|:---:|---|---|---|---|---|
| ⬜ | A-1 | Setup screen | Large | Launch → pick devices → Start; while running, go back, change ticks, Apply | Includes new-device detection and keeping volumes across rebuilds. Decided 2026-12-12 |
| ⬜ | A-2 | Smooth UI repaint | Small | No flash; sliders don't jump mid-drag | Benefits the phone remote too |
| ⬜ | A-3 | Stop button | Small | Stop routing without quitting | After A-1 |
| ⬜ | A-4 | Tray icon + pop-up panel | Medium | Small panel by the tray icon, launch at login, hotkeys | |
| ⬜ | A-5 | VU meters | Medium | Live level bar per device | RMS in the callback, throttled events |
| ⬜ | A-6 | React frontend | Medium | Learning goal: rewrite the UI in React | |

---

## Later

### Robustness

| Status | Feature | Size | What it gives you |
|:---:|---|---|---|
| ⬜ | Volume ramping | Small | No click on sudden volume changes |
| ⬜ | Identify sinks by name/ID, not position | Small | No "wrong slider" risk after a sink is removed |
| ⬜ | Live add/remove of one sink | Large | Add a device without interrupting the others |
| ✅ | Engine tick can't be starved by commands | Small | Disconnect sweep and device checks still run while a slider is being dragged. Done 2026-12-26 (`Instant` tick) |
| ✅ | Notice macOS/Windows volume changes (polling) | Small | Volume keys and Control Center changes show up in Chorus within ~1 s. Done 2026-12-26; on macOS it only works for devices with a main volume control until the Core Audio fix lands |
| ⬜ | OS change notifications instead of polling | Medium | Instant updates for volume, default device, and device list (Core Audio property listeners / Windows `IAudioEndpointVolumeCallback`, `IMMNotificationClient`) |

### Settings

| Status | Feature | Size | What it gives you |
|:---:|---|---|---|
| ⬜ | Save settings (TOML) | Medium | Remember devices and volumes across launches |
| ⬜ | Presets / profiles | Medium | Named setups you can switch between |

### Track B — Audio quality

| Status | # | Feature | Size | What it gives you |
|:---:|---|---|---|---|
| ⬜ | RES-1 | Native format per device + resampling (`rubato`) | Large | Every device at its best format; fixes "second earphone sounds worse" |
| ⬜ | RES-2 | Clock-drift correction | Large | No crackles or dropouts over long sessions |
| ⬜ | RES-3 | Choose the capture point | Medium | Capture quality no longer capped by the default device |
| ⬜ | — | Bluetooth delay compensation | Medium | Wired and Bluetooth outputs line up |

### Track V — Chorus as a virtual device

| Status | # | Feature | Size | What it gives you |
|:---:|---|---|---|---|
| ⬜ | V-0 | BlackHole / VB-Cable experiment | Tiny | Every output equal, Elgato-style (needs a second output device) |
| ⬜ | V-1 | macOS virtual device (Audio Server plug-in) | Very large | Chorus becomes its own device on macOS |
| ⬜ | V-2 | Windows kernel driver | Huge | Same on Windows (needs a signing certificate to distribute) |

### Track D — Wishlist

| Status | Feature |
|:---:|---|
| ⬜ | Effects chain: EQ, bass, compressor, limiter, reverb, karaoke |
| ⬜ | Automation (presets / zones) |
| ⬜ | REST API |
| ⬜ | Android app |
| ⬜ | Party mode |
| ⬜ | A/B comparison |
| ⬜ | Themes |
