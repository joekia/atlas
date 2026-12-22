"use strict";

// ---- The waveform
//
// How loud the song is from its start to its end, measured by the engine from the song itself. It grows as
// the song arrives: what has come is drawn, and the rest is a plain line until then. Nothing is drawn that
// looks like a waveform and is not one. The slider lies over it unseen and does the seeking.
//
// `loud` is what the engine told last, and `seconds` how much of the song that is (null for all of it).
// `bars` are the heights that is drawn as, and `from` the heights they grow from since `since`.
const wave = { id: "", loud: [], seconds: 0, bars: [], from: [], since: 0, moving: 0, timer: 0, drawn: "" };
const GROW = 280;

// Asks for the waveform of the song on the bar, when that is another song now, and says whether it is.
function followWave(song) {
  const id = song ? song.id : "";
  if (id === wave.id) return false;
  clearTimeout(wave.timer);
  Object.assign(wave, { id, loud: [], seconds: 0, bars: [], from: [] });
  if (id) askWave(id, 120);
  return true;
}

// Asks again until all of it is here: soon while it grows, and less and less often while nothing comes.
async function askWave(id, pause) {
  let got;
  try {
    got = await tauri.core.invoke("waveform", { id });
  } catch (why) {
    got = { state: "none", why };
  }
  if (id !== wave.id) return;
  if (got.state === "none") {
    note(`waveform: none for this song. ${got.why || ""}`);
    return;
  }
  const seconds = got.state === "here" ? null : got.seconds || 0;
  const more = seconds !== wave.seconds;
  if (more) {
    Object.assign(wave, { loud: got.loud, seconds, from: waveHeights(), bars: [], since: performance.now() });
    drawTime();
    // The bars get to their height even when the window draws no frames for a while.
    setTimeout(drawTime, GROW + 20);
  }
  if (got.state !== "here") {
    wave.timer = setTimeout(askWave, pause, id, more ? 250 : Math.min(pause * 1.5, 2000));
  }
}

// One bar for every 3 points of the width that the song has arrived for, 0 to 1: how loud the slices that fall
// in it are together (the root of their mean square), against the loudest bar.
function waveBars(width, length) {
  const { loud, seconds } = wave;
  const all = Math.floor((width + 1) / 3);
  const share = seconds === null ? 1 : length > 0 ? Math.min(1, seconds / length) : 0;
  const count = loud.length ? Math.floor(all * share) : 0;
  if (wave.bars.length !== count) {
    const bars = Array.from({ length: count }, (unused, at) => {
      const from = Math.floor((at * loud.length) / (all * share));
      const part = loud.slice(from, Math.max(from + 1, Math.floor(((at + 1) * loud.length) / (all * share))));
      return Math.sqrt(part.reduce((sum, one) => sum + one * one, 0) / part.length);
    });
    const loudest = Math.max(1, ...bars);
    wave.bars = bars.map((one) => one / loudest);
  }
  return wave.bars;
}

// How tall the bars are at this moment: on their way from what was drawn to what the engine told last.
function waveHeights() {
  const done = waveReduced.matches ? 1 : Math.min(1, (performance.now() - wave.since) / GROW);
  const eased = 1 - (1 - done) ** 3;
  return wave.bars.map((to, at) => (wave.from[at] || 0) + (to - (wave.from[at] || 0)) * eased);
}
const waveReduced = matchMedia("(prefers-reduced-motion: reduce)");

