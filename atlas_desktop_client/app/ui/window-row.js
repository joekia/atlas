// The top of the window. It has no bar of its own, so the row moves the window like a title bar does. On the Mac the red,
// yellow and green button stand in it, before the back key, and go out of sight with it. Where they stand, and what a double
// click does, is the Rust side's (app/src/row.rs). Windows has no buttons to lend: there the page draws three keys of its own
// at the right end of the row, where Windows has them, and they come and go with the row in the same way.

"use strict";

// Where the row is not on show, the window is moved by a strip at its top, as high as the bar was.
const TITLE_STRIP = 28;
// What is pressed for what it does, and not to move the window.
const ROW_PRESSED = "button, a, input, select, textarea, label, summary, [role=button], [role=slider], [contenteditable], .menu";

// Whether the Mac's buttons stand in the row. They do not in full screen, where the Mac hides them.
let rowHasButtons = false;
// How the window stands, where the page draws the keys: large, the whole screen, in front. Null on the Mac.
let windowStands = null;
// What the Rust side was told last: whether they are out of sight.
let buttonsAway = false;
// The pointer is where the row would be.
let rowPointed = false;
// Where the second press of a double click went down.
let rowTwice = null;

function drawRow(buttons) {
  rowHasButtons = buttons;
  document.documentElement.classList.toggle("has-buttons", buttons);
}

// They go with the row on Now playing, with everything else on the map alone, and with the keys of a music video. On the
// map alone the pointer brings them back, as it does on Now playing.
function rowIsAway() {
  const page = byId("page").classList;
  if (!byId("watch").hidden) return byId("watch").classList.contains("is-resting");
  if (!byId("news").hidden) return false;
  return page.contains("is-top-away") || (page.contains("map-only") && !rowPointed && !keyPointed);
}

async function tellRow() {
  const away = rowIsAway();
  if (away === buttonsAway) return;
  buttonsAway = away;
  if (windowStands) {
    byId("window-keys").classList.toggle("is-away", away);
    placeSnaps();
    return;
  }
  await tauri.core.invoke("window_row", { away }).catch((why) => note(`window: the buttons could not be told. ${why}`));
}

// The keys on Windows, drawn as Windows has them and as thin as everything here.
const WINDOW_SIGNS = {
  shrink: "M2.5 7.5h9",
  enlarge: "M2.5 2.5h9v9h-9z",
  restore: "M2.5 4.5h7v7h-7zM4.5 4.5v-2h7v7h-2",
  close: "M2.5 2.5l9 9M11.5 2.5l-9 9",
};

function drawKeys(stands) {
  const first = !windowStands;
  windowStands = stands;
  const keys = byId("window-keys"), small = stands.large || stands.whole;
  document.documentElement.classList.toggle("has-keys", true);
  keys.hidden = false;
  keys.classList.toggle("is-behind", !stands.front);
  for (const [name, sign, words] of [["shrink", "shrink", "Minimize"], ["enlarge", small ? "restore" : "enlarge", small ? "Restore" : "Maximize"], ["close", "close", "Close"]]) {
    const key = byId(`window-${name}`);
    if (key.dataset.sign === sign) continue;
    key.dataset.sign = sign;
    key.innerHTML = `<svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true"><path d="${WINDOW_SIGNS[sign]}" fill="none" stroke="currentColor"/></svg>`;
    key.setAttribute("aria-label", words);
  }
  if (first) placeSnaps();
}

// Windows offers its places on the screen when the pointer rests on the key that enlarges. For that the Rust side has to know
// where it is, and takes over what the pointer does there.
let snapsAt = null;
function placeSnaps() {
  if (!windowStands) return;
  const { left, top, width, height } = byId("window-enlarge").getBoundingClientRect();
  // In dots: on a screen with more of them the key is somewhere else in the window, though it stands where it stood here.
  const at = buttonsAway || !byId("room").hidden ? null : [left, top, width, height].map((one) => one * devicePixelRatio);
  if (String(at) === String(snapsAt)) return;
  snapsAt = at;
  tauri.core.invoke("window_snaps", { at }).catch((why) => note(`window: Windows does not know the key that enlarges. ${why}`));
}

const isTitle = (event) => (rowHasButtons || (windowStands && !windowStands.whole)) && event.target instanceof Element && !event.target.closest(ROW_PRESSED) &&
  event.clientY < (byId("watch").hidden && byId("top").offsetHeight || TITLE_STRIP);

