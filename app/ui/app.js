// The first screens. Each box does one thing the rest of the app will lean on, and says what happened.
//
// - Sign in: the page asks the Rust side who is signed in. When nobody is, it shows a form, and hands what is
//   typed to the Rust side, which asks Navidrome and keeps the password in the keychain. The page keeps
//   nothing: not the password, and no address that would work as a sign-in.
// - The queue and the player bar: the Rust side keeps the songs lined up and decides what plays after what.
//   The page shows the queue and plays the sound. A picture and the player are given an address that only
//   the app understands (media://...), which the Rust side answers by asking Navidrome.
// - The library (library.js): artists, albums, an album's songs, search. The settings take its place while
//   they are open: which device the sound goes to, and the record of what happened.
"use strict";

const tauri = window.__TAURI__;
const byId = (id) => document.getElementById(id);
// Waits until all scripts are read. The page is started by library.js, and what is asked for then may be answered before.
const scriptsRead = async () => document.readyState !== "loading" || new Promise((done) => document.addEventListener("DOMContentLoaded", done, { once: true }));

// Where the Rust side answers for covers and songs. Windows spells the same address another way.
let mediaBase = "media://localhost";

function said(id, text, wrong) {
  byId(id).textContent = text;
  byId(id).classList.toggle("is-wrong", wrong);
}

// Says something on the bar that asks for nothing. It goes by itself.
let noteGoes = 0;
function saidForNow(words, stays = 3000) {
  const bar = byId("bar-said"), there = () => bar.textContent === words;
  clearTimeout(noteGoes);
  said("bar-said", words, false);
  noteGoes = setTimeout(async () => {
    if (there() && !isCalm()) await bar.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 300, easing: "ease-out" }).finished.catch(() => {});
    if (there()) said("bar-said", "", false);
  }, stays);
}

// Says that the web player plays, once: not again for every song, until the engine has played one.
let webIsTold = false;
function saidByWeb() {
  if (webIsTold) said("bar-said", "", false);
  else saidForNow("The web player plays this one. Why is in Settings, under What happened.");
  webIsTold = true;
}

// ---- Sound out

// Which sound output devices the system has, and which one the engine would play to. The Rust side lists
// them and words every line. The page shows the lines and puts them in the record. No sound is made.
let soundAsking = false;

// Shows the sound output devices as the Rust side tells them. Each has a key to choose it as the one the
// engine plays to. With one chosen, a last key goes back to the usual rule.
function showSound(told) {
  said("sound-said", told.said, told.wrong);
  const key = (words, name) => {
    const button = document.createElement("button");
    button.className = "ma-btn";
    button.type = "button";
    button.textContent = words;
    button.addEventListener("click", () => pickSound(name));
    return button;
  };
  const rows = told.devices.map((device) => {
    const row = document.createElement("div");
    row.className = "device";
    const text = document.createElement("p");
    text.className = "small";
    text.textContent = device.chosen ? `${device.said} You chose it.` : device.said;
    row.append(text);
    if (!device.chosen) {
      row.append(key("Play to this one", device.name));
    }
    return row;
  });
  if (told.chosen) {
    rows.push(key("Follow the system's sound output", null));
  }
  byId("sound-devices").replaceChildren(...rows);
  for (const line of told.lines) {
    note(line);
  }
}

// Chooses the device the engine plays to, or with no name goes back to the usual rule. It holds from the
// next song on.
async function pickSound(name) {
  if (soundAsking) {
    return;
  }
  soundAsking = true;
  note(name ? `sound out: chosen, ${name}` : "sound out: follows the system's own again");
  try {
    showSound(await tauri.core.invoke("sound_pick", { name }));
    if (engineLive()) {
      said("sound-said", `${byId("sound-said").textContent} The song that plays now stays where it is. The next one goes there.`, false);
    }
  } catch (why) {
    said("sound-said", `The device could not be chosen: ${why}`, true);
    note(`sound out: FAILED to choose, ${why}`);
  }
  soundAsking = false;
}

async function openSound() {
  if (soundAsking) {
    return;
  }
  soundAsking = true;
  byId("sound-ask").disabled = true;
  said("sound-said", "Asking the system.", false);
  try {
    showSound(await tauri.core.invoke("sound_out"));
  } catch (why) {
    said("sound-said", `The sound output devices could not be asked for: ${why}`, true);
    byId("sound-devices").replaceChildren();
    note(`sound out: FAILED, ${why}`);
  }
  byId("sound-ask").disabled = false;
  soundAsking = false;
}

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
  // Nobody is signed in to have a song playing.
  engineBefore.then(takeOver);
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
// The saved place, or the latest jump while a rapid song change is settling.
let resumeAt = 0;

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
        button.title = local ? "Available offline" : "Requires a connection";
      }
    } catch (why) {
      note(`Could not check saved songs. ${why}`);
    }
  });
}
setInterval(() => {
  if (lineUp && isGoing()) markFiles();
}, 10000);

// Never report the previous player's position while the next song is opening.
function saveProgress() {
  const song = current();
  if (!song || pending || queue.serial == null) return;
  if (engineSong ? engineSong !== song.id || !enginePlay || !engineLive()
                 : loaded !== song.id || !player.readyState || player.ended || player.error) return;
  const seconds = Math.floor(playingAt());
  if (seconds !== queue.lastSecond && Number.isFinite(seconds) && seconds >= 0) {
    queue.lastSecond = seconds;
    tauri.core.invoke("queue_progress", { id: song.id, serial: queue.serial, seconds })
      .catch(why => note(`Could not save the playback position. ${why}`));
  }
}
setInterval(saveProgress, 1000);
// The id of the song the player holds, or "" when it holds none.
let loaded = "";
// A seek before the fallback player knows its media. Replaced on every load.
let webStart = 0;
// True while the slider for the place in the song is held, so the song's own progress does not move it.
let held = false;
let started = performance.now();
// The lines of the record.
const noted = [...(cameFrom?.noted || [])];

