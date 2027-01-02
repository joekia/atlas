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
const sungClock = { read: null, at: 0, when: 0, told: 0 };

// ---- One clock for what moves with the music
//
// The words and the light behind them (dressed.js) move by themselves, and a screen may show 144 frames a second or more.
// Each one costs, because the web view puts the whole window together anew for it. So whoever moves says here when it is due
// again, all that is due is drawn in one frame, and until then the web view is asked for none.
//
// How long a frame stands at least, in ms: on a screen with up to 100 a second each one is used, with 120 or 144 every second one.
// A long wait is a timer's, which wakes a little early, because one that is late would lose a frame.
const FRAME_STANDS = 9.5, WAKES = 8;
const due = new Map();
const beat = { timer: 0, frame: 0, now: 0, last: 0 };

// Has `does` called with the time, in the first of these frames that is `after` ms or more from now, or from the frame that
// is being drawn.
function inStep(does, after) {
  due.set(does, (beat.now || performance.now()) + after);
  if (!beat.frame) windBeat();
  return true;
}

function windBeat() {
  clearTimeout(beat.timer);
  const left = Math.max(Math.min(...due.values()), beat.last + FRAME_STANDS) - performance.now(), ask = () => (beat.frame = requestAnimationFrame(onBeat));
  if (left > 2 * WAKES) beat.timer = setTimeout(ask, left - WAKES);
  else ask();
}

function onBeat(now) {
  const at = performance.now() + 1, early = now < beat.last + FRAME_STANDS, ready = early ? [] : [...due].filter(([, when]) => when <= at).map(([does]) => does);
  if (ready.length) beat.now = beat.last = now;
  try {
    for (const does of ready) {
      due.delete(does);
      does(now);
    }
  } finally {
    beat.now = beat.frame = 0;
    if (due.size) windBeat();
  }
}

// A word rises a little when it is its turn, as a transition of half a second. One of those has the web view draw every frame
// the screen can show, and with word after word there is always one. So it goes by the clock above, where a screen may show
// more frames than that: WebKit draws sixty at most.
const FAST_SCREENS = /Chrome\//.test(navigator.userAgent);
const rising = new Set();
function rises(word) {
  if (!FAST_SCREENS || !beat.now) return;
  for (const move of word.getAnimations()) {
    if (move.transitionProperty !== "transform") continue;
    move.pause();
    rising.add({ move, from: beat.now });
  }
}

function moveRising() {
  for (const one of rising) {
    const gone = beat.now - one.from, { move } = one;
    if (move.playState === "paused" && gone < move.effect.getComputedTiming().duration) {
      move.currentTime = gone;
      continue;
    }
    rising.delete(one);
    if (move.playState === "paused") move.finish();
  }
}

// The music stands, or the words are gone: what is on its way goes there by itself.
function letRise() {
  for (const { move } of rising) if (move.playState === "paused") move.play();
  rising.clear();
}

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

// How a line in another script sounds. It lights up with the words.
function soundUnder(line, pieces) {
  const sound = document.createElement("span");
  sound.className = "word-sound";
  if (line.sounds) putPieces(sound, line.sounds, pieces);
  else sound.textContent = line.sound;
  return sound;
}

// What a line in another language means.
const englishUnder = (line) => Object.assign(document.createElement("span"), { className: "word-english", textContent: line.english, lang: "en" });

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
  if (line.sound) node.append(soundUnder(line, pieces));
  if (line.english) node.append(englishUnder(line));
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
  // An answer that is late holds the light back by a frame at most. The words of a song that is timed by the line are drawn
  // only a few times a second, and from what was drawn last they would fall behind further with each one.
  Object.assign(sungClock, { read, at: jump ? read : Math.max(sungClock.told, guess - 0.016, guess + off * 0.2), when });
  return (sungClock.told = sungClock.at);
}

// Whether there are words on show that go by the sound. The last ones stay as they are until the next song's are here.
const wordsMove = () => wordsOnShow() && sungRows.length > 0 && (playing.settles || soundIsShown());

// Called by the player whenever the time is drawn.
function followLyrics() {
  if (!wordsMove()) return;
  if (!soundMoves()) {
    showSung(sungAt() * 1000 + LIGHT_EARLY);
  } else {
    // Also when they would not move before their next line: an answer is right at the moment it comes, and it may be a jump.
    inStep(stepSung, 0);
  }
}

// How long the words can stay as they are, in ms: while a line that is timed by the word is sung, or the dots breathe, they
// move all the time. Otherwise until the next line comes forward or one is over.
function sungStands(ms) {
  if (rising.size) return 0;
  let next = 250;
  for (const { from, end, dots, pieces } of sungRows) {
    if (from > ms) return Math.min(next, from - ms);
    if (ms < end && (dots || pieces.length)) return 0;
    if (ms < end) next = Math.min(next, end - ms);
  }
  return next;
}

function stepSung() {
  if (!wordsMove()) return letRise();
  const ms = sungAt() * 1000 + LIGHT_EARLY;
  moveRising();
  showSung(ms);
  if (soundMoves()) inStep(stepSung, sungStands(ms));
  else letRise();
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
      const up = ms >= piece.starts && !piece.word.classList.contains("is-up");
      piece.node.style.setProperty("--sung", full.toFixed(3));
      piece.word.classList.toggle("is-up", ms >= piece.starts);
      piece.word.classList.toggle("is-sounding", full > 0 && full < 1);
      if (up) rises(piece.word);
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
