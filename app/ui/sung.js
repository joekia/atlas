// The words as they are sung, in Now playing. Each word fills with light while it is sung, and the line it is
// in stands clear. The lines around it are softer the further away they are, and glide up as the song goes on.
//
// The Rust side hands over the rows with their times (`shown` in engine/src/lyrics.rs): the lines, and between them the
// gaps in which nobody sings. A line whose words are timed one by one has `words`, and one with a voice beside it has
// `back`. A line without them lights up as a whole. One in another script has `sound`: how it is said, in our letters. One in
// another language can have `english`: what it means.
//
// The engine says four times a second where the song is. Between two of its answers a clock of the page's own
// runs on, and is put right a little at a time, so that the light moves evenly.

"use strict";

// The light is this far ahead of the sound, in milliseconds: the eye takes a moment too.
const LIGHT_EARLY = 60;
// One breath of the dots in it, and how long they take to go, in milliseconds.
const DOTS_BREATHE = 2800;
const DOTS_GO = 520;
// A word that is held at least this long glows.
const HELD = 1100;
// With no word from the player for this long, the clock waits for it, in seconds.
const CLOCK_WAITS = 0.7;
// An answer of the player's can come late, or the sound can wait for a moment. The light waits for a sound that is
// this much behind it, in seconds, and does not go back.
const LIGHT_WAITS = 1.2;

// The rows on show: `{from, at, end, node, pieces, held}`. `from` is when the row comes forward.
let sungRows = [];
// The row the view goes by, or -1 before the first, and the rows that are being sung.
let sungHead = -1;
let sungNow = new Set();
let sungFrame = 0;
const sungClock = { read: null, at: 0, when: 0, told: 0 };

const calmly = window.matchMedia("(prefers-reduced-motion: reduce)");
// Scripts that are written without spaces: a line may be broken after any piece of them.
const NO_SPACES = /[\u0e00-\u0eff\u3040-\u30ff\u3400-\u9fff\uf900-\ufaff]$/;
const RIGHT_TO_LEFT = /[\u0590-\u08ff\ufb1d-\ufefc]/;

// ---- The rows

// Puts pieces of words into a row, and remembers when each is sung. A word stays on one line.
function putPieces(into, words, pieces) {
  let word = null;
  let starts = 0;
  for (const { at, end, text } of words) {
    if (!word) {
      starts = at;
      word = document.createElement("span");
      word.className = "word";
      into.append(word);
    }
    const piece = document.createElement("span");
    piece.className = "word-piece";
    piece.textContent = piece.dataset.text = text.trimEnd();
    word.append(piece);
    pieces.push({ at, end, node: piece, word, starts, full: -1 });
    if (end - at >= HELD) word.classList.add("is-held");
    if (/\s$/.test(text)) into.append(" ");
    if (/\s$/.test(text) || NO_SPACES.test(text)) word = null;
  }
}

function lineRow(line) {
  const node = document.createElement("button");
  node.type = "button";
  node.className = "word-line";
  node.title = `Jump to ${clock(line.at / 1000)}`;
  const pieces = [];
  if (line.words) {
    putPieces(node, line.words, pieces);
    node.classList.add("is-by-word");
  } else {
    node.textContent = line.text;
  }
  // How it sounds, for a line in another script. It lights up with the words.
  if (line.sound) {
    const sound = document.createElement("span");
    sound.className = "word-sound";
    if (line.sounds) putPieces(sound, line.sounds, pieces);
    else sound.textContent = line.sound;
    node.append(sound);
  }
  if (line.english) node.append(Object.assign(document.createElement("span"), { className: "word-english", textContent: line.english, lang: "en" }));
  if (line.back) {
    const back = document.createElement("span");
    back.className = "word-back";
    putPieces(back, line.back, pieces);
    node.append(back);
  }
  // The light on a word is a second drawing of it. What is read out is the line, once.
  node.setAttribute("aria-label", line.spoken || line.text);
  node.classList.toggle("is-other", line.other === true);
  node.classList.toggle("is-right-to-left", RIGHT_TO_LEFT.test(line.text));
  node.addEventListener("click", () => {
    followAgain();
    jumpTo(line.at / 1000);
    showSung(line.at);
  });
  return { from: line.from, at: line.at, end: line.end, node, pieces };
}

