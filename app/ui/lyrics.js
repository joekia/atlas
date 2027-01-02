// Now playing: the song that plays, large, with its lyrics beside it. It takes the library's place, as the
// settings do, and the cover on the player bar opens and closes it. Without it the lyrics can stand at the right, in
// the queue's place (side.js).
//
// The words come from the Rust side (`lyrics`), which asks Navidrome. Where each line has its moment in the
// song, they follow it (sung.js), and a press on a line jumps the song there.

"use strict";

// The song the view is for, and what was learnt of the lyrics of the songs heard lately, by song id.
let nowFor = null;
const wordsOf = new Map();
// Whether the list keeps the line being sung in view: scrolling by hand stops that, until Follow is pressed or
// a line is.
let following = true;
// Where the library was scrolled to when the view took its place.
let nowScrolledTo = 0;
// What can stand under a line: how it sounds in our letters, and what it means in English. Each has a key over the lyrics
// and a switch in the settings, kept for the next time.
const UNDER = {
  sound: { key: "now-sound", row: "word-sound", none: "no-sounds", shown: "How it sounds is under each line. Press to leave it out", gone: "How it sounds, under each line" },
  english: { key: "now-english", row: "word-english", none: "no-english", shown: "English is under each line. Press to leave it out", gone: "English, under each line" },
};
for (const one of Object.values(UNDER)) one.on = keptChoice(one.key) !== "off";

function nowIsOpen() {
  return !byId("now").hidden;
}

// What is on show is in the classes of the page: at the right of the window is the queue, the lyrics, the credits or your past with the song (side.js).
const page = document.getElementById("page").classList;
const sideIsOpen = () => (page.contains("on-map") ? page.contains("map-queue") : !page.contains("queue-closed"));
const wordsInSide = () => sideIsOpen() && page.contains("side-words") && !nowIsOpen();
// Whether the picture for the whole screen lies over all of it (room.js). The words are in there then.
const roomIsOpen = () => !document.getElementById("room").hidden;
const wordsOnShow = () => nowIsOpen() || wordsInSide() || roomIsOpen();

// The cover on the bar: opens the view, or closes it when it is open.
function openNow() {
  if (byId("top").hidden) {
    return;
  }
  if (nowIsOpen()) {
    closeNow();
    return;
  }
  // A search that still waits would close it again.
  clearTimeout(typing);
  closeSettings();
  nowScrolledTo = scroller().scrollTop;
  nowFor = current();
  byId("library").hidden = true;
  byId("now").hidden = false;
  byId("open-now").classList.add("is-on");
  drawBack();
  drawNow();
  comeIn(byId("now-song"));
}

function closeNow() {
  if (!nowIsOpen()) {
    return;
  }
  byId("now").hidden = true;
  byId("library").hidden = false;
  byId("open-now").classList.remove("is-on");
  scroller().scrollTop = nowScrolledTo;
  drawBack();
}

// Called by the player whenever the queue is told anew: with its current song, or none (null). The view is
// drawn again only when that is another song, so that the words stay where they are scrolled to.
function nowSong(song) {
  const same = (nowFor && nowFor.id) === (song && song.id);
  nowFor = song;
  if (wordsOnShow() && !same) {
    drawNow();
  }
  if (!same) drawPeople();
  drawYours();
  if (!same) pastGoesOn();
}

// The song's name and cover (dressed.js), and its lyrics as far as they are known. Asks for them when they are not.
function drawNow() {
  const song = nowFor;
  if (roomIsOpen()) dressRoom(song);
  else if (nowIsOpen()) dressNow(song);
  dropSung();
  followOn(true);
  const box = byId("words");
  drawUnderKeys(song && wordsOf.get(song.id));
  if (!song) {
    box.replaceChildren();
    said("now-said", "Play a song to see its lyrics here.", false);
    return;
  }
  const told = wordsOf.get(song.id);
  if (!told) {
    box.replaceChildren();
    said("now-said", "Looking for the lyrics.", false);
    askWords(song);
    return;
  }
  if (told.failed) {
    box.replaceChildren();
    said("now-said", `The lyrics could not be asked for. ${told.failed}`, true);
    return;
  }
  const timed = told.timing === "lines";
  said("now-said", told.says, false);
  box.classList.toggle("is-timed", timed);
  if (timed) {
    drawSung(told.lines);
    showSung(playingAt() * 1000);
    followLyrics();
  } else {
    box.replaceChildren(
      ...told.lines.map((line) => {
        const row = document.createElement("p");
        row.className = "word-line";
        row.textContent = line.text;
        if (line.sound) row.append(el("span", "word-sound", line.sound));
        if (line.english) row.append(el("span", "word-english", line.english));
        return row;
      }),
    );
    box.scrollTop = 0;
  }
  comeIn(box);
}