// One line in the record: seconds since the song was started, then what happened.
function note(text) {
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

// Waits for the Rust side's answer to a change of the queue, then does what it says. A refusal is said in
// the queue's box. True when the change was made.
async function change(asking) {
  let answer;
  try {
    answer = await asking;
  } catch (why) {
    said("queue-said", String(why), true);
    return false;
  }
  took(answer);
  return true;
}

// Takes the queue as the Rust side tells it, shows it, and does what the player is told: "play" the current
// song from its start, "stop", or "stay" as it is.
function took(answer) {
  if (answer.then !== "stay" || answer.serial !== queue.serial) resumeAt = 0;
  const before = queue.serials[queue.at];
  queue = {
    serial: answer.serial, songs: answer.songs, serials: answer.serials || [], at: answer.at, repeat: answer.repeat, shuffle: answer.shuffle === true,
    from: answer.from || null, sleep: answer.sleep || null, cleared: answer.cleared || 0, mix: answer.mix || null,
  };
  drawQueue();
  // The Now playing view is for the queue's current song.
  nowSong(current());
  if (answer.then === "play" && current()) {
    playSong(current());
  } else if (answer.then === "stop") {
    clearTimeout(waiting);
    pending = false;
    wanted = false;
    player.pause();
    if (engineLive()) {
      stopEngine();
    } else {
      // An answer of the engine's that is still on its way is for a song that is not to start any more.
      engineAsked += 1;
    }
    if (!current()) {
      engineSong = "";
      emptyPlayer();
    } else if (queue.serials[queue.at] !== before) {
      // The sleep timer was up. The song after it waits, its cover on the bar.
      showCover(current());
      checkLoved(current());
    }
  }
  drawBar();
}

// True while the sound is going, or about to: what the Play key shows as "Pause". A song that failed is not
// going, though the web view still calls it unpaused.
function isGoing() {
  return pending || engineGoing() || (Boolean(loaded) && !player.paused && !player.ended && !player.error);
}

// How often somebody asked for something to play. What has to get its songs first looks here whether something else was
// started meanwhile (thisday.js).
let playsAsked = 0;

// Called by the library. These songs take the queue's place, and the one at `at` plays. `from` is where they come
// from, for the queue to say: { kind, id, name, cover }, with a kind that queue.js knows.
async function playSongs(songs, at, from = null) {
  playsAsked += 1;
  if (!lineUp) {
    const local = await savedSongs(songs);
    if (!local.length) return false;
    at = at === 0 ? 0 : local.indexOf(songs[at]);
    if (at < 0) return false;
    songs = local;
  }
  return change(tauri.core.invoke("queue_play", { songs, at, from }));
}

// Called by the library. Adds songs right after the current one (`next`), or at the end.
function addSongs(songs, next) {
  return change(tauri.core.invoke("queue_add", { songs, next }));
}

// Called once someone is signed in: shows the queue as the Rust side has it. That is the queue of the last
// run when there was one: its current song is put on the bar, cover and all, and waits for a press on Play.
async function openQueue() {
  openAutoplay();
  let answer;
  try {
    answer = await tauri.core.invoke("queue");
  } catch (why) {
    said("queue-said", String(why), true);
    return;
  }
  const before = await engineBefore;
  took(answer);
  takeOver(before);
  drawBar();
  if (!loaded && !engineSong) {
    resumeAt = answer.position || 0;
    drawTime();
  }
  const song = current();
  if (song && !coverPath && !isGoing()) {
    note(`queue: ${queue.songs.length} songs brought back from the last run, at "${song.title}"`);
    showCover(song);
    if (!offlineStart) {
      checkLoved(song);
    }
  }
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
  key.classList.toggle("is-on", autoplay.on);
  key.setAttribute("aria-pressed", String(autoplay.on));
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
    said("queue-said", String(why), true);
    return;
  }
  drawAutoplay();
  // The queue says what autoplay does too.
  drawQueue();
}

// The player bar: what the current song is, and which keys can be pressed.
// The signs on the bar's keys: thin lines with square ends, as the design system has them. Previous, Pause
// and Next are its own. Each is drawn in a square of 14.
const SIGN_LINE = 'fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="square" stroke-linejoin="miter"';
const SIGNS = {
  playNext: `<path d="M1 1.5h12M1 5h5M1 9h3" ${SIGN_LINE}/><path d="M8 4v9l6-4.5z" fill="currentColor"/>`,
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
  search: `<path d="M6 1.8a4.2 4.2 0 1 0 0 8.4 4.2 4.2 0 0 0 0-8.4zM9.2 9.2 12.5 12.5" ${SIGN_LINE}/>`,
  // Two sliders, each with its knob.
  settings: `<path d="M1 4h5M9 4h4M1 10h2M6 10h7M6 2.5h3v3H6zM3 8.5h3v3H3z" ${SIGN_LINE}/>`,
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
  look: `<path d="M12.5 1.5 6.5 8M8 9.5 6 7.5C4 7.5 3 8.5 3 10c0 1-.7 1.8-1.7 2.2C4 13 8 12.4 8 9.5z" ${SIGN_LINE}/>`,
  // A pencil, and what its menu has: letters with a cursor, a picture, no picture, a folder.
  edit: `<path d="M1.8 12.2l.7-3.1L9.6 2 12 4.4l-7.1 7.1zM8 3.6 10.4 6" ${SIGN_LINE}/>`,
  rename: `<path d="M1.5 3h6M4.5 3v8M10.5 2v10M9 1.5h3M9 12.5h3" ${SIGN_LINE}/>`,
  picture: `<path d="M1.5 2.5h11v9h-11zM1.5 9.5l3-3 3 3 2-2 3 3" ${SIGN_LINE}/><path d="M8.8 4.2h1.6v1.6H8.8z" fill="currentColor"/>`,
  noPicture: `<path d="M4.5 2.5h8v7M1.5 4.5v7h8M1.5 1.5l11 11" ${SIGN_LINE}/>`,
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
  const song = current();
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
  const engines = Boolean(song && engineSong === song.id && engineShort);
  const signal = byId("signal-path");
  const format = engines ? engineShort.split(" → ")[0] : song && song.readout;
  byId("readout").textContent = format || "Audio";
  const mixing = engines && Boolean(engineMix && engineMix.on);
  byId("mode").textContent = mixing ? "Mixing" : engines ? (engineExact ? "Bit-perfect" : "Not bit-perfect") : loaded ? "Web player" : "Source";
  signal.classList.toggle("exact", engines && engineExact);
  signal.classList.toggle("lab", mixing);
  paintVolume(Number(byId("volume").value));
  byId("engine-readout").textContent = engines ? engineShort : loaded ? "Playing through the web player." : "Output details appear when playback starts.";
  byId("play").disabled = queue.songs.length === 0;
  const going = isGoing();
  sign("play", going ? "pause" : "play", going ? "Pause" : "Play");
  sign("previous", "previous", "Previous");
  sign("next", "next", "Next");
  byId("previous").disabled = !song;
  byId("next").disabled = queue.songs.length === 0;
  // The favourite: Navidrome's star on the song. "Loved" when it has one.
  byId("love").disabled = !lineUp || !song || loving;
  const loved = Boolean(song && song.loved);
  sign("love", loved ? "loved" : "love", loved ? "Loved. Press to take it back" : "Love");
  sign("shuffle", "shuffle", `Shuffle is ${queue.shuffle ? "on" : "off"}`);
  byId("shuffle").classList.toggle("is-on", Boolean(queue.shuffle));
  sign("repeat", queue.repeat === "one" ? "repeatOne" : "repeat", `Repeat is ${queue.repeat === "one" ? "on for this one song" : queue.repeat === "all" ? "on for the whole queue" : "off"}`);
  byId("repeat").classList.toggle("is-on", queue.repeat !== "off");
  markPlaying();
  followMoving();
  // Those scripts are read after this one.
  if (document.readyState !== "loading") drawWatchKeys(), drawMix(), mapHears();
  // Another song has another waveform. The one of the song before goes at once.
  if (followWave(song)) drawTime();
  tellSystem(going);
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
}

