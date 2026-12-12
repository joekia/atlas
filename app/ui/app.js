// The first screens. Each box tries one thing the rest of the app will lean on, and says what happened.
//
// - The two halves: a page can call a command on the Rust side and get an answer.
// - A cover and a song: a picture and a player can be given an address that only the app understands
//   (media://...), which the Rust side answers by asking Navidrome. The page is never given a sign-in.
"use strict";

const tauri = window.__TAURI__;
const byId = (id) => document.getElementById(id);

// Where the Rust side answers for covers and songs. Windows spells the same address another way.
let mediaBase = "media://localhost";

// ---- The two halves

let times = 0;

async function ask() {
  times += 1;
  if (!tauri) {
    said("answer", "This page is open outside the app, so there is no Rust side to ask.", true);
  } else {
    try {
      const about = await tauri.core.invoke("about");
      if (about.system === "windows") {
        mediaBase = "http://media.localhost";
      }
      said("answer", `The Rust side answered: ${about.name} ${about.version} on ${about.system}.`, false);
    } catch (why) {
      said("answer", `The Rust side did not answer: ${why}`, true);
    }
  }
  byId("asked").textContent = `ASKED ${times} ${times === 1 ? "TIME" : "TIMES"}`;
}

function said(id, text, wrong) {
  byId(id).textContent = text;
  byId(id).classList.toggle("is-wrong", wrong);
}

// ---- A cover and a song

const player = byId("player");
const cover = byId("cover");
let started = performance.now();

// One line in the record: seconds since Load was pressed, then what happened.
function note(text) {
  const at = ((performance.now() - started) / 1000).toFixed(2).padStart(7, " ");
  const log = byId("log");
  log.textContent += `${at}  ${text}\n`;
  log.scrollTop = log.scrollHeight;
}

function clock(seconds) {
  if (!Number.isFinite(seconds)) {
    return "unknown";
  }
  const whole = Math.floor(seconds);
  return `${Math.floor(whole / 60)}:${String(whole % 60).padStart(2, "0")}`;
}

async function load(event) {
  event.preventDefault();
  const id = byId("song-id").value.trim();
  if (!id) {
    said("song-said", "Paste a song's id first.", true);
    return;
  }
  if (!tauri) {
    said("song-said", "This page is open outside the app, so there is no Rust side to ask.", true);
    return;
  }
  started = performance.now();
  byId("log").textContent = "";
  byId("song").hidden = true;
  player.removeAttribute("src");
  player.load();
  said("song-said", "Asking Navidrome about that song.", false);
  let song;
  try {
    song = await tauri.core.invoke("song", { id });
  } catch (why) {
    said("song-said", String(why), true);
    note(`song: ${why}`);
    return;
  }
  note(`song: found "${song.title}" by ${song.artist}`);
  said("song-said", "Navidrome knows it. The cover and the sound come from the Rust side.", false);
  byId("title").textContent = song.title;
  byId("artist").textContent = [song.artist, song.album].filter(Boolean).join(" · ");
  byId("readout").textContent = [song.readout, song.seconds ? clock(song.seconds) : ""].filter(Boolean).join("  //  ");
  byId("song").hidden = false;
  // An id goes into an address with every mark that means something there written out of the way.
  coverPath = song.cover ? `/cover/${encodeURIComponent(song.cover)}/400` : "";
  if (coverPath) {
    note(`cover: asking for ${song.cover}`);
    cover.src = mediaBase + coverPath;
  } else {
    cover.removeAttribute("src");
    note("cover: Navidrome names no cover for this song");
  }
  player.src = `${mediaBase}/song/${encodeURIComponent(song.id)}`;
  player.load();
}

// The address of the cover on show, without its start. Kept so that a failure can be looked into.
let coverPath = "";

cover.addEventListener("load", () => note(`cover: loaded, ${cover.naturalWidth} x ${cover.naturalHeight}`));
cover.addEventListener("error", async () => {
  if (!coverPath) {
    return;
  }
  note("cover: did NOT load");
  // The page is not told why. The Rust side can say what it answers for that address.
  try {
    note(`cover: asked again by command, the Rust side answers: ${await tauri.core.invoke("look", { path: coverPath })}`);
  } catch (why) {
    note(`cover: asked again by command, and that failed: ${why}`);
  }
});

const errors = { 1: "stopped by the page", 2: "the network failed", 3: "it could not be decoded", 4: "this kind of file or address is not supported" };
player.addEventListener("error", () => {
  const error = player.error;
  note(`sound: FAILED, ${error ? errors[error.code] || `code ${error.code}` : "no reason given"}${error && error.message ? ` (${error.message})` : ""}`);
});
player.addEventListener("loadedmetadata", () => note(`sound: ready, the player says it is ${clock(player.duration)} long`));
player.addEventListener("canplay", () => note("sound: enough has arrived to start"));
player.addEventListener("playing", () => note(`sound: playing from ${clock(player.currentTime)}`));
player.addEventListener("pause", () => note(`sound: paused at ${clock(player.currentTime)}`));
player.addEventListener("waiting", () => note(`sound: waiting for more at ${clock(player.currentTime)}`));
player.addEventListener("stalled", () => note("sound: no more is arriving"));
player.addEventListener("seeking", () => note(`sound: jumping to ${clock(player.currentTime)}`));
player.addEventListener("seeked", () => note(`sound: jumped to ${clock(player.currentTime)}`));
player.addEventListener("ended", () => note("sound: played to its end"));

function jump(to) {
  if (!Number.isFinite(player.duration)) {
    note("sound: can't jump, the player does not know how long the song is");
    return;
  }
  player.currentTime = Math.max(0, to(player.duration));
  player.play().catch((why) => note(`sound: could not start, ${why}`));
}

byId("ask").addEventListener("click", ask);
byId("load").addEventListener("submit", load);
byId("middle").addEventListener("click", () => jump((length) => length / 2));
byId("near-end").addEventListener("click", () => jump((length) => length - 10));
ask();