// The keys for what stands under the lines. Each is there for a song that has any of it.
function drawUnderKeys(told) {
  for (const [name, { key: id, none, on, shown, gone }] of Object.entries(UNDER)) {
    const key = byId(id);
    key.hidden = !(told && told[name]);
    buttonIcon(key, name, on ? shown : gone);
    lightKey(key, on);
    byId("words").classList.toggle(none, !on);
  }
}

// Puts one of them under the lines, or takes it away. The line on show stays where it is, and the others glide to their new
// places.
async function switchUnder(name) {
  const what = UNDER[name];
  what.on = !what.on;
  keepChoice(what.key, what.on ? "on" : "off");
  const box = byId("words");
  const inSight = (row) => row.offsetTop + row.offsetHeight > box.scrollTop && row.offsetTop < box.scrollTop + box.clientHeight;
  const seen = [...box.children].filter(inSight), under = seen.flatMap((row) => [...row.querySelectorAll(`.${what.row}`)]);
  if (!what.on && !isCalm()) await Promise.all(under.map((one) => moveOnce(one, [{ opacity: 1 }, { opacity: 0 }], 140, "ease-in").finished.catch(() => {})));
  const [first] = seen, places = seen.map((row) => row.offsetTop - box.scrollTop);
  drawUnderKeys(nowFor && wordsOf.get(nowFor.id));
  // Another song's words may have taken their place meanwhile.
  if (!first || !first.isConnected) return;
  if (following && sungRows.length) settleSung();
  else box.scrollTop = first.offsetTop - places[0];
  if (isCalm()) return;
  seen.forEach((row, at) => {
    const by = places[at] - (row.offsetTop - box.scrollTop);
    if (by) row.animate([{ transform: `translateY(${by}px)` }, { transform: "translateY(0)" }], { duration: 420, easing: "cubic-bezier(.25,.7,.2,1)" }).id = "glide";
  });
  if (what.on) for (const one of under) comeIn(one, 420);
}

// Lyrics that could not be asked for are asked for again after this long, in ms, and after twice as long each time. After so many
// times it is given up, until they are looked at anew.
const WORDS_AGAIN = 5000, WORDS_ASKS = 6;

// Asks the Rust side for a song's lyrics, once, and draws them if that song is still the one on show.
async function askWords(song, missed = 0) {
  let told;
  try {
    told = await tauri.core.invoke("lyrics", { id: song.id });
  } catch (why) {
    told = { failed: String(why) };
    note(`lyrics: could not be asked for. ${why}`);
  }
  if (told.no_sound) note(`lyrics: how the lines sound could not be asked for. ${told.no_sound}`);
  if (told.no_english) note(`lyrics: the English could not be asked for. ${told.no_english}`);
  wordsOf.set(song.id, told);
  // The last twenty songs' lyrics are kept, and no more.
  if (wordsOf.size > 20) {
    wordsOf.delete(wordsOf.keys().next().value);
  }
  if (told.failed) {
    // A failure is not kept: the next look asks again, and the song that is on does so by itself. When the line is away it
    // is asked for once that is back (`refreshLibrary`).
    setTimeout(() => {
      if (wordsOf.get(song.id) !== told) return;
      wordsOf.delete(song.id);
      if (lineUp && missed < WORDS_ASKS && wordsOnShow() && nowFor?.id === song.id) askWords(song, missed + 1);
    }, WORDS_AGAIN << missed);
  }
  if (wordsOnShow() && nowFor && nowFor.id === song.id) {
    drawNow();
  }
}

