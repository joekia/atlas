// Across the room: ATLAS left alone while music plays becomes a picture for the whole screen, with the words large
// enough to read from the couch. A move of the mouse, a press or a key brings the page back as it was. The keys that
// steer the player steer it from here too.
//
// When it comes and goes by itself is the Rust side's rule (engine/src/room.rs), asked every few seconds. That side also
// gives the window the whole screen and keeps the screen on. "F" and a key on Now playing call it at once.
//
// There are two pictures: the cover, which moves where there is a moving one, on its own colours; and a video over the
// whole screen, the artist's or, where that was chosen, the song's own music video (Joey, Dec 26). The words are the ones of Now playing (`#now-words`, lyrics.js and sung.js), which move in here
// for as long as it is on show. Nothing stands still long enough to burn into a television: all of it drifts, and each
// song has it the other way round.
//
// Read last, after every other script.
"use strict";

// How often the rule is asked, how far the mouse is moved before it counts, in dots, and for how long after a press the
// hand may still be on it, in ms.
const ROOM_ASKS = 4000, ROOM_NUDGE = 6, ROOM_GRACE = 2600;
// How long a scene takes to leave, what a new one waits for the words and the look of a song, how long one stands before
// it is turned round within a song, and how long a video may take before the cover stands in for it, in ms.
const ROOM_LEAVES = 550, ROOM_WAITS = 1500, ROOM_STANDS = 6 * 60e3, ROOM_FILM = 9000;
// How long after it came it is looked at how smoothly it goes, and for how long, in ms.
const ROOM_SETTLES = 8000, ROOM_COUNTS = 5000;
const ROOM_SHOWS = [["both", "Covers and artists"], ["covers", "Covers"], ["artists", "Artists' videos"], ["videos", "Music videos"]];
// How often a music video is looked at whether it goes along with its song, in ms; how far apart the two may be before it
// jumps, in seconds, and how long it is left to come nearer by itself after a jump, in ms.
const ROOM_KEEPS = 1000, ROOM_APART = 1.2, ROOM_JUMPED = 5000;

// `wanted` is whether it is to be on show, `running` the way there, and `wake` cuts a slow fade short. `touched` is when
// the window was last touched, and `at` where the mouse was then. `was` is how the page was left.
// `ended` is when the page was last back in its place.
// Then the scene: the song it is for, what it is made of, since when it stands, whether it is turned round, and the
// last one's way out (`leaving`). `films` are the videos that can't be played: an artist's by its file, a music video by its
// song.
const roomOn = { set: null, wanted: false, byHand: false, since: 0, running: null, wake: () => {}, touched: performance.now(), at: null, was: null, ended: -Infinity,
  leaving: Promise.resolve(), turn: 0, song: "", scene: "", kind: "", kindOf: "", album: "", stood: 0, turned: false, films: new Set() };

const roomPause = (time) => new Promise((done) => setTimeout(done, time));
// A window that nobody can see draws no frames, so none of these waits for one for good.
const roomFrames = () => Promise.race([new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))), roomPause(400)]);

// ---- Coming and going

function wantRoom(on, byHand = false) {
  // The screen after an update stays until it is closed (news-screen.js).
  if (on && (!current() || byId("top").hidden || byId("ask").open || newsIsOpen() || watchIsOpen() || roomOn.wanted)) return;
  if (!on) roomOn.touched = performance.now();
  if (roomOn.wanted === on) return;
  note(`across the room: ${on ? (byHand ? "called" : "nobody is here, so it comes") : "it goes"}`);
  Object.assign(roomOn, { wanted: on, byHand, since: performance.now() });
  roomOn.wake();
  roomOn.running ||= (async () => {
    while (roomOn.wanted !== roomIsOpen()) await (roomOn.wanted ? showRoom() : hideRoom());
  })().finally(() => (roomOn.running = null));
}

// Whether it, or the dark before and after it, lies over the page.
const roomIsOver = () => roomIsOpen() || Boolean(roomOn.running);
// Whether it is on show, on its way, or only just gone. The page is not to be changed under anybody then.
const roomIsNear = () => roomIsOver() || performance.now() - roomOn.ended < 5000;

