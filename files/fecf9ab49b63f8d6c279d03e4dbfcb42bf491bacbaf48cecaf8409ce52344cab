// Covers that move, wherever one is on show. The large ones first: one at a time, of the song that plays, on Now
// playing, or the album's own, on its page. All the others are at the end of this file.
//
// The still cover is there first and stays. The video (`moving_cover`, engine/src/moving.rs) comes over the still one,
// whose picture is the video's first. It is tens of MB, and only shown once all of it is here. When that takes more than
// a moment the small video of the same cover moves in its place, and the large one takes over where that one has come to.
// On Now playing it stops where it is when the music does, and goes on from there. Nothing moves for someone who has
// asked their system for less motion.
// How long it takes to come and to go, how long a cover is on show before its moving one is asked for (songs that are
// skipped through ask for nothing), and how long the large one has before the small one is asked for, in ms.
const MOVING_IN = 900, MOVING_OUT = 700, MOVING_WAIT = 350, MOVING_SOON = 250;
// A large one with no picture has the small one asked for after so many ms. After so many more it is given up. One that
// plays and still stands at the same picture is looked at so many times, half a second apart.
const MOVING_NONE = 3000, MOVING_GIVE_UP = 20e3, MOVING_STANDS = 8;
// How far ahead of the small one the large one is made ready, in seconds, and how long that may take at most, in ms.
const MEET_AHEAD = 0.6, MEET_MOST = 3000;
// After so many seconds the record says how far a large one is.
const MOVING_SLOW = [5, 20, 60];
// The place a cover moves in now, the album it is of, the video once it is there, and the small one that it takes over
// from. `turn` counts the covers, and `comes` says that the large one of this turn is on its way. One that could not be
// fetched is asked for `again` after so many ms.
const moving = { box: null, of: "", picture: null, under: null, turn: 0, comes: false, timer: 0, again: 20e3 };
// The files that were fetched anew since the app was opened. The query keeps the page from what it has of the old copy.
const movedAnew = new Set();
const movingPause = (time) => new Promise((done) => setTimeout(done, time));

// Where a cover is to move now, and of which album.
function movingPlace() {
  let box = null, of = "";
  if (roomIsOpen()) {
    if (roomOn.album) [box, of] = [byId("room-cover"), roomOn.album];
  } else if (nowIsOpen()) {
    const album = nowFor && nowFor.album_id, at = byId("now-album");
    // One that has begun stays while the music is paused. None begins then.
    if (album && (isGoing() || (moving.box === at && moving.of === album))) [box, of] = [at, album];
  } else if (byId("settings").hidden && pageSeen()?.kind === "album") {
    [box, of] = [byId("view").querySelector(".release-cover"), pageSeen().id];
  }
  if (!box) return { box, of };
  if (!isCalm()) return { box, of };
  noteOnce("moving covers: they stand still, because this computer asks for less motion.");
  return { box: null, of: "" };
}

// Called whenever something else is on show, plays, or stops playing.
function followMoving() {
  // The library, which says what is on show, is read after the player.
  if (document.readyState === "loading") return;
  moveOrHold();
  moving.timer ||= setTimeout(turnMoving, MOVING_WAIT);
}

