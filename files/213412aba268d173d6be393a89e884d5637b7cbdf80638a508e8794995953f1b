// Now playing: the song that plays, large, with its lyrics beside it. It takes the library's place, as the
// settings do, and the cover on the player bar opens and closes it.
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

function nowIsOpen() {
  return !byId("now").hidden;
}

// The cover on the bar: opens the view, or closes it when it is open.
function openNow() {
  if (byId("top").hidden) {
    return;
  }
  if (nowIsOpen()) {
    closeNow();
    return;
  }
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
  if (nowIsOpen() && !same) {
    drawNow();
  }
}

// The song's name and cover (dressed.js), and its lyrics as far as they are known. Asks for them when they are not.
function drawNow() {
  const song = nowFor;
  dressNow(song);
  dropSung();
  followOn(true);
  const box = byId("words");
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
  said("now-said", told.timing === "none" ? "Navidrome has no lyrics for this song." : timed ? "" : "These lyrics have no times, so they do not follow the song.", false);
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
        return row;
      }),
    );
    box.scrollTop = 0;
  }
  comeIn(box);
}

// Asks the Rust side for a song's lyrics, once, and draws them if that song is still the one on show.
async function askWords(song) {
  let told;
  try {
    told = await tauri.core.invoke("lyrics", { id: song.id });
  } catch (why) {
    told = { failed: String(why) };
    note(`lyrics: could not be asked for. ${why}`);
  }
  wordsOf.set(song.id, told);
  // The last twenty songs' lyrics are kept, and no more.
  if (wordsOf.size > 20) {
    wordsOf.delete(wordsOf.keys().next().value);
  }
  if (told.failed) {
    // A failure is not kept: the next look asks again.
    setTimeout(() => wordsOf.get(song.id) === told && wordsOf.delete(song.id), 5000);
  }
  if (nowIsOpen() && nowFor && nowFor.id === song.id) {
    drawNow();
  }
}

// The next song's lyrics are asked for while this one plays, so that they are there when it starts.
setInterval(() => {
  const next = nowIsOpen() && lineUp && isGoing() && queue.at !== null && queue.songs[queue.at + 1];
  if (next && nowFor && wordsOf.has(nowFor.id) && !wordsOf.has(next.id)) {
    askWords(next);
  }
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

// This file is read before the player's own (`app.js`), which calls into it from its first lines. So the
// keys are found the long way here: the short one is the player's.
document.getElementById("open-now").addEventListener("click", openNow);
document.getElementById("words").addEventListener("wheel", wordsMoved, { passive: true });
document.getElementById("words").addEventListener("touchmove", wordsMoved, { passive: true });
document.getElementById("now-follow").addEventListener("click", followAgain);