// The dark between the page and the picture, under which the window changes its size. A change of mind cuts it short.
function roomDark(to, time) {
  const veil = byId("room-veil"), from = Number(getComputedStyle(veil).opacity);
  veil.hidden = false;
  for (const one of veil.getAnimations()) one.cancel();
  veil.style.opacity = String(to);
  const going = veil.animate([{ opacity: from }, { opacity: to }], { duration: Math.max(1, time * Math.abs(to - from)), easing: "ease-in-out" });
  return Promise.race([going.finished.catch(() => {}), new Promise((done) => (roomOn.wake = done)), roomPause(time + 400)]);
}

// The dark is over, unless it was cut short and the way goes back.
function roomLit() {
  if (roomOn.wanted === roomIsOpen()) byId("room-veil").hidden = true;
}

async function showRoom() {
  await roomDark(1, roomOn.byHand ? 420 : 1800);
  if (roomOn.wanted) {
    const wordsBox = byId("words"), focus = document.activeElement;
    roomOn.was = {
      focus, wide: innerWidth, high: innerHeight, song: nowFor && nowFor.id, following,
      scrolls: [...byId("page").querySelectorAll("*")].filter((one) => one !== wordsBox && (one.scrollTop || one.scrollLeft)).map((one) => [one, one.scrollTop, one.scrollLeft]),
      words: wordsBox.scrollTop,
      // (the covers that move see to themselves, see moving.js)
      films: [...byId("page").querySelectorAll("video:not(.moving)")].filter((one) => !one.still && !one.paused),
    };
    if (focus && focus !== document.body) focus.blur();
    for (const film of roomOn.was.films) film.pause();
    Object.assign(roomOn, { song: "", scene: "", album: "", stood: performance.now() });
    document.body.classList.add("is-across");
    byId("room").hidden = false;
    byId("room").prepend(flow.canvas);
    tendFilms();
    await roomWhole(true);
    const were = wordsWere;
    nowFor = current();
    drawSide();
    // Words that were on show already are drawn again, for the room there is now.
    if (were) drawNow();
    followMoving();
    tendSmalls();
    await roomFrames();
  }
  await roomDark(0, roomOn.wanted ? 1500 : 300);
  roomLit();
  if (roomIsOpen()) sayHowSmooth(roomOn.was);
}

// The record says how smoothly it goes, once each time it comes: how many pictures a second there are, and the longest
// that one took.
async function sayHowSmooth(was) {
  await roomPause(ROOM_SETTLES);
  const began = performance.now(), here = () => roomIsOpen() && roomOn.was === was && !document.hidden;
  let many = 0, longest = 0, last = began;
  while (here() && last - began < ROOM_COUNTS) {
    const now = await new Promise((done) => requestAnimationFrame(() => done(performance.now())));
    [many, longest, last] = [many + 1, Math.max(longest, now - last), now];
  }
  if (!here()) return;
  const has = [byId("room").classList.contains("has-words") && "words", roomOn.kind === "artist" ? "a video" : moving.picture && `a cover that moves (${moving.picture.videoWidth})`].filter(Boolean);
  note(`across the room: ${Math.round((many * 1000) / (last - began))} pictures a second, the longest took ${Math.round(longest)} ms. ${innerWidth} x ${innerHeight} at ${devicePixelRatio}${has.length ? `, with ${has.join(" and ")}` : ""}.`);
}

