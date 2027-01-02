// Music videos. A song that has one says so with a key: on the player bar, on its cover on Now playing, and in the queue's
// menu. An artist's page has all of theirs in a row. The files come from the NAS, through ATLAS web; which song each is of
// is Atlas's to know, and engine/src/videos.rs fetches them.
//
// A video grows out of the cover that was pressed, over the whole window, and goes back into it. The song stands still
// meanwhile. The video of the song that plays starts where the song is, and after it was closed the song goes on where the
// video was (Joey, Dec 26), as far as Atlas has found the one in the other (`video_beside`). When it has not, the video starts at
// its beginning and the song goes on where it was. One that was seen to its end counts as the song's end: the queue goes on with
// the next one.
//
// Read after app.js and before library.js, whose functions it uses once something is pressed. The dark and the whole screen
// are room.js's.
"use strict";

// How often it is asked who has one, and how soon again when that failed, in ms: videos come in while the folder fills.
const WATCH_ASKS = 5 * 60e3, WATCH_AGAIN = 60e3;
// How long it takes to open and to close, how long the keys stay after the last move of the mouse, and how long a wait may
// last before it is spoken of, in ms.
const WATCH_OPENS = 560, WATCH_CLOSES = 420, WATCH_RESTS = 2600, WATCH_SLOW = 700;
// How long the place of a song in its video is waited for, in ms.
const WATCH_BESIDE = 1500;

const watchBox = byId("watch"), watchFilm = byId("watch-film"), watchSeek = byId("watch-seek");
// The songs that have one. `on` is what is on show: { song, video, from, row, at, music, serial }, `turn` counts the ones
// asked for, `left` is where the last one was left, and `was` how the page was.
const watch = { songs: new Set(), timer: 0, on: null, turn: 0, closing: false, whole: false, left: null, was: null, start: 0, held: false, rests: 0, waits: 0, glows: 0, mouse: "" };

const hasVideo = (song) => Boolean(song) && watch.songs.has(song.id);

// ---- Which songs have one

async function whoHasVideos() {
  clearTimeout(watch.timer);
  watch.timer = -1;
  let again = WATCH_ASKS;
  try {
    watch.songs = new Set(await tauri.core.invoke("video_songs"));
  } catch (why) {
    note(`videos: ${why}`);
    again = WATCH_AGAIN;
  }
  watch.timer = setTimeout(whoHasVideos, again);
  drawWatchKeys();
}

// The keys of the song that plays. Called whenever the bar is drawn.
function drawWatchKeys() {
  if (!watch.timer && !byId("bar").hidden) whoHasVideos();
  const has = hasVideo(current());
  for (const key of [byId("watch-key"), byId("now-watch")]) {
    // Not beside the song of another device (connect.js).
    const is = has && !(key.id === "watch-key" && farHeld());
    if (key.hidden !== is) continue;
    key.hidden = !is;
    if (is) comeIn(key, 300);
  }
}

const watchStill = (video) => `${mediaBase}/video/${video.name.replace(/\.mp4$/, ".jpg")}`;

// ---- An artist's, in a row on their page

// `keys` are the ones under the artist's name, if there are any: one more plays them all, one after the other.
async function clipsPlace(artist, place, keys) {
  let late = false;
  const put = tauri.core.invoke("artist_videos", { id: artist.id }).then((row) => {
    if (!row.length) return;
    const head = kindHead("Videos", ""), strip = el("div", "fav-strip clips");
    const all = keys && press("ma-icon", () => openWatch(row[0].song, { from: all, video: row[0].video, row }));
    const count = () => {
      head.lastElementChild.textContent = row.length;
      if (all) buttonIcon(all, "video", `Watch ${row.length === 1 ? "the video" : `the ${row.length} videos`} · ${artist.name}`);
    };
    strip.append(...row.map((one) => {
      const { song } = one, card = press("clip", () => openWatch(song, { from: picture, video: one.video, row, at: row.indexOf(one) })), picture = el("img", "clip-still"), under = el("span", "small");
      picture.alt = "";
      picture.loading = "lazy";
      // Without a still of it, its song's cover.
      const bare = () => {
        if (song.cover) picture.src = mediaBase + coverAddress(song.cover);
        else picture.classList.add("is-missing");
      };
      // Once more when the song has another video, and away when it has none any more.
      const draws = () => {
        picture.classList.remove("is-missing");
        picture.addEventListener("error", bare, { once: true });
        picture.src = watchStill(one.video);
        under.textContent = [song.album, clock(one.video.seconds)].filter(Boolean).join(" · ");
      };
      const leaves = () => {
        row.splice(row.indexOf(one), 1);
        card.remove();
        count();
        if (!row.length) for (const last of [head, strip, all]) if (last) last.remove();
      };
      Object.assign(one, { picture, draws, leaves });
      draws();
      const frame = el("span", "clip-frame"), sign = el("span", "clip-play");
      sign.innerHTML = `<svg width="18" height="18" viewBox="0 0 14 14" aria-hidden="true">${SIGNS.play}</svg>`;
      frame.append(picture, sign);
      card.append(frame, el("span", "card-title", song.title || "No title"), under);
      card.setAttribute("aria-label", `Watch the video of ${song.title || "No title"}`);
      return card;
    }));
    place.append(head, strip);
    count();
    if (all) {
      keys.append(all);
      if (late) comeIn(all, 500);
    }
    if (late && place.isConnected) comeIn(place, 500);
  }, (why) => note(`The videos of ${artist.name}: ${why}`));
  await Promise.race([put, new Promise((done) => setTimeout(done, LOOK_WAIT))]);
  late = true;
}

