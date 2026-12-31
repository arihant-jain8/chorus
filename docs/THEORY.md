# Chorus: The Theory Notes

> Every concept this project leans on, explained from scratch. With jokes, because otherwise it's just a textbook and nobody reads textbooks voluntarily.

**How to use this file:** each concept has a one-line summary and an analogy, plus a pointer to **where it shows up in Chorus**. The deeper explanation sits inside a collapsible ▶ block, so you can skim the headlines and open only what you need.

**Status tags:** ✅ *used in Chorus today* · 🔜 *not used yet, on the roadmap*

**Maintenance rule:** when a feature introduces a new concept, add it here in the same commit.

---

## Contents

1. [Audio fundamentals](#1-audio-fundamentals)
2. [Rust: ownership and friends](#2-rust-ownership-and-friends)
3. [Rust: sharing between threads](#3-rust-sharing-between-threads)
4. [Rust: errors](#4-rust-errors)
5. [Rust: traits and type tricks](#5-rust-traits-and-type-tricks)
6. [The engine design: the actor pattern](#6-the-engine-design-the-actor-pattern)
7. [Tauri: the bridge between Rust and JS](#7-tauri-the-bridge-between-rust-and-js)
8. [Networking basics](#8-networking-basics)
9. [Async Rust](#9-async-rust)
10. [The web server stack (NET-1)](#10-the-web-server-stack-net-1)
11. [Audio to the phone (NET-3)](#11-audio-to-the-phone-net-3)
12. [Smaller audio for the phone (NET-4)](#12-smaller-audio-for-the-phone-net-4)

---

## 1. Audio fundamentals

### Sample ✅
**One number that says how far the speaker cone is pushed at one instant.** In Chorus, it's an `f32` between `-1.0` and `1.0`.

<details><summary>▶ More</summary>

Sound is air wiggling. A microphone turns the wiggle into a voltage, and the computer measures that voltage many times per second. Each measurement is a **sample**. Play the samples back in order, at the same speed, and the speaker wiggles the same way. Congratulations, that's all digital audio is. Everything else is bookkeeping.

```
 0.0   0.4   0.7   0.4   0.0  -0.4  -0.7  -0.4   0.0     ← samples
  ·     ·     ·     ·     ·     ·     ·     ·     ·
       ╱‾‾‾‾‾╲                                           ← the wave they draw
 ─────╱───────╲───────────────╱──
                ╲_________╱
```

**Volume** is literally multiplication: `sample * 0.5` is half as loud. That's what the `*s *= vol` line in `output.rs` does. Mute is just multiplying by `0.0`. Revolutionary.
</details>

### Frequency and amplitude ✅
**Frequency is how many times the wave wiggles per second (its pitch). Amplitude is how tall the wave is (its loudness).**

<details><summary>▶ More</summary>

![Low and high frequency waves, and small and large amplitude waves](images/frequency-amplitude.png)

Frequency is measured in **Hz**, "times per second". People hear up to about 20,000 Hz.

**Don't mix it up with the sample rate**, which is also in Hz. Think of filming someone waving: the hand moves 3 times a second (frequency), the camera takes 30 pictures a second (sample rate). A faster camera doesn't make the hand move faster.
</details>

### Sample rate, channels, frames ✅
**Sample rate** is samples per second (44 100 or 48 000). **Channels** is how many streams play together (2 = stereo). A **frame** is one sample per channel, all at the same instant.

<details><summary>▶ More</summary>

Stereo samples are **interleaved**: left, right, left, right...

```
 [ L0, R0, L1, R1, L2, R2, ... ]
   └frame 0┘ └frame 1┘
```

At 48 000 Hz stereo, that's 96 000 `f32`s every second. This is why Chorus forces every sink to use the **source's** channel count and sample rate (`router.rs`). If they disagreed, the numbers would get misread, and you'd hear chipmunks or demons. (Resampling for the sound cards is Track B.)

![Left and right samples interleaved, and one second split into 50 frames](images/stereo-interleaving.png)

**"Frame" has two meanings.** To cpal it's one sample per channel. To Opus it's a whole **20 ms piece**: 48,000 ÷ 50 = 960 samples per channel, × 2 channels = **1,920 numbers**. The picture shows the second kind.
</details>

### Aliasing ✅
**Measure a wave too rarely and you record a different, lower note that was never there.**

<details><summary>▶ More</summary>

![Enough samples follow the wave; too few trace a false, slower wave](images/aliasing.png)

You need **more than 2 samples per wiggle**, so a sample rate can only hold frequencies up to **half** of itself:

| Sample rate | Highest frequency it can hold |
|---|---|
| 8,000 Hz (old phone calls) | 4,000 Hz |
| 48,000 Hz | 24,000 Hz |
| 384,000 Hz | 192,000 Hz |

This is why you can't go from 384 kHz to 48 kHz by keeping every 8th sample: a 30 kHz sound nobody can hear would come back as an 18 kHz one that you can. Remove the high frequencies **first**. See [Resampling](#resampling).
</details>

### Audio callback ✅
**The OS calls your function hundreds of times a second and says "fill this buffer, NOW."** The analogy is a bucket brigade: a bucket arrives, you fill it before the next one comes, no excuses.

<details><summary>▶ More</summary>

You don't call the speaker. **The speaker calls you.** `build_output_stream(config, data_callback, error_callback)` hands cpal a closure, and cpal runs it on a special high-priority audio thread every time the device needs more samples.

**Golden rule:** the callback must be **fast and never block**. That means no locks you might wait on, no allocating, no printing in a loop, no file I/O. If you're late, the device runs out of samples and you hear a click. That's called an **underrun** (see Xrun below).

**In Chorus:**
- The **input** callback in `source.rs` receives captured samples and pushes them into every sink's ring buffer.
- Each **output** callback in `output.rs` pops samples from its ring buffer, applies volume, and fills the rest with silence (`0.0`) if there isn't enough data.
</details>

### Latency and buffer size ✅
**Latency is how long a sample waits between capture and playback.** Bigger buffers are safer but laggier.

<details><summary>▶ More</summary>

Chorus sizes each ring buffer for about **100 ms** of audio (`app.rs`, "creating a capacity for 100ms of buffer"). That's enough slack to survive a hiccup, and small enough that video and audio still feel in sync.

**The phone adds more on top:** about 20 ms to fill a piece, a cushion in the browser (30 to 130 ms, depending on the mode), plus Wi-Fi and the phone's own audio delay. That's why it plays a moment behind the PC. Section 12 has the measurements.
</details>

### Xrun (underrun / overrun) ✅
**The buffer ran dry (underrun) or overflowed (overrun).** You hear a click or a dropout.

<details><summary>▶ More</summary>

These are common and usually harmless, so Chorus **ignores** `ErrorKind::Xrun` in its error callbacks and only prints the other errors. Otherwise your terminal would look like a slot machine.
</details>

### Loopback capture ✅
**Recording what the computer is *playing*, instead of a microphone.** It's how Chorus gets "the system audio" to copy to other devices.

<details><summary>▶ More</summary>

- **Windows:** WASAPI loopback. You open an *input* stream on an *output* device.
- **macOS 14.6+:** cpal 0.18 uses a **Core Audio process tap** plus an aggregate device when you open an input stream on an output device. The tap listens on the device's ID, so Chorus doesn't hear its own output on other devices. (No infinite echo. 🎉)

**macOS permission gotcha (hit 2026-12-25):** system-audio capture needs **Privacy & Security → Screen & System Audio Recording → "System Audio Recording Only."** Without it, macOS gives **no error and no prompt**: the tap runs and hands you all-zero buffers, so Chorus faithfully mirrors silence. In dev builds the permission belongs to the app you launch from (Terminal, VS Code), not to Chorus. Add it there, quit that app with Cmd+Q, and reopen. A bundled Chorus.app will need `NSAudioCaptureUsageDescription` in its `Info.plist` so macOS can prompt for Chorus itself. Quick diagnostic: capture for a few seconds while music plays and print the peak sample. Exactly `0` means blocked.
</details>

### Clock drift 🔜 (Track B)
**Two devices that both claim to run at 48 000 Hz are actually slightly different.** Over minutes, one gets ahead.

<details><summary>▶ More</summary>

Every audio device has its own crystal clock, and no two crystals agree perfectly. If the source runs at 48 000.0 Hz and a sink at 47 998.5 Hz, the sink's buffer slowly fills up (or drains). Today the ring buffer absorbs it. The phone has its own clock too: `player.js` copes by dropping a chunk when more than 300 ms are queued, and restarting its cushion when it runs dry. Long-term, the fix is resampling (RES-1/2 in the roadmap).
</details>

---

## 2. Rust: ownership and friends

### Ownership ✅
**Every value has exactly one owner. When the owner goes away, the value is dropped (freed).**

<details><summary>▶ More</summary>

It's like a house with one deed. You can sell it (**move**), lend out the address (**borrow**), or build a copy (**clone**). But there's always exactly one deed holder, and when they leave, the house is demolished. That's how Rust frees memory without a garbage collector and without you calling `free()`.

```rust
let a = String::from("Speakers");
let b = a;          // the deed moves to b
println!("{a}");    // ❌ a doesn't own anything anymore
```
</details>

### Borrowing (`&` and `&mut`) ✅
**Use a value without taking it.** `&x` means "look but don't touch," and `&mut x` means "you can change it, but you're the only one."

<details><summary>▶ More</summary>

The rule: at any moment you can have **many `&`** OR **one `&mut`**, never both. That rule is what makes data races impossible at compile time.

**In Chorus:** `if let Some(r) = &router { ... }` borrows the router, so it's still there next loop iteration. Without the `&`, the `if let` would *move* the router out of the `Option`, and the next loop iteration would find nothing.
</details>

### Clone ✅
**Make another one.** For handle-like types (`Arc`, `Sender`, `AppHandle`, `Chorus`), cloning is cheap, because you're copying a **key to the house**, not the house.

<details><summary>▶ More</summary>

```
 chorus         ──► Tauri commands  ─┐
                                     ├──► the same channel and the same shared State
 chorus_events  ──► announcer thread ┘
```

**The most common pattern in Rust concurrency:** *clone a handle, move the clone into something long-lived.* Chorus does it with `chorus.clone()` and `app.handle().clone()`, and the web server does it once per phone connection.
</details>

### Closures (and "secret structs") ✅
**A function you write inline that can use variables from around it.** Behind the scenes, the compiler turns each closure into an unnamed struct that holds what it captured.

<details><summary>▶ More</summary>

```rust
let name = String::from("Speakers");
let greet = || println!("hello {name}");
// the compiler secretly writes roughly:
// struct Closure_7f3a<'a> { name: &'a String }
```

You can never type that struct's name. It's **anonymous**. Async blocks do the same trick (see §9).

**How a closure captures each variable** is picked by what its body does:

| Body does this with `x` | Closure captures |
|---|---|
| only reads it | `&x` |
| changes it | `&mut x` |
| gives it away (moves it) | `x` (ownership) |
</details>

### `move` ✅
**Forces a closure to take ownership of everything it uses.** You need it whenever the closure might outlive the function that created it, like threads and spawned tasks.

<details><summary>▶ More</summary>

The scenario `move` prevents:

```
 main thread                         new thread
 ───────────                         ──────────
 name = "Speakers"
 spawn(closure holding &name) ─────► starting...
 function returns, name DROPPED 💀
                                     println!("{name}") → reads freed memory 💥
```

With `move`, the value travels *inside* the closure, so nothing can drop it from under the thread.

**In Chorus (`desktop/src-tauri/src/lib.rs`):**
- The **inner** `move` (on `thread::spawn`) is required. The announcer thread lives forever and needs to own `handle`, `events`, and `chorus_events`.
- The **outer** `move` (on `.setup`) happens to be inferred anyway, because the body gives those values away, and *you can't give away what you only borrowed*. Writing `move` makes it explicit, and it saves you if the body ever only *reads* a value (which would become a borrow and fail Tauri's `'static` requirement).

**Exception:** `Copy` types (`i32`, `f32`, `bool`) are copied, not moved, so the original stays usable.
</details>

### `'static` ✅
**"Owns everything it touches, or borrows only things that live for the whole program."** `thread::spawn`, Tauri's `.setup`, and `tokio::spawn` all require it.

<details><summary>▶ More</summary>

The compiler doesn't check whether your function *actually* returns. It applies a flat rule: something handed to a thread must not borrow anything that could ever die. That's why `move` and `clone` show up around every spawn.
</details>

### `Option<T>` ✅
**A value that might not be there:** `Some(value)` or `None`. Rust's replacement for null.

<details><summary>▶ More</summary>

**In Chorus:** `router: Option<Router>`. When a build fails, the router is `None`, the loop keeps running, and the next tick retries. Before this, a failed build crashed the app.

**Handy tools:** `if let Some(r) = &router`, `.ok_or("msg")` (turns `None` into an error), `.as_deref()` (turns `Option<String>` into `Option<&str>` for comparisons).
</details>

### `Vec::retain` ✅
**Keep only the items for which your closure returns `true`.** It visits every item once, in order.

<details><summary>▶ More</summary>

**In Chorus:** `remove_dead_sink` in `router.rs` keeps the sinks that aren't dead and records the **positions** it removed. `app.rs` then removes the same positions from `State.sinks`. Positions, not names, because two identical devices can share a name.
</details>

---

## 3. Rust: sharing between threads

### Threads ✅
**Separate workers running at the same time.** Chorus has several: the main/UI thread, the engine (actor) thread, the announcer thread, and cpal's audio-callback threads.

<details><summary>▶ More</summary>

```
 UI thread ──Command──► engine thread ──owns──► Router (cpal streams)
                              │
                              └─Event──► announcer thread ──emit──► webview
 cpal audio threads: input callback ──ring buffers──► output callbacks
```
</details>

### `Arc<T>` ✅
**A shared, reference-counted pointer.** Many owners, one value, and it's freed when the last owner lets go.

<details><summary>▶ More</summary>

`Arc::clone(&x)` just bumps a counter ("one more person has a key"). It's the "A" (atomic) version of `Rc`, which means the counter is safe to update from multiple threads.

**In Chorus:** `Arc<Mutex<State>>` is shared between the engine thread and the `Chorus` handle. `Arc<AtomicU32>` is shared between an `OutputSink` and its audio callback.
</details>

### `Mutex<T>` ✅
**A lock: one thread at a time.** `lock()` waits for your turn, and the lock is released when the guard goes out of scope.

<details><summary>▶ More</summary>

It's like the bathroom key at a café. Grab the key, use the room, hand it back.

**In Chorus:** the `State` "whiteboard" sits behind a `Mutex`. The engine writes it, and `get_state()` reads (clones) it.

**Never** lock a mutex inside an audio callback. If someone else holds the key, the callback waits, and the audio glitches.

**Hold the key as briefly as possible, and never send or wait while holding it.** The guard is released at the closing `}` of the block it lives in, so give it a block of its own:

```rust
{
    let mut s = state.lock().unwrap();   // 🔒
    s.sinks[i].volume = v;
}                                        // 🔓 released here
let _ = event_tx.send(Event::StateChanged);  // announce AFTER
```

If you send while still holding it, whoever reacts to the event (the announcer calls `get_state()`, which locks) has to wait for you. Today that's just a tiny delay; with a bounded channel it can become a **deadlock**: you wait for them to take the message, they wait for you to give back the key. 🔒🔁

A handy trick when you need a value out of the locked section: make the block *produce* it, e.g. `let changed = { let mut s = ...lock(); ...; true };`. The lock is gone by the `;`.
</details>

### Atomics (`AtomicBool`, `AtomicU32`) ✅
**A single number that threads can read and write safely without a lock.** It works like a mailbox flag: flip it up, check it, no waiting.

<details><summary>▶ More</summary>

**In Chorus (`output.rs`, and the same three in `network.rs`):**
- `volume: Arc<AtomicU32>`. There's no `AtomicF32`, so the `f32` is stored as its raw bits with `to_bits()` and read back with `f32::from_bits()`. It's sneaky, it's legal, and everybody does it.
- `muted: Arc<AtomicBool>`. The UI writes it, and the callback reads it.
- `dead: Arc<AtomicBool>`. **The reverse direction:** the *error callback* writes `true` on `DeviceNotAvailable`, and the engine thread reads it with `is_dead()` and cleans up. The rule: never do the cleanup inside the callback. Raise a flag and let someone calmer handle it.
- `CaptureSource` in `source.rs` has a `dead` flag too, but the cure is different: a dead sink is *removed*, while a dead capture means *rebuild everything*, because nothing plays without it. Nobody resets the flag. The old `CaptureSource` is dropped, flag and all, and the new one starts at `false`.
- **Not every error is fatal.** After `Xrun` (a glitch), `RealtimeDenied` (no priority boost) and `DeviceChanged` (already rerouted) the stream is still running. Treat those as death and you'd rebuild a healthy stream, maybe once a second forever.
- `stop: Arc<AtomicBool>` (`NetworkSink` only). `Drop` writes it, and the pump thread reads it on every lap.

`Ordering::Relaxed` means "I just need this one value to be consistent. Don't make any promises about other memory." That's fine for independent flags.
</details>

### Channels (`mpsc`) ✅
**A one-way pipe between threads.** It's "multi-producer, single-consumer": many senders (`Sender` can be cloned), one receiver.

<details><summary>▶ More</summary>

It's like a mail slot. Anyone with a `Sender` can drop letters in, and only the one `Receiver` takes them out, in order.

**In Chorus (`app.rs`):**
- `Sender<Command>` lives inside `Chorus`, and the engine thread holds the `Receiver<Command>`.
- `Sender<Event>` lives inside the engine thread, and the announcer holds the `Receiver<Event>`.
- `rx.recv_timeout(1s)` means "wait for a command, but wake up every second anyway."
- **The `Instant` tick:** the maintenance work (disconnect sweep, default-device check, OS volume poll) used to run only in the `Timeout` arm. Drag a slider and commands arrive every few milliseconds, so `recv_timeout` *never* times out, and maintenance starves. Now a `last_tick = Instant::now()` is checked after **every** loop turn: `if last_tick.elapsed() >= 1s { ...; last_tick = Instant::now(); }`. Commands can't push it back any more. ⏱️
- `for ev in events` loops until every sender is dropped.
</details>

### Bounded channels (`sync_channel`) ✅
**A channel with a size limit.** A plain `channel()` grows forever if nobody reads it; `sync_channel(8)` holds 8 items.

<details><summary>▶ More</summary>

When it's full, `send` **waits** for room and `try_send` returns an error straight away.

| `try_send` returns | Meaning | `NetworkSink` does |
|---|---|---|
| `Ok(())` | there was room | carries on |
| `Full(_)` | the reader is too slow | drops the chunk, since late audio is useless |
| `Disconnected(_)` | the reader is gone for good | marks itself dead and stops |

**Why 8?** One chunk is about 20 ms, so 8 is about 160 ms: enough to ride out a hiccup without building up delay.
</details>

### The pump thread ✅
**A worker that empties a ring buffer on a timer.** A sound card keeps asking for samples through its callback; a network has nobody asking, so we hire someone. 🪣

<details><summary>▶ More</summary>

```
 capture ─push─► ring buffer ─pop─► PUMP ─► × volume ─► Converter ─► channel ─► phone
                                  every ~5 ms           (48 kHz)
```

**Stopping it:** dropping a `JoinHandle` does *not* stop its thread. So `Drop for NetworkSink` sets a `stop` flag, `take()`s the handle out of its `Option` (because `join` needs to own it), and joins. Without this, every router rebuild would leave another pump running.

**The pipe outlives the Router:** `launch()` makes the channel once and each rebuild gets a clone of the sender. Each chunk carries its own sample rate and channel count. The rate is always 48 kHz now, but the channel count still follows the device.

**`break 'pump`:** the pump has a `for` loop inside its `while`. A plain `break` leaves only the inner one, so the outer loop gets a name (`'pump: while ...`) and `break 'pump` leaves that.
</details>

### Ring buffer (SPSC) ✅
**A fixed-size circular queue with exactly one writer and one reader, and no locks.** Picture a tube with two handles: one end pushes, the other end pops.

<details><summary>▶ More</summary>

```
        write ──►
   ┌───┬───┬───┬───┬───┬───┐
   │ 5 │ 6 │ 7 │   │   │   │   wraps around when it hits the end
   └───┴───┴───┴───┴───┴───┘
     ▲ read
```

It's lock-free because the writer only moves the write position and the reader only moves the read position. Each side reads the other's position atomically. That makes it safe to use **inside audio callbacks**, unlike a mutex.

**In Chorus:** each sink has one `HeapRb<f32>`, split into a `HeapProd` and a `HeapCons`. The **source** callback holds *all* the producers (gathered into one `Vec`) and pushes every chunk into each one. Each **sink** holds its own consumer: in the output callback for a sound card, in the pump thread for the phone. That's how one input fans out to N outputs.
</details>

---

## 4. Rust: errors

### `Result<T, E>` ✅
**Either `Ok(value)` or `Err(error)`.** Rust makes failures part of the return type, so you can't forget them.

### The `?` operator ✅
**"If this is an error, return it from my function right now. Otherwise, unwrap the value and keep going."**

<details><summary>▶ More</summary>

```rust
let device = host.default_output_device().ok_or("No default output device")?;
let config = device.default_output_config()?.config();
```

Each `?` is an early-exit door. It also **converts** the error into your function's error type, using `From::from(e)`.
</details>

### `Box<dyn Error>` ✅
**"Some kind of error. I don't care which kind."** It lets one function return several different error types.

<details><summary>▶ More</summary>

**In Chorus:** `build()` in `app.rs` can fail with a `&str` (from `ok_or`), a cpal config error, a device-listing error, or a stream error. `Box<dyn Error>` accepts all of them, and `?` boxes each one automatically.
</details>

### `panic`, `.unwrap()`, `.expect()` ✅
**"Crash right now."** Fine for "this can't happen" bugs. Terrible for "the user unplugged their headphones."

<details><summary>▶ More</summary>

The workspace `Cargo.toml` sets `panic = "abort"` for release builds, so a panic **kills the whole app**. In debug builds, a panic only kills the thread it happens in, which, for the audio thread, means silence with no explanation. Both are bad, which is why the stream-building `.expect()` calls were replaced with `?`.

**The other trap: `unwrap()` takes.** On an `Option<Router>`, `router.unwrap()` moves the router *out*, even if you only wanted to ask it a question (E0382, "borrow of moved value"). To peek inside, borrow first: `router.as_ref().is_some_and(|r| r.source_is_dead())`.
</details>

---

## 5. Rust: traits and type tricks

### Traits ✅
**A set of methods a type promises to have.** Rust's version of an interface.

<details><summary>▶ More</summary>

**Gotcha:** a trait's methods only work if the trait is **imported**. That's why Chorus has `use cpal::traits::{DeviceTrait, HostTrait};` and `use tauri::Emitter;`. Without `Emitter`, `handle.emit(...)` doesn't exist. Not "fails," *doesn't exist*. The compiler will act like it's never heard of it.
</details>

### Default trait methods ✅
**A trait method that comes with a body.** Types get it for free and can override it.

<details><summary>▶ More</summary>

**In Chorus:** `Sink::is_hardware()` returns `true` by default. `OutputSink` says nothing and gets `true`; `NetworkSink` overrides it with `false`. `build()` uses it to skip the phone when it sets every device's OS volume to 100%.

**Why that matters:** the volume library looks devices up by *partial* name, and "Phone" is inside "Head**phone**s". 🪤
</details>

### Trait objects (`Box<dyn Trait>`) ✅
**"Some type that implements this trait, found out at runtime."** It lets one `Vec` hold different types, as long as they all fit the same plug. 🔌

<details><summary>▶ More</summary>

A `Vec` needs every item to be the same size, and an `OutputSink` and a `NetworkSink` won't be. So each one lives on the heap, and the `Vec` stores a `Box` pointing at it, plus a pointer to that type's **vtable** (a table of its methods):

```
 sinks: Vec<Box<dyn Sink>>
   [0] ──► OutputSink  + its method table
   [1] ──► NetworkSink + its method table
```

**In Chorus:** `Router.sinks`. The lookup only happens when the engine thread calls a method (volume, mute, the dead-sink sweep). The audio callbacks own their ring buffer ends directly and never go through it.

**Gotcha: write the type on the `Vec`.** With a bare `Vec::new()`, the first `push(Box::new(sink))` makes it a `Vec<Box<OutputSink>>`. Rust can convert one box to `Box<dyn Sink>` as you push it, but not a whole `Vec` afterwards. So: `let mut sinks: Vec<Box<dyn Sink>> = Vec::new();`

**Why do the setters take `&self`, not `&mut self`?** Volume and mute are atomics, which can be changed through a shared reference (**interior mutability**). The audio callback holds its own `Arc` clones of those same atomics.
</details>

### Unit tests (`#[test]`) ✅
**Small functions that run your code with known input and check the output.** `cargo test -p chorus --lib` runs them, no headphones needed.

<details><summary>▶ More</summary>

**In Chorus (`network.rs`):** `volume_is_applied` pushes 20 ms of samples through a `NetworkSink` at half volume and checks they come out halved. `output_is_always_48k` puts 384 kHz audio in and expects 48 kHz out. `chunk_to_bytes` checks the exact bytes a phone receives.

- `#[cfg(test)]` means "only compile this when testing", so it never ends up in the app.
- `rx.recv_timeout(1s)` instead of `recv()`: a broken pump fails the test rather than hanging it.
- **Gotcha: `_sink`, not `_`.** A plain `_` drops the sink immediately, which stops the pump before any audio gets through.
</details>

### Derive macros (`Clone`, `Debug`, `Serialize`) ✅
**`#[derive(...)]` asks the compiler to write the boring trait code for you.**

<details><summary>▶ More</summary>

**In Chorus:** `State`, `SinkState`, and `DeviceInfo` derive `Serialize`, so Tauri can turn them into JSON for the webview. `Chorus` derives `Clone`, because all its fields (`Sender`, `Arc`) are cheap to clone.
</details>

### Deref coercion ✅
**A wrapper type that automatically "becomes" the thing it wraps when you call methods on it.**

<details><summary>▶ More</summary>

`tauri::State<'_, Chorus>` isn't a `Chorus`. It's a wrapper. But it implements `Deref<Target = Chorus>`, so `chorus.set_sink_volume(...)` reaches through it automatically. The same mechanism lets `&String` act as `&str`.
</details>

### Builder pattern ✅
**Configure something step by step with chained method calls, then build it at the end.**

<details><summary>▶ More</summary>

```rust
tauri::Builder::default()
    .manage(chorus)
    .setup(...)
    .invoke_handler(...)
    .run(...)
```

Each call returns the builder, so you can keep chaining. Nothing actually starts until `.run()`.
</details>

### serde ✅
**The library that converts Rust types to and from formats like JSON.** `Serialize` goes Rust → JSON, and `Deserialize` goes JSON → Rust.

<details><summary>▶ More</summary>

Chorus uses both directions:
- **Serialize:** `State` → JSON for the UI (Tauri `emit` / `get_state`).
- **Deserialize (NET-1 step 2):** phone messages like `{"cmd":"set_sink_volume","index":0,"volume":0.3}` become `ClientCmd::SetSinkVolume { index: 0, volume: 0.3 }` in `server.rs`. The enum has `#[derive(Deserialize)]` and `#[serde(tag = "cmd", rename_all = "snake_case")]`: an **internally tagged** enum, where the `"cmd"` field picks the variant and `rename_all` maps `SetSinkVolume` ↔ `"set_sink_volume"`. Variants must use named `{ }` fields. See https://serde.rs/enum-representations.html.

`serde_json::from_str::<ClientCmd>(&text)` does the parsing. The `::<ClientCmd>` is the **turbofish** 🐟: it tells the generic function which type to produce. Bad input (unknown `cmd`, missing field) returns `Err`, which Chorus logs and ignores instead of dropping the connection.
</details>

---

## 6. The engine design: the actor pattern

### Actor ✅
**One thread owns all the tricky stuff, and everyone else sends it messages.** Picture a DJ in a booth: the audience passes request cards through a slot, and only the DJ touches the decks.

<details><summary>▶ More</summary>

```
 UI / Tauri commands                engine thread (the DJ)
 ───────────────────                ──────────────────────
 chorus.set_sink_volume() ─Command─► recv_timeout loop
                                       ├─ owns Router (all cpal streams)
                                       ├─ writes State (the whiteboard)
                                       └─ sends Event ─► announcer ─► UI
 chorus.get_state() ◄──── reads a copy of the whiteboard
```

**Why bother?**
- cpal `Stream`s historically weren't `Send` on every platform. Keeping them all on one thread sidesteps that question entirely.
- One owner means no fights over who changes the router, and no locks around audio objects.
- The `Chorus` handle is just `{ tx: Sender<Command>, state: Arc<Mutex<State>> }`. It's cheap to clone and safe to hand to anyone.

**The maintenance tick** (once per second) is the DJ glancing at the room:
1. **Sweep:** remove sinks whose `dead` flag is set.
2. **Rebuild check:** if the default output device changed, the capture died, or there's no router yet, rebuild.
3. **OS volume check:** if the volume keys changed the source's volume or mute, update State and announce it.
</details>

### Implicit retry ✅
**If a build fails, don't update `source_name`. The next tick will see a mismatch and try again.** No retry counter, no extra code. It retries because nothing changed.

---

## 7. Tauri: the bridge between Rust and JS

### Two programs, one app ✅
**The window is a web page (the webview). The engine is a native Rust program.** They're separate worlds that talk by sending JSON over an IPC bridge.

<details><summary>▶ More</summary>

There are only two directions:

```
              JS (webview)                         Rust (native)
 JS → Rust    invoke("set_sink_volume", {...}) ──► #[tauri::command] fn set_sink_volume
              .then(result)                   ◄─── return value
 Rust → JS    listen("state-changed", cb)     ◄─── handle.emit("state-changed", state)
```

> **`invoke`** = JS asks Rust and gets an answer (a phone call).
> **`emit` / `listen`** = Rust announces, and JS hears it whenever it happens (a radio broadcast).
</details>

### JS → Rust: commands ✅

<details><summary>▶ The pieces</summary>

| Piece | Side | What it does |
|---|---|---|
| `invoke(name, args)` | JS | Calls a Rust command by name and returns a Promise of its return value |
| `#[tauri::command]` | Rust | Macro that generates glue: decode JSON args, call the fn, encode the return value |
| `generate_handler![...]` | Rust | Builds the name → function table. **Also the allow-list:** if it isn't listed, JS can't call it |
| `.invoke_handler(...)` | Rust | Installs that table into the app |
| `.manage(value)` | Rust | Stores a value in Tauri's "keyed by type" registry |
| `tauri::State<'_, T>` | Rust | A command parameter meaning "inject the managed `T` here" (dependency injection) |

**Gotchas:**
- JS arg names are camelCase and Rust params are snake_case. Tauri converts.
- Command names are strings. A typo is a runtime error, not a compile error. 😬
</details>

### Rust → JS: events ✅

<details><summary>▶ The pieces</summary>

| Piece | Side | What it does |
|---|---|---|
| `AppHandle` | Rust | Owned handle to the running app. It's what you emit *through* |
| `use tauri::Emitter;` | Rust | The trait that adds `.emit()` |
| `handle.emit(event, payload)` | Rust | Broadcasts an event with a serializable payload |
| `listen(event, cb)` | JS | Runs `cb` every time the event fires. The data is in `e.payload` |
</details>

### `.setup` and `AppHandle` ✅
**`.setup` runs once, the moment the app exists. It's where Chorus starts the announcer thread.**

<details><summary>▶ More</summary>

- Setup is the **first moment the app exists**. Before it, the builder is only a blueprint.
- Setup gives you `app: &mut App`, a **borrow** that lasts only until setup returns.
- `app.handle()` returns `&AppHandle`, which is *still* a borrow.
- `.clone()` gives an **owned** `AppHandle`. It's cheap (internally an `Arc`), `'static`, and `Send`, so it can be moved into the immortal announcer thread.

```
 setup: app (borrowed) → app.handle() (borrowed) → .clone() (owned) ──move──► announcer thread
```
</details>

### The full Chorus loop ✅

```
 1. page loads ── invoke("get_state") ──► State ──► renderState()           (initial picture)
 2. slider drag ── invoke("set_sink_volume") ──► Chorus ──Command──► engine thread
 3. engine changes something ──Event──► announcer thread
 4. announcer ── emit("state-changed", State) ──► listen(...) ──► renderState()   (live update)
```

The phone runs the same loop with a WebSocket in place of `invoke` and `emit`: see [section 10](#10-the-web-server-stack-net-1).

---

## 8. Networking basics

### IP addresses and ports ✅
**An IP address names a machine. A port names a door on that machine.** `192.168.1.20:7878` means "that computer, door 7878."

<details><summary>▶ More</summary>

| Address | Meaning |
|---|---|
| `127.0.0.1` (localhost) | "This machine only." Your phone can't reach it |
| `0.0.0.0` | "Every network interface I have." Use this so the phone can connect |
| `192.168.x.x`, `10.x.x.x` | Private home/office network addresses (see NAT) |

**Gotcha: `0.0.0.0` is for *listening*, not *visiting*.** A server binds it to mean "accept on any interface." A browser told to go to `http://0.0.0.0:7878` has no single machine to knock on; Windows Chrome refuses with `ERR_ADDRESS_INVALID`. Visit `localhost:7878` on the PC, or `<PC's IPv4 from ipconfig>:7878` from the phone.

**Gotcha: the firewall.** The first time Chorus listens, Windows asks whether to allow it on **Private** and/or **Public** networks. Allow **Private** only: Chorus has no login, so on café Wi-Fi anyone could move your sliders. Your home Wi-Fi must be set to the Private profile, or the phone's connection is silently dropped.
</details>

### NAT and private networks ✅
**Your router hands out private addresses inside your home and shares one public address with the outside world.**

<details><summary>▶ More</summary>

That's why your laptop is `192.168.something`, and why the **phone must be on the same Wi-Fi** for NET-1. From the outside internet, `192.168.1.20` means nothing.
</details>

### Sockets and the system-call dance ✅
**A socket is the OS's handle for one end of a network connection.** Servers and clients make different sequences of calls.

<details><summary>▶ More</summary>

```
        SERVER                              CLIENT
  socket()   "give me a phone"        socket()
  bind()     "my number is :7878"
  listen()   "ringer on"
  accept() ◄────── ring ring ──────── connect()
  send()/recv() ◄═══ conversation ═══► send()/recv()
  close()                             close()
```

Things to remember (from Beej, ch. 5–6):
- `accept()` returns a **new** socket for each client. The listening socket stays at the front desk.
- `send()` may send only part of your data. You have to loop.
- `recv()` returning `0` means **the other side hung up**.
- C servers used `fork()` per client because `accept`/`recv` **block**. Rust servers use an async task per client (§9).

In Rust, `socket` + `bind` + `listen` collapse into `TcpListener::bind("0.0.0.0:7878")`, and axum runs the `accept` loop for you.
</details>

### TCP vs UDP ✅

| | TCP (stream) | UDP (datagram) |
|---|---|---|
| Connection | Yes | No |
| Delivery | Everything arrives, in order | Maybe, in any order, possibly never |
| Analogy | A phone call | Throwing postcards over a wall |
| Chorus uses | **NET-1 and NET-3** (HTTP and WebSocket run on TCP) | Not yet. NET-4 (WebRTC) will use it for audio, where a late packet is worthless |

### HTTP ✅
**Request → response, then done.** The browser asks for `/index.html` and gets it back. The server can never speak first.

<details><summary>▶ More</summary>

That's why HTTP alone can't push live updates to the phone. It has the same limitation as `invoke`, which is why desktop Chorus needed events. Reference: MDN, "An overview of HTTP."

**HTTP vs HTTPS gotcha (hit during NET-1 step 1):** HTTPS is HTTP inside an encrypted (TLS) tunnel, and it needs a certificate. Chorus's server speaks **plain HTTP**. Modern Chrome tries HTTPS first ("Always use secure connections"), and against a plain-HTTP server that fails with *"This site can't provide a secure connection."* Fix: type `http://` explicitly and tap "Continue to site," or turn that setting off. Browsers also ask for **local network / nearby devices** permission before a page may talk to a `192.168.x.x` address. Allow it.
</details>

### WebSocket ✅
**A connection that starts as HTTP, says "let's upgrade," and then stays open so either side can send whenever it wants.**

<details><summary>▶ More</summary>

**The upgrade handshake:**
```
 browser:  GET /ws HTTP/1.1
           Upgrade: websocket            ← "can we switch to a two-way pipe?"
 server:   HTTP/1.1 101 Switching Protocols
           ═══ same TCP connection, now a message pipe in both directions ═══
```
The URL scheme is `ws://` (or `wss://` for the encrypted version), not `http://`.

**In Chorus (`server.rs`), two sockets:**

| Route | Carries | Direction |
|---|---|---|
| `/ws` | JSON text: commands and State | both ways |
| `/audio` | binary audio chunks | PC → phone |

- `.route("/ws", get(ws_handler))` sends upgrade requests to `ws_handler`.
- `ws_handler` calls `ws.on_upgrade(move |socket| handle_socket(...))`. That returns the `101` response right away and saves the closure for when the pipe opens. It needs `move` because the handler has already returned by then.
- `handle_socket` sends the current State, then loops on a `tokio::select!` that waits for the phone's next message *or* the next State broadcast. If `socket.recv()` gives `None` or an error, the browser left (Beej: `recv()` returned 0), so the loop ends. Text messages are parsed into `ClientCmd` and passed to the same `Chorus` methods the Tauri commands use.
- `handle_audio` has the same shape, but forwards audio and only listens to notice when the phone leaves.

Test by hand from a browser console:
```js
ws = new WebSocket("ws://localhost:7878/ws");
ws.send(JSON.stringify({ cmd: "set_sink_volume", index: 0, volume: 0.1 }))
```

```
 phone → PC message  =  the phone's version of invoke
 PC → phone message  =  the phone's version of emit
```

Messages are JSON text:
```
 phone → PC:  {"cmd":"set_sink_volume","index":1,"volume":0.7}
 PC → phone:  {"event":"state-changed","payload":{ ...State... }}
```
</details>

---

## 9. Async Rust

### Why async? ✅
**Servers mostly wait.** Async lets one thread juggle many waiting connections: one waiter serving many tables, instead of one waiter standing beside each table.

### Future ✅
**A value that stands for work that hasn't happened yet.** It's like the numbered token at a food counter: it isn't the food, it's the promise of food.

<details><summary>▶ More</summary>

The `Future` trait basically has one method, `poll`, which means "are you done yet?" It answers either `Pending` ("not yet, wake me later") or `Ready(value)` ("here's your burger").
</details>

### `async` blocks and `async fn` ✅
**`async` doesn't run your code. It packages the code into a pausable struct (a Future).**

<details><summary>▶ More</summary>

- An **`async` block** compiles into an anonymous struct (a little state machine) that implements `Future`. Each `.await` becomes a bookmark where it can pause.
- An **`async fn`** is sugar for a normal function that returns that struct:

```rust
async fn get_number() -> i32 { 42 }
// is the same as
fn get_number() -> impl Future<Output = i32> { async { 42 } }
```

The `-> i32` isn't what you get back right away. It's what the token *eventually* turns into.

**Trace:**

| Step | What happens | Printed? |
|---|---|---|
| `let t = get_number();` | Builds the struct. **Runs none of the body** | nothing |
| `t.await` | The runtime polls it, the body runs, and it returns `Ready(42)` | yes |

⚠️ An async fn called **without** `.await` does *nothing*. Rust warns you: "futures do nothing unless you `.await` or poll them."
</details>

### `.await` ✅
**"Pause me here until this is ready, and let someone else run in the meantime."**

### Runtime (tokio) ✅
**The thing that actually polls futures and decides which paused task to wake up next.** Rust doesn't ship one built in. tokio is the standard choice, and **Tauri already runs tokio internally**.

<details><summary>▶ More</summary>

```
 poll phone A's task → Pending (no bytes yet) → set aside
 poll phone B's task → Pending                → set aside
 poll phone C's task → Ready → handle the slider move
 bytes arrive for A  → poll A again → it resumes from its bookmark
```

- `tauri::async_runtime::spawn(async move { ... })` starts a task on Tauri's tokio runtime.
- `async move` follows the **same rule as threads**: the task might outlive the function that started it, so it must own what it uses.
</details>

### `tokio::sync::broadcast` ✅
**A radio station channel: one sender, many receivers, and every receiver hears every message.** 📻

<details><summary>▶ More</summary>

`mpsc` is many → one. `broadcast` is one → many. Every message is *cloned* for each listener, so the type must be `Clone` (`State` is).

**In Chorus:**
- `lib.rs`: `let (state_tx, _) = broadcast::channel::<State>(16);` The initial receiver is thrown away; nobody's listening yet.
- The announcer thread does `emit` to the window **and** `state_tx.send(state)` for the phones. `send` returns `Err` when there are zero listeners, which is fine, hence `let _ =`.
- `ws_handler` calls `state_tx.subscribe()` **once per phone**, right as it connects: each phone tunes its own radio and hears everything from then on.

**Its two errors:**

| `recv()` returns | Meaning | Chorus does |
|---|---|---|
| `Err(Lagged(n))` | This listener was too slow; the 16-slot buffer wrapped and it missed `n` old messages | Ignore it. Each State is a full snapshot, so the next one fixes everything |
| `Err(Closed)` | Every sender is gone, so the station is off the air (app quitting) | `break` |
</details>

### `tokio::select!` ✅
**Wait on several futures at once and run the branch of whichever finishes first.**

<details><summary>▶ More</summary>

Each phone's task has two things to listen to: the phone (`socket.recv()`) and the radio (`rx.recv()`). Awaiting one blocks the other, so `select!` waits on both:

```rust
loop {
    tokio::select! {
        msg = socket.recv() => { /* phone said something → apply the command */ }
        res = rx.recv()     => { /* State changed → send it to the phone */ }
    }
}
```

- The shape is `name = future => { block }`. Forget the `=>` and you get a cryptic macro error ("no rules expected `}`").
- The branch that loses is **dropped**, not paused. That's safe for both of these: nothing was consumed yet, and the next loop turn starts a fresh wait.
- `break` inside a branch breaks the surrounding `loop`; `select!` itself is not a loop.
</details>

---

## 10. The web server stack (NET-1)

### axum ✅
**A web framework on top of tokio that maps URLs to handler functions.**

<details><summary>▶ More</summary>

```
 Beej, in C                   Rust / axum
 ──────────                   ───────────
 socket + bind + listen  ──►  TcpListener::bind("0.0.0.0:7878")
 accept() loop           ──►  axum::serve(listener, app)
 parse HTTP              ──►  Router: "/" → files, "/ws" → WebSocket
 send()                  ──►  return a value from the handler
 fork() per client       ──►  an async task per client
```

**Extractors:** a handler's *parameters* say what it needs, and axum fills them in. It's the same dependency-injection idea as `tauri::State`:

| Tauri | axum |
|---|---|
| `.manage(chorus)` | `.with_state(app_state)` on the Router |
| `chorus: tauri::State<'_, Chorus>` | `State(app): State<AppState>` (the pattern unpacks the wrapper) |

Other extractors used in Chorus: `WebSocketUpgrade` ("this request wants a WebSocket").

**Gotchas:**
- WebSocket support needs the `ws` cargo feature on axum.
- Two types named `Response`: use `axum::response::Response` (body type filled in), not `axum::http::Response<B>` (generic, so you get "missing generics"). Autocomplete likes to pick the wrong one.
- `chorus::app::State` and `axum::extract::State` clash. `server.rs` renames the engine one on import: `use chorus::app::{Chorus, State as EngineState};`. Same type, local nickname. 🏷️
- `.with_state()` takes **one** value. To hand handlers several things, bundle them in a small `#[derive(Clone)] struct AppState { chorus, state_tx, audio_tx }`.
</details>

### Static file serving ✅
**Handing the existing `desktop/src` files (HTML, CSS, JS) to the phone's browser.** `tower-http`'s `ServeDir` does it in one line.

<details><summary>▶ More</summary>

**In Chorus (`desktop/src-tauri/src/server.rs`):** `.fallback_service(ServeDir::new(dir))`. A request that isn't `/ws` or `/audio` falls through to the **fallback**: a catch-all that looks the path up as a file in `desktop/src` (`/` → `index.html`). The folder path is built at compile time with `concat!(env!("CARGO_MANIFEST_DIR"), "/../src")`, so it works no matter which folder you launch from.

It's started from `.setup` with `tauri::async_runtime::spawn(server::run_server(...))`: calling the async fn builds the Future, `spawn` hands it to Tauri's tokio runtime, and setup carries on without waiting. If `bind` fails (port taken), the server prints an error and returns; the desktop app keeps working.

**Release gotcha:** bundled Tauri apps embed the frontend files *inside the binary*, so the folder won't exist on disk. We'll need to embed or serve them differently for release builds.
</details>

### The NET-1 shape ✅

```
            ┌──────── desktop window: invoke / emit (unchanged)
 Chorus ────┤
 handle     └──────── axum server :7878
                         ├─ GET /        → frontend files
                         └─ /ws (one task per phone)
                              ├─ JSON in  → chorus.set_…() → Command → engine thread
                              └─ JSON out ← broadcast ← announcer ← Event
```

**One State change, end to end:** volume key pressed → the engine's 1 s poll notices → State updated → `Event::StateChanged` → announcer → `emit` (window) + `broadcast` (every phone task) → `select!` wakes → JSON out → `renderState`.

**Smooth repaint (desktop `main.js`):** with an event after *every* change, rebuilding the cards each time would delete the slider under your finger mid-drag. So cards are rebuilt only when the list of device names changes; otherwise values are updated in place, and a slider you touched in the last 500 ms is skipped: the user's finger wins. Mute buttons send `!current.muted` from the latest State and repaint when the echo arrives, so the engine stays the single source of truth.

**Polling vs notifications:** the OS volume is *polled* once a second, so a volume-key press shows up 0–1 s later (like checking the mailbox hourly 📬). The real fix is a doorbell 🔔: Windows `IAudioEndpointVolumeCallback` / macOS `AudioObjectAddPropertyListener`, which call us the instant something changes. On the roadmap.

**The frontend transport layer:** `send(cmd, args)` and `onState(fn)` use `invoke`/`listen` when `window.__TAURI__` exists (desktop), and the WebSocket otherwise (phone). `renderState` doesn't change at all.

<details><summary>▶ How <code>transport.js</code> works</summary>

| | Desktop (`window.__TAURI__` exists) | Phone (plain browser) |
|---|---|---|
| `send(cmd, args)` | `invoke(cmd, args)` | `ws.send(JSON.stringify({ cmd, ...args }))` |
| `onState(fn)` | `invoke("get_state")` + `listen("state-changed")` | `ws.onmessage` → `fn(msg.payload)` if `msg.event === "state-changed"` |

- The WebSocket JSON was designed to **mirror** `invoke`, so `{ cmd, ...args }` (JS *spread*: copy all of `args`' fields in) is the whole translation.
- `ws://${location.host}/ws` points back at whatever address the phone typed, so there's no hardcoded IP.
- No `get_state` on the phone: the server sends the current State the moment a socket connects.
- `ws.onclose = () => setTimeout(connect, 1000)`: reconnect after a lock screen or Wi-Fi blip; the fresh on-connect State catches the page up.
- `main.js` loads with `type="module"`, which is what allows `import { send, onState } from "./transport.js"`.

**JS gotchas we hit:** a typo'd property (`ws.readState`) is just `undefined`, never an error, and `"state_changed"` vs `"state-changed"` silently never matches. Rust would have refused to compile both. Also: `a - b || 0` is `(a - b) || 0`, because `-` binds tighter than `||`; write `a - (b || 0)`.
</details>

<details><summary>▶ Echo lag: why sliders rubber-banded on the phone</summary>

Every slider movement sends a command, and every command makes the engine broadcast a State **echo**. Over Wi-Fi the echoes queue up, so after you let go they keep arriving with *older* values:

```
 sent:    30 35 40 45 50   (release at 50)
 echoes:     30....35....40....45....50   ← slider jumps back to 30 and crawls up 🐌
```

Two fixes, working together:
1. **Throttle with a trailing send** (`transport.js`): at most one message per 50 ms per control (keyed by `cmd + index`), and the latest value is always sent at the end, so the final position is never lost. Fewer messages, shorter echo queue.
2. **Hold after touch** (`main.js`): every `input` event sets `holdUntil = now + 500 ms`, and `setSlider` ignores engine updates until then. Late echoes land during the hold and are ignored; by the time it ends, the engine has caught up. Unlike pointerdown/pointerup tracking, this also survives the `pointercancel` mobile browsers fire mid-drag.
</details>

**Security note:** nothing checks who connects. Anyone on your Wi-Fi can control Chorus and, through `/audio`, listen to whatever the PC is playing. A PIN or token comes later.

---

## 11. Audio to the phone (NET-3)

### The NET-3 shape ✅
```
 pump ─► audio_rx ─► forwarder thread ─► broadcast ─┬─► /audio socket ─► phone 1
                     (chunk → bytes)                └─► /audio socket ─► phone 2
```
It's the same radio-station pattern as State, on its own WebSocket, so audio can't hold up the sliders and only phones that tap "listen" receive it.

### Packing bytes (serialization) ✅
**A WebSocket carries bytes, not structs, so both sides agree on a fixed order.**

<details><summary>▶ More</summary>

```
 bytes 0–3        4–7             8–11       12–15   ...
 sample_rate u32  channels u32    f32        f32
```

- **Little-endian** = smallest byte first: `48000` → `[128, 187, 0, 0]`, because 128 + 187 × 256 = 48000.
- `channels` is widened to `u32` so the header is 8 bytes. JavaScript's `Float32Array` can only start at a position divisible by 4.
- **Why not JSON?** Stereo at 48 kHz is 96,000 numbers a second. Raw is always 4 bytes each.
- `Bytes` is cheap to clone (it bumps a counter, like `Arc`), so a chunk is packed once however many phones listen.
</details>

### Scheduled playback and the jitter buffer ✅
**Chunks arrive unevenly but must play without gaps, so start a little late and line them up end to end.**

<details><summary>▶ More</summary>

```
 arrives:    1  2    3 4      5
 plays:             [ 1 ][ 2 ][ 3 ][ 4 ][ 5 ]
             └100 ms┘
```

`nextTime` in `player.js` is where the last chunk ends.

| Situation | What happens |
|---|---|
| `nextTime` is in the past (ran dry) | restart 100 ms ahead, with an audible gap |
| more than 300 ms queued | drop the chunk, so delay can't keep growing |

**The trade-off:** a bigger cushion survives worse Wi-Fi but plays later.

**Interleaving:** we send `L R L R`, but the browser wants each channel separately, so the player splits them.
</details>

### Boost and the limiter ✅
**Boost multiplies every sample. A limiter catches the ones that would go past 1.0, because a speaker can't play those and they crackle.**

<details><summary>▶ More</summary>

```
 chunk ─► gain (× boost) ─► limiter ─► trim ─► speaker        (at 1x: straight to the speaker)
```

- The limiter is the browser's `DynamicsCompressorNode` with a high `ratio`: above the `threshold`, louder input barely gets louder.
- **Gotcha: a low threshold sounds dirty.** Our first version started squashing at -6 dB (half volume), so at 8x it was working constantly. On a music-like test signal the clean-to-noise ratio was 16 dB; moving the threshold to -1 dB raised it to 42 dB.
- That node also raises the overall volume a little on its own, so `trim` turns it back down.
- Boost raises *everything*, including hiss. Fixing a quiet source is always better.
</details>

### Matching the sample rate ✅
**Run the browser's audio engine at the chunks' own rate.** Otherwise the browser converts every chunk separately, and each join leaves a tiny click, about 50 a second, which sounds like static. `openAudio(sampleRate)` in `player.js` rebuilds the engine when the rate changes. Since NET-4 the chunks are always 48 kHz, which is also what the player starts with.

### Feedback loop gotcha ✅
Listening from a browser on the *same* PC makes Chorus capture its own output and send it round again. The buttons are hidden in the desktop window and on `localhost`, but opening the PC's Wi-Fi address on the PC itself still shows them.

### Which volume sliders reach the phone? ✅
```
 app's own slider ─► Windows mixer ─► [Chorus captures here] ─► Windows volume ─► ears
                                              └─► Phone slider ─► phone's own volume
```
Anything **before** the capture point changes the phone's loudness; the main Windows volume doesn't (measured 2026-12-28 on the Audiocular D07: 66% → 31% left the captured level unchanged). So a quiet phone means something *before* the capture point is turning the music down.

**Gotcha: call ducking.** Windows can lower other apps by 80% during a call (`mmsys.cpl` → Communications → "Do nothing" turns it off), and Discord has its own Attenuation setting. On 2026-12-28 Spotify reached Chorus at a peak of about 0.1 with its slider at 100%, then 0.73 after Discord was closed. Ducking is the likely cause, not a proven one.

---

## 12. Smaller audio for the phone (NET-4)

**Status:** Uncompressed and Low delay both work, and a button on the phone switches between them. `Converter` (= `Framer` + `To48k`) runs in the phone sink's pump thread, and `Encoder` adds an Opus packet to every chunk. Original is planned.

**Why in the engine and not in Tauri?** All audio work lives in the engine, where it can be tested without the app, and both modes start from the same 48 kHz chunks. The pump is a normal thread, so the time-critical audio callbacks aren't slowed down.

### The whole trip
**Cut out 20 ms, convert it to 48 kHz, describe it with Opus, send it.**

<details><summary>▶ More</summary>

![One 20 ms piece of sound from the D07 to the phone, with its size at each step](images/pipeline-20ms.png)

The sizes are for the Audiocular D07 at 384 kHz stereo, with Opus at 256 kbit/s. Packet sizes vary a little; this one was 641 bytes. In total, the Wi-Fi carries about **96 times less** than the D07 produces.

**Three modes:**

| | Low delay | Uncompressed | Original (planned) |
|---|---|---|---|
| Path | `Framer` → `To48k` → `Encoder` → WebRTC | `Framer` → `To48k` → `/audio` WebSocket | no conversion → `/audio` WebSocket |
| Data | ~0.26 Mbit/s | ~3 Mbit/s | ~25 Mbit/s at 384 kHz |
| Bad Wi-Fi | skips a tiny piece | waits, so it may pause | the same, and more likely |

**Why not "Lossless"?** Because converting to 48 kHz drops everything above about 24 kHz. That's beyond human hearing, but it is a loss. Original keeps it, although most phones convert to their own rate anyway. Uncompressed measured 2026-12-30 with the D07 as source: 3.08 Mbit/s, where 384 kHz used to need about 25.
</details>

### Framing: the bucket
**Chunks arrive in uneven sizes, but the next steps need exact ones.** `Framer` pours chunks in, scoops exact pieces out, and keeps the leftovers for next time.

<details><summary>▶ More</summary>

```
 frame_len = sample rate ÷ 50 × channels        (50 pieces a second = 20 ms each)
```

| Source | One speaker | `frame_len` (stereo) |
|---|---|---|
| 384,000 Hz | 7,680 | 15,360 |
| 48,000 Hz | 960 | 1,920 |
| 44,100 Hz | 882 | 1,764 |

`pop_frame()` returns `None` until there's enough, then `drain(..frame_len)` takes the oldest numbers and leaves the rest. `To48k::frame_len()` tells the `Framer` which size to cut, so the maths lives in one place.
</details>

### Resampling
**Change how many samples describe the sound, without changing its pitch or speed.** `To48k` uses the `rubato` crate, because Opus takes 48 kHz at most.

<details><summary>▶ More</summary>

**View 1: as frequencies.** An **FFT** (Fast Fourier Transform) turns samples into a recipe: which frequencies are in the sound, and how strong each is. Cross out everything above about 24 kHz, turn the recipe back into samples, and 960 are enough where there were 7,680.

![The spectrum of 384 kHz audio, with everything above 24 kHz removed](images/resampling-fft.png)

Measured with `rubato`: tones at 1 kHz and 18 kHz came through at full strength, and a 30 kHz tone disappeared.

**View 2: as samples.** The same thing seen from the other side: each output sample is a **weighted average** of the input samples around it. Then the weights slide along by 8 for the next one.

![A weighted average of nearby samples makes each output, then slides by 8](images/resampling-weights.png)

The curve is simplified. The real filter covers far more samples and dips below zero in places.

It adds about 10 ms of delay. A source that is already at 48 kHz skips this step (`inner` is `None`).
</details>

### Opus
**Don't send the samples, send a short description of the sound.** Like saying "a big circle with a small square inside" instead of listing every dot of a drawing.

<details><summary>▶ More</summary>

![The wave becomes frequencies in bands, then a packet with a label, loudness and pattern](images/opus-packet.png)

- **Label** (1 byte): "20 ms, stereo, one frame".
- **Loudness per band:** how strong each range of notes is. Low notes get narrow bands because our ears tell them apart better.
- **Pattern inside each band:** the finer shape. Most of the bytes go here.

A single packet byte means nothing alone; the bytes only describe the sound together. A one-frame packet is never more than 1,276 bytes, so the 1,500-byte `out` buffer always fits it, and `encode` returns only the `n` bytes that were used.

**Lossy** means the phone gets *almost* the same samples back:

![Six samples before and after Opus: close, but not identical](images/opus-lossy.png)

These are real values from a test sound at 256 kbit/s. They were decoded on the PC and lined up, because Opus also adds about 6.5 ms of delay.

**Why `opus-rs`?** It's pure Rust, so no CMake is needed. On the same test sound its quality matched the official C library.
</details>

---

### WebRTC: a phone call for sound ✅
**Browsers don't let a page use plain UDP, but they do offer WebRTC, which runs on top of it.** TCP (`/audio`) waits for lost data. For live sound, skipping 20 ms is better than waiting.

<details><summary>▶ More</summary>

```
 PHONE                                        PC
   │ ── 1. offer, over /ws ─────────────────► │  "I want to receive audio, I speak Opus"
   │ ◄────────────────── 2. answer, over /ws ─ │  "OK. Here's my address and password"
   │ ◄─ 3. knock, knock (UDP) ──────────────► │  does this address work?
   │ ◄═ 4. agree on encryption keys ════════► │
   │ ◄═ 5. an Opus packet every 20 ms ═══════ │  🔊
```

| Step | Official name |
|---|---|
| 1, 2 | **signaling**; the messages are **SDP** |
| 3 | **ICE**; an address we can be reached at is a **candidate** |
| 4 | **DTLS** |
| 5 | **RTP**, encrypted as **SRTP** |

- **Signaling goes over TCP** because it's sent once and must arrive.
- **The phone knocks first.** Browsers usually hide the phone's IP, so the PC learns it from the first packet.
- **`stereo=1`** is added to the offer in `rtc.js`. Browsers decode Opus as mono unless asked.
- **The timestamp counts moments, not numbers:** +960 per 20 ms packet, because left and right play together. A jump of 1,920 tells the phone that one packet is missing.
</details>

### Sans-IO: the brain and the postman ✅
**`str0m` knows the WebRTC rules but never touches the network or the clock.** `rtc::run` does that for it, like a postman for someone who can't leave the house. 📮

<details><summary>▶ More</summary>

```
 loop {
   A. ask the brain "what should I do?"      poll_output()
        Transmit → send this packet            → ask again
        Event    → news: connected, gone...    → ask again
        Timeout  → nothing now, wake me at t   → go to B
   B. wait for whichever comes first         tokio::select!
        a UDP packet   → handle_input(Receive)
        the time is up → handle_input(Timeout)
        a new piece    → writer.write(...)     → comes back encrypted, as a Transmit
 }
```

**Gotchas we hit:**
- `let _ = socket.send_to(...)` without `.await` sends nothing, and `let _ =` hides the compiler's warning.
- `break` leaves only the inner loop, so a finished call needs `return`.
- Bad packets get `continue`, not `?`: anyone on the Wi-Fi can send junk to the port, and that shouldn't end the music.
- Each call gets its own `opus_tx.subscribe()`, made *before* `tokio::spawn`, so the sender isn't moved into the first call.
</details>

### Jitter: why an uneven sender costs delay ✅
**Jitter means packets don't arrive evenly. The browser protects itself by holding back more sound.** Like a bus that sometimes comes after 5 minutes and sometimes after 35: you leave home much earlier. 🚌

<details><summary>▶ More</summary>

The pump used to sleep 20 ms and *then* work, so each lap took longer than 20 ms, and now and then two pieces left at once. Sleeping 5 ms fixed that. The piece size didn't change, because `Framer` still waits for a full 20 ms.

| Pump sleeps | Jitter (PC) | Cushion (PC) | Cushion (Pixel 6a) |
|---|---|---|---|
| 20 ms | 16 ms | 98 ms | 62 ms |
| 5 ms | 3 ms | 69 ms | **30 ms** |

Asking the browser for a smaller cushion (`jitterBufferTarget = 0`) changed nothing. A steadier sender did.

**Where the delay goes in Low delay (partly estimated):** 20 ms to fill a piece + up to 5 ms in the pump + a few ms of Wi-Fi + 30 ms cushion + about 27 ms in the phone = roughly 80 to 90 ms.
</details>

## Further reading

| Topic | Link |
|---|---|
| Sockets, the fun way | Beej's Guide to Network Programming: https://beej.us/guide/bgnet/ |
| Build a web server by hand in Rust | The Rust Book, final chapter: https://doc.rust-lang.org/book/ |
| Async in the Rust Book | https://doc.rust-lang.org/book/ch17-00-async-await.html |
| HTTP | MDN: https://developer.mozilla.org/en-US/docs/Web/HTTP/Overview |
| WebSocket | MDN: https://developer.mozilla.org/en-US/docs/Web/API/WebSockets_API |
| serde enums | https://serde.rs/enum-representations.html |
| tokio | Tutorial: https://tokio.rs/tokio/tutorial |
| axum | Docs: https://docs.rs/axum/latest/axum/ · Examples (`static-file-server`, `websockets`, `chat`): https://github.com/tokio-rs/axum/tree/main/examples |
| Tauri IPC | https://v2.tauri.app/develop/calling-rust/ |
| Web Audio | MDN: https://developer.mozilla.org/en-US/docs/Web/API/Web_Audio_API |