async function hideRoom() {
  await roomDark(1, 200);
  const { was } = roomOn;
  roomOn.turn += 1;
  byId("room").hidden = true;
  byId("room-stage").classList.remove("is-lit");
  byId("now").prepend(flow.canvas);
  roomFilmAway();
  drawSide();
  if (nowIsOpen()) drawNow();
  await roomWhole(false);
  // The window is told its size after it was asked to change it.
  for (let waits = 0; waits < 12 && (innerWidth !== was.wide || innerHeight !== was.high); waits += 1) await roomPause(40);
  document.body.classList.remove("is-across");
  for (const [box, top, left] of was.scrolls) {
    box.scrollTop = top;
    box.scrollLeft = left;
  }
  // Words that were being read by hand are left where they were, when they are still the same ones.
  const box = byId("words");
  if (nowFor && nowFor.id === was.song && (!was.following || !box.classList.contains("is-timed"))) {
    if (!was.following) followOn(false);
    box.scrollTop = was.words;
  }
  if (was.focus && was.focus.isConnected) was.focus.focus({ preventScroll: true });
  followMoving();
  tendSmalls();
  for (const film of was.films) if (film.isConnected) film.play().catch(() => {});
  tendFilms();
  roomOn.ended = performance.now();
  await roomDark(0, 420);
  roomLit();
}

async function roomWhole(on) {
  try {
    await tauri.core.invoke("room_whole", { on });
  } catch (why) {
    note(`across the room: the window could not be ${on ? "given the whole screen" : "put back"}. ${why}`);
  }
}

// Asks the rule, with how things stand here.
async function askRoom() {
  if (roomOn.running || byId("top").hidden) return;
  // (rounded down: with half a millisecond more than it was, an answer that comes at once would look like somebody came back)
  const told = {
    music: isGoing(), still: Math.floor(performance.now() - roomOn.touched), shown: roomIsOpen(), by_hand: roomOn.byHand,
    busy: byId("ask").open || newsIsOpen() || pressed, sleeps: Boolean(queue.sleep),
  };
  let does;
  try {
    does = await tauri.core.invoke("room_ask", { told });
  } catch (why) {
    note(`across the room: ${why}`);
    return;
  }
  // Somebody may have come back while it was asked.
  if (does === "come" && performance.now() - roomOn.touched >= told.still) wantRoom(true);
  else if (does === "go") wantRoom(false);
  else if (roomIsOpen() && performance.now() - roomOn.stood > ROOM_STANDS) turnRoom();
}
setInterval(askRoom, ROOM_ASKS);

// ---- Somebody is here

// Whether a touch may still be of the hand that called it.
const roomIsYoung = () => roomOn.byHand && performance.now() - roomOn.since < ROOM_GRACE;

function roomTouched() {
  roomOn.touched = performance.now();
  if (roomOn.wanted && !roomIsYoung()) wantRoom(false);
}

// A web view also tells of the mouse when only the page moved under it. It is where it was on the screen then, and in the
// window too, unless the window has another size.
function roomPoint({ screenX, screenY, clientX, clientY }) {
  const at = [screenX, screenY, clientX, clientY, innerWidth, innerHeight], was = roomOn.at || at;
  const same = was[4] === at[4] && was[5] === at[5];
  const far = Math.max(Math.hypot(at[0] - was[0], at[1] - was[1]), same ? Math.hypot(at[2] - was[2], at[3] - was[3]) : 0);
  if (roomOn.at && roomOn.wanted && !roomIsYoung()) {
    // It counts from where it lay. A desk that is only leant on moves it by a dot or two.
    if (far >= ROOM_NUDGE) roomTouched();
    else if (same) return;
  }
  if (far) roomOn.touched = performance.now();
  roomOn.at = at;
}

// The keys that steer the player, which it hears itself (app.js).
function steersPlayer(event) {
  const { key, shiftKey: shift, altKey: alt } = event, command = event.metaKey || event.ctrlKey;
  if (alt) return false;
  if (command) return !shift && (/^Arrow/.test(key) || key.toLowerCase() === "l");
  return shift ? /^Arrow(Left|Right)$/.test(key) : event.code === "Space";
}

function roomKey(event) {
  // Louder, quieter and the like are keys of the computer's own.
  if (/^(Shift|Meta|Control|Alt|CapsLock|Audio|Media|Brightness)/.test(event.key)) return;
  if (!roomOn.wanted) {
    roomOn.touched = performance.now();
    return;
  }
  if (steersPlayer(event)) return;
  event.stopImmediatePropagation();
  // With Command it is the Mac's own menus', with Alt the window's.
  if (!event.metaKey && !event.altKey) event.preventDefault();
  // The key that called it may still be held down.
  if (!event.repeat) wantRoom(false);
}

