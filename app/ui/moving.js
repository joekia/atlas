// Covers that move, wherever one is on show. The large ones first: one at a time, of the song that plays, on Now
// playing, or the album's own, on its page. All the others are at the end of this file.
//
// The still cover is there first and stays. Once all of the video is here (`moving_cover`, engine/src/moving.rs) it
// comes over the still one, whose picture is the video's first. On Now playing it stops where it is when the music
// does, and goes on from there. Nothing moves for someone who has asked their system for less motion.
// How long it takes to come and to go, and how long a cover is on show before its moving one is asked for, in ms:
// songs that are skipped through ask for nothing.
const MOVING_IN = 900, MOVING_OUT = 700, MOVING_WAIT = 350;
// The place a cover moves in now, the album it is of, and the video once it is there.
const moving = { box: null, of: "", picture: null, timer: 0 };

// Where a cover is to move now, and of which album.
function movingPlace() {
  let box = null, of = "";
  if (roomIsOpen()) {
    if (roomOn.album) [box, of] = [byId("room-cover"), roomOn.album];
  } else if (nowIsOpen()) {
    const album = nowFor && nowFor.album_id, at = byId("now-album");
    // One that has begun stays while the music is paused. None begins then.
    if (album && (isGoing() || (moving.box === at && moving.of === album))) [box, of] = [at, album];
  } else if (byId("settings").hidden && here && here.kind === "album") {
    [box, of] = [byId("view").querySelector(".release-cover"), here.id];
  }
  return box && !isCalm() ? { box, of } : { box: null, of: "" };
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
  if (moving.picture) stillAgain(moving.picture);
  Object.assign(moving, { box, of, picture: null });
  if (!box) return;
  const mine = () => moving.box === box && moving.of === of;
  let file;
  try {
    file = await tauri.core.invoke("moving_cover", { id: of });
  } catch (why) {
    note(`moving cover: ${why}`);
  }
  if (!file || !mine()) return;
  const picture = await aMovingCover(file, "moving");
  if (!picture) return;
  if (!mine()) {
    videoAway(picture);
    return;
  }
  moving.picture = picture;
  box.append(picture);
  moveOrHold();
  comeIn(picture, MOVING_IN);
}

// The video in this file, once its first picture is there, or null when it can't be played.
async function aMovingCover(file, looks) {
  const picture = el("video", looks);
  Object.assign(picture, { muted: true, defaultMuted: true, loop: true, playsInline: true, disablePictureInPicture: true, disableRemotePlayback: true, preload: "auto" });
  picture.setAttribute("aria-hidden", "true");
  const came = await new Promise((done) => {
    picture.addEventListener("loadeddata", () => done(true), { once: true });
    picture.addEventListener("error", () => done(false), { once: true });
    picture.src = `${mediaBase}/moving/${file}`;
    picture.load();
  });
  if (came) return picture;
  note(`moving cover: it can't be played: ${picture.error ? `${picture.error.code} ${picture.error.message}` : "no reason given"}`);
  videoAway(picture);
  return null;
}

// The one of the song that plays goes with the music. None goes while the window can't be seen.
function moveOrHold() {
  const { picture, box } = moving;
  if (!picture) return;
  if (!document.hidden && !watchIsOpen() && (isGoing() || ![byId("now-album"), byId("room-cover")].includes(box))) picture.play().catch(() => {});
  else picture.pause();
}

document.addEventListener("visibilitychange", () => {
  moveOrHold();
  tendSmalls();
});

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
// none while it is on its way or when there is none.
const smalls = { albums: null, asking: false, seen: new Set(), on: new Map(), timer: 0 };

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
  try {
    smalls.albums = new Set(await tauri.core.invoke("moving_albums"));
    // An album that came in since is found within the hour.
    setTimeout(whoMoves, 3600e3);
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
    else if (one.video && one.video.paused) one.video.play().catch(() => {});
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
    note(`moving cover: ${why}`);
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
  if (!smallsRest()) video.play().catch(() => {});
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