// Three dots that light up one after the other while nobody sings.
function breakRow({ from, at, end }) {
  const node = document.createElement("div"), dots = document.createElement("span");
  node.className = "word-break";
  node.setAttribute("aria-hidden", "true");
  dots.append(...Array.from({ length: 3 }, () => document.createElement("i")));
  node.append(dots);
  return { from, at, end, node, pieces: [], dots };
}

// The dots breathe with the song's own time, so they hold their breath when it is paused. Just before somebody sings they
// swell and are gone.
function drawDots(row, ms) {
  const done = Math.min(1, Math.max(0, (ms - row.at) / (row.end - row.at))), left = row.end - ms, goes = 1 - Math.min(1, Math.max(0, left / DOTS_GO));
  [...row.dots.children].forEach((dot, at) => (dot.style.opacity = (0.28 + 0.72 * Math.min(1, Math.max(0, done * 3 - at))).toFixed(3)));
  const breath = isCalm() ? 1 : 1.05 - 0.07 * Math.cos(((ms - row.at) / DOTS_BREATHE) * 2 * Math.PI);
  row.dots.style.transform = `scale(${(isCalm() ? 1 : goes < 0.45 ? breath + goes * 0.4 : (breath + 0.18) * (1 - (goes - 0.45) / 0.55)).toFixed(3)})`;
  row.dots.style.opacity = goes < 0.45 ? "" : (1 - (goes - 0.45) / 0.55).toFixed(3);
}

// Draws timed lyrics anew.
function drawSung(lines) {
  sungRows = lines.map((row) => (row.rest ? breakRow(row) : lineRow(row)));
  sungHead = -1;
  sungNow = new Set();
  sungClock.read = null;
  byId("words").replaceChildren(...sungRows.map((row) => row.node));
  byId("words").scrollTop = 0;
  setFar();
}

function dropSung() {
  sungRows = [];
  sungNow = new Set();
  sungHead = -1;
}

// ---- Where the song is

// Whether a player has the song whose words are on show. One that waits for the next press has none yet.
const soundIsShown = () => Boolean(nowFor) && playing.sound === nowFor.id;

// The next place that is told is a jump, however near it is.
function lightJumps() {
  sungClock.read = null;
}

// True while the sound moves on: not while it is paused, being opened or fetched.
function soundMoves() {
  return playing.moves && soundIsShown();
}

// Where the song is at this moment, in seconds.
function sungAt() {
  const read = playingAt();
  const when = performance.now();
  if (!soundMoves()) {
    // The last answer can be a little older than what is lit. The light rests where it is then, and does not go back.
    const lit = sungClock.told - read;
    const at = sungClock.read !== null && lit > 0 && lit < LIGHT_WAITS ? sungClock.told : read;
    Object.assign(sungClock, { read, at, when, told: at });
    return at;
  }
  const guess = sungClock.at + Math.min(CLOCK_WAITS, (when - sungClock.when) / 1000);
  if (read === sungClock.read) return (sungClock.told = guess);
  // A small difference is taken up bit by bit, and never by going back. A large one is a jump.
  const off = read - guess;
  const jump = sungClock.read === null || off > 0.3 || off < -LIGHT_WAITS;
  Object.assign(sungClock, { read, at: jump ? read : Math.max(sungClock.told, guess + off * 0.2), when });
  return (sungClock.told = sungClock.at);
}

// Whether there are words on show that go by the sound. The last ones stay as they are until the next song's are here.
const wordsMove = () => wordsOnShow() && sungRows.length > 0 && (playing.settles || soundIsShown());

// Called by the player whenever the time is drawn.
function followLyrics() {
  if (!wordsMove()) return;
  if (!soundMoves()) {
    showSung(sungAt() * 1000 + LIGHT_EARLY);
  } else if (!sungFrame) {
    sungFrame = requestAnimationFrame(stepSung);
  }
}

function stepSung() {
  sungFrame = 0;
  if (!wordsMove()) return;
  showSung(sungAt() * 1000 + LIGHT_EARLY);
  if (soundMoves()) sungFrame = requestAnimationFrame(stepSung);
}

