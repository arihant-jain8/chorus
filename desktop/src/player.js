import { openCall } from "./rtc.js";

const LEAD = 0.1;      // start 100 ms late, to absorb Wi-Fi hiccups
const MAX_LEAD = 0.3;  // more than 300 ms queued? drop chunks to catch up

const btn = document.querySelector("#listen-btn");

// Boost: music often reaches us quiet, and phone speakers need a strong signal
const boostBtn = document.querySelector("#boost-btn");
const BOOSTS = [1, 2, 4, 8];
let boost = BOOSTS.includes(Number(localStorage.getItem("boost"))) ? Number(localStorage.getItem("boost")) : 1;

// Mode: how the audio travels to this phone
const modeBtn = document.querySelector("#mode-btn");
const MODES = { full: "Uncompressed", low: "Low delay" };
let mode = localStorage.getItem("mode") === "low" ? "low" : "full";

let ctx = null;     // the phone's audio engine
let gain = null;    // multiplies the samples by `boost`, then feeds the limiter
let live = null;    // Low delay only: the sound coming out of the call
let hangUp = null;  // closes the current connection
let call = null;    // Low delay only: the WebRTC connection
let nextTime = 0;   // when the next chunk should start

function playChunk(data) {
  // unpack the box: the same layout as to_bytes()
  const view = new DataView(data);
  const sampleRate = view.getUint32(0, true); // true = little-endian
  const channels = view.getUint32(4, true);
  const samples = new Float32Array(data, 8);  // everything after the header
  const frames = samples.length / channels;
  if (ctx.sampleRate !== sampleRate) openAudio(sampleRate);

  // we send L R L R..., the browser wants LL... and RR... separately
  const buffer = ctx.createBuffer(channels, frames, sampleRate);
  for (let ch = 0; ch < channels; ch++) {
    const out = buffer.getChannelData(ch);
    for (let i = 0; i < frames; i++) out[i] = samples[i * channels + ch];
  }

  const now = ctx.currentTime;
  if (nextTime < now) nextTime = now + LEAD;  // first chunk, or we ran dry
  if (nextTime > now + MAX_LEAD) return;      // too far behind: skip this one

  const source = ctx.createBufferSource();
  source.buffer = buffer;
  source.connect(boost > 1 ? gain : ctx.destination); // 1x = untouched
  source.start(nextTime);
  nextTime += buffer.duration;
}

// (Re)build the audio engine at the chunks' own sample rate. If the rates differ,
// every chunk is converted separately and the joins add noise.
function openAudio(sampleRate) {
  if (ctx) ctx.close();
  ctx = new AudioContext({ sampleRate });
  ctx.resume();
  nextTime = 0;

  // boosted chunks -> gain -> limiter -> trim -> speaker
  // The limiter only touches peaks close to 1.0; pushing down more than that sounds dirty.
  const limiter = new DynamicsCompressorNode(ctx, { threshold: -1, knee: 0, ratio: 20, attack: 0.003, release: 0.1 });
  const trim = ctx.createGain();
  trim.gain.value = 0.94; // undo the small volume rise the browser's limiter adds
  gain = ctx.createGain();
  gain.gain.value = boost;
  gain.connect(limiter).connect(trim).connect(ctx.destination);
}

// 1x goes straight to the speaker, anything louder through the limiter
function routeLive() {
  live.disconnect();
  live.connect(boost > 1 ? gain : ctx.destination);
}

// Uncompressed: 48 kHz samples over /audio, played chunk by chunk
function startChunks() {
  const ws = new WebSocket(`ws://${location.host}/audio`);
  ws.binaryType = "arraybuffer";
  ws.onmessage = (e) => playChunk(e.data);
  ws.onclose = stop;
  return () => { ws.onclose = null; ws.close(); };
}

// Low delay: a WebRTC call
function startCall() {
  before = { delay: 0, count: 0 };
  let pc = null;
  let over = false;
  const lost = () => { if (!over) stop(); };
  const el = new Audio(); // Chrome only delivers the sound if an element plays it too
  el.muted = true;

  openCall((stream) => {
    if (over) return;
    el.srcObject = stream;
    el.play().catch(() => {});
    live = ctx.createMediaStreamSource(stream);
    routeLive();
  }, lost).then((p) => (over ? p.close() : (call = pc = p)), lost);

  return () => { over = true; pc?.close(); el.srcObject = null; live = null; call = null; };
}

function start() {
  openAudio(48000); // the usual rate; playChunk() corrects it if needed
  hangUp = mode === "low" ? startCall() : startChunks();
  btn.textContent = "⏹ Stop";
}

function stop() {
  hangUp();
  ctx.close();
  hangUp = null;
  ctx = null;
  gain = null;
  btn.textContent = "🔊 Tap to listen";
}

// Where does the delay come from? A small readout, updated every second
const info = document.createElement("p");
let before = { delay: 0, count: 0 };

async function showDelay() {
  if (!ctx) { info.textContent = ""; return; }
  const ms = (seconds) => Math.round(seconds * 1000);
  let waiting = Math.max(0, nextTime - ctx.currentTime); // Uncompressed: what's queued up

  if (call) {
    waiting = 0;
    (await call.getStats()).forEach((s) => {
      if (s.type !== "inbound-rtp" || !s.jitterBufferEmittedCount) return;
      const count = s.jitterBufferEmittedCount - before.count;
      if (count > 0) waiting = (s.jitterBufferDelay - before.delay) / count;
      before = { delay: s.jitterBufferDelay, count: s.jitterBufferEmittedCount };
    });
    if (!ctx) return; // stopped while we were asking
  }
  info.textContent = `${MODES[mode]}: browser cushion ${ms(waiting)} ms, ` +
    `phone output ${ms(ctx.baseLatency || 0)} + ${ms(ctx.outputLatency || 0)} ms, ${ctx.sampleRate} Hz`;
}

// Only on phones: on this PC, Chorus would capture its own playback and echo
const onThisPc = window.__TAURI__ || ["localhost", "127.0.0.1"].includes(location.hostname);
if (!onThisPc) {
  btn.hidden = false;
  document.querySelector(".app-header").after(info);
  setInterval(showDelay, 1000);
  btn.onclick = () => (ctx ? stop() : start());

  const showBoost = () => (boostBtn.textContent = `Boost: ${boost}x`);
  showBoost();
  boostBtn.hidden = false;
  boostBtn.onclick = () => {
    boost = BOOSTS[(BOOSTS.indexOf(boost) + 1) % BOOSTS.length]; // 1 -> 2 -> 4 -> 8 -> 1
    localStorage.setItem("boost", boost);
    if (gain) gain.gain.value = boost;
    if (live) routeLive();
    showBoost();
  };

  const showMode = () => (modeBtn.textContent = `Mode: ${MODES[mode]}`);
  showMode();
  modeBtn.hidden = false;
  modeBtn.onclick = () => {
    mode = mode === "low" ? "full" : "low";
    localStorage.setItem("mode", mode);
    showMode();
    if (ctx) { stop(); start(); } // already listening? reconnect in the new mode
  };
}