async function turnMoving() {
  moving.timer = 0;
  const { box, of } = movingPlace();
  if (box === moving.box && of === moving.of) return;
  if (box && of === moving.of && (moving.picture || moving.comes)) {
    // The same cover has another place now. The video goes there as it is: read anew, all tens of MB of it, it is late.
    moving.box = box;
    for (const one of [moving.under, moving.picture]) if (one) box.append(one);
    moveOrHold();
    return;
  }
  if (moving.under) videoAway(moving.under);
  if (moving.picture) stillAgain(moving.picture);
  const turn = moving.turn + 1, mine = () => moving.turn === turn;
  Object.assign(moving, { box, of, picture: null, under: null, turn, comes: Boolean(box) });
  if (!box) return;
  // The file, null when there is none, or nothing when it could not be fetched.
  const ask = (which, what = { id: of }) => tauri.core.invoke(which, what).catch((why) => void noteOnce(`moving cover: ${why}`));
  let small = false;
  const askSmall = () => {
    if (small || !mine() || moving.picture) return;
    small = true;
    ask("moving_small").then((file) => file && mine() && putMoving(file, false, mine));
  };
  const large = ask("moving_cover"), soon = await Promise.race([large, movingPause(MOVING_SOON).then(() => "late")]);
  if ((soon === "late" || soon === undefined) && mine()) {
    if (soon) sayHowFar(large, mine);
    askSmall();
  }
  let file = await large;
  // What came of it so far is kept, so asking again goes on from there.
  while (file === undefined && mine()) {
    await movingPause(moving.again);
    if (mine()) file = await ask("moving_cover");
  }
  // One that can't be played was damaged on this computer: the small one moves instead, and the large one is fetched
  // anew, once.
  for (let tries = 0; file && mine() && tries < 2; tries += 1) {
    const none = setTimeout(askSmall, MOVING_NONE), moves = await putMoving(movedAnew.has(file) ? `${file}?anew` : file, true, mine);
    clearTimeout(none);
    if (moves) {
      const picture = moving.picture;
      if (!mine() || !picture) return;
      moving.comes = false;
      // It may still break off further on.
      await new Promise((done) => picture.addEventListener("error", done, { once: true }));
      if (!mine()) return;
      note(`moving cover: ${file} broke off at ${picture.currentTime.toFixed(1)} s: ${picture.error?.message || "no reason given"}`);
      Object.assign(moving, { picture: null, comes: true });
      videoAway(picture);
    }
    small &&= Boolean(moving.picture);
    askSmall();
    if (tries) break;
    note(`moving cover: ${file} is fetched anew.`);
    movedAnew.add(file);
    file = await ask("moving_anew", { file });
  }
  if (mine()) moving.comes = false;
}

// Puts a video over the still cover. False when it can't be played, or plays and stands still.
async function putMoving(file, isLarge, mine) {
  const picture = await aMovingCover(file, "moving");
  if (!picture) return false;
  if (isLarge && mine() && moving.picture) await meetMoving(picture, moving.picture);
  if (!mine() || (moving.picture && !isLarge)) {
    videoAway(picture);
    return true;
  }
  const under = moving.picture, from = picture.currentTime;
  Object.assign(moving, { picture, under });
  moving.box.append(picture);
  moveOrHold();
  comeIn(picture, MOVING_IN);
  if (!isLarge) return true;
  await movingPause(MOVING_IN);
  const stands = () => moving.picture === picture && (picture.error || (!picture.paused && !document.hidden && picture.currentTime === from));
  for (let waits = 0; waits < MOVING_STANDS && stands() && !picture.error; waits += 1) await movingPause(500);
  if (stands()) {
    // The small one goes on instead.
    noteOnce(`moving cover: ${file} is here and stands still at ${from.toFixed(1)} s (${stateOf(picture)}). The small one goes on.`);
    Object.assign(moving, { picture: under, under: null });
    videoAway(picture);
    return false;
  }
  if (under) videoAway(under);
  if (moving.under === under) moving.under = null;
  return true;
}

// Has a video ready at the picture that another one of the same cover will be at in a moment, and waits for that one.
async function meetMoving(picture, other) {
  if (!(picture.duration > 1)) return;
  const at = (other.currentTime + (other.paused ? 0 : MEET_AHEAD)) % picture.duration;
  const there = new Promise((done) => picture.addEventListener("seeked", done, { once: true }));
  picture.currentTime = at;
  await Promise.race([there, movingPause(MEET_MOST)]);
  // (the end is followed by the beginning)
  const left = () => (at - other.currentTime + picture.duration) % picture.duration;
  while (!other.paused && left() > 0.02 && left() <= MEET_AHEAD) await movingPause(Math.min(40, left() * 1000));
}

// The record says how far a large one is that takes long, and when it came.
async function sayHowFar(large, mine) {
  const began = performance.now(), mb = (bytes) => Math.round(bytes / 1e6);
  let come = false, slow = false;
  large.then((file) => {
    come = true;
    if (file && slow) note(`moving cover: all of it is here after ${Math.round((performance.now() - began) / 1000)} s.`);
  });
  for (const after of MOVING_SLOW) {
    await movingPause(began + after * 1000 - performance.now());
    if (come || !mine()) return;
    const far = await tauri.core.invoke("moving_far").catch(() => null);
    if (come) return;
    slow = true;
    note(`moving cover: after ${after} s ${far ? `${mb(far[0])} of ${mb(far[1])} MB are here` : "nothing of it is here"}.`);
  }
}

