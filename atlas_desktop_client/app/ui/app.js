// The first screens. Each box does one thing the rest of the app will lean on, and says what happened.
//
// - Sign in: the page asks the Rust side who is signed in. When nobody is, it shows a form, and hands what is
//   typed to the Rust side, which asks Navidrome and keeps the password in the keychain. The page keeps
//   nothing: not the password, and no address that would work as a sign-in.
// - The queue and the player bar: the Rust side keeps the songs lined up, plays them, and says what is to be shown of
//   it. The page shows that and passes the presses on. It has a player of its own for the songs the engine does not
//   play, and that one does what the Rust side says too. A picture and that player are given an address that only
//   the app understands (media://...), which the Rust side answers by asking Navidrome.
// - The library (library.js): artists, albums, an album's songs, search. The settings take its place while
//   they are open: which device the sound goes to, and the record of what happened.
"use strict";

const tauri = window.__TAURI__;
const byId = (id) => document.getElementById(id);
// Which computer this is counts for a few words only: what the page does is the same on both.
const ON_WINDOWS = navigator.userAgent.includes("Windows");
document.documentElement.classList.toggle("is-windows", ON_WINDOWS);
const KEPT_IN = ON_WINDOWS ? "Windows' Credential Manager" : "this computer's keychain";
byId("kept-in").textContent = KEPT_IN;
// Waits until all scripts are read. The page is started by library.js, and what is asked for then may be answered before.
const scriptsRead = async () => document.readyState !== "loading" || new Promise((done) => document.addEventListener("DOMContentLoaded", done, { once: true }));

// Where the Rust side answers for covers and songs. Windows spells the same address another way.
let mediaBase = "media://localhost";
// Where a part of an artist's look is: Atlas's, a file that was added by hand, or a cover, as large as it is shown. It is
// here because a page can be drawn before artist.js has been read.
const lookAddress = (part) => mediaBase + (part.cover ? `/cover/${encodeURIComponent(part.cover)}/1200` : `/${part.own ? "pick" : "look"}/${part.f}`);

function said(id, text, wrong) {
  byId(id).textContent = text;
  byId(id).classList.toggle("is-wrong", wrong);
}

// Says something on the bar that asks for nothing. It goes by itself.
let noteGoes = 0;
function saidForNow(words, stays = 3000, wrong = false) {
  const bar = byId("bar-said"), there = () => bar.textContent === words;
  clearTimeout(noteGoes);
  said("bar-said", words, wrong);
  noteGoes = setTimeout(async () => {
    if (there() && !isCalm()) await bar.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 300, easing: "ease-out" }).finished.catch(() => {});
    if (there()) said("bar-said", "", false);
  }, stays);
}

// ---- Sound out

// Which sound output devices the system has, and which one the engine would play to. The Rust side lists
// them and words every line. The page shows the lines and puts them in the record. No sound is made.
//
// One question at a time, in their order: what is chosen while the outputs are being asked for waits for that answer.
let soundAsked = Promise.resolve(), soundWaits = 0;
function askSound(what) {
  soundWaits += 1;
  soundAsked = soundAsked.then(what, what).finally(() => (soundWaits -= 1));
  return soundAsked;
}

// Keeps the sound output devices as the Rust side tells them, for the settings (settings.js).
let soundTold = { said: "", wrong: false, devices: [] }, soundAgain = 0, soundWas = "";
function showSound(told) {
  // It is asked for again and again while it is on show, and is the same nearly every time.
  clearTimeout(soundAgain);
  if (told.looks) soundAgain = setTimeout(openSound, 1900, true);
  const now = JSON.stringify({ ...told, looks: 0 });
  if (now === soundWas) return;
  soundWas = now;
  const names = ({ said, devices }) => JSON.stringify([said, (devices || []).map((one) => one.name)]), isNews = names(told) !== names(soundTold);
  soundTold = { devices: [], ...told };
  drawSettings();
  drawDevices();
  for (const line of (isNews && told.lines) || []) {
    note(line);
  }
  askCorrected();
}

// The headphones whose sound can be corrected, for the output it goes to (engine/src/correct.rs). It is chosen for each output on
// its own, and off until then.
let corrected = null;
async function askCorrected() {
  try {
    corrected = await tauri.core.invoke("headphones");
  } catch (why) {
    note(`headphones: FAILED, ${why}`);
    if (corrected) corrected = { ...corrected, said: String(why) };
  }
  drawSettings();
}
// The sound may go to another output by now than the one the row names: then nothing is chosen, and the row says why.
async function correctFor(to) {
  try {
    corrected = await tauri.core.invoke("headphones_pick", { output: corrected.output, to });
    note(`headphones: ${corrected.said}`);
    drawSettings();
  } catch (why) {
    await askCorrected();
    note(`headphones: FAILED, ${why}`);
    if (corrected) corrected = { ...corrected, said: String(why) };
    drawSettings();
  }
}

// Chooses the device the engine plays to, or with no name goes back to the usual rule. The song that plays goes on there from
// its place. When a speaker can't be reached, nothing changes.
const pickSound = (name) => askSound(async () => {
  note(name ? `sound out: chosen, ${name}` : "sound out: follows the system's own again");
  try {
    showSound(await tauri.core.invoke("sound_pick", { name }));
  } catch (why) {
    showSound({ ...soundTold, looks: false, lines: [], said: `The device could not be chosen: ${why}.`.replace(/\.\.$/, "."), wrong: true });
    // The list goes back to the one that plays.
    drawSettings();
    note(`sound out: FAILED to choose, ${why}`);
  }
});

// Has ATLAS keep the device to itself while it plays, or share it. Only Windows has this.
async function setAlone(on) {
  try {
    showSound(await tauri.core.invoke("sound_alone", { on }));
    note(`sound out: exclusive mode ${on ? "on" : "off"}, from the next song on`);
  } catch (why) {
    drawSettings();
    note(`sound out: FAILED to change exclusive mode, ${why}`);
  }
}

// `again`: by itself, while they are on show. Then what could not be chosen stays said for as long as they are the same.
const openSound = (again = false) => soundWaits || askSound(async () => {
  try {
    const told = await tauri.core.invoke("sound_out");
    if (!again || !soundTold.wrong || JSON.stringify(told.devices) !== JSON.stringify(soundTold.devices)) showSound(told);
  } catch (why) {
    showSound({ said: `The sound output devices could not be asked for: ${why}`, wrong: true });
    note(`sound out: FAILED, ${why}`);
  }
});
// Headphones are put on, a speaker is plugged in: the system tells a page nothing of it.
setInterval(() => !document.hidden && (!byId("settings").hidden || devicesOnShow()) && openSound(true), 4000);

// ---- Sign in

// Shows one of three things: starting, the sign-in form, or what a signed-in person sees (a line along the
// top, the library, the queue in a column at the right, the player bar along the bottom).
function show(which) {
  byId("starting").hidden = which !== "starting";
  byId("sign-in").hidden = which !== "sign-in";
  byId("top").hidden = which !== "signed-in";
  byId("side").hidden = which !== "signed-in";
  byId("library").hidden = which !== "signed-in";
  byId("settings").hidden = true;
  byId("now").hidden = true;
  byId("bar").hidden = which !== "signed-in";
  byId("page").classList.toggle("is-in", which === "signed-in");
}

// A saved queue can be used before the library is reachable.
let offlineStart = false;

