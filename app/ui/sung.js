// The words as they are sung, in Now playing. Each word fills with light while it is sung, and the line it is
// in stands clear. The lines around it are softer the further away they are, and glide up as the song goes on.
//
// The Rust side hands over the lines with their times (`lyrics`). A line whose words are timed one by one has
// `words`, and one with a voice beside it has `back`. A line without them lights up as a whole.
//
// The engine says four times a second where the song is. Between two of its answers a clock of the page's own
// runs on, and is put right a little at a time, so that the light moves evenly.

"use strict";

// A line comes forward this long before it is sung, in milliseconds, when the line before it is over by then.
const COMES_EARLY = 220;
// The light is this far ahead of the sound: the eye takes a moment too.
const LIGHT_EARLY = 60;
// A gap in the singing that is at least this long has a mark of its own.
const LONG_BREAK = 5000;
// A word that is held at least this long glows.
const HELD = 1100;
// With no word from the player for this long, the clock waits for it, in seconds.
const CLOCK_WAITS = 0.7;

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
  if (line.back) {
    const back = document.createElement("span");
    back.className = "word-back";
    putPieces(back, line.back, pieces);
    node.append(back);
  }
  // The light on a word is a second drawing of it. What is read out is the line, once.
  node.setAttribute("aria-label", [line.text, line.back ? `(${line.back.map((piece) => piece.text).join("")})` : ""].join(" ").trim());
  // The second singer, the fourth and so on stand at the other side.
  node.classList.toggle("is-other", Boolean(line.voice) && line.voice % 2 === 0);
  node.classList.toggle("is-right-to-left", RIGHT_TO_LEFT.test(line.text));
  node.addEventListener("click", () => {
    followAgain();
    jumpTo(line.at / 1000);
    showSung(line.at);
  });
  return { at: line.at, end: Math.max(line.end, ...pieces.map((piece) => piece.end)), node, pieces };
}

// A line that fills while nobody sings.
function breakRow(at, end) {
  const node = document.createElement("div");
  node.className = "word-break";
  node.setAttribute("aria-hidden", "true");
  const fill = document.createElement("i");
  node.append(fill);
  return { at, end, node, pieces: [], fill };
}

// Draws timed lyrics anew.
function drawSung(lines) {
  sungRows = [];
  let over = 0;
  for (const line of lines) {
    if (line.at - over >= LONG_BREAK) sungRows.push(breakRow(over, line.at));
    sungRows.push(lineRow(line));
    over = Math.max(over, line.end);
  }
  sungRows.forEach((row, at) => {
    const before = at ? sungRows[at - 1].end : 0;
    row.from = Math.min(row.at, Math.max(row.at - COMES_EARLY, before));
  });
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

// True while the sound moves on: not while it is paused, being opened or fetched.
function soundMoves() {
  if (pending) return false;
  return engineSong ? engineState === "playing" : Boolean(loaded) && !player.paused && !player.ended && player.readyState > 2;
}

// Where the song is at this moment, in seconds.
function sungAt() {
  const read = playingAt();
  const when = performance.now();
  if (!soundMoves()) {
    // The last answer can be a little older than what is lit. The light rests where it is then, and does not go back.
    const lit = sungClock.told - read;
    const at = sungClock.read !== null && lit > 0 && lit < 0.3 ? sungClock.told : read;
    Object.assign(sungClock, { read, at, when, told: at });
    return at;
  }
  const guess = sungClock.at + Math.min(CLOCK_WAITS, (when - sungClock.when) / 1000);
  if (read === sungClock.read) return (sungClock.told = guess);
  // A small difference is taken up bit by bit, and never by going back. A large one is a jump.
  const off = read - guess;
  const jump = sungClock.read === null || Math.abs(off) > 0.3;
  Object.assign(sungClock, { read, at: jump ? read : Math.max(sungClock.told, guess + off * 0.2), when });
  return (sungClock.told = sungClock.at);
}

// Called by the player whenever the time is drawn.
function followLyrics() {
  if (!nowIsOpen() || !sungRows.length) return;
  if (!soundMoves()) {
    showSung(sungAt() * 1000 + LIGHT_EARLY);
  } else if (!sungFrame) {
    sungFrame = requestAnimationFrame(stepSung);
  }
}

function stepSung() {
  sungFrame = 0;
  if (!nowIsOpen() || !sungRows.length) return;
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
  if (moved || now.size !== sungNow.size || [...now].some((row) => !sungNow.has(row))) {
    sungRows.forEach((row, at) => {
      row.node.classList.toggle("is-now", now.has(row));
      row.node.classList.toggle("is-sung", at < head && !now.has(row));
    });
    sungNow = now;
  }
  for (const row of now) {
    if (row.fill) row.fill.style.transform = `scaleX(${Math.min(1, Math.max(0, (ms - row.at) / (row.end - row.at))).toFixed(4)})`;
    for (const piece of row.pieces) {
      const full = ms < piece.at ? 0 : ms >= piece.end ? 1 : (ms - piece.at) / (piece.end - piece.at);
      if (full === piece.full) continue;
      piece.full = full;
      piece.node.style.setProperty("--sung", full.toFixed(3));
      piece.word.classList.toggle("is-up", ms >= piece.starts);
      piece.word.classList.toggle("is-sounding", full > 0 && full < 1);
    }
  }
  if (moved) {
    sungHead = head;
    setFar();
    if (following) glideTo(head);
  }
}

// How far each row is from the one being sung: the further, the softer. What was sung goes sooner.
function setFar() {
  const head = Math.max(0, sungHead);
  sungRows.forEach((row, at) => {
    const far = sungNow.has(row) ? 0 : at < head ? head - at + 1 : at - head;
    row.node.style.setProperty("--far", Math.min(6, far));
  });
}

// Brings a row to its place, a third of the way down. The list is put there at once and each row then slides
// from where it stood, the ones below a moment after the ones above. A glide under way goes on from where it is.
function glideTo(at) {
  const box = byId("words");
  const from = box.scrollTop;
  const row = sungRows[Math.max(0, at)].node;
  const high = box.clientHeight;
  const standing = sungRows.map(({ node }) => node).filter((node) => node.offsetTop < from + high * 2 && node.offsetTop + node.offsetHeight > from - high);
  const were = standing.map((node) => new DOMMatrixReadOnly(getComputedStyle(node).transform).m42);
  box.scrollTop = Math.round(at < 0 ? 0 : row.offsetTop - high * 0.3);
  const by = box.scrollTop - from;
  if (!by) return;
  for (const node of standing) for (const running of node.getAnimations()) if (running.id === "glide") running.cancel();
  if (calmly.matches) return;
  if (Math.abs(by) > high) {
    // Too far to slide: the words come up where they are now.
    box.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 320, easing: "ease-out" });
    return;
  }
  const first = standing.indexOf(row);
  standing.forEach((node, nth) => {
    const slide = node.animate([{ transform: `translateY(${by + were[nth]}px)` }, { transform: "none" }], {
      duration: 640, delay: Math.min(6, Math.max(0, nth - first + 1)) * 34, easing: "cubic-bezier(.25,.7,.2,1)", fill: "backwards",
    });
    slide.id = "glide";
  });
}
