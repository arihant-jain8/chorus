const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

function pct(v) {
  return Math.round(v * 100) + "%";
}

// ---------- shared state ----------
let current = null;   // the latest State from the engine (source of truth)
let sinkKey = "";     // which sinks the cards were built for, e.g. "TOBIII|MacBook Air Speakers"

// ---------- helpers ----------
// Remember when a slider is being dragged, so updates don't yank it away from the user
function trackDrag(slider) {
  slider.addEventListener("pointerdown", () => (slider.dataset.dragging = "1"));
  const end = () => (slider.dataset.dragging = "");
  slider.addEventListener("pointerup", end);
  slider.addEventListener("pointercancel", end);
  slider.addEventListener("change", end); // fires when the drag is released
}

function setSlider(slider, percentEl, v) {
  if (slider.dataset.dragging === "1") return; // user is holding it: their finger wins
  slider.value = v;
  percentEl.textContent = pct(v);
}

function setMute(btn, muted) {
  btn.textContent = muted ? "🔇" : "🔊";
  btn.classList.toggle("muted", muted);
}

// ---------- source (built once, in the HTML) ----------
const sourceNameEl = document.querySelector("#source-name");
const sourceVolumeEl = document.querySelector("#source-volume");
const sourcePercentEl = document.querySelector("#source-percent");
const sourceMuteEl = document.querySelector("#source-mute");

trackDrag(sourceVolumeEl);

sourceVolumeEl.oninput = (e) => {
  const v = Number(e.target.value);
  sourcePercentEl.textContent = pct(v);
  invoke("set_source_volume", { volume: v });
};

sourceMuteEl.onclick = () => {
  if (!current) return;
  invoke("set_source_mute", { muted: !current.source_muted }); // the event will repaint the button
};

// ---------- sinks ----------
const sinksEl = document.querySelector("#sinks");

// Build the cards from scratch: ONLY when the list of sinks changes
function buildSinks(sinks) {
  sinksEl.innerHTML = "";

  sinks.forEach((sink, i) => {
    const cardEl = document.createElement("div");
    cardEl.className = "card";

    const topEl = document.createElement("div");
    topEl.className = "card-top";

    const iconEl = document.createElement("span");
    iconEl.className = "icon";
    iconEl.textContent = "🎧";

    const nameEl = document.createElement("span");
    nameEl.className = "device-name";
    nameEl.textContent = sink.name;

    topEl.append(iconEl, nameEl);

    const controlsEl = document.createElement("div");
    controlsEl.className = "controls";

    const sliderEl = document.createElement("input");
    sliderEl.type = "range";
    sliderEl.className = "volume-slider";
    sliderEl.min = 0;
    sliderEl.max = 1;
    sliderEl.step = 0.01;

    const percentEl = document.createElement("span");
    percentEl.className = "percent";

    const muteEl = document.createElement("button");
    muteEl.className = "mute-btn";

    trackDrag(sliderEl);

    sliderEl.oninput = (e) => {
      const v = Number(e.target.value);
      percentEl.textContent = pct(v);
      invoke("set_sink_volume", { index: i, volume: v });
    };

    muteEl.onclick = () => {
      if (!current || !current.sinks[i]) return;
      invoke("set_sink_mute", { index: i, muted: !current.sinks[i].muted });
    };

    controlsEl.append(sliderEl, percentEl, muteEl);
    cardEl.append(topEl, controlsEl);
    sinksEl.appendChild(cardEl);
  });
}

// Update the existing cards in place: volume, %, mute
function updateSinks(sinks) {
  const cards = sinksEl.querySelectorAll(".card");
  sinks.forEach((sink, i) => {
    const card = cards[i];
    if (!card) return;
    setSlider(card.querySelector(".volume-slider"), card.querySelector(".percent"), sink.volume);
    setMute(card.querySelector(".mute-btn"), sink.muted);
  });
}

// ---------- the one function every State goes through ----------
function renderState(state) {
  current = state;

  sourceNameEl.textContent = state.source_name;
  setSlider(sourceVolumeEl, sourcePercentEl, state.source_volume);
  setMute(sourceMuteEl, state.source_muted);

  const key = state.sinks.map((s) => s.name).join("|");
  if (key !== sinkKey) {   // the list of devices changed → rebuild the cards
    buildSinks(state.sinks);
    sinkKey = key;
  }
  updateSinks(state.sinks); // always: fill in the current values
}

// first paint: ask once for the current state
invoke("get_state").then(renderState);

// after that, repaint whenever the engine announces a change
listen("state-changed", (event) => renderState(event.payload));