// ---- Opening and closing

// The part of the window that a cover has, as a shape to cut the video to.
function watchShape(from) {
  const box = from && from.isConnected && from.getBoundingClientRect();
  if (!box || !box.width || box.bottom < 0 || box.top > innerHeight || box.right < 0 || box.left > innerWidth) return "";
  const [top, right, bottom, left] = [box.top, innerWidth - box.right, innerHeight - box.bottom, box.left].map((one) => `${Math.max(0, one).toFixed(1)}px`);
  return `inset(${top} ${right} ${bottom} ${left})`;
}

function watchGrows(from, opens) {
  const small = isCalm() ? "" : watchShape(from), large = "inset(0px 0px 0px 0px)";
  const frames = small ? [{ clipPath: small, opacity: 0 }, { opacity: 1, offset: 0.25 }, { clipPath: large, opacity: 1 }] : [{ opacity: 0 }, { opacity: 1 }];
  const going = watchBox.animate(frames, { duration: opens ? WATCH_OPENS : WATCH_CLOSES, direction: opens ? "normal" : "reverse", easing: opens ? "cubic-bezier(.3, .1, .15, 1)" : "cubic-bezier(.7, 0, .75, .9)", fill: "both" });
  return Promise.race([going.finished.catch(() => {}), roomPause(WATCH_OPENS + 400)]).then(() => going);
}

// Shows a song's video. `from` is the picture it grows out of. `row` are more to go on with, and `at` is its place there.
async function openWatch(song, { from = null, video = null, row = null, at = 0 } = {}) {
  if (watch.on || watch.closing || roomIsOpen() || roomOn.running) return;
  const turn = (watch.turn += 1);
  try {
    video ||= await tauri.core.invoke("video_of", { id: song.id });
  } catch (why) {
    said("bar-said", String(why), true);
    return;
  }
  if (turn !== watch.turn) return;
  if (!video) {
    whoHasVideos();
    said("bar-said", "This song's video isn't on the NAS any more.", true);
    return;
  }
  const playing = current(), theirs = Boolean(playing) && playing.id === song.id;
  // A song that has only just begun has its video from the start, with what comes before the music.
  const place = theirs && playingAt() > 2 ? await besideWatch(song, playingAt(), false) : null;
  if (turn !== watch.turn) return;
  watch.on = { song, video, from, row, at, music: isGoing(), serial: playing && queue.serials[queue.at], theirs, place };
  note(`video: "${song.title}", ${video.width} x ${video.height}, ${clock(video.seconds)}`);
  setPlaying(false);
  // After the song was held: the media keys are the video's from here on.
  watchTold(true);
  closeEdit();
  const page = byId("page"), bar = byId("bar");
  watch.was = { focus: document.activeElement, films: [...page.querySelectorAll("video")].filter((one) => !one.still && !one.paused) };
  // The screen after an update may stand open under it, and then the page is out of reach already.
  watch.was.under = [page, bar, byId("news")].filter((one) => !one.inert);
  for (const one of watch.was.under) one.inert = true;
  watchBox.hidden = false;
  watchBox.focus({ preventScroll: true });
  dressWatch();
  // In exclusive mode Windows gives a video its sound only once the song has let go of the device, a moment after it was held.
  // A video that asked before that would stay silent. The still is on show until then.
  const waits = ON_WINDOWS && watch.on.music;
  if (waits) {
    // Nothing of the one before is to be seen meanwhile.
    watchSays("");
    watchFilm.classList.remove("is-lit");
    drawWatch();
  } else loadWatch();
  wakeWatch();
  const grown = await watchGrows(from, true);
  grown.cancel();
  if (!watch.on || watch.closing) return;
  if (waits && !watchFilm.getAttribute("src")) loadWatch();
  document.body.classList.add("is-watching");
  for (const film of watch.was.films) film.pause();
  followMoving();
  tendSmalls();
}