// ---- What it looks like then

// Shows the words as they are `ms` into the song.
function showSung(ms) {
  let head = -1;
  while (head + 1 < sungRows.length && sungRows[head + 1].from <= ms) head += 1;
  // Two voices can sing over each other: every line that is not over yet stays lit.
  const now = new Set(sungRows.filter((row, at) => at === head || (at < head && ms < row.end)));
  const moved = head !== sungHead;
  let other = moved;
  if (moved || now.size !== sungNow.size || [...now].some((row) => !sungNow.has(row))) {
    sungRows.forEach((row, at) => {
      row.node.classList.toggle("is-now", now.has(row));
      row.node.classList.toggle("is-sung", at < head && !now.has(row));
    });
    sungNow = now;
    other = true;
  }
  for (const row of now) {
    if (row.dots) drawDots(row, ms);
    for (const piece of row.pieces) {
      const full = ms < piece.at ? 0 : ms >= piece.end ? 1 : (ms - piece.at) / (piece.end - piece.at);
      if (full === piece.full) continue;
      piece.full = full;
      piece.node.style.setProperty("--sung", full.toFixed(3));
      piece.word.classList.toggle("is-up", ms >= piece.starts);
      piece.word.classList.toggle("is-sounding", full > 0 && full < 1);
    }
  }
  sungHead = head;
  if (other) setFar();
  if (moved && following) glideTo(head);
}

// How far each row is from the one being sung: the further, the softer. What was sung goes sooner.
function setFar() {
  const head = Math.max(0, sungHead);
  sungRows.forEach((row, at) => {
    const far = sungNow.has(row) ? 0 : at < head ? head - at + 1 : at - head;
    row.node.style.setProperty("--far", Math.min(6, far));
  });
}

// How far the list is scrolled when a row stands in its place, a third of the way down.
const placeOfRow = (at, box) => Math.round(at < 0 ? 0 : sungRows[at].node.offsetTop - box.clientHeight * 0.3);

function stopGlides(rows) {
  for (const node of rows) for (const running of node.getAnimations()) if (running.id === "glide") running.cancel();
}

// Puts the row being sung in its place at once, when the box is not as high or as wide as it was.
function settleSung() {
  const box = byId("words");
  if (!wordsOnShow() || !sungRows.length || !following || !box.clientHeight) return;
  if (Math.abs(box.scrollTop - Math.max(0, placeOfRow(sungHead, box))) < 2) return;
  stopGlides(sungRows.map(({ node }) => node));
  box.scrollTop = placeOfRow(sungHead, box);
}

// Brings a row to its place. The list is put there at once and each row then slides from where it stood, the ones
// below a moment after the ones above. A glide under way goes on from where it is.
function glideTo(at) {
  wordsRest();
  const box = byId("words");
  const from = box.scrollTop;
  const row = sungRows[Math.max(0, at)].node;
  const high = box.clientHeight;
  const standing = sungRows.map(({ node }) => node).filter((node) => node.offsetTop < from + high * 2 && node.offsetTop + node.offsetHeight > from - high);
  const were = standing.map((node) => new DOMMatrixReadOnly(getComputedStyle(node).transform).m42);
  box.scrollTop = placeOfRow(at, box);
  const by = box.scrollTop - from;
  if (!by) return;
  stopGlides(standing);
  if (calmly.matches) return;
  if (Math.abs(by) > high) {
    // Too far to slide: the words come up where they are now.
    box.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 320, easing: "ease-out" });
    return;
  }
  const first = standing.indexOf(row);
  standing.forEach((node, nth) => {
    // The wait is a part of the slide, so that the row is held where it stood from the first frame on.
    const stood = `translateY(${by + were[nth]}px)`, wait = Math.min(6, Math.max(0, nth - first + 1)) * 34, all = wait + 640;
    const slide = node.animate([{ transform: stood }, { transform: stood, offset: wait / all, easing: "cubic-bezier(.25,.7,.2,1)" }, { transform: "translateY(0)" }], { duration: all });
    slide.id = "glide";
  });
}
