// The art on top of the panel of a new version (Joey, Jan 2, 2027, on the third draft: "Waveform, you can make it more faint, and
// you can follow the music", then "Yes, build it"). The bars are the song that plays, with the waveform that the player bar has
// (player.js): the middle is now, to its left is what was heard, to its right what comes. The number of the release is a ghost
// that the song lights where its bars reach. A finger swells the bars, and a press is a beat that runs outward. Neither changes the
// song.
//
// Nothing playing is a plain line, and so is what has not arrived of a song. While nothing moves nothing is drawn, and with less
// motion asked for it is one picture that stands.
"use strict";

// The same numbers in every version of ATLAS. In px: from one bar to the next, how wide one is, and how far a finger reaches.
const ART_STEP = 4, ART_BAR = 2.4, ART_REACH = 102;
// In ms: a beat, the way back after a finger, the opening, and how soon a bar has the height that the song gives it.
const ART_BEAT = 590, ART_BACK = 660, ART_OPENS = 480, ART_SOON = 90;
// The seconds of the song in one bar, and how high the loudest one goes, as a part of the field.
const ART_SECONDS = 0.2, ART_TALL = 0.34;
// How strong the number is where the song lights it and where it does not, and the bars behind the middle and before it.
const ART_LIT = 0.54, ART_GHOST = 0.07, ART_HEARD = 0.2, ART_AHEAD = 0.115;
const ART_GREY = "236 235 231", ART_CANARY = "250 149 35";
// From 0 to 1, slow at both ends.
const artEase = (way) => ((way) => way * way * (3 - 2 * way))(Math.min(1, Math.max(0, way)));

// Of the panel that is open, or null. For each bar: `high` is how high the song has it, `swell` how much the finger adds, and
// `number` the pieces of it, from top to foot, that are in the number.
let art = null;

// The place for it in the panel. It is drawn once that is on show, and anew when the field gets another size.
function artPlace(number) {
  const place = el("div", "release-art"), canvas = el("canvas"), name = el("span", "ma-label", updates.canary ? "Canary" : "Update");
  const own = { place, canvas, pen: canvas.getContext("2d"), tone: updates.canary ? ART_CANARY : ART_GREY, number: String(number || ""), calm: isCalm(), bars: [], beats: [], finger: null, held: false, at: 0, told: null, since: 0, loud: 0, began: 0, last: 0 };
  name.style.color = `rgb(${own.tone})`;
  place.setAttribute("aria-hidden", "true");
  place.append(canvas, name);
  if (!own.calm) artTouched(own);
  // A canvas does not wait for its letters.
  document.fonts.load('700 100px "Agency FB"').catch(() => {}).then(() => new ResizeObserver(() => own === art && artFits()).observe(place));
  art = own;
  return place;
}

// A newer version took its place while the panel is open.
function artNumber(number) {
  if (!art || art.number === String(number)) return;
  art.number = String(number);
  artFits();
}

// ---- The picture

function artFits() {
  const { canvas, pen, number: words } = art, { clientWidth: wide, clientHeight: high } = canvas, sharp = Math.min(2, devicePixelRatio || 1);
  if (!wide || !high) return;
  [canvas.width, canvas.height] = [Math.round(wide * sharp), Math.round(high * sharp)];
  pen.setTransform(sharp, 0, 0, sharp, 0, 0);
  const paper = Object.assign(document.createElement("canvas"), { width: wide, height: high }).getContext("2d", { willReadFrequently: true });
  paper.font = `700 ${high * 0.9}px "Agency FB"`;
  paper.textAlign = "center";
  const { actualBoundingBoxAscent: up, actualBoundingBoxDescent: down } = paper.measureText(words);
  paper.fillText(words, wide / 2, (high + up - down) / 2);
  const { data } = paper.getImageData(0, 0, wide, high);
  // On whole dots of the screen, so that no bar is blurred.
  const dot = (px) => Math.round(px * sharp) / sharp;
  art.bars = Array.from({ length: Math.ceil(wide / ART_STEP) }, (unused, nth) => {
    const middle = Math.min(wide - 1, (nth + 0.5) * ART_STEP), number = [];
    for (let y = 0, from = -1; y <= high; y += 1) {
      const inside = y < high && data[4 * (y * wide + Math.floor(middle)) + 3] > 127;
      if (inside && from < 0) from = y;
      if (!inside && from >= 0) number.push([from, y]), (from = -1);
    }
    return { middle, left: dot(middle - ART_BAR / 2), number, high: 0, swell: 0 };
  });
  art.bar = dot(ART_BAR);
  artMoves(performance.now(), true);
  artGoes();
}

// How loud the song is at a moment of it, 0 to 1. Before its start, after its end and where it has not arrived there is nothing.
function loudAt(at, length) {
  const { loud, seconds } = wave, here = seconds ?? length;
  if (!loud.length || at < 0 || at >= here) return 0;
  const place = Math.max(0, (at / here) * loud.length - 0.5), from = Math.floor(place), next = loud[Math.min(from + 1, loud.length - 1)];
  return (loud[from] + (next - loud[from]) * (place - from)) / 255;
}