// Where the video stands when its song is at `seconds`, or with `back` the other way round. Null when nobody knows, or when it is
// over by then. Undefined when there is no answer, or not soon: neither the video nor the music waits for an Atlas that is slow.
async function besideWatch(song, seconds, back) {
  try {
    return await Promise.race([tauri.core.invoke("video_beside", { id: song.id, seconds, back }), roomPause(WATCH_BESIDE)]);
  } catch (why) {
    noteOnce(`video: where it is in "${song.title}" could not be asked: ${why}`);
  }
}

// Takes it off. `over` when it was seen to its end.
async function closeWatch(over = false) {
  const { on, was } = watch;
  if (!on || watch.closing) return;
  watch.closing = true;
  const at = watchFilm.currentTime, whole = watch.whole;
  watch.left = !over && at > 5 && at < watchLength() * 0.92 ? { name: on.video.name, at } : null;
  watchWaitsNot();
  const music = musicBack(on, over);
  if (whole) await roomDark(1, 320);
  document.body.classList.remove("is-watching");
  if (!whole) await watchGrows(on.from, false).then((shrunk) => (watch.shrunk = shrunk));
  await Promise.race([music, roomPause(400)]);
  watchBox.hidden = true;
  if (watch.shrunk) watch.shrunk.cancel();
  watch.shrunk = null;
  clearInterval(watch.glows);
  clearTimeout(watch.rests);
  watchFilm.pause();
  watchFilm.removeAttribute("src");
  watchFilm.load();
  byId("watch-still").removeAttribute("src");
  Object.assign(watch, { on: null, closing: false, held: false });
  watched = null;
  for (const one of was.under) one.inert = false;
  for (const one of (on.row || []).filter(({ gone }) => gone)) one.leaves();
  if (was.focus && was.focus.isConnected) was.focus.focus({ preventScroll: true });
  watchTold(false);
  for (const film of was.films) if (film.isConnected) film.play().catch(() => {});
  followMoving();
  tendSmalls();
  roomOn.touched = performance.now();
  tellSystem(isGoing());
  await music;
  if (whole) await watchWindow(false);
}

// The music goes on, when it was going: where the video was, or with what comes after the song that was seen. It does so while
// the video is still on its way out, and the video's own sound goes once the song is heard, so that there is no gap (Joey, Dec
// 27: "small gap for the song to pick back up"). Where the song has the device to itself the video is silent first.
async function musicBack(on, over) {
  const { song, theirs, music, serial } = on;
  const at = watchFilm.currentTime, seen = watchFilm.readyState > 1, alone = ON_WINDOWS && soundTold.alone !== false;
  const hushed = alone && fadeWatch(3).then(() => watchFilm.pause());
  const place = theirs && !over && seen ? await besideWatch(song, at, true) : null;
  await hushed;
  // (unless another video was opened meanwhile, by a quick hand)
  if (current() && queue.serials[queue.at] === serial && !isGoing() && (!watch.on || watch.on === on)) {
    // (the video has gone on meanwhile)
    if (Number.isFinite(place)) await jumpTo(Math.min(place + Math.max(0, watchFilm.currentTime - at), playing.length - 1));
    if (music && over && theirs) await change(tauri.core.invoke("queue_ended"));
    else if (music) await setPlaying(true);
  }
  if (!alone) await fadeWatch(6);
}

// Its sound goes softly, in so many steps.
async function fadeWatch(steps = 8) {
  const from = watchFilm.volume;
  for (let left = steps; left >= 0 && !watchFilm.paused; left -= 1) {
    watchFilm.volume = (from * left) / steps;
    await roomPause(40);
  }
}