// ---- The system's own media controls
//
// The web view hands these on to the Mac's Now Playing and to Windows' media controls: the keyboard's play,
// next and previous keys, headphone buttons, and the song shown in the system's own panel.
//
// That is for a song the web view's player plays. While the engine has the song, the Rust side tells the
// system itself, and the web view is told that nothing plays here, so the two do not speak at once. A
// press on the system's controls that is the page's to act on arrives as "system-press".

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
  const song = watched || (engineSong ? null : current());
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
function setShuffle(on) {
  note(`queue: shuffle ${on ? "on" : "off"}`);
  change(tauri.core.invoke("queue_shuffle", { on }));
}

// True while Navidrome is being told of a favourite. A second press waits for the first.
let loving = false;

// The favourite button, and its key. The Rust side tells Navidrome and answers with the queue, in which
// the song says whether it is loved now.
async function pressLove() {
  const song = current();
  if (!lineUp || !song || loving) {
    return;
  }
  loving = true;
  drawBar();
  try {
    took(await tauri.core.invoke("love"));
    lovesChanged();
    const now = queue.songs.find((other) => other.id === song.id);
    markSongs(song.id, Boolean(now && now.loved));
    note(`love: "${song.title}" is ${now && now.loved ? "loved now" : "not loved any more"}. Navidrome was told`);
  } catch (why) {
    note(`love: Navidrome could not be told. ${why}`);
    said("bar-said", String(why), true);
  }
  loving = false;
  drawBar();
}

// A press on the system's controls, passed on by the Rust side: {press: "next"}, "previous", "play",
// "pause", "toggle", {press: "jump", seconds}, {press: "shuffle", on} or {press: "repeat", mode}. Next,
// Previous, shuffle and repeat always come here. The others come only
// when the engine has no song, so they are for the web view's player.
function systemPress(pressed) {
  note(`keys: the system's controls, ${pressed.press}`);
  if (watchPressed(pressed)) return;
  if (pressed.press === "next") {
    pressNext();
  } else if (pressed.press === "previous") {
    pressPrevious();
  } else if (pressed.press === "shuffle") {
    setShuffle(pressed.on === true);
  } else if (pressed.press === "repeat") {
    change(tauri.core.invoke("queue_repeat", { mode: pressed.mode }));
  } else if (pressed.press === "toggle") {
    pressPlay();
  } else if (pressed.press === "play") {
    if (!wanted) {
      pressPlay();
    }
  } else if (pressed.press === "pause") {
    if (wanted) {
      pressPlay();
    }
  } else if (pressed.press === "jump" && (pending || loaded)) {
    jumpTo(pressed.seconds);
  }
}

if (tauri.event) {
  tauri.event.listen("system-press", (event) => systemPress(event.payload || {}));
  // "Settings..." in the Mac's menu bar.
  tauri.event.listen("open-settings", () => openSettings());
  // Autoplay lined up more songs, by itself: the queue as it stands now. What plays stays as it is.
  tauri.event.listen("queue-more", (event) => took(event.payload));
  tauri.event.listen("autoplay-failed", (event) => note(`autoplay: no songs were lined up. ${event.payload}`));
}

// How long the song is: what the player says once it knows, and until then what Navidrome said.
function songLength() {
  // During rapid skips the previous player still knows the old song's length.
  if (pending) return current()?.seconds || 0;
  if (engineSong && engineLength > 0) {
    return engineLength;
  }
  if (Number.isFinite(player.duration) && player.duration > 0) {
    return player.duration;
  }
  const song = current();
  return song && song.seconds ? song.seconds : 0;
}

// The slider and the two times beside it.
function drawTime() {
  const length = songLength();
  // The engine says where its song is. The web view's player says where its own is.
  const at = held ? Number(seek.value) : playingAt();
  seek.max = String(Math.floor(length));
  seek.disabled = !(pending || loaded || engineLive()) || length === 0;
  if (seek.disabled) {
    // A slider that can't be moved is not being held.
    held = false;
  }
  if (!held) {
    seek.value = String(Math.floor(at));
  }
  drawScale(length, at);
  byId("time-at").textContent = clock(at);
  byId("time-all").textContent = clock(length);
  // The lyrics follow the song, not a slider that is being held.
  followLyrics();
}

// How far into the song the sound is, in seconds.
function playingAt() {
  if (pending || resumeAt) return resumeAt;
  if (engineSong) return engineAt;
  return loaded ? webStart || player.currentTime || 0 : 0;
}

// Jumps to a place in the song, in seconds from its start. Nothing happens while no song is in a player.
function jumpTo(seconds) {
  const length = songLength();
  if (!Number.isFinite(seconds)) return;
  const to = Math.max(0, length > 0 ? Math.min(seconds, length) : seconds);
  lightJumps();
  if (pending) {
    // The next play hasn't reached Rust yet. Send the target with that play.
    resumeAt = to;
  } else if (engineLive()) {
    jumpEngine(to);
  } else if (loaded) {
    if (player.readyState === 0) {
      webStart = to;
    } else {
      webStart = 0;
      player.currentTime = to;
    }
  }
  drawTime();
}

