// Now playing: the song that plays, large, with its lyrics beside it. It takes the library's place, as the
// settings do, and the cover on the player bar opens and closes it.
//
// The words come from the Rust side (`lyrics`), which asks Navidrome. Where each line has its moment in the
// song, the line being sung is marked and kept in view, and a press on a line jumps the song there.

"use strict";

// The song the view is for, and what was learnt of the lyrics of the songs heard lately, by song id.
let nowFor = null;
const wordsOf = new Map();
// Which line is marked, or -1. Whether the list keeps the marked line in view: scrolling by hand stops
// that, until Follow is pressed or a line is.
let lineNow = -1;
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

// The song's name and cover, and its lyrics as far as they are known. Asks for them when they are not.
function drawNow() {
  const song = nowFor;
  const picture = byId("now-cover");
  const light = byId("cover-light");
  light.hidden = !(song && song.cover);
  byId("now-album").disabled = !(song && song.album_id);
  byId("now-title").textContent = song ? song.title || "No title" : "Nothing is playing";
  byId("now-by").textContent = song ? [song.artist, song.album].filter(Boolean).join(" · ") : "";
  picture.classList.toggle("is-missing", !(song && song.cover));
  if (song && song.cover) {
    const address = `${mediaBase}/cover/${encodeURIComponent(song.cover)}/400`;
    if (picture.src !== address) {
      picture.src = address;
      light.src = address;
    }
  } else {
    picture.removeAttribute("src");
    light.removeAttribute("src");
  }
  lineNow = -1;
  following = true;
  byId("now-follow").hidden = true;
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
  box.replaceChildren(
    ...told.lines.map((line, at) => {
      // A timed line is a key: a press jumps the song to it. A plain one is only words.
      const row = document.createElement(timed ? "button" : "p");
      row.className = "word-line";
      row.textContent = line.text;
      if (timed) {
        row.type = "button";
        row.title = `Jump to ${clock(line.at / 1000)}`;
        row.addEventListener("click", () => {
          following = true;
          byId("now-follow").hidden = true;
          jumpTo(line.at / 1000);
          markLine(at);
        });
      }
      return row;
    }),
  );
  box.scrollTop = 0;
  if (timed) {
    followLyrics(playingAt());
  }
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

// Marks the line at `at` as the one being sung (-1: none yet), and the ones before it as sung.
function markLine(at) {
  const rows = byId("words").children;
  if (at === lineNow || !rows.length) {
    return;
  }
  lineNow = at;
  for (let n = 0; n < rows.length; n += 1) {
    rows[n].classList.toggle("is-now", n === at);
    rows[n].classList.toggle("is-sung", n < at);
  }
  if (following && at >= 0) {
    const box = byId("words");
    const row = rows[at];
    // A third of the way down, so that the lines to come are in sight.
    const to = Math.max(0, row.offsetTop - box.offsetTop - box.clientHeight / 3);
    const calm = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    box.scrollTo({ top: to, behavior: calm ? "auto" : "smooth" });
  }
}

// Called by the player as the song moves on: `seconds` into it. Marks the line that is being sung.
function followLyrics(seconds) {
  const told = nowFor && wordsOf.get(nowFor.id);
  if (!nowIsOpen() || !told || told.timing !== "lines") {
    return;
  }
  const ms = seconds * 1000;
  let at = -1;
  for (let n = 0; n < told.lines.length && told.lines[n].at <= ms; n += 1) {
    at = n;
  }
  markLine(at);
}

// Scrolling the words by hand stops them following the song, and shows the way back.
function wordsMoved() {
  const told = nowFor && wordsOf.get(nowFor.id);
  if (!told || told.timing !== "lines" || !following) {
    return;
  }
  following = false;
  byId("now-follow").hidden = false;
}

// This file is read before the player's own (`app.js`), which calls into it from its first lines. So the
// keys are found the long way here: the short one is the player's.
document.getElementById("open-now").addEventListener("click", openNow);
document.getElementById("words").addEventListener("wheel", wordsMoved, { passive: true });
document.getElementById("words").addEventListener("touchmove", wordsMoved, { passive: true });
document.getElementById("now-follow").addEventListener("click", () => {
  following = true;
  byId("now-follow").hidden = true;
  const was = lineNow;
  lineNow = -2;
  markLine(was);
});