// ---- The video

const watchLength = () => (Number.isFinite(watchFilm.duration) && watchFilm.duration > 0 ? watchFilm.duration : (watch.on && watch.on.video.seconds) || 0);

// The words and the still of the one on show.
function dressWatch() {
  const { song, video, row } = watch.on, still = byId("watch-still");
  watched = song;
  byId("watch-title").textContent = song.title || "No title";
  byId("watch-by").textContent = [song.artist, song.album].filter(Boolean).join(" · ");
  watchBox.setAttribute("aria-label", `The video of ${song.title || "No title"}`);
  still.src = watchStill(video);
  for (const id of ["watch-previous", "watch-next"]) byId(id).hidden = !row || row.length < 2;
  byId("watch-previous").disabled = besideInRow(-1) < 0;
  byId("watch-next").disabled = besideInRow(1) < 0;
  // Until its first picture is here, the light is the cover's.
  const cover = new Image();
  cover.addEventListener("load", () => watch.on && watch.on.song === song && watchFilm.readyState < 2 && glowWatch(cover, 1));
  if (song.cover) cover.src = mediaBase + coverAddress(song.cover);
  tellSystem(false);
}

// The Rust side hears that a video is on show, and whether it goes: the keys in Windows' taskbar show Play or Pause by it.
function watchTold(on) {
  tauri.core.invoke("video_shown", { on, goes: on && !watchFilm.paused }).catch((why) => note(`video: ${why}`));
}

function loadWatch(at = null) {
  const { video } = watch.on;
  watchSays("");
  watchFilm.classList.remove("is-lit");
  watch.start = at ?? watch.on.place ?? (watch.left && watch.left.name === video.name ? watch.left.at : 0);
  watchVolume();
  watchFilm.src = `${mediaBase}/video/${video.name}`;
  watchFilm.load();
  watchFilm.play().catch((why) => why.name === "AbortError" || note(`video: it did not start. ${why}`));
  watchWaits();
  drawWatch();
}

// Another one takes its place.
async function swapWatch(next) {
  const turn = (watch.turn += 1);
  watchFilm.classList.remove("is-lit");
  byId("watch-still").classList.remove("is-lit");
  await fadeWatch();
  if (!isCalm()) await roomPause(200);
  if (!watch.on || watch.closing || turn !== watch.turn) return;
  Object.assign(watch.on, next);
  dressWatch();
  loadWatch();
}

// Where in the row the one before is, or the one after, and -1 past its end. One that is not its song's video is passed over.
function besideInRow(by) {
  const { row, at } = watch.on;
  let to = at + by;
  while (row && row[to]?.gone) to += by;
  return row && row[to] ? to : -1;
}

// True while another one of the row is on its way, and the one before it still on show.
const watchSteps = () => Boolean(watch.on.row) && watch.on.row[watch.on.at].song !== watch.on.song;

// To the one before, or after. False when there is none.
function stepWatch(by) {
  const to = besideInRow(by);
  if (to < 0) return false;
  const next = watch.on.row[to];
  // Its place counts at once: two quick presses go two on.
  watch.on.at = to;
  // It goes back into its own picture. The page under it is there, only out of sight.
  if (next.picture) next.picture.scrollIntoView({ block: "nearest", inline: "nearest" });
  swapWatch({ song: next.song, video: next.video, from: next.picture, theirs: false, place: null });
  return true;
}

function toggleWatch() {
  if (!watch.on || watch.closing || !byId("watch-says").hidden) return;
  if (watchFilm.paused) watchFilm.play().catch((why) => note(`video: it did not go on. ${why}`));
  else watchFilm.pause();
}

function jumpWatch(seconds) {
  const length = watchLength();
  if (!length || !Number.isFinite(seconds)) return;
  // Before its first part is here it has no place to go to. It begins there then.
  if (watchFilm.readyState < 1) watch.start = Math.max(0, seconds);
  else watchFilm.currentTime = Math.max(0, Math.min(seconds, length - 0.2));
  drawWatch();
}

// The same loudness as the music has at the same place of the knob: the engine's goes by the cube too (play.rs).
function watchVolume() {
  const loud = Number(byId("volume").value);
  if (!watch.closing) watchFilm.volume = (loud / 100) ** 3;
}