// English that Atlas is still making, and what it could not be asked for, also how the lines sound: for the song that is on it is
// asked for again every 24 seconds, for four minutes, and comes under the lines that stand there.
async function askUnder() {
  const song = nowFor, had = song && wordsOf.get(song.id);
  if (!had || !(had.english_waits || had.no_english || had.no_sound) || !wordsOnShow()) return;
  had.turns = (had.turns || 0) + 1;
  if (had.turns % 3 !== 1 || had.turns > 30) return;
  const told = await tauri.core.invoke("lyrics", { id: song.id }).catch(() => null);
  const isNew = (name) => (line, at) => line[name] && !had.lines[at]?.[name], came = told ? Object.keys(UNDER).filter((name) => told.lines.some(isNew(name))) : [];
  if (!came.length || nowFor?.id !== song.id || wordsOf.get(song.id) !== had) return;
  told.turns = had.turns;
  wordsOf.set(song.id, told);
  const rows = [...byId("words").children], on = came.filter((name) => UNDER[name].on);
  if (rows.length !== told.lines.length || told.lines.some((line, at) => line.text !== had.lines[at]?.text)) return drawNow();
  // They are put there unseen, and come as if their key had been pressed.
  for (const name of came) UNDER[name].on = false;
  drawUnderKeys(told);
  told.lines.forEach((line, at) => {
    const put = (under, before) => rows[at].insertBefore(under, rows[at].querySelector(before));
    if (isNew("sound")(line, at)) put(soundUnder(line, sungRows[at]?.pieces || []), ".word-english, .word-back");
    if (isNew("english")(line, at)) put(englishUnder(line), ".word-back");
  });
  for (const name of on) switchUnder(name);
}

// The next song's lyrics are asked for while this one plays, so that they are there when it starts.
setInterval(() => {
  const next = wordsOnShow() && lineUp && isGoing() && queue.at !== null && queue.songs[queue.at + 1];
  if (next && nowFor && wordsOf.has(nowFor.id) && !wordsOf.has(next.id)) {
    askWords(next);
  }
  askUnder();
}, 8000);

// Whether the words follow the song. While they do not, they are all clear, to be read.
function followOn(on) {
  following = on;
  byId("now-follow").hidden = on;
  byId("words").classList.toggle("is-read", !on);
}

function followAgain() {
  if (following) return;
  followOn(true);
  if (sungRows.length) glideTo(sungHead);
}

// Scrolling the words by hand stops them following the song, and shows the way back.
function wordsMoved() {
  const told = nowFor && wordsOf.get(nowFor.id);
  if (!told || told.timing !== "lines" || !following) {
    return;
  }
  followOn(false);
}

// A finger that only rests on the mouse rolls its wheel a little, too. That is no scrolling.
const PULL = 12;
const pull = { by: 0, when: 0 };
function wordsPulled(event) {
  const now = performance.now();
  if (now - pull.when > 300) pull.by = 0;
  pull.when = now;
  pull.by += event.deltaY;
  if (Math.abs(pull.by) >= PULL) wordsMoved();
}

// A line that is pointed at is clear, for as long as the pointer moves. Under one that rests, the lines that glide by
// would each light up in passing.
const POINTS = 1200;
const point = { x: 0, y: 0, timer: 0 };
function wordsPoint(event) {
  if (event.clientX === point.x && event.clientY === point.y) return;
  [point.x, point.y] = [event.clientX, event.clientY];
  byId("words").classList.add("is-pointed");
  clearTimeout(point.timer);
  point.timer = setTimeout(wordsRest, POINTS);
}
function wordsRest() {
  clearTimeout(point.timer);
  byId("words").classList.remove("is-pointed");
}

// This file is read before the player's own (`app.js`), which calls into it from its first lines. So the
// keys are found the long way here: the short one is the player's.
// Under the cover of another device's song is that device (connect.js).
document.getElementById("open-now").addEventListener("click", () => (farHeld() && !nowIsOpen() ? byId("toggle-devices").click() : openNow()));
document.getElementById("words").addEventListener("wheel", wordsPulled, { passive: true });
document.getElementById("words").addEventListener("pointermove", wordsPoint);
document.getElementById("words").addEventListener("pointerleave", wordsRest);
document.getElementById("words").addEventListener("touchmove", wordsMoved, { passive: true });
document.getElementById("now-follow").addEventListener("click", followAgain);
for (const [name, { key }] of Object.entries(UNDER)) document.getElementById(key).addEventListener("click", () => switchUnder(name));
