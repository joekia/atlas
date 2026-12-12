// The first screens. Each box does one thing the rest of the app will lean on, and says what happened.
//
// - Sign in: the page asks the Rust side who is signed in. When nobody is, it shows a form, and hands what is
//   typed to the Rust side, which asks Navidrome and keeps the password in the keychain. The page keeps
//   nothing: not the password, and no address that would work as a sign-in.
// - A test player: a picture and a player are given an address that only the app understands
//   (media://...), which the Rust side answers by asking Navidrome. It stands in until the queue is built.
// - The library (library.js): artists, albums, an album's songs.
"use strict";

const tauri = window.__TAURI__;
const byId = (id) => document.getElementById(id);

// Where the Rust side answers for covers and songs. Windows spells the same address another way.
let mediaBase = "media://localhost";

function said(id, text, wrong) {
  byId(id).textContent = text;
  byId(id).classList.toggle("is-wrong", wrong);
}

// ---- Sign in

// Shows one of three things: starting, the sign-in form, or what a signed-in person sees (who is signed in
// and the test player in a column, the library beside it).
function show(which) {
  byId("starting").hidden = which !== "starting";
  byId("sign-in").hidden = which !== "sign-in";
  byId("side").hidden = which !== "signed-in";
  byId("library").hidden = which !== "signed-in";
  byId("page").classList.toggle("is-in", which === "signed-in");
}

// "https://music.example.ts.net" is shown as "music.example.ts.net".
function plainAddress(address) {
  return address.startsWith("https://") ? address.slice("https://".length) : address;
}

// Puts on screen what the Rust side said about the sign-in.
function showSession(info) {
  if (info.signed_in) {
    const from = info.from_shell ? " This sign-in comes from ND_URL, ND_USER and ND_PASS in the Terminal window the app was started from." : "";
    said("who", `${info.user} on ${plainAddress(info.address)}, which is ${info.server}.${from}`, false);
    byId("who-note").textContent = info.note || "";
    byId("who-note").hidden = !info.note;
    said("sign-out-said", "", false);
    byId("password").value = "";
    byId("password").type = "password";
    byId("show-password").textContent = "Show";
    show("signed-in");
    openLibrary();
    return;
  }
  // The address and user name that are known are filled in, unless something has been typed there already.
  if (!byId("address").value) {
    byId("address").value = plainAddress(info.address);
  }
  if (!byId("user").value) {
    byId("user").value = info.user;
  }
  said("sign-in-said", info.why || "", Boolean(info.why));
  byId("retry").hidden = !info.can_retry;
  show("sign-in");
}

// Asks the Rust side who is signed in. Run when the app starts, and by "Try again".
async function start() {
  said("starting-said", "Checking the sign-in.", false);
  show("starting");
  if (!tauri) {
    said("starting-said", "This page is open outside the app, so there is no Rust side to ask.", true);
    return;
  }
  try {
    const about = await tauri.core.invoke("about");
    if (about.system === "windows") {
      mediaBase = "http://media.localhost";
    }
    showSession(await tauri.core.invoke("session"));
  } catch (why) {
    said("starting-said", `The sign-in could not be checked: ${why}`, true);
  }
}

async function signIn(event) {
  event.preventDefault();
  byId("sign-in-go").disabled = true;
  said("sign-in-said", "Asking Navidrome.", false);
  try {
    const info = await tauri.core.invoke("sign_in", {
      address: byId("address").value,
      user: byId("user").value,
      password: byId("password").value,
    });
    showSession(info);
  } catch (why) {
    said("sign-in-said", String(why), true);
    // The password that did not work is marked, so that typing puts a new one in its place. Left as it
    // was, the next one typed would be added to its end, unseen, and be wrong again.
    byId("password").focus();
    byId("password").select();
  }
  byId("sign-in-go").disabled = false;
}

// Shows the password as letters, or hides it again.
function showPassword() {
  const shown = byId("password").type === "text";
  byId("password").type = shown ? "password" : "text";
  byId("show-password").textContent = shown ? "Show" : "Hide";
}

async function signOut() {
  try {
    await tauri.core.invoke("sign_out");
  } catch (why) {
    said("sign-out-said", String(why), true);
    return;
  }
  // Nothing of the library or of the song that was on show stays behind.
  closeLibrary();
  byId("song").hidden = true;
  byId("log").textContent = "";
  coverPath = "";
  cover.removeAttribute("src");
  player.removeAttribute("src");
  player.load();
  showSession(await tauri.core.invoke("session"));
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
  said("song-said", "Asking Navidrome about that song.", false);
  let song;
  try {
    song = await tauri.core.invoke("song", { id });
  } catch (why) {
    said("song-said", String(why), true);
    return;
  }
  showSong(song, false);
}