// The keys and the times as they stand.
function drawWatch() {
  if (!watch.on) return;
  const length = watchLength(), at = watch.held ? Number(watchSeek.value) : watchFilm.readyState < 1 ? watch.start : watchFilm.currentTime;
  let here = at;
  for (let part = 0; part < watchFilm.buffered.length; part += 1) if (watchFilm.buffered.start(part) <= at + 1) here = Math.max(here, watchFilm.buffered.end(part));
  watchSeek.max = String(length);
  if (!watch.held) watchSeek.value = String(at);
  watchSeek.style.setProperty("--at", `${length ? (100 * at) / length : 0}%`);
  watchSeek.style.setProperty("--here", `${length ? (100 * here) / length : 0}%`);
  watchSeek.setAttribute("aria-valuetext", `${clock(at)} of ${clock(length)}`);
  byId("watch-at").textContent = clock(at);
  byId("watch-all").textContent = clock(length);
  const going = !watchFilm.paused;
  sign("watch-play", going ? "pause" : "play", going ? "Pause" : "Play");
}

// ---- What it says

// Says something in the middle of it, with keys to answer. Nothing to say takes it away.
function watchSays(words, ...keys) {
  const box = byId("watch-says");
  box.hidden = !words;
  watchBox.classList.toggle("is-told", Boolean(words));
  if (!words) return;
  watchWaitsNot();
  byId("watch-says-what").textContent = words;
  byId("watch-says-keys").replaceChildren(...keys.map(([label, act]) => {
    const key = press("ma-btn", act, label);
    return key;
  }));
  comeIn(box, 240);
  wakeWatch();
}

// It waits for more to come. When that takes long it says so, and why, when there is something to say.
function watchWaits() {
  if (watch.waits || !watch.on) return;
  watch.waits = setInterval(async () => {
    const mine = watch.waits, why = await tauri.core.invoke("video_trouble").catch(() => null);
    if (mine !== watch.waits) return;
    byId("watch-wait").textContent = why ? `${why} Trying again.` : "Loading";
    byId("watch-wait").classList.add("is-lit");
  }, WATCH_SLOW);
}

function watchWaitsNot() {
  clearInterval(watch.waits);
  watch.waits = 0;
  byId("watch-wait").classList.remove("is-lit");
}

async function watchFails() {
  if (!watch.on || watch.closing || !watchFilm.getAttribute("src")) return;
  const { video } = watch.on, at = watchFilm.currentTime || watch.start, fault = watchFilm.error;
  const why = await tauri.core.invoke("video_trouble").catch(() => null);
  if (!watch.on || watch.on.video !== video) return;
  note(`video: FAILED at ${clock(at)}: ${why || (fault ? `${fault.code} ${fault.message}` : "no reason given")}`);
  watchSays(why || "This video can't be played here.", ["Try again", () => loadWatch(at)], ["Close", () => closeWatch()]);
}

// Atlas matched the wrong file to this song. It takes another one, when there is one, and this can be taken back. In the row of
// an artist's it changes as well, for who comes back to it.
async function notThisVideo() {
  const { song, video, row } = watch.on, one = row && row.find((other) => other.song === song), at = watchFilm.currentTime, key = byId("watch-wrong");
  const tell = async (wrong) => {
    key.disabled = true;
    try {
      return { now: await tauri.core.invoke("video_wrong", { id: song.id, name: video.name, wrong }) };
    } catch (why) {
      watchSays(String(why), ["Close this", () => watchSays("")]);
      return null;
    } finally {
      key.disabled = false;
      whoHasVideos();
    }
  };
  const mine = () => watch.on && !watch.closing && watch.on.song === song && !watchSteps();
  const has = (now) => {
    if (!one) return;
    one.gone = !now;
    if (now) {
      one.video = now;
      one.draws();
    } else if (watch.on?.row !== row) one.leaves();
  };
  const back = async () => {
    if (!(await tell(false))) return;
    has(video);
    if (!mine()) return;
    watch.on.video = video;
    dressWatch();
    loadWatch(at);
  };
  const told = await tell(true);
  if (!told) return;
  has(told.now);
  if (!mine()) return;
  note(`video: "${video.called}" is not the video of "${song.title}"`);
  if (told.now) {
    const place = watch.on.theirs && playingAt() > 2 ? await besideWatch(song, playingAt(), false) : null;
    if (!mine()) return;
    await swapWatch({ video: told.now, place });
    if (mine()) watchSays("This is another video of the song.", ["Keep it", () => watchSays("")], ["Undo", back]);
    return;
  }
  watchFilm.pause();
  watchSays(`"${song.title}" won't show this video any more.`, ["Undo", back], ["Close", () => closeWatch()]);
}

