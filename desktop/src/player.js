const LEAD = 0.1;      // start 100 ms late, to absorb Wi-Fi hiccups
const MAX_LEAD = 0.3;  // more than 300 ms queued? drop chunks to catch up

const btn = document.querySelector("#listen-btn");

// Boost: music often reaches us quiet, and phone speakers need a strong signal
const boostBtn = document.querySelector("#boost-btn");
const BOOSTS = [1, 2, 4, 8];
let boost = BOOSTS.includes(Number(localStorage.getItem("boost"))) ? Number(localStorage.getItem("boost")) : 1;

let ctx = null;     // the phone's audio engine
let gain = null;    // multiplies the samples by `boost`, then feeds the limiter
let ws = null;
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

function start() {
  openAudio(48000); // the usual rate; playChunk() corrects it if needed

  ws = new WebSocket(`ws://${location.host}/audio`);
  ws.binaryType = "arraybuffer";
  ws.onmessage = (e) => playChunk(e.data);
  ws.onclose = stop;
  btn.textContent = "⏹ Stop";
}

function stop() {
  ws.onclose = null;
  ws.close();
  ctx.close();
  ws = null;
  ctx = null;
  gain = null;
  btn.textContent = "🔊 Tap to listen";
}

// Only on phones: on this PC, Chorus would capture its own playback and echo
const onThisPc = window.__TAURI__ || ["localhost", "127.0.0.1"].includes(location.hostname);
if (!onThisPc) {
  btn.hidden = false;
  btn.onclick = () => (ws ? stop() : start());

  const showBoost = () => (boostBtn.textContent = `Boost: ${boost}x`);
  showBoost();
  boostBtn.hidden = false;
  boostBtn.onclick = () => {
    boost = BOOSTS[(BOOSTS.indexOf(boost) + 1) % BOOSTS.length]; // 1 -> 2 -> 4 -> 8 -> 1
    localStorage.setItem("boost", boost);
    if (gain) gain.gain.value = boost;
    showBoost();
  };
}
