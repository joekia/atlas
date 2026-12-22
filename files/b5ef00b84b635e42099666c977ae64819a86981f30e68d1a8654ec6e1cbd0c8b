// Covers that move. One at a time: the one of the song that plays, on Now playing, or the album's own, on its page.
//
// The still cover is there first and stays. Once all of the moving one is here (`moving_cover`, engine/src/moving.rs)
// it comes over the still one, whose picture is the first of the moving one's. On Now playing it goes away again while
// the music is paused. Nothing moves for someone who has asked their system for less motion.
"use strict";

// How long it takes to come and to go, and how long a cover is on show before its moving one is asked for, in ms:
// songs that are skipped through ask for nothing.
const MOVING_IN = 900, MOVING_OUT = 700, MOVING_WAIT = 350;
// The place a cover moves in now, the album it is of, and the picture once it is there.
const moving = { box: null, of: "", picture: null, timer: 0 };

// Where a cover is to move now, and of which album.
function movingPlace() {
  let box = null, of = "";
  if (nowIsOpen()) {
    if (isGoing() && nowFor && nowFor.album_id) [box, of] = [byId("now-album"), nowFor.album_id];
  } else if (byId("settings").hidden && here && here.kind === "album") {
    [box, of] = [byId("view").querySelector(".release-cover"), here.id];
  }
  return box && !isCalm() ? { box, of } : { box: null, of: "" };
}

// Called whenever something else is on show, plays, or stops playing.
function followMoving() {
  // The library, which says what is on show, is read after the player.
  if (document.readyState === "loading") return;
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
  const picture = el("img", "moving");
  picture.alt = "";
  picture.src = `${mediaBase}/moving/${file}`;
  const came = await picture.decode().then(() => true, () => false);
  if (!came) note("moving cover: the web view could not show it");
  if (!came || !mine()) return;
  moving.picture = picture;
  box.append(picture);
  comeIn(picture, MOVING_IN);
}

function stillAgain(picture) {
  if (isCalm() || !picture.isConnected) {
    picture.remove();
    return;
  }
  const going = picture.animate([{ opacity: getComputedStyle(picture).opacity }, { opacity: 0 }], { duration: MOVING_OUT, easing: "ease-in-out", fill: "forwards" });
  going.finished.catch(() => {}).then(() => picture.remove());
}
