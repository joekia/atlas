// Covers that move. One at a time: the one of the song that plays, on Now playing, or the album's own, on its page.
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
  if (nowIsOpen()) {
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
  const picture = el("video", "moving");
  Object.assign(picture, { muted: true, defaultMuted: true, loop: true, playsInline: true, disablePictureInPicture: true, disableRemotePlayback: true, preload: "auto" });
  picture.setAttribute("aria-hidden", "true");
  const came = await new Promise((done) => {
    picture.addEventListener("loadeddata", () => done(true), { once: true });
    picture.addEventListener("error", () => done(false), { once: true });
    picture.src = `${mediaBase}/moving/${file}`;
    picture.load();
  });
  if (!came) note(`moving cover: it can't be played: ${picture.error ? `${picture.error.code} ${picture.error.message}` : "no reason given"}`);
  if (!came || !mine()) {
    videoAway(picture);
    return;
  }
  moving.picture = picture;
  box.append(picture);
  moveOrHold();
  comeIn(picture, MOVING_IN);
}

// The one on Now playing goes with the music. None goes while the window can't be seen.
function moveOrHold() {
  const { picture, box } = moving;
  if (!picture) return;
  if (!document.hidden && (box !== byId("now-album") || isGoing())) picture.play().catch(() => {});
  else picture.pause();
}

document.addEventListener("visibilitychange", moveOrHold);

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
