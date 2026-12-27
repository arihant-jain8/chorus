# Chorus

Chorus is a desktop audio router. It captures audio from the default output
device and mirrors it to every other available output device, with per-device
volume and mute controls. A phone on the same Wi-Fi can act as a remote control
and as an extra speaker, straight from its browser.

The project is organized around a reusable Rust audio engine, a Tauri desktop
frontend, and a small web server for phones.

![Chorus desktop screenshot](chorus_ss.png)

## Features

- Mirror audio to available output devices.
- Adjust source and output volumes.
- Mute the source or individual outputs.
- Follow the default output device: the router is rebuilt when it changes.
- Drop a device that is unplugged while the others keep playing.
- Control everything from a phone browser, with live updates in both directions.
- Listen on the phone ("Tap to listen"), with an optional volume boost.

## Project structure

```text
crates/
  chorus/       Core audio engine and command-line examples
desktop/
  src/          Frontend shared by the window and the phone (HTML, CSS, JavaScript)
  src-tauri/    Tauri application, commands, and the web server for phones
docs/           Features, roadmap, theory notes, and architecture map
Cargo.toml      Rust workspace manifest
chorus_ss.png   Application screenshot
```

The `chorus` crate contains the audio capture, routing, and output logic. The
Tauri application in `desktop/` uses that crate and exposes the engine state
and controls to the frontend.

## Requirements

- Rust and Cargo (the workspace uses Rust edition 2024).
- Bun, to install the desktop frontend's Tauri CLI dependency.
- The platform prerequisites for [Tauri 2](https://v2.tauri.app/start/prerequisites/).
- Audio input/output devices supported by [CPAL](https://github.com/RustAudio/cpal).

## Run the desktop app

From the repository root:

```sh
cd desktop
bun install
bun run tauri dev
```

To create a desktop bundle:

```sh
bun run tauri build
```

## Use your phone

1. Start the app. The terminal prints an address such as
   `http://192.168.1.20:7878` for phones.
2. Open it in a browser on a phone connected to the same Wi-Fi. Type `http://`
   explicitly, and allow Chorus through the Windows firewall on **private**
   networks if asked.
3. Move the sliders to control Chorus, or press **Tap to listen** to play the
   audio on the phone.

Notes:

- There is **no login yet**: anyone on the same network can control Chorus and
  listen to what the PC is playing. Use it only on networks you trust.
- Don't listen from a browser on the PC itself. Chorus would capture its own
  playback and echo.
- The phone page is served from the source folder, so it works in development
  builds but not yet in a bundled release.

## Work with the Rust engine

Check the core crate and run its tests:

```sh
cargo check -p chorus
cargo test -p chorus --lib
```

Run the interactive command-line example:

```sh
cargo run -p chorus --example cli
```

The CLI lists active output devices. Enter an output index and volume between
`0.0` and `1.0` to adjust an output, or enter `s` and a volume to adjust the
source. Enter `q` to quit.

Record five seconds of system audio through the network sink to `test.wav`
(start some music first):

```sh
cargo run -p chorus --example network_wav
```

## Documentation

- [`docs/FEATURES.md`](docs/FEATURES.md): every feature and its status
- [`docs/ROADMAP.md`](docs/ROADMAP.md): plans and design notes
- [`docs/THEORY.md`](docs/THEORY.md): the concepts behind the code, from scratch
- [`docs/architecture.html`](docs/architecture.html): a map of every part of the
  code (open it in a browser)
- [`CHANGELOG.md`](CHANGELOG.md): what changed

## License

No license has been specified yet.