// Brings everything on to where it is `now` and draws it. Says whether it has to go on. `stands`: without a way there.
function artMoves(now, stands = false) {
  const { canvas, bars, beats, finger, calm } = art, wide = canvas.clientWidth, length = timeOnBar().length, passed = art.last ? Math.max(0, now - art.last) : 16;
  const nears = (is, goal, time) => (stands ? goal : is + (goal - is) * (1 - Math.exp(-passed / time)));
  const goes = artClock(now, passed, stands);
  art.last = now;
  art.began ||= now;
  while (beats.length && now - beats[0].from >= ART_BEAT) beats.shift();
  const opened = calm ? 1 : (now - art.began) / ART_OPENS, was = art.loud;
  art.loud = nears(was, loudAt(art.at, length), 110);
  let change = Math.abs(art.loud - was);
  bars.forEach((bar, nth) => {
    const { high, swell } = bar, near = finger === null ? 0 : Math.max(0, 1 - Math.abs(bar.middle - finger) / ART_REACH) ** 2 * (art.held ? 0.5 : 0.26);
    // (the power sets the loud apart from the less loud: in a song of today all of it is loud)
    bar.high = nears(high, loudAt(art.at + (nth + 0.5 - bars.length / 2) * ART_SECONDS, length) ** 2.4, ART_SOON);
    bar.swell = nears(swell, near, near > swell ? 60 : ART_BACK / 4);
    change = Math.max(change, Math.abs(bar.high - high), Math.abs(bar.swell - swell));
    const beat = beats.reduce((sum, { x, from }) => {
      const age = Math.max(0, now - from) / ART_BEAT;
      return sum + 0.4 * artEase(age / 0.12) * (1 - age) * Math.exp(-(((Math.abs(bar.middle - x) - age * wide * 0.7) / 26) ** 2));
    }, 0);
    bar.now = bar.high * artEase((opened - (bar.middle / wide) * 0.55) / 0.45) + bar.swell + beat;
  });
  drawArt();
  return !calm && (goes || beats.length > 0 || opened < 1 || change > 0.0005);
}

// Where the song is. The player says it four times a second. In between it goes on by itself, and what is off is taken up bit by
// bit. A song that is paused stands at once where it was drawn last.
function artClock(now, passed, stands) {
  const device = farHeld(), goes = device ? farGoes(farShown(device)) : playing.moves, { at } = timeOnBar();
  if (at !== art.told) [art.told, art.since] = [at, now];
  const there = at + (goes ? Math.min(CLOCK_WAITS, (now - art.since) / 1000) : 0), by = art.at + (goes ? passed / 1000 : 0), off = there - by;
  if (stands || Math.abs(off) > (goes ? 1 : 0.3)) art.at = there;
  else if (goes) art.at = by + off * (1 - Math.exp(-passed / 300));
  return goes;
}

function drawArt() {
  const { canvas, pen, tone, bars, bar: wide } = art, { clientWidth: whole, clientHeight: field } = canvas, middle = field / 2;
  const tall = (bar) => Math.max(0.5, Math.min(middle - 5, bar.now * field * ART_TALL)), plays = wave.loud.length > 0;
  pen.clearRect(0, 0, whole, field);
  pen.fillStyle = `rgb(${ART_GREY})`;
  for (const bar of bars) {
    // To both ends they fade away.
    const ends = artEase(Math.min(bar.middle, whole - bar.middle) / whole / 0.16);
    pen.globalAlpha = (plays && bar.middle < whole / 2 ? ART_HEARD : ART_AHEAD) * (0.25 + 0.75 * ends);
    pen.fillRect(bar.left, middle - tall(bar), wide, 2 * tall(bar));
  }
  for (const bar of bars.filter(({ number }) => number.length)) {
    pen.globalAlpha = ART_GHOST;
    pen.fillStyle = `rgb(${tone})`;
    for (const [from, to] of bar.number) pen.fillRect(bar.left, from, wide, to - from);
    // Strongest at the middle, and more while the song is loud.
    const [top, foot] = [middle - tall(bar), middle + tall(bar)];
    if (foot - top < 4) continue;
    const light = pen.createLinearGradient(0, top, 0, foot);
    for (const [at, much] of [[0, 0.1], [0.3, 0.85], [0.5, 1], [0.7, 0.85], [1, 0.1]]) light.addColorStop(at, `rgb(${tone} / ${much})`);
    pen.globalAlpha = ART_LIT * (0.5 + 0.5 * art.loud);
    pen.fillStyle = light;
    for (const [from, to] of bar.number) if (from < foot && to > top) pen.fillRect(bar.left, Math.max(from, top), wide, Math.min(to, foot) - Math.max(from, top));
  }
  pen.globalAlpha = 1;
}

// ---- When it moves

// Called when something may have changed: where the song is (`drawTime`), a finger, and the window that is on show again.
function artGoes() {
  if (art?.bars.length && !art.calm && !document.hidden) inStep(artStep, 0);
}
document.addEventListener("visibilitychange", artGoes);

// In the frames of whatever else moves with the music (sung.js).
function artStep(now) {
  if (!byId("ask").open || !art?.place.isConnected) art = null;
  else if (!document.hidden && artMoves(now)) inStep(artStep, 0);
  // After a rest it begins anew from where it stands.
  else art.last = 0;
}

function artTouched(own) {
  const { place } = own, on = (name, does) => place.addEventListener(name, (event) => {
    does(event);
    artGoes();
  });
  const where = (event) => event.clientX - place.getBoundingClientRect().left;
  on("pointerdown", (event) => {
    if (event.button) return;
    // It stays with the art until it is let go, so none of the panel's keys hears of it.
    place.setPointerCapture(event.pointerId);
    Object.assign(own, { finger: where(event), held: true });
    own.beats.push({ x: own.finger, from: performance.now() });
  });
  on("pointermove", (event) => (own.finger = where(event)));
  on("pointerup", () => (own.held = false));
  for (const name of ["pointerleave", "pointercancel"]) on(name, () => Object.assign(own, { finger: null, held: false }));
  // Return is still Update, and no words are picked on the way.
  place.addEventListener("mousedown", (event) => event.preventDefault());
}