window.addEventListener("pointermove", roomPoint, { capture: true, passive: true });
window.addEventListener("keydown", roomKey, true);
for (const happening of ["pointerdown", "wheel", "touchstart"]) window.addEventListener(happening, roomTouched, { capture: true, passive: true });

// ---- The scene

// Takes the scene off. Whoever asks while it is on its way out waits for the same moment.
function roomLeaves() {
  const stage = byId("room-stage");
  if (stage.classList.contains("is-lit")) {
    stage.classList.remove("is-lit");
    roomOn.leaving = roomPause(ROOM_LEAVES);
  }
  return roomOn.leaving;
}

// Called whenever the song or its words change while it is on show (`drawNow`). The words themselves are drawn there.
async function dressRoom(song) {
  if (!song) {
    wantRoom(false);
    return;
  }
  const mine = (roomOn.turn += 1), still = () => mine === roomOn.turn && roomIsOpen();
  const stage = byId("room-stage"), told = wordsOf.get(song.id);
  if (roomOn.song !== song.id) {
    // Nothing of the scene before counts any more, also when its song comes straight back.
    Object.assign(roomOn, { song: song.id, scene: "", stood: performance.now() });
    roomLeaves();
    byId("room-film").classList.remove("is-lit");
  }
  flowIn(song, still);
  // This is called again once the words are here, also when there are none.
  const [found] = await Promise.all([Promise.race([nowLook(song), roomPause(ROOM_WAITS)]), told || roomPause(ROOM_WAITS), roomOn.leaving]);
  if (!still()) return;
  const { artist, look } = found || {};
  if (roomOn.kindOf !== song.id) Object.assign(roomOn, { kindOf: song.id, kind: roomKind(song, look) });
  let film = null;
  if (roomOn.kind === "video") {
    film = await roomSongs(song);
    if (!still()) return;
    if (!film) roomOn.kind = roomKind(song, look, false);
  }
  if (roomOn.kind === "artist") film = look && look.video;
  const sings = Boolean(told) && told.timing === "lines";
  const scene = JSON.stringify([song.id, roomOn.kind, sings]);
  if (scene === roomOn.scene) {
    stage.classList.add("is-lit");
    return;
  }
  await roomLeaves();
  if (!still()) return;
  const [cover, words] = await Promise.all([film ? null : roomCover(song), roomWords(song, artist, look)]);
  if (!still()) return;
  // Without its cover it is no scene to stay with: the next look asks for it again, and that is when the line is back.
  roomOn.scene = film || cover || !song.cover ? scene : "";
  byId("room").classList.toggle("is-film", Boolean(film));
  byId("room").classList.toggle("has-words", sings);
  roomTurned(!roomOn.turned);
  byId("room-text").replaceChildren(...words);
  roomPictures(song, cover, film, artist);
  await roomFrames();
  if (still()) stage.classList.add("is-lit");
}

function roomTurned(turned) {
  roomOn.turned = turned;
  roomOn.stood = performance.now();
  byId("room").classList.toggle("is-turned", turned);
}

// The same scene the other way round, in a song that goes on and on.
async function turnRoom() {
  const stage = byId("room-stage");
  // One that is still being put together goes first.
  if (!stage.classList.contains("is-lit")) return;
  const mine = (roomOn.turn += 1);
  await roomLeaves();
  if (mine !== roomOn.turn || !roomIsOpen()) return;
  roomTurned(!roomOn.turned);
  await roomFrames();
  stage.classList.add("is-lit");
}

// The cover, the artist, or the song's own video. Where there is a cover that moves and an artist, each has its turn. A
// video is nothing for less motion.
function roomKind(song, look, withVideo = true) {
  const shows = roomOn.set ? roomOn.set.shows : "both";
  if (withVideo && shows === "videos" && !isCalm() && hasVideo(song) && !roomOn.films.has(song.id)) return "video";
  if (shows === "covers" || isCalm() || !look || !look.video || roomOn.films.has(look.video.f)) return "cover";
  const moves = Boolean(smalls.albums && smalls.albums.has(song.album_id));
  return shows === "artists" || !moves || roomOn.kind === "cover" ? "artist" : "cover";
}

