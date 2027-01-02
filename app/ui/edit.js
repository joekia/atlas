// The pencil: a small menu of what can be changed about a playlist or a folder. It opens at the key that was pressed,
// or on the cover, and goes with the next press anywhere else.
//
// Read after app.js and before library.js, whose functions it uses once something is pressed.
"use strict";

const editMenu = document.createElement("div");
editMenu.className = "edit-menu";
editMenu.hidden = true;
editMenu.setAttribute("role", "menu");
byId("page").append(editMenu);
// What was pressed to open it: it stands there, and the keyboard goes back to it.
let editFrom = null;

// `rows` are [sign, words, what it does]. `name` is what is being changed. With `at` it opens there, where the other button of
// the mouse was pressed, and not at the key.
function openEdit(from, name, rows, at) {
  const again = !at && editFrom === from && !editMenu.hidden;
  closeEdit();
  if (again) return;
  editFrom = from;
  editMenu.setAttribute("aria-label", `Edit ${name}`);
  editMenu.replaceChildren(...rows.map(([sign, words, act]) => {
    const row = press("edit-row", () => {
      closeEdit();
      act();
    });
    row.setAttribute("role", "menuitem");
    row.innerHTML = `<svg width="16" height="16" viewBox="0 0 14 14" aria-hidden="true">${SIGNS[sign]}</svg>`;
    row.append(el("span", "", words));
    return row;
  }));
  editMenu.hidden = false;
  from.setAttribute("aria-expanded", "true");
  // Under the key, or over it where there is no room under it. On a cover, in its middle. Never on the player bar, which would hide it.
  const box = from.getBoundingClientRect(), { offsetWidth: wide, offsetHeight: high } = editMenu, foot = byId("bar").getBoundingClientRect().top - 8;
  const large = box.height > 90;
  let left = large ? box.left + (box.width - wide) / 2 : box.left, top = large ? box.top + (box.height - high) / 2 : box.bottom + 6;
  if (at) [left, top] = [at.x, at.y];
  if (top + high > foot) top = at ? (at.y <= foot && at.y - high > 8 ? at.y - high : foot - high) : large ? foot - high : box.top - high - 6;
  left = Math.max(8, Math.min(left, innerWidth - wide - 8));
  Object.assign(editMenu.style, { left: `${left}px`, top: `${Math.max(8, top)}px` });
  editMenu.firstElementChild.focus({ preventScroll: true });
}

function closeEdit(back) {
  if (editMenu.hidden) return;
  editMenu.hidden = true;
  const from = editFrom;
  editFrom = null;
  if (!from) return;
  from.setAttribute("aria-expanded", "false");
  if (back && from.isConnected) from.focus({ preventScroll: true });
}

document.addEventListener("pointerdown", (event) => {
  if (!editMenu.contains(event.target) && !(editFrom && editFrom.contains(event.target))) closeEdit();
}, true);
// It goes when what it hangs on is scrolled away from under it. The lyrics beside it go on by themselves, and it stays.
document.addEventListener("scroll", (event) => (!editFrom?.isConnected || event.target.contains(editFrom)) && closeEdit(), true);
window.addEventListener("resize", () => closeEdit());
document.addEventListener("keydown", (event) => {
  if (editMenu.hidden) return;
  const rows = [...editMenu.children], at = rows.indexOf(document.activeElement);
  const to = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: rows.length - 1 }[event.key];
  if (event.key === "Tab") closeEdit(true);
  else if (event.key === "Escape") closeEdit(true);
  else if (event.key === " " && at >= 0) rows[at].click();
  else if (to === undefined) return;
  else rows[(to + rows.length) % rows.length].focus();
  // The arrows, Space and Esc mean something else to the page under it.
  event.preventDefault();
  event.stopImmediatePropagation();
}, true);

// The key that opens it. `className` as the place has its keys.
function editKey(className, name, rows) {
  const key = press(`${className} online-only`, (event) => {
    event.stopPropagation();
    openEdit(key, name, rows());
  });
  buttonIcon(key, "edit", `Edit · ${name}`);
  key.setAttribute("aria-haspopup", "menu");
  key.setAttribute("aria-expanded", "false");
  return key;
}

// A cover that says "Edit" when it is pointed at. The pencil among the keys does the same, so the keyboard skips this.
function editCover(cover, name, rows) {
  const frame = el("div", "edit-cover");
  const key = editKey("edit-over", name, rows);
  key.append(el("span", "", "Edit"));
  key.tabIndex = -1;
  key.setAttribute("aria-label", `Edit · the cover of ${name}`);
  frame.append(cover, key);
  return frame;
}

// The keys of a page as signs, in one row: [sign, words, what it does, kind]. The first one, Play, is the large one.
// `kind` is "online" for one that needs a connection, "apart" for the first of the next group, "danger" for a red one.
function signKeys(all) {
  const line = el("div", "line release-actions");
  for (const one of all) {
    if (one instanceof Node) {
      line.append(one);
      continue;
    }
    const [sign, words, act, kind = ""] = one;
    const key = press("ma-icon", act);
    buttonIcon(key, sign, words);
    key.classList.toggle("is-main", sign === "play");
    key.classList.toggle("online-only", /online|danger/.test(kind));
    key.classList.toggle("is-apart", /apart/.test(kind));
    key.classList.toggle("is-danger", /danger/.test(kind));
    key.classList.toggle("is-on", /\bon\b/.test(kind));
    line.append(key);
  }
  return line;
}
