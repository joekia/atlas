// The volume, as ATLAS's own knob: black and fluted, with a cap of spun metal, and round its foot one ring of light that fills as
// it is turned and gets stronger to the right. The light has the colour of the cover that plays.
//
// Joey, Dec 31, 2026: "Let's do Option 2 and have the dial light up based off the album cover", and before that "something that
// looks like it's been carried over the versions but stays as the stable unique feature of the app". So it is the same in both
// looks. The numbers are docs/VOLUME.md's, which the Mac, the iPhone and the iPad go by too: change them there and in both. How
// loud a percent is, and in what words, is the Rust side's (engine/src/play.rs, engine/src/bar.rs).
"use strict";

// It is not drawn here: knob-room.webp and knob-light.webp have it once for every percent, ten in a row, the knob in the light of a
// room and its own light by itself (tools/knob-sheet.py). Changed other than by a hand on it, it goes through those between in so many ms.
const KNOB_ROW = 10, KNOB_RUNS = 90;
// A notch is 5 percent, 13.5 degrees. Turned, 12 px go from one to the next: 2 before it and 2 behind it, it holds, and in the 8
// between them are the four percents. So a hand finds the notches, and every percent is still there. With Shift it all is five times as far.
const KNOB_NOTCH = 5, KNOB_STEP = 12, KNOB_HOLDS = 2, KNOB_FINE = 5;
// A mouse wheel says 120 with each click of its own, however Windows is set, and one click is one notch. What comes in smaller pieces
// is a trackpad, and needs twice as much. No two notches come faster than this, in ms: what still runs out must not make it loud.
const KNOB_CLICK = 120, KNOB_CLICKS = 45;

// How loud it is after so many px of the way, from 0 to 240, and how far along the way a percent is.
function knobAt(way) {
  const nth = Math.round(way / KNOB_STEP), off = way - nth * KNOB_STEP;
  if (Math.abs(off) <= KNOB_HOLDS) return nth * KNOB_NOTCH;
  return nth * KNOB_NOTCH + Math.round((Math.sign(off) * (Math.abs(off) - KNOB_HOLDS) * KNOB_NOTCH) / (KNOB_STEP - 2 * KNOB_HOLDS));
}
function knobWay(percent) {
  const nth = Math.round(percent / KNOB_NOTCH), off = percent - nth * KNOB_NOTCH;
  return nth * KNOB_STEP + (off && Math.sign(off) * (KNOB_HOLDS + (Math.abs(off) * (KNOB_STEP - 2 * KNOB_HOLDS)) / KNOB_NOTCH));
}
// The next notch from here, one way or the other.
const knobNext = (percent, way) => Math.min(100, Math.max(0, (way > 0 ? Math.floor(percent / KNOB_NOTCH) + 1 : Math.ceil(percent / KNOB_NOTCH) - 1) * KNOB_NOTCH));

// Puts the knob around `input`, a slider from 0 to 100 that is itself out of sight and keeps what a slider can: its arrows, its
// name and its value for a screen reader. `turned(percent)` is told what a hand, a wheel or a key asks for.
function knob(input, turned) {
  const box = input.parentElement;
  box.insertAdjacentHTML("afterbegin", '<span class="knob-room"></span><span class="knob-light"></span><span class="knob-mark"></span>');
  const own = (box.knob = { at: null, shown: null, frame: 0, grip: null, wheel: 0, clicked: 0 });
  drawKnob(input, Number(input.value));
  const say = (percent) => percent !== Number(input.value) && turned(percent);

  input.addEventListener("pointerdown", (event) => {
    if (event.button !== 0 || !event.isPrimary || own.grip) return;
    event.preventDefault();
    input.focus({ preventScroll: true });
    input.setPointerCapture(event.pointerId);
    own.grip = { id: event.pointerId, x: event.clientX, y: event.clientY, way: knobWay(Number(input.value)) };
    box.classList.add("held");
  });
  // To the right and up is louder. It goes on outside the knob, and never jumps to where it was pressed.
  input.addEventListener("pointermove", (event) => {
    const { grip } = own;
    if (!grip || grip.id !== event.pointerId) return;
    const by = event.clientX - grip.x - (event.clientY - grip.y);
    [grip.x, grip.y] = [event.clientX, event.clientY];
    grip.way = Math.max(0, Math.min((100 / KNOB_NOTCH) * KNOB_STEP, grip.way + by / (event.shiftKey ? KNOB_FINE : 1)));
    say(knobAt(grip.way));
  });
  const release = (event) => {
    if (!own.grip || (event.type !== "blur" && own.grip.id !== event.pointerId)) return;
    const { id } = own.grip;
    own.grip = null;
    box.classList.remove("held");
    if (input.hasPointerCapture(id)) input.releasePointerCapture(id);
  };
  for (const event of ["pointerup", "pointercancel", "lostpointercapture"]) input.addEventListener(event, release);
  window.addEventListener("blur", release);
  input.addEventListener("dblclick", () => say(100));
  input.addEventListener("wheel", (event) => {
    event.preventDefault();
    if (input.disabled || event.ctrlKey) return;
    // Up is more here, unlike in `deltaY`, which also changes with the size of the letters in Windows.
    const said = event.wheelDeltaY, by = Math.abs(said) < KNOB_CLICK ? said / 2 : said, way = Math.sign(by);
    own.wheel = way === Math.sign(own.wheel) ? own.wheel + by : by;
    if (Math.abs(own.wheel) < KNOB_CLICK) return;
    own.wheel = 0;
    if (event.timeStamp - own.clicked < KNOB_CLICKS) return;
    own.clicked = event.timeStamp;
    say(knobNext(Number(input.value), way));
  }, { passive: false });
  input.addEventListener("keydown", (event) => {
    if (!["PageUp", "PageDown"].includes(event.key) || event.ctrlKey || event.metaKey || event.altKey) return;
    event.preventDefault();
    say(knobNext(Number(input.value), event.key === "PageUp" ? 1 : -1));
  });
}