function pressRow(event) {
  rowTwice = null;
  if (event.button !== 0 || event.detail > 2 || !isTitle(event)) return;
  // No text is marked, and what was typed in is left, as with a press beside it.
  event.preventDefault();
  if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
  // On Windows the window has the mouse from here on, and the page does not hear of the end of the press: it is over for it (updates.js).
  if (windowStands) pressed = false;
  if (event.detail === 2 && windowStands) tauri.core.invoke("window_twice").catch(() => {});
  // On the Mac it counts once the button is let go in the same place: the hand may be about to move the window.
  else if (event.detail === 2) rowTwice = [event.clientX, event.clientY];
  else tauri.core.invoke("window_drag").catch(() => {});
}

function rowLetGo(event) {
  const twice = rowTwice;
  rowTwice = null;
  if (twice && event.detail === 2 && event.clientX === twice[0] && event.clientY === twice[1]) tauri.core.invoke("window_twice").catch(() => {});
}

if (tauri) {
  window.addEventListener("mousedown", pressRow, true);
  window.addEventListener("mouseup", rowLetGo, true);
  // The map would be moved with the window.
  window.addEventListener("pointerdown", (event) => {
    if (event.button === 0 && isTitle(event) && event.target.closest("atlas-orbits")) event.stopPropagation();
  }, true);
  window.addEventListener("pointermove", (event) => {
    const pointed = event.clientY < 64;
    if (pointed === rowPointed) return;
    rowPointed = pointed;
    tellRow();
  });
  document.documentElement.addEventListener("pointerleave", () => {
    rowPointed = false;
    // It may only have gone onto the key that enlarges, and the word of that comes a moment later.
    if (windowStands) setTimeout(tellRow, 150);
    else tellRow();
  });
  const watched = new MutationObserver(tellRow);
  for (const id of ["page", "watch", "news"]) watched.observe(byId(id), { attributes: true, attributeFilter: ["class", "hidden"] });
  // The Mac's own full screen takes the buttons away, and gives them back.
  tauri.event.listen("window-row", ({ payload }) => drawRow(payload === true));
  tauri.core.invoke("window_row", { away: false }).then(drawRow, () => {});

  // Windows' keys. The page asks once, and is told when the window stands differently.
  const pressKey = (name) => tauri.core.invoke("window_key", { name }).catch(() => {});
  for (const name of ["shrink", "enlarge", "close"]) byId(`window-${name}`).addEventListener("click", () => pressKey(name));
  tauri.event.listen("window-keys", ({ payload }) => {
    drawKeys(payload);
    // Restore was pressed while a video had the whole screen: the video is to know that it has it no more.
    if (!payload.whole && watch.on && watch.whole && !watch.turning) {
      watch.turning = true;
      watchWindow(false).finally(() => (watch.turning = false));
    }
  });
  tauri.event.listen("window-pointed", ({ payload }) => {
    keyPointed = payload === true;
    byId("window-enlarge").classList.toggle("is-pointed", keyPointed);
    tellRow();
    topRests();
  });
  tauri.core.invoke("window_keys").then((stands) => {
    if (!stands) return;
    drawKeys(stands);
    window.addEventListener("resize", placeSnaps);
    new MutationObserver(placeSnaps).observe(byId("room"), { attributes: true, attributeFilter: ["hidden"] });
    // A box that asks something keeps every press to itself, and one beside it puts it away. The keys are the window's, not
    // the page's: they do what they do on any window, and the box stays. A press counts where it began: a hand that marks text
    // in the box may let go over a key.
    let began = null;
    const under = (event) => byId("ask").open && ["shrink", "enlarge", "close"].find((name) => {
      const { left, right, top, bottom } = byId(`window-${name}`).getBoundingClientRect();
      return event.clientX >= left && event.clientX < right && event.clientY >= top && event.clientY < bottom;
    });
    for (const kind of ["pointerdown", "mousedown", "click"]) window.addEventListener(kind, (event) => {
      const name = event.button === 0 && under(event);
      if (kind === "pointerdown") began = name;
      if (!name) return;
      event.preventDefault();
      event.stopImmediatePropagation();
      if (kind === "click" && name === began) pressKey(name);
    }, true);
    // As on every window of Windows', the keyboard stays where it was when one of them is pressed.
    byId("window-keys").addEventListener("mousedown", (event) => event.preventDefault());
    // Every Windows program that can have the whole screen has it on this key. On the Mac the green button does it. What's
    // new keeps other keys to itself, a video has the whole screen its own way (watch.js), and any key ends Across the room.
    window.addEventListener("keydown", (event) => {
      if (event.key !== "F11" || event.repeat || !byId("room").hidden) return;
      event.preventDefault();
      tauri.core.invoke("window_key", { name: "whole" }).catch(() => {});
    }, true);
  }, () => {});
}