// Puts on screen what the Rust side said about the sign-in.
function showSession(info) {
  if (info.signed_in) {
    // Who is signed in is not shown: there is one user. Only something to mind about the sign-in is said.
    said("sign-in-note", info.note || "", false);
    byId("password").value = "";
    byId("password").type = "password";
    byId("show-password").textContent = "Show";
    show("signed-in");
    offlineStart = Boolean(info.offline);
    drawLine({ up: !offlineStart, seconds: 0 });
    fileRequest += 1;
    savedIds.clear();
    wordsOf.clear();
    openLibrary();
    openQueue();
    openSound();
    if (!offlineStart) {
      openKeys();
      lookForNews();
    }
    return;
  }
  // The address and user name that are known are filled in, unless something has been typed there already.
  if (!byId("address").value) {
    // "https://music.example.ts.net" is shown as "music.example.ts.net".
    byId("address").value = info.address.startsWith("https://") ? info.address.slice("https://".length) : info.address;
  }
  if (!byId("user").value) {
    byId("user").value = info.user;
  }
  said("sign-in-said", info.why || "", Boolean(info.why));
  byId("retry").hidden = !info.can_retry;
  show("sign-in");
  document.documentElement.classList.remove("is-changing");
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
    const from = performance.now(), who = await tauri.core.invoke("session");
    note(`page: who is signed in: answered in ${Math.round(performance.now() - from)} ms`);
    showSession(who);
  } catch (why) {
    said("starting-said", `The sign-in could not be checked: ${why}`, true);
    document.documentElement.classList.remove("is-changing");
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

// ---- The queue and the player bar

const player = byId("player");
const cover = byId("cover");
const seek = byId("seek");
// The queue as the Rust side last told it. `at` is where the current song is in `songs`, or null. `serials` has a
// number for each song, which it keeps for as long as it is in the queue. `from` is where the songs were played
// from, `sleep` the sleep timer (null, "song", or the time it is up), `cleared` how many songs can be brought back.
// The queue is drawn in queue.js.
let queue = { songs: [], serials: [], at: null, repeat: "off", from: null, sleep: null, cleared: 0 };
// The number of the news the queue came with (`playing.turn`).
let queueTurn = 0;
// How the player stands, as the Rust side last said: `Player::shown` in engine/src/player.rs has it field by field.
let playing = {
  turn: 0, song: null, serial: null, goes: false, moves: false, opening: false, settles: false, at: 0, length: 0, can_jump: false, sound: "", by: null, play: 0,
  signal: { format: "Audio", mode: "Source", tone: "", more: "Output details appear when playback starts." },
  keys: Object.fromEntries(["play", "previous", "next", "love", "shuffle", "repeat"].map((key) => [key, { sign: key, words: { play: "Play", previous: "Previous", next: "Next", love: "Love", shuffle: "Shuffle is off", repeat: "Repeat is off" }[key], can: false }])),
  mix: null, volume: { percent: 100, words: "" }, says: { number: 0, words: "", wrong: false, stays: null }, other: null, engine: true, upto: 0,
};

// Ask once per group of rows, and again as downloads finish or make room on disk.
const savedIds = new Set();
let checkingFiles = 0;
let fileRequest = 0;
async function onDisk(ids) {
  return new Set(await tauri.core.invoke("available", { ids: [...new Set(ids)] }));
}

// A mix may be played directly from Explore, without ever drawing its tracks.
async function savedSongs(songs) {
  try {
    const ids = await onDisk(songs.map(song => song.id));
    const local = songs.filter(song => ids.has(song.id));
    for (const id of ids) savedIds.add(id);
    if (!local.length) said("library-said", "These songs need a connection.", false);
    return local;
  } catch (why) {
    said("library-said", String(why), true);
    return [];
  }
}

function markFiles() {
  if (checkingFiles) return;
  checkingFiles = requestAnimationFrame(async () => {
    checkingFiles = 0;
    const request = ++fileRequest;
    const rows = [...document.querySelectorAll("[data-song]")];
    const ids = rows.map(row => row.dataset.song);
    if (!ids.length || byId("top").hidden) return;
    try {
      const saved = await onDisk(ids);
      if (request !== fileRequest) return;
      savedIds.clear();
      for (const id of saved) savedIds.add(id);
      for (const row of rows) {
        const local = savedIds.has(row.dataset.song);
        row.classList.toggle("on-disk", local);
        row.classList.toggle("needs-download", !local);
        const button = row.querySelector(".track-title, .queue-song");
        // (a song of the month has a key with words of its own, months.js)
        if (button) button.title = local ? "Available offline" : "Requires a connection";
      }
    } catch (why) {
      note(`Could not check saved songs. ${why}`);
    }
  });
}
setInterval(() => {
  if (lineUp && isGoing()) markFiles();
}, 10000);

// True while the slider for the place in the song is held, so the song's own progress does not move it.
let held = false;
let started = performance.now();
// The lines of the record.
const noted = [...(cameFrom?.noted || [])];

// One line in the record: seconds since the song was started, then what happened.
// What the page notes while the Rust side's lines are on their way here stands under them: a song's own line comes first.
let linesAsked = false;
const notedAfter = [];
function note(text) {
  if (linesAsked) notedAfter.push(text);
  else writeDown(text);
}

function writeDown(text) {
  const at = ((performance.now() - started) / 1000).toFixed(2).padStart(7, " ");
  noted.push(`${at}  ${text}`);
  // The record is kept from song to song, so that what went wrong is still there after the next song
  // started. The oldest lines go when it gets long.
  if (noted.length > 400) {
    noted.splice(0, noted.length - 400);
  }
  const log = byId("log");
  log.textContent = `${noted.join("\n")}\n`;
  log.scrollTop = log.scrollHeight;
}

function clock(seconds) {
  if (!Number.isFinite(seconds)) {
    return "unknown";
  }
  const whole = Math.floor(seconds);
  return `${Math.floor(whole / 60)}:${String(whole % 60).padStart(2, "0")}`;
}

// The current song, or null.
function current() {
  return queue.at === null ? null : queue.songs[queue.at] || null;
}

// Why the queue does not do what was asked. It is said in its box, and over the player while that is out of sight: shut, or with
// the lyrics in its place.
const REFUSED_STAYS = 8000;
function queueRefuses(why, wrong = true) {
  const line = byId("queue-said"), words = String(why);
  said("queue-said", words, wrong);
  const { top } = line.getBoundingClientRect();
  if (!line.checkVisibility({ visibilityProperty: true }) || top < 0 || top > byId("bar").getBoundingClientRect().top) saidForNow(words, REFUSED_STAYS, wrong);
}

// Waits for the Rust side's answer to a change of the queue, and shows it, or why there is none. True when the change was made.
async function change(asking) {
  let answer;
  try {
    answer = await asking;
  } catch (why) {
    queueRefuses(why);
    return false;
  }
  took(answer);
  return true;
}

// Takes what the Rust side answers to a press, or tells by itself: how the player stands, and with it the queue when that
// changed. News that was overtaken by newer news is dropped.
function took(answer) {
  const told = answer.player, before = playing, newer = told.turn > before.turn, line = answer.songs && told.turn > queueTurn;
  if (newer) {
    playing = told;
    // A jump that is on its way has the last word on where the song is.
    if (told.serial !== before.serial) held = false;
    else if (jumps) playing.at = before.at;
  }
  if (line) {
    queueTurn = told.turn;
    queue = {
      songs: answer.songs, serials: answer.serials || [], at: answer.at, repeat: answer.repeat, shuffle: answer.shuffle === true,
      from: answer.from || null, sleep: answer.sleep || null, cleared: answer.cleared || 0, mix: answer.mix || null,
    };
    drawQueue();
    // The Now playing view is for the queue's current song.
    nowSong(current());
  }
  if (newer) {
    if (told.engine !== before.engine) drawSettings();
    if (told.says.number !== before.says.number) sayPlayer(told.says, before.turn === 0);
    steerWeb();
  }
  if (!newer && !line) return;
  fetchLines();
  if (cameFrom && before.turn === 0 && playing.goes && playing.song) note(`sound: "${playing.song.title}" goes on from the page before, at ${clock(playing.at)}`);
  // Music that begins here is what the bar is for again (connect.js).
  if (playing.goes && !before.goes && before.turn > 0) farBack();
  if (!playing.settles) coverOnBar();
  drawPlayer();
  drawTime();
  drawDevices();
}

// Whatever of the player bar changed since it was drawn last. Where the song is changes all the time, and has its own.
let barDrawn = "";
function drawPlayer() {
  const now = JSON.stringify([{ ...playing, at: 0, upto: 0, turn: 0 }, queueTurn, farHeld() && onBar()]);
  if (now === barDrawn) return;
  barDrawn = now;
  drawBar();
}

// A line of the player's on the bar. Without words it clears the bar, whoever has written there. A page that has just come
// leaves that be, and what was only for a moment.
function sayPlayer({ words, wrong, stays }, first) {
  if (first && !words) return;
  if (stays && !first) saidForNow(words, stays);
  else if (!stays) said("bar-said", words, wrong);
}

// Puts what the Rust side has written down since the last time into the record. Each song starts the count of seconds
// again, under a line of its own.
let linesSeen = cameFrom?.lines ?? 0;
async function fetchLines() {
  if (linesAsked) return;
  linesAsked = true;
  while (playing.upto > linesSeen) {
    try {
      const told = await tauri.core.invoke("player_lines", { since: linesSeen });
      linesSeen = Math.max(told.upto, linesSeen + 1);
      for (const line of told.lines) {
        if (line.startsWith("---- song")) {
          started = performance.now();
          saidAt = -100;
          stuckAt = -1;
        }
        writeDown(line);
      }
    } catch (why) {
      writeDown(`player: what it wrote down could not be read. ${why}`);
      break;
    }
  }
  linesAsked = false;
  for (const text of notedAfter.splice(0)) writeDown(text);
}

// True while the sound is going, or about to: what the Play key shows as "Pause".
function isGoing() {
  return playing.goes;
}

// Presses one of the player's keys, on the Rust side (`Playing::key`), and shows what came of it.
async function steer(what, to = null) {
  try {
    took(await tauri.core.invoke("player_press", { what, to }));
  } catch (why) {
    said("bar-said", String(why), true);
  }
}

// How often somebody asked for something to play. What has to get its songs first looks here whether something else was
// started meanwhile (thisday.js).
let playsAsked = 0;

// Called by the library. These songs take the queue's place, and the one at `at` plays. `from` is where they come
// from, for the queue to say: { kind, id, name, cover }, with a kind that queue.js knows. When they are the beginning of all songs,
// `rest` says what follows them, { order, from }: the Rust side lines that up behind them while the song plays already.
async function playSongs(songs, at, from = null, rest = null) {
  playsAsked += 1;
  if (!lineUp) {
    const local = await savedSongs(songs);
    if (!local.length) return false;
    at = at === 0 ? 0 : local.indexOf(songs[at]);
    if (at < 0) return false;
    songs = local;
    rest = null;
  }
  farBack();
  return change(tauri.core.invoke("queue_play", { songs, at, from, ...(rest && { rest }) }));
}

// Plays this song from a moment in it, in seconds. What was lined up stays.
function hearSong(song, seconds) {
  playsAsked += 1;
  farBack();
  return change(tauri.core.invoke("queue_hear", { song, seconds }));
}

// Called by the library. Adds songs right after the current one (`next`), or at the end.
function addSongs(songs, next) {
  return change(tauri.core.invoke("queue_add", { songs, next }));
}

// Called once someone is signed in: shows the queue and the player as the Rust side has them. That is the queue of the
// last run when there was one, with its current song waiting for a press on Play, or whatever plays already.
async function openQueue() {
  openAutoplay();
  let answer;
  try {
    answer = await tauri.core.invoke("queue");
  } catch (why) {
    queueRefuses(why);
    return;
  }
  await scriptsRead();
  took(answer);
}

// Autoplay: whether songs that fit are lined up when the queue is about to run out, and how much the fit
// counts, 0 to 100. The Rust side keeps it and does the lining up. This is how it stood when last told.
let autoplay = { on: true, strength: 70 };

// How much the fit counts, in words.
function fitInWords(strength) {
  return strength === 0 ? "Any song" : strength < 35 ? "Loose" : strength < 70 ? "Fairly close" : strength < 100 ? "Close" : "Closest";
}

function drawAutoplay() {
  const key = byId("autoplay");
  sign("autoplay", "endless", autoplay.on ? "Autoplay is on" : "Autoplay is off");
  lightKey(key, autoplay.on);
  const fit = byId("autoplay-fit");
  // The fit is shuffle's too, so the slider stays live while autoplay is off.
  fit.value = String(autoplay.strength);
  fit.setAttribute("aria-valuetext", fitInWords(autoplay.strength));
  byId("autoplay-fit-said").textContent = String(autoplay.strength);
  const how = autoplay.strength === 0 ? "Any songs from the library" : `Songs that fit the last ones (${fitInWords(autoplay.strength).toLowerCase()}, by tempo, genre and key)`;
  const auto = autoplay.on ? `${how} are lined up when the queue is about to run out.` : "Autoplay is off. The music stops when the queue ends.";
  const mixed = autoplay.strength === 0 ? "Shuffle is by chance alone." : "Shuffle keeps songs that fit together, and artists apart.";
  said("autoplay-said", `${auto} ${mixed}${queue.mix && autoplay.strength ? " Both look for songs that mix first." : ""}`, false);
}

async function openAutoplay() {
  try {
    autoplay = await tauri.core.invoke("autoplay");
  } catch (why) {
    note(`autoplay: the setting could not be read. ${why}`);
  }
  drawAutoplay();
}

// Switches autoplay, or sets how much the fit counts. The Rust side answers with how it stands now.
async function setAutoplay(on, strength) {
  try {
    autoplay = await tauri.core.invoke("autoplay_set", { on, strength });
  } catch (why) {
    queueRefuses(why);
    return;
  }
  drawAutoplay();
  // The queue says what autoplay does too, and so do the settings.
  drawQueue();
  drawSettings();
}

// The player bar: what the current song is, and which keys can be pressed.
// The signs on the bar's keys: thin lines with square ends, as the design system has them. Previous, Pause
// and Next are its own. Each is drawn in a square of 14.
const SIGN_LINE = 'fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="square" stroke-linejoin="miter"';
const SIGNS = {
  // The two are each other upside down: the play sign at the top of the list, and at its end (Joey, Dec 29, 2026).
  playNext: `<path d="M1 12.5h12M1 9h12M1 5.5h5" ${SIGN_LINE}/><path d="M8 0v7l6-3.5z" fill="currentColor"/>`,
  playLast: `<path d="M1 1.5h12M1 5h12M1 8.5h5" ${SIGN_LINE}/><path d="M8 7v7l6-3.5z" fill="currentColor"/>`,
  listAdd: `<path d="M1 2h12M1 6h5M1 10h4M8 9h5M10.5 6.5v5" ${SIGN_LINE}/>`,
  // A picture for the whole screen (room.js).
  screen: `<path d="M1 2h12v8.2H1zM4.5 12.8h5" ${SIGN_LINE}/>`,
  // A video, the whole screen and back out of it, and how loud (watch.js).
  video: `<path d="M1 2.5h12v9H1z" ${SIGN_LINE}/><path d="M5.6 4.7 9.6 7l-4 2.3z" fill="currentColor"/>`,
  whole: `<path d="M1.5 5V1.5H5M9 1.5h3.5V5M12.5 9v3.5H9M5 12.5H1.5V9" ${SIGN_LINE}/>`,
  shrink: `<path d="M5 1.5V5H1.5M12.5 5H9V1.5M9 12.5V9h3.5M1.5 9H5v3.5" ${SIGN_LINE}/>`,
  speaker: `<path d="M1.5 5H4l3-2.7v9.4L4 9H1.5zM9.3 4.9c1 1.2 1 3 0 4.2M11.2 3.2c2 2.2 2 5.4 0 7.6" ${SIGN_LINE}/>`,
  // The map's: orbits with a song on one, songs that sound alike, a page of a calendar, the middle, and out of sight.
  rings: `<circle cx="7" cy="7" r="5.6" ${SIGN_LINE}/><circle cx="7" cy="7" r="2" ${SIGN_LINE}/><path d="M9.4 1.2h3.2v3.2H9.4z" fill="currentColor"/>`,
  genres: `<path d="M3 3.5 7 7l4.5-3M7 7l-2.5 4.5M7 7l4 3.5" fill="none" stroke="currentColor"/><path d="M1.7 2.2h2.6v2.6H1.7zM5.4 5.4h3.2v3.2H5.4zM10.4 2.9h2.2v2.2h-2.2zM3.4 10.4h2.2v2.2H3.4zM9.8 9.3h2.4v2.4H9.8z" fill="currentColor"/>`,
  years: `<path d="M1.5 3h11v9.5h-11zM1.5 6h11M4.5 1.2V3M9.5 1.2V3" ${SIGN_LINE}/>`,
  less: `<path d="M3 7h8" ${SIGN_LINE}/>`,
  more: `<path d="M3 7h8M7 3v8" ${SIGN_LINE}/>`,
  centre: `<path d="M7 1.5v2.2M7 10.3v2.2M1.5 7h2.2M10.3 7h2.2" ${SIGN_LINE}/><path d="M5.7 5.7h2.6v2.6H5.7z" fill="currentColor"/>`,
  hide: `<path d="M1 7c1.8-2.7 3.8-4 6-4s4.2 1.3 6 4c-1.8 2.7-3.8 4-6 4S2.8 9.7 1 7zM2.5 12.5l9-11" ${SIGN_LINE}/>`,
  // The devices, one of each kind, and a loudspeaker (connect.js).
  devices: `<path d="M9 8.5H1v-6h8v3M.5 11h5.5M9 5.5h4v6.5H9z" ${SIGN_LINE}/>`,
  mac: `<path d="M2.3 3h9.4v6.4H2.3zM.8 11.7h12.4" ${SIGN_LINE}/>`,
  pc: `<path d="M1.5 2.3h11v7.2h-11zM7 9.5v2.3M4.5 12h5" ${SIGN_LINE}/>`,
  phone: `<path d="M4 1.2h6v11.6H4zM6.2 10.7h1.6" ${SIGN_LINE}/>`,
  pad: `<path d="M2.5 1.5h9v11h-9zM6.2 10.5h1.6" ${SIGN_LINE}/>`,
  box: `<path d="M3.3 1.3h7.4v11.4H3.3zM5.2 8.7a1.8 1.8 0 1 0 3.6 0a1.8 1.8 0 1 0 -3.6 0zM6.7 3.9h.6" ${SIGN_LINE}/>`,
  queue: `<path d="M1 2h12M1 6h12M1 10h5" ${SIGN_LINE}/><path d="M9 8v5l4-2.5z" fill="currentColor"/>`,
  back: `<path d="M8.5 2 3.5 7l5 5" ${SIGN_LINE}/>`,
  forth: `<path d="M5.5 2l5 5-5 5" ${SIGN_LINE}/>`,
  // The queue's: no end, two rings that overlap, three dots, a cross, a moon, and a clock that goes back.
  endless: `<path d="M7 7C5.7 5.1 4.7 4.2 3.5 4.2a2.8 2.8 0 0 0 0 5.6C4.7 9.8 5.7 8.9 7 7s2.3-2.8 3.5-2.8a2.8 2.8 0 0 1 0 5.6C9.3 9.8 8.3 8.9 7 7z" ${SIGN_LINE}/>`,
  // One gets less as the other gets more.
  mix: `<path d="M1.2 2.4 9.4 7l-8.2 4.6zM12.8 2.4 4.6 7l8.2 4.6z" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="miter"/>`,
  fit: `<circle cx="5" cy="7" r="3.7" ${SIGN_LINE}/><circle cx="9" cy="7" r="3.7" ${SIGN_LINE}/>`,
  dots: '<path d="M2 6.2h1.6v1.6H2zM6.2 6.2h1.6v1.6H6.2zM10.4 6.2H12v1.6h-1.6z" fill="currentColor"/>',
  out: `<path d="M3.5 3.5l7 7M10.5 3.5l-7 7" ${SIGN_LINE}/>`,
  moon: `<path d="M12 8.7A5.3 5.3 0 1 1 5.6 1.9 4.3 4.3 0 0 0 12 8.7z" ${SIGN_LINE}/>`,
  before: `<path d="M2.4 4.3A5.3 5.3 0 1 1 1.7 7M2 1.5v3h3M7 4.2v3.1l2.2 1.3" ${SIGN_LINE}/>`,
  // A sleeve with its record looking out, a note, and a head and shoulders.
  albums: `<path d="M1.5 2.5h8v9h-8zM9.5 4a3.4 3.4 0 0 1 0 6" ${SIGN_LINE}/>`,
  songs: `<path d="M5 10.5V2.5h6v7M5 5h6" ${SIGN_LINE}/><path d="M2 9h3v3H2zM8 8h3v3H8z" fill="currentColor"/>`,
  // A compass.
  explore: `<path d="M7 1.5a5.5 5.5 0 1 0 0 11 5.5 5.5 0 0 0 0-11z" ${SIGN_LINE}/><path d="M9.8 4.2 8 8 4.2 9.8 6 6z" fill="currentColor"/>`,
  playlists: `<path d="M1.5 3h8M1.5 6.5h8M1.5 10h4M8 8.5v4l3.5-2z" ${SIGN_LINE}/>`,
  artists: `<path d="M7 1.8a2.4 2.4 0 1 0 0 4.8 2.4 2.4 0 0 0 0-4.8zM2 12.5V11l2-2h6l2 2v1.5" ${SIGN_LINE}/>`,
  bell: `<path d="M3 10.5V6.2a4 4 0 0 1 8 0v4.3M1.5 10.5h11M5.7 12.7h2.6" ${SIGN_LINE}/>`,
  flag: `<path d="M3 12.5v-11h8.5L9 4.5l2.5 3H3" ${SIGN_LINE}/>`,
  search: `<path d="M6 1.8a4.2 4.2 0 1 0 0 8.4 4.2 4.2 0 0 0 0-8.4zM9.2 9.2 12.5 12.5" ${SIGN_LINE}/>`,
  // A cog for the settings, the Mac's own. Two sliders, each with its knob, for what a list shows.
  settings: `<path d="M5.73 2.89L5.81 1.12L8.19 1.12L8.27 2.89L9.92 3.85L11.5 3.03L12.69 5.09L11.19 6.05L11.19 7.95L12.69 8.91L11.5 10.97L9.92 10.15L8.27 11.11L8.19 12.88L5.81 12.88L5.73 11.11L4.08 10.15L2.5 10.97L1.31 8.91L2.81 7.95L2.81 6.05L1.31 5.09L2.5 3.03L4.08 3.85zM5.3 7a1.7 1.7 0 1 0 3.4 0a1.7 1.7 0 1 0 -3.4 0z" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linejoin="miter"/>`,
  sliders: `<path d="M1 4h5M9 4h4M1 10h2M6 10h7M6 2.5h3v3H6zM3 8.5h3v3H3z" ${SIGN_LINE}/>`,
  previous: '<path d="M3 2v10M12 2 5 7l7 5z" fill="currentColor" stroke="currentColor"/>',
  next: '<path d="M11 2v10M2 2l7 5-7 5z" fill="currentColor" stroke="currentColor"/>',
  pause: '<path d="M4 2h2v10H4zM8 2h2v10H8z" fill="currentColor"/>',
  play: '<path d="M4 2l8 5-8 5z" fill="currentColor"/>',
  love: `<path d="M7 12 2.2 7.3a2.8 2.8 0 0 1 4-4L7 4.1l.8-.8a2.8 2.8 0 0 1 4 4z" ${SIGN_LINE}/>`,
  loved: '<path d="M7 12 2.2 7.3a2.8 2.8 0 0 1 4-4L7 4.1l.8-.8a2.8 2.8 0 0 1 4 4z" fill="currentColor" stroke="currentColor" stroke-width="1.5"/>',
  // A bookmark: something that is wanted.
  want: `<path d="M3.2 1.5h7.6v11L7 9.4l-3.8 3.1z" ${SIGN_LINE}/>`,
  wanted: '<path d="M3.2 1.5h7.6v11L7 9.4l-3.8 3.1z" fill="currentColor" stroke="currentColor" stroke-width="1.5"/>',
  // A tray, for what waits to be put away.
  tray: `<path d="M1.5 8.2 3.4 2h7.2l1.9 6.2v4.3h-11zM1.5 8.2h3.3l.8 1.7h2.8l.8-1.7h3.3" ${SIGN_LINE}/>`,
  // A crate, for deepcrate.
  crate: `<path d="M1.5 4.5h11v8h-11zM1.5 4.5l1.6-3h7.8l1.6 3M5 7.5h4" ${SIGN_LINE}/>`,
  // A brush, for how an artist's page looks.
  // What somebody says, in two lines.
  lyrics: `<path d="M1.5 2h11v7.6H7.2L4.2 12.3V9.6H1.5zM4.2 4.7h5.6M4.2 7h3.6" ${SIGN_LINE}/>`,
  // The same, with a sound in it.
  vibe: `<path d="M1.5 2h11v7.6H7.2L4.2 12.3V9.6H1.5zM4 6.6V5M6 7.6V4M8 6.9V4.7M10 6.3V5.3" ${SIGN_LINE}/>`,
  // A funnel: rules that sift the library.
  sift: `<path d="M1.5 2h11L8.6 7.2v4L5.4 12.6V7.2z" ${SIGN_LINE}/>`,
  // Somebody, and what they did.
  credits: `<path d="M4.5 2a2 2 0 1 0 0 4 2 2 0 0 0 0-4zM1 12v-1.6L2.6 8.8h3.8L8 10.4V12M9 3h4M9 6h4M10.5 9H13" ${SIGN_LINE}/>`,
  // How often, from the first time until now.
  yours: `<path d="M1.5 12.5h11M3 9.4V7.6M7 9.4V2M11 9.4V5" ${SIGN_LINE}/>`,
  english: `<path d="M6 3.5H2v7h4M2 7h3.4M8.2 10.5v-7l4 7v-7" ${SIGN_LINE}/>`,
  sound: `<path d="M7 1v1.7M2 3h10M4.2 3.2C5 6 7.4 7.7 11 8.6M9.8 3.2C9 6 6.6 7.7 3 8.6M3.5 12.2h7" ${SIGN_LINE}/>`,
  look: `<path d="M12.5 1.5 6.5 8M8 9.5 6 7.5C4 7.5 3 8.5 3 10c0 1-.7 1.8-1.7 2.2C4 13 8 12.4 8 9.5z" ${SIGN_LINE}/>`,
  // Song Radio: a dot, and what goes out from it to both sides.
  radio: `<path d="M4.6 9.4a3.4 3.4 0 0 1 0-4.8M9.4 4.6a3.4 3.4 0 0 1 0 4.8M2.4 11.6a6.5 6.5 0 0 1 0-9.2M11.6 2.4a6.5 6.5 0 0 1 0 9.2" ${SIGN_LINE}/><path d="M6 6h2v2H6z" fill="currentColor"/>`,
  // A pencil, and what its menu has: letters with a cursor, a picture, no picture, a folder.
  edit: `<path d="M1.8 12.2l.7-3.1L9.6 2 12 4.4l-7.1 7.1zM8 3.6 10.4 6" ${SIGN_LINE}/>`,
  rename: `<path d="M1.5 3h6M4.5 3v8M10.5 2v10M9 1.5h3M9 12.5h3" ${SIGN_LINE}/>`,
  picture: `<path d="M1.5 2.5h11v9h-11zM1.5 9.5l3-3 3 3 2-2 3 3" ${SIGN_LINE}/><path d="M8.8 4.2h1.6v1.6H8.8z" fill="currentColor"/>`,
  noPicture: `<path d="M4.5 2.5h8v7M1.5 4.5v7h8M1.5 1.5l11 11" ${SIGN_LINE}/>`,
  // Covers, large and small: four squares, and nine.
  large: `<path d="M2 2h4v4H2zM8 2h4v4H8zM2 8h4v4H2zM8 8h4v4H8z" ${SIGN_LINE}/>`,
  small: '<path d="M1.5 1.5h2.6v2.6H1.5zM5.7 1.5h2.6v2.6H5.7zM9.9 1.5h2.6v2.6H9.9zM1.5 5.7h2.6v2.6H1.5zM5.7 5.7h2.6v2.6H5.7zM9.9 5.7h2.6v2.6H9.9zM1.5 9.9h2.6v2.6H1.5zM5.7 9.9h2.6v2.6H5.7zM9.9 9.9h2.6v2.6H9.9z" fill="currentColor"/>',
  folder: `<path d="M1.5 11.5v-9h4l1.5 2h5.5v7z" ${SIGN_LINE}/>`,
  folderAdd: `<path d="M1.5 11.5v-9h4l1.5 2h5.5v7zM7 6.2v3.6M5.2 8h3.6" ${SIGN_LINE}/>`,
  bin: `<path d="M1.5 3.5h11M5 3.5v-2h4v2M3 3.5l.6 9h6.8l.6-9M5.8 6.2v3.6M8.2 6.2v3.6" ${SIGN_LINE}/>`,
  warning: `<path d="M7 1.8 13 12.2H1zM7 5.6v3.2" ${SIGN_LINE}/><path d="M6.2 9.9h1.6v1.4H6.2z" fill="currentColor"/>`,
  // Once more, and a flag at the end of the way.
  again: `<path d="M11.7 8.2A5 5 0 1 1 10.6 3.5L12 5M12 1.8V5H8.8" ${SIGN_LINE}/>`,
  flag: `<path d="M3 12.5v-11h8.5L9 4.5l2.5 3H3" ${SIGN_LINE}/>`,
  // A pin, and one that is stuck in.
  pin: `<path d="M4 1.5h6M5 1.5v4L3 8.5h8l-2-3v-4M7 8.5v4" ${SIGN_LINE}/>`,
  pinned: `<path d="M5 1.5v4L3 8.5h8l-2-3v-4z" fill="currentColor"/><path d="M4 1.5h6M5 1.5v4L3 8.5h8l-2-3v-4M7 8.5v4" ${SIGN_LINE}/>`,
  shuffle: `<path d="M1 4h2.5l5 6H12M1 10h2.5l1.6-1.9M7.4 5.9 8.5 4H12M10.5 2.5 12 4l-1.5 1.5M10.5 8.5 12 10l-1.5 1.5" ${SIGN_LINE}/>`,
  repeat: `<path d="M2 7V4h9M9.5 2.5 11 4 9.5 5.5M12 7v3H3M4.5 8.5 3 10 4.5 11.5" ${SIGN_LINE}/>`,
  // The same, with a 1 in the middle.
  repeatOne: `<path d="M2 7V4h9M9.5 2.5 11 4 9.5 5.5M12 7v3H3M4.5 8.5 3 10 4.5 11.5M6.4 6.3 7.2 5.8v2.6" ${SIGN_LINE}/>`,
};

// Puts a sign on a key, and what the key is in words, for a screen reader and for the pointer resting on
// it. Nothing is redrawn when the key shows that sign already.
function sign(id, name, words) {
  buttonIcon(byId(id), name, words);
}

function buttonIcon(key, name, words) {
  if (key.dataset.sign !== name) {
    key.dataset.sign = name;
    key.innerHTML = `<svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true">${SIGNS[name]}</svg>`;
  }
  key.setAttribute("aria-label", words);
  key.title = words;
}

function drawBar() {
  // This PC's, or those of a device that is controlled from here (connect.js).
  const { song, signal, keys } = onBar();
  // The song's title, artist and album can be pressed, to go to them in the library. The title goes to the
  // album the song is on.
  byId("title").textContent = song ? song.title || "No title" : "Nothing is playing";
  byId("title").disabled = !(song && song.album_id);
  byId("bar-artist").textContent = song ? song.artist || "" : "";
  byId("bar-artist").disabled = !(song && song.artist_id);
  byId("bar-artist").hidden = !(song && song.artist);
  byId("bar-album").textContent = song ? song.album || "" : "";
  byId("bar-album").disabled = !(song && song.album_id);
  byId("bar-album").hidden = !(song && song.album);
  byId("bar-dot").hidden = !(song && song.artist && song.album);
  byId("readout").textContent = signal.format;
  byId("mode").textContent = signal.mode;
  byId("signal-path").classList.toggle("exact", signal.tone === "exact");
  byId("signal-path").classList.toggle("lab", signal.tone === "lab");
  byId("engine-readout").textContent = signal.more;
  byId("volume-value").textContent = playing.volume.words;
  // While the knob is turned it knows better.
  if (!volumeAsks && Number(byId("volume").value) !== playing.volume.percent) turnVolume(playing.volume.percent);
  for (const [key, { sign: name, words, can, on }] of Object.entries(keys)) {
    sign(key, name, words);
    byId(key).disabled = !can;
    if (on !== undefined) byId(key).classList.toggle("is-on", on);
  }
  markPlaying();
  followMoving();
  // Those scripts are read after this one.
  if (document.readyState !== "loading") drawWatchKeys(), drawMix(), mapHears(), drawDialOnBar(), lampOf(song);
  // Another song has another waveform. The one of the song before goes at once.
  if (followWave(song)) drawTime();
  tellSystem(playing.goes);
  // The colours behind Now playing move while the music does.
  if (nowIsOpen() || roomIsOpen()) flowOn();
}

// Marks the current song wherever the library shows it in a list.
function markPlaying() {
  const song = current();
  for (const row of document.querySelectorAll(":is(.track, .month-song)[data-song]")) {
    const same = Boolean(song) && row.dataset.song === song.id;
    row.classList.toggle("is-playing", same);
    // The current song's heart is the freshest word there is on it.
    if (same && row.heart) row.heart(Boolean(song.loved));
  }
  severalAgain();
}

// ---- The system's own media controls
//
// The web view hands these on to the Mac's Now Playing and to Windows' media controls: the keyboard's play,
// next and previous keys, headphone buttons, and the song shown in the system's own panel.
//
// That is for a song the web view's player plays. While the engine has the song, the Rust side tells the
// system itself, and the web view is told that nothing plays here, so the two do not speak at once. While a
// music video is on show, a press on the system's controls arrives as "system-press".

const system = navigator.mediaSession;
// The song the system was last told about: its id and its cover.
let systemTold = "";
// The song whose video is on show (watch.js), or null. The system is told of that then.
let watched = null;
const watchIsOpen = () => Boolean(watched);

function tellSystem(going) {
  if (!system) {
    return;
  }
  // The engine's song is not the web view's to tell of. A video is.
  const song = watched || (playing.by === "engine" ? null : current());
  if (watched) going = !byId("watch-film").paused;
  const telling = song ? `${song.id} ${song.cover || ""} ${watched ? "video" : ""}` : "";
  if (telling !== systemTold) {
    systemTold = telling;
    const about = song ? { title: song.title || "No title", artist: song.artist || "", album: song.album || "" } : null;
    try {
      // The cover is given by the app's own address. A system that can't fetch that shows no picture.
      const artwork = song && song.cover ? [{ src: `${mediaBase}/cover/${encodeURIComponent(song.cover)}/400`, sizes: "400x400" }] : [];
      system.metadata = about ? new MediaMetadata({ ...about, artwork }) : null;
    } catch (unused) {
      try {
        system.metadata = about ? new MediaMetadata(about) : null;
      } catch (still) {
        note(`keys: the system could not be told what is playing. ${still}`);
      }
    }
  }
  system.playbackState = song ? (going ? "playing" : "paused") : "none";
}

// Shuffle on or off. The Rust side puts the songs in a new order after the one that plays, or back in the
// order they were lined up in, and answers with the queue.
function pressShuffle() {
  change(tauri.core.invoke("player_shuffle", { on: null }));
}

function setShuffle(on) {
  return change(tauri.core.invoke("player_shuffle", { on }));
}

// The favourite button, and its key. The Rust side tells Navidrome and answers with the queue, in which
// the song says whether it is loved now.
async function pressLove() {
  const song = current(), was = Boolean(song && song.loved);
  if (!playing.keys.love.can) return;
  try {
    took(await tauri.core.invoke("love"));
  } catch (why) {
    said("bar-said", String(why), true);
  }
  const now = queue.songs.find((other) => other.id === song.id);
  if (!now || Boolean(now.loved) === was) return;
  lovesChanged();
  markSongs(song.id, !was);
}

// A press on the system's controls while a music video is on show, passed on by the Rust side: {press: "next"},
// "previous", "play", "pause", "toggle", or {press: "jump", seconds}. One that comes as the video goes is the song's.
function systemPress(pressed) {
  note(`keys: the system's controls, ${pressed.press}`);
  if (watchPressed(pressed)) return;
  const does = { next: pressNext, previous: pressPrevious, toggle: pressPlay, play: () => setPlaying(true), pause: () => setPlaying(false), jump: () => jumpTo(pressed.seconds) };
  does[pressed.press]?.();
}

if (tauri.event) {
  tauri.event.listen("system-press", (event) => systemPress(event.payload || {}));
  // "Settings..." in the Mac's menu bar.
  tauri.event.listen("open-settings", () => openSettings());
  // What changed by itself: where the song is, the next one, or a queue that grew.
  tauri.event.listen("player", async ({ payload }) => {
    await scriptsRead();
    took(payload);
  });
  tauri.event.listen("autoplay-failed", (event) => note(`autoplay: no songs were lined up. ${event.payload}`));
}

// How long the song is, in seconds, or 0.
function songLength() {
  return playing.length;
}

// The slider and the two times beside it.
function drawTime() {
  const bar = timeOnBar(), { length } = bar;
  const at = held ? Number(seek.value) : bar.at;
  seek.max = String(Math.floor(length));
  seek.disabled = !bar.can;
  if (seek.disabled) {
    // A slider that can't be moved is not being held.
    held = false;
  }
  if (!held) {
    seek.value = String(Math.floor(at));
  }
  drawScale(length, at);
  // (the queue is read after this script)
  if (document.readyState !== "loading") drawQueueFar(songLength(), playingAt()), drawDeviceTime(), artGoes();
  byId("time-at").textContent = clock(at);
  byId("time-all").textContent = clock(length);
  // The lyrics follow the song, not a slider that is being held.
  followLyrics();
}

// How far into the song the sound is, in seconds.
function playingAt() {
  return playing.at;
}

// Jumps to a place in the song, in seconds from its start. Nothing happens while no song is in a player. The time shows
// the new place at once.
let jumps = 0;
async function jumpTo(seconds) {
  if (!Number.isFinite(seconds) || !playing.can_jump) return;
  lightJumps();
  playing.at = Math.min(Math.max(0, seconds), playing.length);
  drawTime();
  jumps += 1;
  try {
    await steer("jump", seconds);
  } finally {
    jumps -= 1;
  }
}

// Puts the cover of the current song on the bar, once for each time a song comes. `anew` asks for it again.
let coverFor = null;
function coverOnBar(anew = false) {
  showCover(farHeld() ? onBar().song : playing.song, anew);
}

function showCover(song, anew = false) {
  // Somebody else who signs in has a queue with numbers of its own.
  const serial = song ? `${onBar().serial} ${song.id}` : null;
  if (serial === coverFor && !anew) return;
  coverFor = serial;
  if (!song) {
    coverPath = "";
    cover.removeAttribute("src");
    cover.classList.add("is-missing");
    return;
  }
  // An id goes into an address with every mark that means something there written out of the way.
  coverPath = song.cover ? `/cover/${encodeURIComponent(song.cover)}/400` : "";
  coverMoves(cover, coverPath && song.album_id);
  cover.classList.toggle("is-missing", !coverPath);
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
}

// ---- The page's own player
//
// The engine plays the songs, untouched and at the file's own rate. A song it does not play (a kind of file it does not
// read, a rate the device does not offer), or one whose device went away, the web view's player gets, and the record says
// why. A switch in the settings gives it all of them.
//
// What it is to do stands in `playing.other`: which song, from where, whether it goes, and the last jump. What it does
// it says back (`webSays`). What comes of that, and what Navidrome is told of it, is the Rust side's to decide.

// What it was last told: the number of the song it has, or 0, and that song. `starts` is where the song is to start, until
// the player knows it. `went` is true once it has made a sound.
const web = { number: 0, song: "", on: false, jumps: 0, starts: 0, went: false };

function steerWeb() {
  const to = playing.other;
  if (!to) {
    if (!web.number) return;
    Object.assign(web, { number: 0, song: "", on: false, starts: 0, went: false });
    player.pause();
    player.removeAttribute("src");
    player.load();
    return;
  }
  if (to.number !== web.number) {
    const same = web.song === to.song && !player.error && player.readyState > 0;
    // A page that has just come goes on where the one before it was.
    const from = playing.at;
    Object.assign(web, { number: to.number, song: to.song, on: to.on, jumps: to.jumps, starts: same ? 0 : from, went: same && !player.paused });
    if (same) {
      // The same song again, without asking for it again.
      note(from > 0 ? `sound: the same song again, from ${clock(from)}` : "sound: the same song again, from its start");
      player.currentTime = from;
    } else {
      player.src = `${mediaBase}/song/${encodeURIComponent(to.song)}`;
      player.load();
    }
    if (to.on) startWeb();
    else player.pause();
    return;
  }
  if (to.jumps !== web.jumps) {
    web.jumps = to.jumps;
    if (player.readyState === 0) web.starts = to.to;
    else player.currentTime = to.to;
  }
  if (to.on !== web.on) {
    web.on = to.on;
    if (to.on) startWeb();
    else player.pause();
  }
}

// Asks it to start.
//
// When another song was playing, the web view answers "aborted" to this request though it goes on to play.
// (It gives that answer to every request that is open when the old song is dropped, and this one has just
// been made.) Seen on the Mac, Dec 11. So that answer is not a failure. In case some web view does stop
// there, the player is asked once more when enough of the song has arrived, unless it is to stand still by then.
function startWeb() {
  const { number } = web;
  const still = () => web.on && web.number === number;
  player.play().catch((why) => {
    if (!still()) return;
    if (!why || why.name !== "AbortError") {
      // A song that failed to load says why itself, and more fully.
      if (!player.error) webSays("refused", String(why));
      return;
    }
    note("sound: changing songs, it starts when enough has arrived");
    player.addEventListener("canplay", () => {
      if (still() && player.paused) player.play().catch((again) => note(`sound: could not start, ${again}`));
    }, { once: true });
  });
}

// Tells the Rust side how it stands with its song (`Said` in engine/src/player.rs).
async function webSays(stands, why = null) {
  if (!web.number) return;
  const length = Number.isFinite(player.duration) && player.duration > 0 ? player.duration : null;
  try {
    took(await tauri.core.invoke("player_other", { said: { number: web.number, stands, at: web.starts || player.currentTime || 0, length, why } }));
  } catch (unsaid) {
    note(`sound: the app could not be told how the web player stands. ${unsaid}`);
  }
}

// While it goes: whether sound comes out of it, or it waits for more of the song.
function webGoes() {
  if (!player.paused && !player.ended) webSays(player.readyState > 2 ? "plays" : "waits");
}

// The switch: who plays the sound from now on. A song that is going is started again, from its start, by
// the other player.
function pressSoundBy() {
  change(tauri.core.invoke("player_switch", { engine: !playing.engine }));
}

// The keys. What each of them does is the Rust side's to say (engine/src/player.rs).
function pressPlay() {
  return steer("play");
}

function pressNext() {
  return steer("next");
}

function pressPrevious() {
  return steer("previous");
}

// Repeat goes round: off, all, one.
function pressRepeat() {
  return steer("repeat");
}

// Makes the sound go, or stop, whichever way the Play key stands now.
function setPlaying(want) {
  return steer(want ? "go" : "stand");
}

// Sets how loud, from 0 to 100. The engine has the same volume as the web view's player. At 100 it leaves the samples
// untouched. Below it the song is not bit-perfect, and the readout on the bar says so.
let volumeAsks = 0;
async function setVolume(percent) {
  const loud = Math.min(Math.max(0, Math.round(percent)), 100);
  turnVolume(loud, true);
  volumeAsks += 1;
  try {
    await steer("volume", loud);
  } finally {
    volumeAsks -= 1;
  }
}

// Shows how loud it is on the knobs, and has whatever plays on this page play that loud. `byHand` when somebody turned it.
function turnVolume(loud, byHand) {
  for (const id of ["volume", "watch-volume"]) drawKnob(byId(id), loud, byHand);
  // As loud as the engine is at the same place of the knob: a song it can't play, or not any more, stays as loud.
  player.volume = (loud / 100) ** 3;
  watchVolume();
}

// To the next notch, louder or quieter.
const notchVolume = (way) => setVolume(knobNext(Number(byId("volume").value), way));

// The address of the cover on show, without its start. Kept so that a failure can be looked into.
let coverPath = "";

cover.addEventListener("load", () => note(`cover: loaded, ${cover.naturalWidth} x ${cover.naturalHeight}`));
cover.addEventListener("error", async () => {
  if (!coverPath) {
    return;
  }
  cover.classList.add("is-missing");
  if (!lineUp) return;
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
  // Taking the song out of the player counts as a failure to the web view. It is not one.
  if (!web.number) {
    return;
  }
  const error = player.error;
  const why = `${error ? errors[error.code] || `code ${error.code}` : "no reason given"}${error && error.message ? ` (${error.message})` : ""}`;
  webSays("failed", why);
});
player.addEventListener("loadedmetadata", () => {
  note(`sound: ready, the player says it is ${clock(player.duration)} long`);
  if (web.starts > 0) {
    player.currentTime = web.starts;
    web.starts = 0;
  }
  webSays("waits");
});
player.addEventListener("canplay", () => note("sound: enough has arrived to start"));
player.addEventListener("playing", () => note(`sound: playing from ${clock(player.currentTime)}`));
player.addEventListener("pause", () => note(`sound: paused at ${clock(player.currentTime)}`));
player.addEventListener("waiting", () => note(`sound: waiting for more at ${clock(player.currentTime)}`));
player.addEventListener("stalled", () => note("sound: no more is arriving"));
player.addEventListener("seeking", () => note(`sound: jumping to ${clock(player.currentTime)}`));
player.addEventListener("seeked", () => note(`sound: jumped to ${clock(player.currentTime)}`));
player.addEventListener("seeked", () => webSays("jumped"));
player.addEventListener("ended", () => webSays("ended"));
player.addEventListener("playing", () => (web.went = true));
// Somebody else paused it, such as the system when headphones are taken off. A song that is over pauses too.
player.addEventListener("pause", () => {
  if (!web.on || !web.went || player.ended || !player.paused) return;
  web.on = false;
  webSays("paused");
});
for (const happening of ["playing", "waiting", "timeupdate", "durationchange"]) player.addEventListener(happening, webGoes);

// How far the song has arrived without a break, counted from where it is playing.
function loadedUpTo() {
  const arrived = player.buffered;
  for (let part = 0; part < arrived.length; part += 1) {
    if (arrived.start(part) <= player.currentTime + 0.5 && arrived.end(part) >= player.currentTime) {
      return arrived.end(part);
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

byId("sign-in-form").addEventListener("submit", signIn);
byId("show-password").addEventListener("click", showPassword);
byId("retry").addEventListener("click", start);
for (const key of ["play", "next", "previous", "shuffle", "repeat"]) byId(key).addEventListener("click", () => pressBar(key));
// The keys have their signs from the start, before anything has been drawn.
sign("back", "back", "Back");
sign("search-go", "search", "Search");
sign("go-history", "before", "History");
sign("go-notices", "bell", "Notifications");
sign("go-settings", "settings", "Settings");
sign("shows", "sliders", "What this list shows");
sign("previous", "previous", "Previous");
sign("play", "play", "Play");
sign("next", "next", "Next");
sign("love", "love", "Love");
sign("shuffle", "shuffle", "Shuffle is off");
sign("repeat", "repeat", "Repeat is off");
byId("love").addEventListener("click", pressLove);
// The song's title and album go to its album in the library, the artist to the artist.
function toAlbum(event) {
  const song = event.currentTarget.closest(".bar") ? onBar().song : current();
  if (song && song.album_id) {
    goTo({ kind: "album", id: song.album_id });
  }
}
byId("title").addEventListener("click", toAlbum);
byId("bar-album").addEventListener("click", toAlbum);
byId("now-album").addEventListener("click", toAlbum);
byId("bar-artist").addEventListener("click", () => {
  const { song } = onBar();
  if (song && song.artist_id) {
    goTo({ kind: "artist", id: song.artist_id });
  }
});
byId("autoplay").addEventListener("click", () => setAutoplay(!autoplay.on, autoplay.strength));
// While the slider is dragged only the number follows. The Rust side is told when it is let go.
byId("autoplay-fit").addEventListener("input", (event) => (byId("autoplay-fit-said").textContent = event.target.value));
byId("autoplay-fit").addEventListener("change", (event) => setAutoplay(autoplay.on, Number(event.target.value)));
// While the slider is held it shows where it would go. Let go, the song jumps there.
seek.addEventListener("input", () => {
  held = true;
  drawTime();
});
// Letting go is told in more than one way, and not every way every time. The first one counts.
function letGo() {
  if (!held) {
    return;
  }
  held = false;
  jumpOnBar(Number(seek.value));
}
for (const happening of ["change", "pointerup", "keyup", "blur"]) {
  seek.addEventListener(happening, letGo);
}
for (const id of ["volume", "watch-volume"]) byId(id).addEventListener("input", (event) => setVolume(Number(event.target.value)));

// ---- The line to Navidrome
//
// The Rust side knows whether Navidrome can be reached: every call it makes shows it, and it checks by
// itself when nothing has been asked for a while. The page asks it every two seconds, and shows "No
// connection" under the search for as long as the line is down, with why in small print under the queue.
// Songs that are already here play on meanwhile.

// How the line stood when last asked, how long it had been down then, and whether an answer is awaited.
let lineUp = true;
let lineDownFor = 0;
let lineAsked = false;

function drawLine(line) {
  byId("no-line").hidden = line.up;
  byId("no-line-for").textContent = line.up ? "" : `for ${clock(line.seconds)}`;
  said("no-line-why", line.up ? "" : `Navidrome can't be reached. ${line.why || ""} Songs marked ↓ are available offline. Edits return when connected.`, true);
  document.body.classList.toggle("offline", !line.up);
  byId("search").placeholder = line.up ? "Search" : "Search what is here";
  if (line.up !== lineUp) {
    lineUp = line.up;
    markFiles();
    drawBar();
    note(line.up ? `line: connected again, after ${clock(lineDownFor)}` : `line: NO CONNECTION. ${line.why || ""}`);
  }
  lineDownFor = line.up ? 0 : line.seconds;
}

async function checkLine() {
  // Nobody is signed in, or the last answer is still awaited.
  if (byId("top").hidden || lineAsked) {
    return;
  }
  lineAsked = true;
  try {
    const line = await tauri.core.invoke("line");
    if (byId("top").hidden) {
      return;
    }
    const returned = !lineUp && line.up;
    if ((offlineStart && line.up) || line.refused) {
      // A reachable server can still reject the saved sign-in: at the start, or once the password was changed somewhere else.
      const info = await tauri.core.invoke("session");
      if (info.offline) {
        return;
      }
      offlineStart = false;
      if (!info.signed_in) {
        showSession(info);
        return;
      }
    }
    drawLine(line);
    if (returned) {
      refreshLibrary();
      openKeys();
      lookForNews();
      drawQueueAnew();
      drawYours(true);
      if (playing.song) coverOnBar(true);
    }
  } catch (unused) {
    // Nobody is signed in any more. The notice goes when the top line does.
  } finally {
    lineAsked = false;
  }
}
setInterval(checkLine, 2000);

// ---- What the page itself goes through
//
// The record also says when the window is covered or put away, when another app is in front, and when the
// page stood still: a quarter of a second is asked for, again and again, and one that comes much later than
// that means the page could do nothing in between.

let ticked = performance.now();
// True for the first look after the page came back on show. A hidden page is looked at seldom, by design.
let cameBack = false;
document.addEventListener("visibilitychange", () => {
  cameBack = true;
  note(document.visibilityState === "visible" ? "page: on show again" : "page: hidden. The window is covered or put away");
});
window.addEventListener("blur", () => note("page: another window or app is in front"));
window.addEventListener("focus", () => note("page: in front again"));
setInterval(() => {
  const now = performance.now();
  const gap = now - ticked;
  ticked = now;
  if (gap > 700 && document.visibilityState === "visible" && !cameBack) {
    note(`page: STOOD STILL for ${(gap / 1000).toFixed(1)} s`);
  }
  cameBack = false;
}, 250);

// ---- Keys
//
// The keys most music players share. Space plays or pauses. Command (or Ctrl) with Right or Left is the next
// or the previous song, and with Up or Down it is louder or quieter. Shift with Right or Left moves 5 seconds.
// Command (or Ctrl) with F, or a slash, goes to the search box, and Esc leaves it. Command (or Ctrl) with [,
// or Alt with Left, goes back. Command (or Ctrl) with a comma opens the settings, and Esc closes them. F has the
// whole screen show what plays (room.js). Command (or Ctrl) and Shift with M opens and closes the mini player. None of
// them fires while something is being typed, but the ones for search and settings.

// True when keys pressed there are text being typed.
function isTyping(target) {
  if (!target || !target.tagName) {
    return false;
  }
  if (target.tagName === "TEXTAREA" || target.isContentEditable) {
    return true;
  }
  return target.tagName === "INPUT" && target.type !== "range" && target.type !== "button" && target.type !== "checkbox";
}

// The web view's own menu is a browser's, with Back, Reload and Print. It stays away but where something is typed: there it
// has copy and paste. Whatever has a menu of its own has opened that by now.
document.addEventListener("contextmenu", (event) => isTyping(event.target) || event.preventDefault());

document.addEventListener("keydown", (event) => {
  // Before anyone is signed in there is nothing to steer. A box that asks something has the keys to itself.
  if (byId("bar").hidden || byId("ask").open) {
    return;
  }
  const typing = isTyping(event.target);
  const command = event.metaKey || event.ctrlKey;
  const key = event.key;
  if (key === "Escape" && typing) {
    event.target.blur();
    return;
  }
  if (command && !event.altKey && !event.shiftKey && ["f", "k"].includes(key.toLowerCase())) {
    event.preventDefault();
    mapOnly(false);
    byId("search").focus();
    byId("search").select();
    return;
  }
  if (command && !event.altKey && !event.shiftKey && key === ",") {
    event.preventDefault();
    openSettings();
    return;
  }
  if (typing) {
    return;
  }
  if (key === "Escape" && !byId("settings").hidden) {
    closeSettings();
    return;
  }
  if (key === "Escape" && nowIsOpen()) {
    closeNow();
    return;
  }
  // What the key does, or nothing. Keys held down repeat only where that helps: louder, quieter, on, back.
  let does = null;
  let repeats = false;
  // Across the room shows what plays here, so its keys are this player's own, whichever one the bar stands for.
  const away = farHeld() && !roomOn.wanted;
  const jumpBy = (seconds) => (away ? jumpOnBar(timeOnBar().at + seconds) : jumpTo(playingAt() + seconds));
  if (!command && !event.altKey && !event.shiftKey) {
    if (event.code === "Space") {
      does = () => (away ? pressBar("play") : pressPlay());
    } else if (key === "/") {
      does = () => {
        mapOnly(false);
        byId("search").focus();
      };
    } else if (key.toLowerCase() === "f") {
      does = () => wantRoom(true, true);
    }
  } else if (command && !event.altKey && !event.shiftKey) {
    if (key === "ArrowRight") {
      does = () => (away ? pressBar("next") : pressNext());
    } else if (key === "ArrowLeft") {
      does = () => (away ? pressBar("previous") : pressPrevious());
    } else if (key === "ArrowUp") {
      does = () => away || notchVolume(1);
      repeats = true;
    } else if (key === "ArrowDown") {
      does = () => away || notchVolume(-1);
      repeats = true;
    } else if (key === "[") {
      does = () => turnPage(back);
    } else if (key === "]") {
      does = () => turnPage(forward);
    } else if (key.toLowerCase() === "l") {
      does = () => away || pressLove();
    }
  } else if (command && event.shiftKey && !event.altKey && key.toLowerCase() === "m") {
    does = () => byId("toggle-pop").click();
  } else if (event.shiftKey && !command && !event.altKey) {
    if (key === "ArrowRight") {
      does = () => jumpBy(5);
      repeats = true;
    } else if (key === "ArrowLeft") {
      does = () => jumpBy(-5);
      repeats = true;
    }
  } else if (event.altKey && !command && !event.shiftKey && ["ArrowLeft", "ArrowRight"].includes(key)) {
    does = () => turnPage(key === "ArrowLeft" ? back : forward);
  }
  if (!does) {
    return;
  }
  event.preventDefault();
  // Space on a key that has the keyboard's attention would press that key too. It lets go of it first.
  if (event.code === "Space" && event.target.tagName === "BUTTON") {
    event.target.blur();
  }
  if (!event.repeat || repeats) {
    does();
  }
});

// The keyboard's own play, next and previous keys, and the system's media controls.
if (system) {
  const asked = {
    play: () => setPlaying(true),
    pause: () => setPlaying(false),
    stop: () => setPlaying(false),
    nexttrack: pressNext,
    previoustrack: pressPrevious,
    seekto: (to) => jumpTo(to.seekTime),
  };
  for (const [what, doIt] of Object.entries(asked)) {
    try {
      // Each one goes in the record, so it can be told apart from the player stopping by itself: taking
      // headphones off, for one, has the system ask for a pause.
      system.setActionHandler(what, (asking) => {
        note(`keys: the system asked for "${what}"`);
        if (!watchPressed({ press: { nexttrack: "next", previoustrack: "previous", seekto: "jump" }[what] || what, seconds: asking.seekTime })) doIt(asking);
      });
    } catch (unused) {
      // A web view that does not know one of these still takes the others.
    }
  }
}
connectPlayer();
connectDevices();
drawBar();
drawTime();
// The page is started at the end of library.js, once both scripts have been read.