// The video in this file, once its first picture is there, or null when it can't be played.
async function aMovingCover(file, looks) {
  const picture = el("video", looks);
  Object.assign(picture, { muted: true, defaultMuted: true, loop: true, playsInline: true, disablePictureInPicture: true, disableRemotePlayback: true, preload: "auto" });
  picture.setAttribute("aria-hidden", "true");
  let gone = 0, long = 0;
  const came = await new Promise((done) => {
    // Only while the window can be seen: a system may let a video wait behind others.
    long = setInterval(() => {
      if (document.hidden) return;
      gone += 1000;
      if (gone === 8000) noteOnce(`moving cover: there is no picture of ${file} after 8 s (${stateOf(picture)}).`);
      if (gone >= MOVING_GIVE_UP) done(false);
    }, 1000);
    picture.addEventListener("loadeddata", () => done(true), { once: true });
    picture.addEventListener("error", () => done(false), { once: true });
    picture.src = `${mediaBase}/moving/${file}`;
    picture.load();
  });
  clearInterval(long);
  if (came) return picture;
  note(`moving cover: it can't be played: ${picture.error ? `${picture.error.code} ${picture.error.message}` : "no reason given"}`);
  videoAway(picture);
  return null;
}

// The one of the song that plays goes with the music. None goes while the window can't be seen.
function moveOrHold() {
  const { picture, box } = moving;
  if (!picture) return;
  const goes = !document.hidden && !watchIsOpen() && (isGoing() || ![byId("now-album"), byId("room-cover")].includes(box));
  for (const one of [picture, moving.under]) if (one) goes ? letMove(one, "moving cover") : one.pause();
}

document.addEventListener("visibilitychange", () => {
  moveOrHold();
  tendSmalls();
});

// ---- A video that the system refuses
//
// The system can refuse to play one, also without sound: a Mac in Low Power Mode does. The record says so, with the
// reason, once for each. All that stand still are asked again after a while, and with the next press or key: what comes
// of one of those is always let through.
const REFUSED_WAIT = 2000, REFUSED_MOST = 60e3;
const refused = { timer: 0, wait: REFUSED_WAIT }, notedOnce = new Set();

function noteOnce(text) {
  if (!notedOnce.has(text)) note(text);
  notedOnce.add(text);
}

const stateOf = (video) => `state ${video.readyState}, line ${video.networkState}`;

function letMove(video, what) {
  if (!video.paused) return;
  const at = video.currentTime;
  video.play().then(() => {
    refused.wait = REFUSED_WAIT;
    setTimeout(() => {
      if (video.isConnected && !video.paused && !document.hidden && video.currentTime === at) noteOnce(`${what}: it plays, but stands still at ${at.toFixed(1)} s (${stateOf(video)}).`);
    }, 4000);
  }, (why) => {
    // It was stopped or put away before it began.
    if (why.name === "AbortError") return;
    noteOnce(`${what}: the system refused to play it. ${why.name}: ${why.message}`);
    if (refused.timer) return;
    refused.timer = setTimeout(moveAgain, refused.wait);
    refused.wait = Math.min(REFUSED_MOST, refused.wait * 3);
  });
}

function moveAgain() {
  clearTimeout(refused.timer);
  refused.timer = 0;
  moveOrHold();
  tendSmalls();
  tendFilms();
}

for (const kind of ["pointerdown", "keydown"]) document.addEventListener(kind, () => refused.timer && moveAgain(), true);

// A video that is only taken off the page keeps its place on the graphics chip for a while.
function videoAway(picture) {
  picture.remove();
  picture.removeAttribute("src");
  picture.load();
}

function stillAgain(picture) {
  if (isCalm() || !picture.isConnected) {
    videoAway(picture);
    return;
  }
  const going = picture.animate([{ opacity: getComputedStyle(picture).opacity }, { opacity: 0 }], { duration: MOVING_OUT, easing: "ease-in-out", fill: "forwards" });
  going.finished.catch(() => {}).then(() => videoAway(picture));
}