// ---- The light in the bars beside it: the video's own colours, soft and slow

// One moment of it. A web view does not mix a video into a drawing, it puts it in the place of what was there.
const glowNow = document.createElement("canvas");

function glowWatch(picture, much) {
  const canvas = byId("watch-glow"), brush = canvas.getContext("2d"), { width, height } = canvas;
  Object.assign(glowNow, { width, height });
  glowNow.getContext("2d").drawImage(picture, 0, 0, width, height);
  brush.globalAlpha = much;
  brush.drawImage(glowNow, 0, 0);
}

function tendGlow() {
  clearInterval(watch.glows);
  if (!watch.on || watchFilm.paused) return;
  watch.glows = setInterval(() => {
    // A video that fills the window has none.
    const bars = Math.abs((watchFilm.videoWidth * innerHeight) / (watchFilm.videoHeight * innerWidth) - 1) > 0.005;
    if (bars && !document.hidden && watchFilm.readyState > 1) glowWatch(watchFilm, 0.09);
  }, 120);
}

// ---- The whole screen

async function watchWindow(on) {
  const page = byId("page"), { innerWidth: wide, innerHeight: high } = window;
  if (on) watch.scrolls = [...page.querySelectorAll("*")].filter((one) => one.scrollTop || one.scrollLeft).map((one) => [one, one.scrollTop, one.scrollLeft]);
  watch.whole = on;
  await roomWhole(on);
  // The window is told its size after it was asked to change it.
  for (let waits = 0; waits < 12 && innerWidth === wide && innerHeight === high; waits += 1) await roomPause(40);
  if (!on) for (const [box, top, left] of watch.scrolls || []) box.scrollTo({ top, left, behavior: "instant" });
  drawWatchWhole();
  await roomFrames();
  await roomDark(0, 420);
  byId("room-veil").hidden = true;
}

async function wholeWatch() {
  if (!watch.on || watch.closing || watch.turning) return;
  watch.turning = true;
  await roomDark(1, 260);
  if (watch.on && !watch.closing) await watchWindow(!watch.whole);
  // It came to its end in that moment. The dark is not to stay.
  else if (!watch.whole) {
    await roomDark(0, 260);
    byId("room-veil").hidden = true;
  }
  watch.turning = false;
}

const drawWatchWhole = () => sign("watch-whole", watch.whole ? "shrink" : "whole", watch.whole ? "Leave the whole screen" : "Whole screen");

// ---- The keys and the mouse

// They go when nobody has moved for a while, and come back with the next move.
function wakeWatch() {
  watchBox.classList.remove("is-resting");
  clearTimeout(watch.rests);
  watch.rests = setTimeout(() => {
    if (watch.on && !watchFilm.paused && !watch.held && byId("watch-says").hidden) watchBox.classList.add("is-resting");
  }, WATCH_RESTS);
}

// A press on the system's own controls, while a video is on show. True when it was for the video.
function watchPressed({ press: what, seconds }) {
  if (!watch.on) return false;
  if (what === "toggle" || (what === "play" && watchFilm.paused) || ((what === "pause" || what === "stop") && !watchFilm.paused)) toggleWatch();
  else if (what === "jump") jumpWatch(seconds);
  else if (what === "next") stepWatch(1) || closeWatch(true);
  else if (what === "previous") previousWatch();
  return true;
}

function previousWatch() {
  if (watchFilm.currentTime > 4 || !stepWatch(-1)) jumpWatch(0);
}