// Takes the song out of the player and its cover off the bar.
function emptyPlayer() {
  clearTimeout(waiting);
  pending = false;
  wanted = false;
  play = 0;
  loaded = "";
  coverPath = "";
  cover.removeAttribute("src");
  cover.classList.add("is-missing");
  player.removeAttribute("src");
  player.load();
  said("bar-said", "", false);
  drawTime();
}

// How long, in thousandths of a second, a change of song waits for another one to follow it.
const SETTLE = 300;
// The wait for a song that is to be put in the player, and whether one is waiting.
let waiting = 0;
let pending = false;
// True from the moment the sound is asked to go until it is asked to stop. A song that was asked to play and
// has not started yet starts only while this still stands.
let wanted = false;
// When a song was last asked to play.
let lastAsked = -Infinity;

// Plays a song from its start. A song asked for by itself starts at once. When songs follow each other
// quickly, as when Next is pressed again and again, the sound stops and only the song landed on is put in
// the player, a moment after the last press. Each song put in the player is asked of Navidrome, so the ones
// passed over would otherwise fill the line and hold up the one that is wanted.
function playSong(song) {
  clearTimeout(waiting);
  held = false;
  const now = performance.now();
  const quick = now - lastAsked < SETTLE;
  lastAsked = now;
  if (!quick) {
    pending = false;
    loadSong(song);
    return;
  }
  pending = true;
  // The song before this one is not to start, also when it was still on its way.
  wanted = false;
  player.pause();
  if (engineLive()) {
    stopEngine();
  }
  drawTime();
  waiting = setTimeout(() => {
    pending = false;
    loadSong(song);
    drawBar();
  }, SETTLE);
}

// Puts a song in the player and starts it: its cover on the bar, its sound in the player.
function loadSong(song) {
  if (!lineUp && !savedIds.has(song.id)) {
    if (engineLive()) stopEngine();
    engineSong = "";
    emptyPlayer();
    showCover(song);
    said("bar-said", "This song needs a connection. Choose a song marked ↓.", false);
    return;
  }
  const from = resumeAt;
  resumeAt = 0;
  showSong(song);
  if (byEngine) {
    // The Rust side counts a song the engine plays. The page only says its last word on the song before.
    leaveListen();
    loadByEngine(song, from);
  } else {
    if (engineSong) {
      // The engine had a song. The web view's player takes over.
      stopEngine();
      engineSong = "";
    }
    loadByWeb(song, from);
    startListen(song);
  }
}

// Asks Navidrome whether the song that starts is loved. What the song carried may be out of date: the list
// it was pressed in keeps what it knew when it was fetched, and the heart can be set elsewhere. The answer
// is the queue, in which the song says so. An answer that comes after another song has started, or while
// the Love key is at work, is dropped.
async function checkLoved(song) {
  try {
    const answer = await tauri.core.invoke("love_check");
    const now = current();
    if (loving || !now || now.id !== song.id) {
      return;
    }
    // Nothing is drawn again when Navidrome says what the key shows already, which is the usual case.
    const theirs = (answer.songs || []).find((other) => other.id === song.id);
    const is = Boolean(theirs && theirs.loved);
    if (!theirs || is === Boolean(now.loved)) {
      return;
    }
    took(answer);
    note(`love: Navidrome says "${song.title}" is ${is ? "loved" : "not loved"}`);
  } catch (why) {
    note(`love: Navidrome could not be asked whether this song is loved. ${why}`);
  }
}

// A song starts: its line in the record, and its cover on the bar.
function showSong(song) {
  if (lineUp) checkLoved(song);
  started = performance.now();
  saidAt = -100;
  stuckAt = -1;
  // Each song starts the count of seconds again, under a line of its own.
  note(`---- song: "${song.title}" by ${song.artist}, ${song.readout || "kind of file not known"}`);
  said("bar-said", "", false);
  showCover(song);
}

