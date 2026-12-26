// The top of the window. On the Mac it has no bar of its own: the red, yellow and green button stand in the top row, before
// the back key. The row moves the window like a title bar does, and the buttons go out of sight with it. Where they stand,
// and what a double click does, is the Rust side's (app/src/row.rs). Windows keeps its title bar, and none of this counts.

"use strict";

// Where the row is not on show, the window is moved by a strip at its top, as high as the bar was.
const TITLE_STRIP = 28;
// What is pressed for what it does, and not to move the window.
const ROW_PRESSED = "button, a, input, select, textarea, label, summary, [role=button], [role=slider], [contenteditable], .menu";

// Whether the buttons stand in the row. They do not on Windows, and in full screen, where the Mac hides them.
let rowHasButtons = false;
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
  return page.contains("is-top-away") || (page.contains("map-only") && !rowPointed);
}

async function tellRow() {
  const away = rowIsAway();
  if (away === buttonsAway) return;
  buttonsAway = away;
  await tauri.core.invoke("window_row", { away }).catch((why) => note(`window: the buttons could not be told. ${why}`));
}

const isTitle = (event) => rowHasButtons && event.target instanceof Element && !event.target.closest(ROW_PRESSED) &&
  event.clientY < (byId("watch").hidden && byId("top").offsetHeight || TITLE_STRIP);

function pressRow(event) {
  rowTwice = null;
  if (event.button !== 0 || event.detail > 2 || !isTitle(event)) return;
  // No text is marked, and what was typed in is left, as with a press beside it.
  event.preventDefault();
  if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
  // It counts once the button is let go in the same place: the hand may be about to move the window.
  if (event.detail === 2) rowTwice = [event.clientX, event.clientY];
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
    tellRow();
  });
  const watched = new MutationObserver(tellRow);
  for (const id of ["page", "watch", "news"]) watched.observe(byId(id), { attributes: true, attributeFilter: ["class", "hidden"] });
  // The Mac's own full screen takes the buttons away, and gives them back.
  tauri.event.listen("window-row", ({ payload }) => drawRow(payload === true));
  tauri.core.invoke("window_row", { away: false }).then(drawRow, () => {});
}