// Draws the waveform with what has been heard brighter and a mark where the song is.
function drawScale(length, at) {
  byId("seek").setAttribute("aria-valuetext", clock(at) + " of " + clock(length));
  const canvas = byId("wave");
  const { clientWidth: width, clientHeight: height } = canvas;
  if (!width || !height) return;
  const ratio = window.devicePixelRatio || 1;
  const here = length > 0 ? Math.max(0, Math.min(1, at / length)) * width : 0;
  const count = waveBars(width, length).length;
  const growing = count > 0 && !waveReduced.matches && performance.now() - wave.since < GROW;
  // Nothing is drawn again until the mark has moved by a dot of the screen, or while the bars still grow.
  const now = [wave.id, wave.since, growing, count, width, height, ratio, length > 0, Math.round(here * ratio)].join();
  if (growing && !wave.moving) {
    wave.moving = requestAnimationFrame(() => {
      wave.moving = 0;
      drawTime();
    });
  }
  if (now === wave.drawn && !growing) return;
  wave.drawn = now;
  canvas.width = Math.round(width * ratio);
  canvas.height = Math.round(height * ratio);
  const pen = canvas.getContext("2d");
  pen.scale(ratio, ratio);
  const middle = height / 2;
  const bar = (x, wide, tall, colour) => {
    pen.fillStyle = colour;
    pen.fillRect(x, middle - tall / 2, wide, tall);
  };
  const [heard, ahead] = ["#f1f4f8", "#717882"];
  waveHeights().forEach((loud, at) => {
    bar(at * 3, 2, Math.max(1, loud * (height - 2)), at * 3 + 1 <= here ? heard : ahead);
  });
  // The rest of the song is not here yet.
  const rest = count * 3;
  if (rest < width - 2) {
    bar(rest, width - rest, 1, "#5a6069");
    if (here > rest) bar(rest, here - rest, 1, heard);
  }
  if (length > 0) bar(Math.min(width - 2, Math.max(0, here - 1)), 2, height - 2, "#ffca85");
}

function paintVolume(value) {
  const input = byId("volume");
  input.parentElement.style.setProperty("--angle", (-135 + 2.7 * value) + "deg");
  input.setAttribute("aria-valuetext", value + "%");
  // play::decibels uses cubic gain. The fallback media element is linear.
  const power = loaded ? 20 : 60;
  const level = value ? (power * Math.log10(value / 100)).toFixed(1) + " dB" : "Muted";
  byId("volume-value").textContent = level;
}

function connectPlayer() {
  // The bar's width changes with the window, also while nothing plays, and the bar can come back into sight.
  new ResizeObserver(() => drawTime()).observe(byId("wave"));
  const toggle = byId("toggle-queue");
  sign("toggle-queue", "queue", "Queue");
  let moving = 0;
  toggle.addEventListener("click", () => {
    const root = byId("page");
    // It slides for its own key. Another page, or these pages loaded again, find it where it is at once.
    root.classList.add("queue-moves");
    clearTimeout(moving);
    moving = setTimeout(() => root.classList.remove("queue-moves"), 500);
    // Orbits opens full width. Keep the listening queue and other pages' preference intact.
    if (root.classList.contains("on-map")) {
      toggle.setAttribute("aria-expanded", String(root.classList.toggle("map-queue")));
      return;
    }
    const closed = root.classList.toggle("queue-closed");
    toggle.setAttribute("aria-expanded", String(!closed));
    if (!closed && matchMedia("(max-width: 900px)").matches) {
      byId("side").scrollIntoView({ block: "start" });
    }
  });
  const signal = byId("signal-path");
  document.addEventListener("pointerdown", event => {
    if (!signal.contains(event.target)) signal.open = false;
  });
  signal.addEventListener("keydown", event => {
    if (event.key === "Escape" && signal.open) {
      event.stopPropagation();
      signal.open = false;
      signal.querySelector("summary").focus();
    }
  });

  // Keep fractional steps across pointer moves. The face never follows the pointer.
  const input = byId("volume");
  const wheel = input.parentElement;
  let grip;
  paintVolume(Number(input.value));
  input.addEventListener("pointerdown", event => {
    if (event.button !== 0 || !event.isPrimary || grip) return;
    event.preventDefault();
    input.focus({ preventScroll: true });
    input.setPointerCapture(event.pointerId);
    grip = { id: event.pointerId, x: event.clientX, value: Number(input.value) };
    wheel.classList.add("held");
  });
  input.addEventListener("pointermove", event => {
    if (!grip || grip.id !== event.pointerId) return;
    const delta = (event.clientX - grip.x) * 100 / (event.shiftKey ? 1200 : 240);
    grip.x = event.clientX;
    grip.value = Math.max(0, Math.min(100, grip.value + delta));
    if (Math.round(grip.value) !== Number(input.value)) setVolume(grip.value);
  });
  function release(event) {
    if (!grip || (event.type !== "blur" && grip.id !== event.pointerId)) return;
    const { id } = grip;
    grip = null;
    wheel.classList.remove("held");
    if (input.hasPointerCapture(id)) input.releasePointerCapture(id);
  }
  for (const event of ["pointerup", "pointercancel", "lostpointercapture"]) input.addEventListener(event, release);
  window.addEventListener("blur", release);
  input.addEventListener("dblclick", () => setVolume(100));
}