window.addEventListener("keydown", (event) => {
  if (!watch.on || /^(Shift|Meta|Control|Alt|CapsLock|Audio|Media|Brightness|Tab|Enter)/.test(event.key)) return;
  // The page under it hears nothing.
  event.stopImmediatePropagation();
  const { key } = event, command = event.metaKey || event.ctrlKey;
  wakeWatch();
  let does = null, repeats = false;
  if (key === "Escape") does = () => (watch.whole ? wholeWatch() : closeWatch());
  else if (event.altKey) return;
  else if (key === "ArrowUp" || key === "ArrowDown") [does, repeats] = [() => notchVolume(key === "ArrowUp" ? 1 : -1), true];
  else if (command && key === "ArrowRight") does = () => watchPressed({ press: "next" });
  else if (command && key === "ArrowLeft") does = previousWatch;
  // Others with Command are the Mac's own. These would do something to the page.
  else if (command) does = "rfkl,[".includes(key.toLowerCase()) ? () => {} : null;
  else if (key === "ArrowRight" || key === "ArrowLeft") [does, repeats] = [() => jumpWatch(watchFilm.currentTime + (key === "ArrowRight" ? 5 : -5)), true];
  else if (event.code === "Space") does = toggleWatch;
  else if (key.toLowerCase() === "f" || (ON_WINDOWS && key === "F11")) does = wholeWatch;
  if (!does) return;
  event.preventDefault();
  if (!event.repeat || repeats) does();
}, true);
// A key that has the keyboard's attention would be pressed by Space as well.
watchBox.addEventListener("keyup", (event) => event.code === "Space" && event.preventDefault());

watchBox.addEventListener("pointermove", ({ screenX, screenY }) => {
  // A web view also tells of the mouse when only the page moved under it.
  const mouse = `${screenX} ${screenY}`;
  if (mouse === watch.mouse) return;
  watch.mouse = mouse;
  wakeWatch();
});
watchBox.addEventListener("pointerdown", wakeWatch);
for (const under of [watchFilm, byId("watch-still"), byId("watch-glow")]) {
  under.addEventListener("click", toggleWatch);
  under.addEventListener("dblclick", wholeWatch);
}

watchSeek.addEventListener("input", () => {
  watch.held = true;
  // What is here already is shown while it is dragged. The rest is only asked for where it is let go.
  const to = Number(watchSeek.value);
  for (let part = 0; part < watchFilm.buffered.length; part += 1) if (watchFilm.buffered.start(part) <= to && to < watchFilm.buffered.end(part)) watchFilm.currentTime = to;
  drawWatch();
});
watchSeek.addEventListener("change", () => {
  watch.held = false;
  jumpWatch(Number(watchSeek.value));
  wakeWatch();
});

watchFilm.addEventListener("loadedmetadata", () => {
  if (watch.start > 0) watchFilm.currentTime = Math.min(watch.start, Math.max(0, watchFilm.duration - 1));
  watch.start = 0;
  drawWatch();
});
watchFilm.addEventListener("loadeddata", () => watchFilm.classList.add("is-lit"));
byId("watch-still").addEventListener("load", () => byId("watch-still").classList.add("is-lit"));
byId("watch-still").addEventListener("error", () => byId("watch-still").classList.remove("is-lit"));
watchFilm.addEventListener("waiting", watchWaits);
for (const happening of ["playing", "seeked", "canplay"]) watchFilm.addEventListener(happening, watchWaitsNot);
for (const happening of ["play", "pause", "playing"]) {
  watchFilm.addEventListener(happening, () => {
    if (!watch.on || watch.closing) return;
    drawWatch();
    tendGlow();
    wakeWatch();
    watchTold(true);
    tellSystem(!watchFilm.paused);
  });
}
for (const happening of ["timeupdate", "progress", "durationchange"]) watchFilm.addEventListener(happening, drawWatch);
watchFilm.addEventListener("ended", () => watch.on && !watch.closing && !watchSteps() && (stepWatch(1) || closeWatch(true)));
watchFilm.addEventListener("error", watchFails);

for (const [id, name, words, does] of [
  ["watch-key", "video", "Watch the video", () => openWatch(current(), { from: cover })],
  ["watch-close", "out", "Close the video", () => closeWatch()],
  ["watch-play", "play", "Play", toggleWatch],
  ["watch-previous", "previous", "The video before", previousWatch],
  ["watch-next", "next", "The next video", () => stepWatch(1)],
  ["watch-whole", "whole", "Whole screen", wholeWatch],
]) {
  sign(id, name, words);
  byId(id).addEventListener("click", does);
}
byId("now-watch").insertAdjacentHTML("afterbegin", `<svg width="16" height="16" viewBox="0 0 14 14" aria-hidden="true">${SIGNS.video}</svg>`);
byId("now-watch").addEventListener("click", () => openWatch(current(), { from: byId("now-album") }));
byId("watch-wrong").addEventListener("click", notThisVideo);
document.addEventListener("DOMContentLoaded", drawWatchKeys);