// ---- All the others
//
// Every other cover moves too while it can be seen: in the grids, the queue, the player bar. Those get the small video of
// it (`moving_small`), which takes the still one's place on the page once it is here, and gives it back when the cover is
// out of sight. So no more of them play than are on show.
const SMALLS_MOST = 32, SMALLS_WAIT = 160;
// Which albums have one, or null until that is known. The covers in sight. Those that move, each with its video, or with
// none while it is on its way or when there is none. `later` is when it is asked again which albums have one.
const smalls = { albums: null, asking: false, later: 0, seen: new Set(), on: new Map(), timer: 0 };

const smallsEye = new IntersectionObserver((all) => {
  for (const { target, isIntersecting } of all) smalls.seen[isIntersecting ? "add" : "delete"](target.still || target);
  tendSoon();
}, { threshold: 0.15 });

// Says which album a cover on the page is of. Said again for a cover that shows another one now.
function coverMoves(picture, album) {
  if (picture.dataset.of === album) return;
  picture.dataset.of = album || "";
  if (smalls.on.has(picture)) stillSmall(picture);
  if (album) smallsEye.observe(picture);
  else smallsEye.unobserve(picture);
  tendSoon();
}

function tendSoon() {
  smalls.timer ||= setTimeout(tendSmalls, SMALLS_WAIT);
}

async function whoMoves() {
  if (smalls.asking) return;
  smalls.asking = true;
  clearTimeout(smalls.later);
  try {
    smalls.albums = new Set(await tauri.core.invoke("moving_albums"));
    // An album that came in since is found within the hour.
    smalls.later = setTimeout(whoMoves, 3600e3);
  } catch (why) {
    note(`moving covers: ${why}`);
    setTimeout(() => {
      smalls.asking = false;
      whoMoves();
    }, 60e3);
    return;
  }
  smalls.asking = false;
  tendSoon();
}

// An album has another cover now (album.js): what moves of the old one is let go, and it is asked again which covers move.
function movesAnew(album) {
  for (const picture of [...smalls.on.keys()]) if (picture.dataset.of === album) stillSmall(picture);
  if (moving.of === album) moving.of = "";
  followMoving();
  if (smalls.albums) whoMoves();
}

// Nobody sees them: the window is hidden, or the picture for the whole screen or a music video is over them.
const smallsRest = () => document.hidden || roomIsOpen() || watchIsOpen();

function tendSmalls() {
  clearTimeout(smalls.timer);
  smalls.timer = 0;
  if (!smalls.albums) {
    if (smalls.seen.size) whoMoves();
    return;
  }
  for (const [picture, one] of [...smalls.on]) {
    if (!smalls.seen.has(picture) || isCalm()) stillSmall(picture);
    // A row that was moved on the page may have stopped its video.
    else if (one.video && smallsRest()) one.video.pause();
    else if (one.video) letMove(one.video, "small moving cover");
  }
  if (isCalm() || smallsRest()) return;
  for (const picture of smalls.seen) {
    if (smalls.on.size >= SMALLS_MOST) break;
    if (!smalls.on.has(picture) && smalls.albums.has(picture.dataset.of)) moveSmall(picture);
  }
}

async function moveSmall(picture) {
  const one = { video: null };
  smalls.on.set(picture, one);
  const mine = () => smalls.on.get(picture) === one && picture.isConnected;
  let file;
  try {
    file = await tauri.core.invoke("moving_small", { id: picture.dataset.of });
  } catch (why) {
    noteOnce(`moving cover: ${why}`);
    // It is let go of a little later, and asked for again when it can still be seen.
    await movingPause(moving.again);
    if (!mine()) return;
    smalls.on.delete(picture);
    tendSoon();
    return;
  }
  const video = file && mine() && (await aMovingCover(file, picture.className));
  if (!video) return;
  if (!mine()) {
    videoAway(video);
    return;
  }
  one.video = video;
  video.still = picture;
  video.classList.remove("is-missing");
  // Until the first picture of it is drawn, the still one shows through.
  video.style.background = `center / cover url("${picture.src}")`;
  smallsEye.unobserve(picture);
  picture.after(video);
  picture.classList.add("is-moving");
  smallsEye.observe(video);
  if (!smallsRest()) letMove(video, "small moving cover");
}

function stillSmall(picture) {
  const { video } = smalls.on.get(picture);
  smalls.on.delete(picture);
  if (!video) return;
  picture.classList.remove("is-moving");
  smallsEye.unobserve(video);
  videoAway(video);
  if (picture.dataset.of) smallsEye.observe(picture);
}