// Puts a song's cover on the bar.
function showCover(song) {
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

// Puts a song's sound in the web view's own player and starts it.
// `from` is where in the song to start, in seconds: its start when left out.
function loadByWeb(song, from = 0) {
  webStart = 0;
  if (loaded === song.id && !player.error && player.readyState > 0) {
    // The same song again: back to its start, without asking for it again.
    note(from > 0 ? `sound: the same song again, from ${clock(from)}` : "sound: the same song again, from its start");
    player.currentTime = from;
  } else {
    loaded = song.id;
    webStart = from;
    player.src = `${mediaBase}/song/${encodeURIComponent(song.id)}`;
    player.load();
  }
  drawTime();
  startPlaying();
}

// ---- The engine
//
// The Rust engine can play a song in the place of the web view's player: untouched, at the file's own rate.
// A switch says who plays, and starts on the web view. The engine answers for each song whether it plays
// it. A song it does not play (a kind of file it does not read, a rate the device does not offer) goes to
// the web view's player, and the record says why. Every line about it is worded by the Rust side.
//
// The Play key pauses the engine's song and goes on with it. The time and the slider follow the engine: it
// says where the song is, from the samples the device has taken, and the page asks four times a second.
//
// The slider, Shift with Left or Right, and the system's own controls jump within the engine's song.
//
// When a song ends the engine goes on to the next one in the queue by itself, with no gap when the two
// have the same rate. The page finds out when it asks how the engine stands, and moves the queue on.
//
// A song the engine plays is counted in Navidrome by the Rust side, from the samples the device took. The
// page does not count it.
//
// The engine plays unless the switch in the settings is pressed: Joey heard it on the Scarlett, Dec 13. The
// web view stays for a song the engine can't play, and for one whose device was lost part way. Each time
// the app is opened it starts on the engine again. A change of pages (updates.js) leaves it as it was.

// True when songs are to be played by the engine.
let byEngine = cameFrom?.byEngine ?? true;
// The id of the song the engine was last asked to play, or "" when the web view has the song.
let engineSong = "";
// The engine's number for that play, once it has answered, and how it last said the play stands.
let enginePlay = 0;
let engineState = "idle";
// Counts what the engine is asked, so that an answer that comes late, for a song left behind, is dropped.
let engineAsked = 0;
// Where the engine's song is and how long it is, in seconds, as the engine last said. 0 when not known.
let engineAt = 0;
let engineLength = 0;
// What the engine does with its song, for the bar: the line, and whether it is bit-perfect. "" until the
// engine has said.
let engineShort = "";
let engineExact = false;
// How the engine's song goes over into the next one, once that is worked out: `{next, kind, from, to, on}`.
let engineMix = null;
// Counts the presses that pause the engine, have it go on, or have it jump. How the engine stood is asked
// all the time, and an answer that was asked for before such a press is not followed: it says how things
// were, and where the song was.
let enginePresses = 0;
// The number of the last of the engine's lines that is in the record.
let engineSeen = 0;
let engineAsking = false;

// True while the engine is opening or playing the song it has.
function engineGoing() {
  return Boolean(engineSong) && (engineState === "opening" || engineState === "playing");
}

// True while the engine holds a song that is not over: opening, playing or paused.
function engineLive() {
  return engineGoing() || (Boolean(engineSong) && engineState === "paused");
}

// Pauses the engine's song. One that is still being opened starts paused.
function pauseEngine() {
  enginePresses += 1;
  engineState = "paused";
  saveProgress();
  note(`sound: paused at ${clock(engineAt)}`);
  tauri.core.invoke("engine_pause").catch((why) => note(`engine: FAILED to pause, ${why}`));
  drawBar();
}

// Has the engine jump to a place in its song, in seconds. The time shows the new place at once.
function jumpEngine(to) {
  enginePresses += 1;
  engineAt = to;
  saveProgress();
  note(`sound: jumping to ${clock(to)}`);
  tauri.core.invoke("engine_jump", { seconds: to }).catch((why) => note(`engine: FAILED to jump, ${why}`));
}

// Has the engine go on after a pause.
function goOnEngine() {
  enginePresses += 1;
  // Until the engine has answered that it plays the song, the song is still being opened.
  engineState = enginePlay ? "playing" : "opening";
  note(`sound: going on from ${clock(engineAt)}`);
  tauri.core.invoke("engine_go_on").catch((why) => note(`engine: FAILED to go on, ${why}`));
  drawBar();
}

// Has the engine play a song from its start. The web view's player is emptied first, so that it makes no
// sound and asks for nothing.
async function loadByEngine(song, from) {
  wanted = false;
  player.pause();
  if (loaded) {
    loaded = "";
    player.removeAttribute("src");
    player.load();
  }
  engineAsked += 1;
  const mine = engineAsked;
  engineSong = song.id;
  enginePlay = 0;
  engineState = "opening";
  engineAt = from;
  engineLength = 0;
  engineShort = "";
  engineMix = null;
  drawTime();
  drawBar();
  let answer;
  try {
    answer = await tauri.core.invoke("engine_play", { id: song.id, from });
  } catch (why) {
    note(`engine: FAILED, ${why}`);
    answer = { then: "web", play: 0, said: `The engine could not be asked to play: ${why}` };
  }
  if (mine !== engineAsked) {
    // Another song was asked for since, or this one was stopped.
    return;
  }
  if (answer.then === "engine") {
    enginePlay = answer.play;
    // A song that was paused while it was being opened stays paused: the last press is what holds. If the
    // engine sees it otherwise, its next word on how it stands puts this right.
    if (engineState !== "paused") {
      engineState = "playing";
    }
    webIsTold = false;
    said("bar-said", "", false);
    drawBar();
    engineLines();
  } else if (answer.then === "web") {
    await engineLines();
    if (mine !== engineAsked) {
      // Another song was asked for, or the sound was stopped, while the lines were fetched.
      return;
    }
    engineSong = "";
    engineState = "idle";
    saidByWeb();
    if (current() && current().id === song.id) {
      // A jump while the engine was opening supersedes the saved position.
      loadByWeb(song, engineAt);
      startListen(song);
    }
    drawBar();
  } else {
    engineState = "stopped";
    drawBar();
  }
}

// Stops the song the engine has. An answer that is still on its way for it is dropped.
function stopEngine() {
  engineAsked += 1;
  // What the engine says of that play from here on is not followed: it is stopped, as far as the page goes.
  enginePlay = 0;
  engineState = "stopped";
  tauri.core.invoke("engine_stop").catch((why) => note(`engine: FAILED to stop, ${why}`));
  // The engine's last line about the song comes a moment after, also when nobody asks any more.
  setTimeout(engineLines, 1000);
  drawBar();
}

// The engine has gone on by itself to the song that follows the one it had. The queue is moved on to it,
// and the bar shows it. The sound is not touched: the song is playing already.
async function engineWentOn(told) {
  note("sound: played to its end");
  enginePlay = told.play;
  engineSong = told.song;
  // How the new play stands is taken up below, like any other change: it may be over already.
  engineState = "opening";
  engineAt = 0;
  engineLength = 0;
  engineShort = "";
  let answer;
  try {
    answer = await tauri.core.invoke("queue_follow");
  } catch (why) {
    note(`engine: FAILED to move the queue on, ${why}`);
    return;
  }
  took(answer);
  if (answer.then === "stop") {
    // The queue says nothing follows: it was changed in the song's last moments. The engine was stopped.
    return;
  }
  const song = current();
  if (!song || song.id !== told.song) {
    // The queue was changed in the song's last moments, after the engine had asked what follows, or
    // the engine went through more than one song between two looks. The queue is right: its song is
    // played, or the sound stops.
    if (song) {
      playSong(song);
    } else {
      stopEngine();
    }
    return;
  }
  showSong(song);
  if (told.state === "declined") {
    // The engine does not play this one. The web view's player does, and the record says why.
    engineSong = "";
    enginePlay = 0;
    engineState = "idle";
    saidByWeb();
    loadByWeb(song);
    startListen(song);
  } else {
    said("bar-said", "", false);
  }
  drawBar();
}

// Puts what the engine has said since the last look into the record, and follows a song that the engine
// played to its end with the next one, as the web view's player does when a song ends.
async function engineLines() {
  if (engineAsking) {
    return;
  }
  engineAsking = true;
  const presses = enginePresses;
  try {
    const told = await tauri.core.invoke("engine_state", { since: engineSeen });
    engineSeen = told.upto;
    for (const line of told.lines) {
      note(line);
    }
    // The engine is on a later play than the page knows, one that followed by itself.
    if (enginePlay && told.follows !== null && told.play > enginePlay) {
      await engineWentOn(told);
    }
    if (enginePlay && told.play === enginePlay && presses === enginePresses) {
      // Where the song is, for the time and the slider.
      if (told.at !== null) {
        engineAt = told.at;
      }
      if (told.length !== null) {
        engineLength = told.length;
      }
      const short = told.short || "";
      const mix = told.mix || null;
      if (short !== engineShort || (told.exact === true) !== engineExact || JSON.stringify(mix) !== JSON.stringify(engineMix)) {
        engineShort = short;
        engineExact = told.exact === true;
        engineMix = mix;
        drawBar();
      }
      drawTime();
    }
    if (enginePlay && told.play === enginePlay && told.state !== engineState && presses === enginePresses) {
      engineState = told.state;
      if (told.state === "ended") {
        note("sound: played to its end");
        change(tauri.core.invoke("queue_ended"));
      } else if (told.state === "failed") {
        const song = current();
        if (told.device_lost && song && song.id === engineSong) {
          // The device went away, or something changed its rate. The song is not at fault: the web
          // view's player plays it on from where it was. What was heard of it by the engine is counted
          // by the Rust side. The rest is not counted again.
          const from = engineAt;
          note(`sound: the device was lost at ${clock(from)}. The web player plays the song on`);
          engineSong = "";
          enginePlay = 0;
          engineState = "idle";
          saidForNow("The sound device went away or was changed. The web player plays the song on.", 5000);
          webIsTold = true;
          loadByWeb(song, from);
        } else {
          said("bar-said", "The engine stopped playing this song. Why is in Settings, under What happened.", true);
        }
      }
      drawBar();
    }
  } catch (why) {
    note(`engine: FAILED to say how it stands, ${why}`);
  }
  engineAsking = false;
}

setInterval(() => {
  if (byEngine || engineSong) {
    engineLines();
  }
}, 250);

// A page that is loaded again, as after an update (updates.js), finds the engine as the page before it left
// it, perhaps playing. How it stood is asked first of all. What it said before is not put in the record a
// second time.
const engineBefore = tauri.core
  .invoke("engine_state", { since: 0 })
  .then((told) => {
    engineSeen = Math.max(engineSeen, told.upto);
    if (Number.isFinite(told.volume)) {
      byId("volume").value = String(told.volume);
      player.volume = told.volume / 100;
      paintVolume(told.volume);
    }
    return told;
  })
  .catch((why) => note(`engine: FAILED to say how it stands at the start, ${why}`));

// Takes over the song the engine has, when it is the queue's: the sound is not touched. Any other song is
// stopped. Asked once, with what the engine said when the page started.
let engineTaken = false;
function takeOver(told) {
  if (engineTaken) {
    return;
  }
  engineTaken = true;
  if (!told || !["opening", "playing", "paused"].includes(told.state)) {
    return;
  }
  const song = current();
  const same = Boolean(song) && told.song === song.id;
  // The engine may have gone on to the next song while no page was there to move the queue. Then the page
  // takes up the play before that one, and finds out the usual way that the engine went on.
  if (!same && !(song && told.follows)) {
    tauri.core.invoke("engine_stop").catch((why) => note(`engine: FAILED to stop at the start, ${why}`));
    return;
  }
  engineSong = song.id;
  enginePlay = same ? told.play : told.follows;
  engineState = told.state;
  engineAt = same ? told.at || 0 : 0;
  engineLength = same ? told.length || 0 : 0;
  engineShort = (same && told.short) || "";
  engineExact = same && told.exact === true;
  engineMix = (same && told.mix) || null;
  note(`sound: "${song.title}" plays on from the page before, at ${clock(engineAt)}`);
  showCover(song);
}

function saySoundBy() {
  byId("sound-by-said").textContent = byEngine
    ? "The engine plays supported files. Check the signal path on the player for bit-perfect output. A song it can't play goes to the web view."
    : "The web view plays the sound.";
  byId("sound-by").textContent = byEngine ? "Play through the web view" : "Play through the engine";
}
saySoundBy();

// The switch: who plays the sound from now on. A song that is going is started again, from its start, by
// the other player.
function pressSoundBy() {
  byEngine = !byEngine;
  saySoundBy();
  note(`sound: played through ${byEngine ? "the engine" : "the web view"} from now on`);
  const song = current();
  if (pending) {
    // A song is about to be put in a player, a moment from now. It goes to the one chosen here.
  } else if (song && isGoing()) {
    loadSong(song);
  } else if (!byEngine && engineSong) {
    stopEngine();
    engineSong = "";
  } else if (byEngine && loaded) {
    // The web view holds a song that is paused. It is taken out, so that Play starts the song in the
    // engine and not where it was left in the web view.
    loaded = "";
    player.removeAttribute("src");
    player.load();
    drawTime();
  }
  drawBar();
}

// ---- What Navidrome is told
//
// When a song starts, Navidrome is told it is playing. As it plays, the page counts the seconds that were
// really heard (not the place in the song: a jump forward is not listening) and tells the Rust side every
// ten of them. The Rust side decides when that is a listen, and tells Navidrome once.
//
// That is for a song the web view's player plays. A song the engine plays is counted by the Rust side
// alone: its lines in the record start with "engine: listen:".

// This play's number, from the Rust side. 0 until it has answered.
let play = 0;
// Counts the plays started here, so an answer that comes late, for a play left behind, is dropped.
let plays = 0;
// The seconds heard of this play, where the song was at the last look, and `heard` when the Rust side was
// last told.
let heard = 0;
let heardFrom = 0;
let heardTold = 0;
// The clock on the wall at the last look, and how long this play's song is.
let heardAt = 0;
let heardLength = 0;
// True once this play has counted as a listen.
let counted = false;

async function startListen(song) {
  // The last word on the play before this one, a skipped song too. It is sent first and waited for, so that
  // the Rust side hears of the old play before the new one takes its place.
  const before = tellHeard();
  play = 0;
  heard = 0;
  heardFrom = 0;
  heardTold = 0;
  heardAt = performance.now();
  heardLength = song.seconds || 0;
  counted = false;
  plays += 1;
  const mine = plays;
  await before;
  if (mine !== plays) {
    // Another song has started since. This one was passed over, and Navidrome is not told of it.
    return;
  }
  try {
    const answer = await tauri.core.invoke("playing", { id: song.id });
    if (mine !== plays) {
      return;
    }
    play = answer.play;
    note(answer.failed ? `listen: Navidrome could not be told this is playing. ${answer.failed}` : "listen: Navidrome was told this is playing");
  } catch (why) {
    note(`listen: Navidrome could not be told this is playing. ${why}`);
  }
}

// The engine plays the next song, and the Rust side counts it. The page says its last word on the song the
// web view's player had, and counts nothing until that player has a song again.
function leaveListen() {
  tellHeard();
  play = 0;
  plays += 1;
  heard = 0;
  heardTold = 0;
  counted = false;
}

// Tells the Rust side how much of this play has been heard. It answers true the one time that makes it a
// listen.
async function tellHeard() {
  heardTold = heard;
  if (counted || !play) {
    return;
  }
  const mine = play;
  const length = heardLength;
  try {
    const now = await tauri.core.invoke("heard", { play: mine, seconds: heard, length: length > 0 ? length : null });
    if (now && mine === play) {
      counted = true;
      note("listen: counted. Navidrome was told this song was listened to");
    }
  } catch (why) {
    note(`listen: Navidrome could not be told of this listen. It is tried again. ${why}`);
  }
}

// Called as the song moves. What was heard since the last look is how far the song moved, and never more
// than the time that passed on the wall: a jump forward moves the song far in no time, and is not listening.
// A window that is hidden is looked at less often, and then both are long.
function countHeard() {
  const now = performance.now();
  const moved = player.currentTime - heardFrom;
  const passed = (now - heardAt) / 1000;
  heardFrom = player.currentTime;
  heardAt = now;
  if (!player.paused && !player.seeking && moved > 0) {
    heard += Math.min(moved, passed);
  }
  if (Number.isFinite(player.duration) && player.duration > 0) {
    heardLength = player.duration;
  }
  if (heard - heardTold >= 10) {
    tellHeard();
  }
}

// Asks the player to start.
//
// When another song was playing, the web view answers "aborted" to this request though it goes on to play.
// (It gives that answer to every request that is open when the old song is dropped, and this one has just
// been made.) Seen on the Mac, Dec 11. So that answer is not a failure. In case some web view does stop
// there, the player is asked once more when enough of the song has arrived, unless the person has paused.
function startPlaying() {
  const address = player.src;
  wanted = true;
  player.play().catch((why) => {
    if (!why || why.name !== "AbortError") {
      note(`sound: could not start, ${why}`);
      // A song that failed to load says why itself, and more fully.
      if (!player.error) {
        said("bar-said", `The song could not start: ${why}`, true);
      }
      return;
    }
    // The same answer comes when the sound was stopped before it had started. Then it is to stay stopped.
    if (!wanted || player.src !== address) {
      return;
    }
    note("sound: changing songs, it starts when enough has arrived");
    player.addEventListener("canplay", () => {
      if (player.src === address && player.paused && wanted) {
        player.play().catch((again) => note(`sound: could not start, ${again}`));
      }
    }, { once: true });
  });
}

// The Play key: starts the queue when nothing is current, puts the current song in the player when it is not
// there yet, and otherwise pauses or goes on.
function pressPlay() {
  const song = current();
  if (!song) {
    if (queue.songs.length) {
      change(tauri.core.invoke("queue_jump", { at: 0 }));
    }
    return;
  }
  if (pending) {
    // A song was about to start. The press holds it back.
    clearTimeout(waiting);
    pending = false;
    drawBar();
  } else if (engineSong === song.id) {
    // The engine has this song: pause it, go on with it, or start it again when it is over.
    if (engineState === "paused") {
      goOnEngine();
    } else if (engineGoing()) {
      pauseEngine();
    } else {
      playSong(song);
    }
  } else if (loaded !== song.id || player.error) {
    loaded = "";
    playSong(song);
  } else if (player.ended) {
    // The queue ran out and the last song is played again. That is a play of its own.
    loadSong(song);
  } else if (player.paused) {
    startPlaying();
  } else {
    wanted = false;
    player.pause();
  }
}

// Makes the sound go, or stop, whichever way the Play key stands now.
function setPlaying(want) {
  if (want !== isGoing()) {
    pressPlay();
  }
}

function pressNext() {
  if (queue.songs.length) {
    change(tauri.core.invoke("queue_next"));
  }
}

// Previous starts the same song again once it is a few seconds in. The Rust side decides, from the time.
function pressPrevious() {
  if (current()) {
    change(tauri.core.invoke("queue_previous", { played: playingAt() }));
  }
}

// Moves so many seconds on or back in the song.
function seekBy(seconds) {
  jumpTo(playingAt() + seconds);
}

// Sets how loud, from 0 to 100.
function setVolume(percent) {
  const loud = Math.min(Math.max(0, Math.round(percent)), 100);
  byId("volume").value = String(loud);
  paintVolume(loud);
  player.volume = loud / 100;
  watchVolume();
  // The engine has the same volume. At 100 it leaves the samples untouched. Below it the song is not
  // bit-perfect, and the readout on the bar says so.
  if (tauri) {
    tauri.core.invoke("engine_volume", { percent: loud }).catch((why) => note(`sound: the engine's volume could not be set. ${why}`));
  }
}

// Repeat goes round: off, all, one.
function pressRepeat() {
  const mode = { off: "all", all: "one", one: "off" }[queue.repeat] || "off";
  change(tauri.core.invoke("queue_repeat", { mode }));
}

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
  if (!loaded) {
    return;
  }
  const error = player.error;
  const why = `${error ? errors[error.code] || `code ${error.code}` : "no reason given"}${error && error.message ? ` (${error.message})` : ""}`;
  note(`sound: FAILED, ${why}`);
  said("bar-said", `This song did not play: ${why}. Press Play to try again, or Next.`, true);
  drawBar();
  // The player does not say more than that, and it says "not supported" for a song that could not be
  // fetched as much as for a file it can't play. The Rust side asks for the song's start itself and says
  // which it is. The line on the bar is put right once it has, if the same song is still the one that failed.
  const failed = loaded;
  tauri.core.invoke("song_look", { id: failed }).then(
    (looked) => {
      note(`sound: the app asked for the song's start itself: ${looked.arrived ? "it arrived" : "it did not arrive"}. ${looked.said}`);
      if (loaded !== failed || !player.error) {
        return;
      }
      if (looked.arrived) {
        said("bar-said", `The song is here, but the player would not play it (${why}). Press Play to try again, or Next.`, true);
      } else {
        said("bar-said", `This song could not be fetched. ${looked.said} Press Play to try again, or Next.`, true);
      }
    },
    (unasked) => note(`sound: the app could not ask for the song's start itself: ${unasked}`),
  );
});
player.addEventListener("loadedmetadata", () => {
  note(`sound: ready, the player says it is ${clock(player.duration)} long`);
  if (loaded && webStart > 0) {
    player.currentTime = webStart;
    webStart = 0;
  }
});
player.addEventListener("canplay", () => note("sound: enough has arrived to start"));
player.addEventListener("pause", saveProgress);
player.addEventListener("seeked", saveProgress);
player.addEventListener("playing", () => note(`sound: playing from ${clock(player.currentTime)}`));
player.addEventListener("pause", () => note(`sound: paused at ${clock(player.currentTime)}`));
player.addEventListener("waiting", () => note(`sound: waiting for more at ${clock(player.currentTime)}`));
player.addEventListener("stalled", () => note("sound: no more is arriving"));
player.addEventListener("seeking", () => note(`sound: jumping to ${clock(player.currentTime)}`));
player.addEventListener("seeked", () => note(`sound: jumped to ${clock(player.currentTime)}`));
// A song that plays to its end: the Rust side says what comes next.
player.addEventListener("ended", () => {
  note("sound: played to its end");
  // The last word on what was heard goes first: the next song is a new play.
  tellHeard();
  change(tauri.core.invoke("queue_ended"));
});
player.addEventListener("timeupdate", countHeard);
player.addEventListener("seeked", () => {
  heardFrom = player.currentTime;
});
for (const happening of ["play", "playing", "pause", "ended", "emptied"]) {
  player.addEventListener(happening, drawBar);
}
for (const happening of ["timeupdate", "durationchange", "loadedmetadata", "seeked", "emptied"]) {
  player.addEventListener(happening, drawTime);
}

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
byId("sound-ask").addEventListener("click", openSound);
byId("sound-by").addEventListener("click", pressSoundBy);
byId("play").addEventListener("click", pressPlay);
byId("next").addEventListener("click", pressNext);
byId("previous").addEventListener("click", pressPrevious);
// The keys have their signs from the start, before anything has been drawn.
sign("back", "back", "Back");
sign("search-go", "search", "Search");
sign("go-history", "before", "History");
sign("go-settings", "settings", "Settings");
sign("previous", "previous", "Previous");
sign("play", "play", "Play");
sign("next", "next", "Next");
sign("love", "love", "Love");
sign("shuffle", "shuffle", "Shuffle is off");
sign("repeat", "repeat", "Repeat is off");
byId("love").addEventListener("click", pressLove);
byId("shuffle").addEventListener("click", () => setShuffle(!queue.shuffle));
byId("repeat").addEventListener("click", pressRepeat);
// The song's title and album go to its album in the library, the artist to the artist.
function toAlbum() {
  const song = current();
  if (song && song.album_id) {
    goTo({ kind: "album", id: song.album_id });
  }
}
byId("title").addEventListener("click", toAlbum);
byId("bar-album").addEventListener("click", toAlbum);
byId("now-album").addEventListener("click", toAlbum);
byId("bar-artist").addEventListener("click", () => {
  const song = current();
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
  jumpTo(Number(seek.value));
}
for (const happening of ["change", "pointerup", "keyup", "blur"]) {
  seek.addEventListener(happening, letGo);
}
byId("volume").addEventListener("input", () => setVolume(Number(byId("volume").value)));

// ---- The line to Navidrome
//
// The Rust side knows whether Navidrome can be reached: every call it makes shows it, and it checks by
// itself when nothing has been asked for a while. The page asks it every two seconds, and shows "No
// connection" in the top line for as long as the line is down, with why in small print under the queue.
// Songs that are already here play on meanwhile.

// How the line stood when last asked, how long it had been down then, and whether an answer is awaited.
let lineUp = true;
let lineDownFor = 0;
let lineAsked = false;

function drawLine(line) {
  byId("no-line").hidden = line.up;
  byId("no-line-for").textContent = line.up ? "" : `for ${clock(line.seconds)}`;
  said("no-line-why", line.up ? "" : `Navidrome can't be reached. ${line.why || ""} Songs marked ↓ are available offline. Search and edits return when connected.`, true);
  document.body.classList.toggle("offline", !line.up);
  byId("search").disabled = byId("search-go").disabled = !line.up;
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
    if (offlineStart && line.up) {
      // A reachable server can still reject the saved sign-in. Check before opening the library.
      const info = await tauri.core.invoke("session");
      if (info.offline) {
        return;
      }
      offlineStart = false;
      if (!info.signed_in) {
        took({ songs: [], at: null, repeat: "off", then: "stop" });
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
      if (current()) {
        showCover(current());
        checkLoved(current());
      }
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
// whole screen show what plays (room.js). None of them fires while something is being typed, but the ones for
// search and settings.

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
  if (!command && !event.altKey && !event.shiftKey) {
    if (event.code === "Space") {
      does = pressPlay;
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
      does = pressNext;
    } else if (key === "ArrowLeft") {
      does = pressPrevious;
    } else if (key === "ArrowUp") {
      does = () => setVolume(Number(byId("volume").value) + 5);
      repeats = true;
    } else if (key === "ArrowDown") {
      does = () => setVolume(Number(byId("volume").value) - 5);
      repeats = true;
    } else if (key === "[") {
      does = back;
    } else if (key.toLowerCase() === "l") {
      does = pressLove;
    }
  } else if (event.shiftKey && !command && !event.altKey) {
    if (key === "ArrowRight") {
      does = () => seekBy(5);
      repeats = true;
    } else if (key === "ArrowLeft") {
      does = () => seekBy(-5);
      repeats = true;
    }
  } else if (event.altKey && !command && !event.shiftKey && key === "ArrowLeft") {
    does = back;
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
drawBar();
drawTime();
// The page is started at the end of library.js, once both scripts have been read.