// Turns it to where it is as loud as this. Turned by hand, the mark of the notch that it came to or went over lights up.
function drawKnob(input, percent, byHand) {
  const box = input.parentElement, { knob: own } = box, was = own.at;
  if (was === percent) return;
  own.at = percent;
  input.value = String(percent);
  input.setAttribute("aria-valuetext", percent + "%");
  const from = own.shown, start = performance.now();
  cancelAnimationFrame(own.frame);
  if (from === null || own.grip || isCalm()) showKnob(box, percent);
  else {
    const step = (now) => {
      const gone = Math.min(1, Math.max(0, now - start) / KNOB_RUNS);
      showKnob(box, Math.round(from + (percent - from) * (1 - (1 - gone) ** 2)));
      if (gone < 1) own.frame = requestAnimationFrame(step);
    };
    own.frame = requestAnimationFrame(step);
  }
  if (!byHand) return;
  const nth = percent > was ? Math.floor(percent / KNOB_NOTCH) : Math.ceil(percent / KNOB_NOTCH), at = nth * KNOB_NOTCH;
  if (percent > was ? at > was : at < was) lightMark(box.querySelector(".knob-mark"), nth);
}

// The picture of this percent.
function showKnob(box, percent) {
  box.knob.shown = percent;
  box.style.setProperty("--column", percent % KNOB_ROW);
  box.style.setProperty("--row", Math.floor(percent / KNOB_ROW));
}

function lightMark(mark, nth) {
  mark.classList.toggle("is-half", nth % 2 === 1);
  mark.style.setProperty("--turn", `${-135 + 13.5 * nth}deg`);
  if (!isCalm()) mark.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 260, easing: "ease-in" });
}

// ---- The colour of its light

// The one that stands out most on the cover, bright enough for a lamp and no brighter: a light red is pink. Yellow is lighter than
// the others, and goes a little towards gold (colours.js). Without one it is the soft colour over the whole cover, or null.
function lampColour({ found = [], cast } = {}) {
  const within = (much, least, most) => Math.min(most, Math.max(least, much));
  if (!found.length) return cast ? shade(0.82, within(3 * cast.strength, 0.03, 0.07), cast.hue) : null;
  const [{ hue, strength }] = found, yellow = Math.max(0, 1 - Math.abs(hue - 0.28) / 0.08);
  return shade(0.68 + 0.12 * yellow, within(1.5 * strength, 0.13, 0.24), hue - 0.035 * yellow);
}

// Gives the light the colour of this song's cover. With nothing playing, and without a colour, it is bone white (knob.css).
let lampCover = null;
async function lampOf(song) {
  const cover = (song && song.cover) || "";
  if (lampCover === cover) return;
  lampCover = cover;
  const colours = cover ? await coverColours([cover]) : {};
  if (lampCover !== cover) return;
  // A cover that could not be read is asked for again the next time.
  if (cover && !colours.read) lampCover = null;
  const colour = lampColour(colours);
  for (const box of document.querySelectorAll(".knob")) colour ? box.style.setProperty("--lamp", colour) : box.style.removeProperty("--lamp");
}