// Puts a song in the test player: what it is, its cover, its sound. With `andPlay` it starts at once, which
// the web view allows because a press led here.
function showSong(song, andPlay) {
  started = performance.now();
  saidAt = -100;
  stuckAt = -1;
  byId("log").textContent = "";
  note(`song: "${song.title}" by ${song.artist}`);
  said("song-said", "The cover and the sound come from the Rust side.", false);
  byId("title").textContent = song.title;
  byId("artist").textContent = [song.artist, song.album].filter(Boolean).join(" · ");
  byId("readout").textContent = [song.readout, song.seconds ? clock(song.seconds) : ""].filter(Boolean).join("  //  ");
  byId("song").hidden = false;
  // An id goes into an address with every mark that means something there written out of the way.
  coverPath = song.cover ? `/cover/${encodeURIComponent(song.cover)}/400` : "";
  if (!coverPath) {
    cover.removeAttribute("src");
    note("cover: Navidrome names no cover for this song");
  } else if (cover.src === mediaBase + coverPath && cover.complete && cover.naturalWidth > 0) {
    // The web view says nothing about a picture it already shows, so the record says it here.
    note("cover: the same as the song before, already on show");
  } else {
    note(`cover: asking for ${song.cover}`);
    cover.src = mediaBase + coverPath;
  }
  player.src = `${mediaBase}/song/${encodeURIComponent(song.id)}`;
  player.load();
  if (andPlay) {
    startPlaying();
  }
}

// Asks the player to start, in the same breath as the press that led here: the web view wants that.
//
// When another song was playing, the web view answers "aborted" to this request though it goes on to play.
// (It gives that answer to every request that is open when the old song is dropped, and this one has just
// been made.) Seen on the Mac, Dec 11. So that answer is not a failure. In case some web view does stop
// there, the player is asked once more when enough of the song has arrived, unless the person has paused.
function startPlaying() {
  const address = player.src;
  player.play().catch((why) => {
    if (!why || why.name !== "AbortError") {
      note(`sound: could not start, ${why}`);
      return;
    }
    note("sound: changing songs, it starts when enough has arrived");
    let paused = false;
    player.addEventListener("pause", () => { paused = true; }, { once: true });
    player.addEventListener("canplay", () => {
      if (player.src === address && player.paused && !paused) {
        player.play().catch((again) => note(`sound: could not start, ${again}`));
      }
    }, { once: true });
  });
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

// How far the song has arrived without a break, counted from where it is playing.
function loadedUpTo() {
  const loaded = player.buffered;
  for (let part = 0; part < loaded.length; part += 1) {
    if (loaded.start(part) <= player.currentTime + 0.5 && loaded.end(part) >= player.currentTime) {
      return loaded.end(part);
    }
  }
  return player.currentTime;
}

// Every ten seconds of the song, the record says where it is and how far ahead it has arrived.
let saidAt = -100;
player.addEventListener("timeupdate", () => {
  if (Math.abs(player.currentTime - saidAt) >= 10) {
    saidAt = player.currentTime;
    note(`sound: at ${clock(player.currentTime)}, arrived up to ${clock(loadedUpTo())}`);
  }
});

// The web view does not always say when a song stops to wait. So once a second this looks whether a song
// that should be playing has moved, and says so once when it has not.
let stuckAt = -1;
let before = -1;
setInterval(() => {
  const at = player.currentTime;
  const shouldMove = !player.paused && !player.ended && !player.seeking && player.readyState > 0;
  if (shouldMove && at === before && stuckAt !== at) {
    stuckAt = at;
    note(`sound: STOPPED TO WAIT at ${clock(at)}, arrived up to ${clock(loadedUpTo())}`);
  } else if (at !== before && stuckAt >= 0 && shouldMove) {
    note(`sound: going again at ${clock(at)}`);
    stuckAt = -1;
  }
  before = at;
}, 1000);

function jump(to) {
  if (!Number.isFinite(player.duration)) {
    note("sound: can't jump, the player does not know how long the song is");
    return;
  }
  player.currentTime = Math.max(0, to(player.duration));
  player.play().catch((why) => note(`sound: could not start, ${why}`));
}

byId("sign-in-form").addEventListener("submit", signIn);
byId("show-password").addEventListener("click", showPassword);
byId("retry").addEventListener("click", start);
byId("sign-out").addEventListener("click", signOut);
byId("load").addEventListener("submit", load);
byId("middle").addEventListener("click", () => jump((length) => length / 2));
byId("near-end").addEventListener("click", () => jump((length) => length - 10));
// The page is started at the end of library.js, once both scripts have been read.