// The song's cover, as large as the library has it. A slow one has the small one before it.
async function roomCover(song) {
  if (!song.cover) return null;
  const whole = wholeCover(song.cover), first = await Promise.race([whole, roomPause(ROOM_WAITS)]);
  if (first) return first;
  const small = el("img", "cover");
  small.alt = "";
  small.src = `${mediaBase}/cover/${encodeURIComponent(song.cover)}/400`;
  small.whole = whole;
  return small.decode().then(() => small, () => null);
}

// The song's music video, as the look of an artist has theirs. None when it is not to be had. One that could not be asked for is
// asked for again the next time the song comes.
async function roomSongs(song) {
  try {
    const video = await tauri.core.invoke("video_of", { id: song.id });
    if (video) return { f: video.name, song, video };
    roomOn.films.add(song.id);
  } catch (why) {
    note(`across the room: the video of "${song.title}": ${why}`);
  }
  return null;
}

// The title in the artist's font, and their logo or their name.
async function roomWords(song, artist, look) {
  const title = artistName(song.title || "No title", look ? await fontOf(look) : null);
  title.classList.add("room-title");
  title.classList.toggle("is-long", (song.title || "").length > 34);
  const words = [title];
  if (artist && look && look.logo) {
    const mark = el("div", "room-logo");
    await artistLogo(mark, artist.name, look.logo);
    if (mark.firstChild) words.push(mark);
  }
  if (song.artist && (words.length === 1 || song.artist !== artist.name)) words.push(el("p", "room-by", song.artist));
  return words;
}

function roomPictures(song, cover, film, artist) {
  const box = byId("room-cover"), album = film ? "" : song.album_id || "";
  if (roomOn.album !== album && moving.box === box) {
    // The stage is dark: the one of the album before goes at once.
    if (moving.picture) videoAway(moving.picture);
    Object.assign(moving, { box: null, of: "", picture: null });
  }
  for (const old of box.querySelectorAll(".cover")) old.remove();
  if (cover) box.prepend(cover);
  if (cover && cover.whole) cover.whole.then((picture) => picture && cover.isConnected && cover.replaceWith(picture));
  box.hidden = !cover;
  roomOn.album = cover ? album : "";
  followMoving();
  const place = byId("room-film");
  if (!film) {
    roomFilmAway();
    return;
  }
  if (place.dataset.of !== film.f) {
    roomFilmAway(film);
    place.dataset.of = film.f;
    if (film.song) place.dataset.songs = film.song.id;
    const stage = el("div", "room-reel");
    place.append(stage);
    roomFilmComes(stage, film);
  }
  place.classList.add("is-lit");
}

// Waits for a video to play. When it would not, or not in time, the cover has its place for this song. One that is here
// and can't be played is not tried again.
async function roomFilmComes(stage, film) {
  let here = null;
  if (film.song) here = songFilm(stage, film);
  else artistFilm(stage, film, () => stage.isConnected).then((came) => (here = came));
  for (let waited = 0; waited < ROOM_FILM && here !== false; waited += document.hidden ? 0 : 250) {
    await roomPause(250);
    // A window that nobody can see plays nothing, and that is no fault of the video's.
    if (!stage.isConnected || stage.classList.contains("is-lit")) return;
    if (here && !stage.querySelector("video")) {
      roomOn.films.add(film.song ? film.song.id : film.f);
      break;
    }
  }
  if (stage.isConnected) roomCovers();
}

// The cover takes the video's place, for the rest of this song.
function roomCovers() {
  if (!roomIsOpen() || !nowFor) return;
  Object.assign(roomOn, { kindOf: nowFor.id, kind: "cover", scene: "" });
  dressRoom(nowFor);
}

// A music video without its sound: the music is the song's own. Where Atlas has found the one in the other it goes along
// with the song, a little faster or slower when they drift apart, and with a jump when the song has jumped or the video
// has something of its own there. Any other one plays from its beginning, round and round. True: it was put in.
function songFilm(stage, { song, video }) {
  const film = el("video"), follows = Array.isArray(video.at) && video.at.length > 0;
  Object.assign(film, { muted: true, defaultMuted: true, loop: !follows, playsInline: true, disablePictureInPicture: true, disableRemotePlayback: true, preload: "auto" });
  let asks = false, last = null, jumped = -Infinity;
  const keep = async () => {
    if (!film.isConnected) {
      clearInterval(beats);
      return;
    }
    if (document.hidden || !isGoing()) {
      film.pause();
      return;
    }
    if (asks || film.readyState < 1) return;
    if (follows && nowFor && nowFor.id === song.id) {
      asks = true;
      const at = film.currentTime, there = await besideWatch(song, playingAt(), false);
      asks = false;
      if (!film.isConnected || !isGoing()) return;
      // Nobody answered. It goes on as it does, and is asked about again in a moment.
      if (there === undefined) return;
      // The video is over, and the song is not.
      if (there === null) {
        clearInterval(beats);
        roomCovers();
        return;
      }
      const off = there - at, now = performance.now();
      // A part of the song that the video leaves out: it plays on until the two meet again.
      if (there !== last && !film.seeking) {
        if (Math.abs(off) > ROOM_APART && (now - jumped > ROOM_JUMPED || Math.abs(there - last) > 2 * ROOM_APART)) {
          film.currentTime = there;
          film.playbackRate = 1;
          jumped = now;
        } else film.playbackRate = Math.abs(off) < 0.08 ? 1 : 1 + Math.max(-0.08, Math.min(0.08, off / 8));
      }
      last = there;
    }
    letMove(film, "music video across the room");
  };
  const beats = setInterval(keep, ROOM_KEEPS);
  film.addEventListener("loadedmetadata", keep, { once: true });
  film.addEventListener("playing", () => {
    film.classList.add("is-lit");
    stage.classList.add("is-lit");
  }, { once: true });
  film.addEventListener("error", () => {
    if (!film.isConnected) return;
    note(`across the room: the video of "${song.title}" can't be played: ${film.error ? `${film.error.code} ${film.error.message}` : "no reason given"}`);
    film.remove();
    // One that has not begun yet is `roomFilmComes`'s to see to.
    if (film.classList.contains("is-lit")) roomCovers();
  });
  film.src = `${mediaBase}/video/${video.name}`;
  stage.append(film);
  return true;
}

// `next` is the one that takes its place.
function roomFilmAway(next = null) {
  const place = byId("room-film");
  // Nothing more of a music video is fetched once it is gone. Another one takes over by itself.
  if (place.dataset.songs && !(next && next.song)) tauri.core.invoke("video_shown", { on: false, goes: false }).catch((why) => note(`video: ${why}`));
  delete place.dataset.songs;
  place.classList.remove("is-lit");
  delete place.dataset.of;
  for (const film of place.querySelectorAll("video")) videoAway(film);
  place.replaceChildren();
}

// ---- The settings, and the keys that call it

async function setRoom(change) {
  try {
    roomOn.set = await tauri.core.invoke("room_set", { on: roomOn.set.on, minutes: roomOn.set.minutes, shows: roomOn.set.shows, ...change });
  } catch (why) {
    note(`across the room: the setting could not be kept. ${why}`);
  }
  drawSettings();
}

async function openRoomSet() {
  try {
    roomOn.set = await tauri.core.invoke("room");
  } catch (why) {
    note(`across the room: ${why}`);
    return;
  }
  drawSettings();
}

buttonIcon(byId("now-room"), "screen", "Across the room: the whole screen (F)");
byId("now-room").addEventListener("click", () => wantRoom(true, true));
document.addEventListener("DOMContentLoaded", openRoomSet);
// Pages that were loaded again while it was on show find the window as large as the screen.
roomWhole(false);
