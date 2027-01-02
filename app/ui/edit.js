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
// The menu turns into another one, and how long that takes, in ms.
let editTurns = null;
const EDIT_TURN = 200;

// `rows` are [sign, words, what it does]. `name` is what is being changed. With `at` it opens there, where the other button of
// the mouse was pressed, and not at the key.
//
// What a row does can be a menu of its own, `{head, rows}`: the menu turns into that, with an arrow back (Joey, Jan 2, 2027: "Yes,
// build A"). `rows()` makes its rows, as they are at that moment. A key can open such a menu too, and then it has no arrow.
function openEdit(from, name, rows, at) {
  const again = !at && editFrom === from && !editMenu.hidden;
  closeEdit();
  if (again) return;
  editFrom = from;
  editMenu.setAttribute("aria-label", Array.isArray(rows) ? `Edit ${name}` : `${rows.head} · ${name}`);
  editMenu.replaceChildren(...(Array.isArray(rows) ? rows.map(editRow) : [editHead(rows.head), ...rows.rows()]));
  editMenu.hidden = false;
  from.setAttribute("aria-expanded", "true");
  // Under the key, or over it where there is no room under it. On a cover, in its middle. Never on the player bar, which would hide it.
  // At a key of the bar for several songs it keeps clear of the whole bar.
  const box = from.getBoundingClientRect(), around = from.closest(".several-bar")?.getBoundingClientRect() || box, foot = editFoot();
  // (without its own rim)
  editMenu.style.maxHeight = `${foot - 8 - 18}px`;
  const { offsetWidth: wide, offsetHeight: high } = editMenu, large = box.height > 90;
  let left = large ? box.left + (box.width - wide) / 2 : box.left, top = large ? box.top + (box.height - high) / 2 : box.bottom + 6;
  if (at) [left, top] = [at.x, at.y];
  if (top + high > foot) top = at ? (at.y <= foot && at.y - high > 8 ? at.y - high : foot - high) : large ? foot - high : around.top - high - 6;
  putEdit(left, top);
  editMenu.querySelector("button").focus({ preventScroll: true });
}

const editFoot = () => byId("bar").getBoundingClientRect().top - 8;
const putEdit = (left, top) => Object.assign(editMenu.style, { left: `${Math.max(8, Math.min(left, innerWidth - editMenu.offsetWidth - 8))}px`, top: `${Math.max(8, top)}px` });

function editRow([sign, words, act]) {
  const leads = typeof act === "object", row = press("edit-row", () => {
    if (leads) return turnEdit(row, act);
    closeEdit();
    act();
  });
  row.setAttribute("role", "menuitem");
  row.innerHTML = `<svg width="16" height="16" viewBox="0 0 14 14" aria-hidden="true">${SIGNS[sign]}</svg>`;
  row.append(el("span", "", words));
  if (leads) {
    row.setAttribute("aria-haspopup", "menu");
    row.insertAdjacentHTML("beforeend", `<svg class="leads" width="11" height="11" viewBox="0 0 14 14" aria-hidden="true">${SIGNS.forth}</svg>`);
  }
  return row;
}

function editHead(words, back) {
  const head = el("div", "menu-head");
  if (back) {
    const key = press("menu-back", back);
    buttonIcon(key, "back", "Back");
    head.append(key);
  }
  head.append(el("span", "ma-label", words));
  return head;
}

// What a row leads to comes in from the right, and what was there before from the left. Its upper corner stays where it is, under the
// hand that pressed.
function turnEdit(row, { head, rows }) {
  const before = [...editMenu.children], { left, top } = editMenu.style;
  const turn = (nodes, way, focus) => {
    const size = () => { const { width, height, left, top } = getComputedStyle(editMenu); return { width, height, left, top }; }, was = size();
    editTurns?.cancel();
    editMenu.replaceChildren(...nodes);
    putEdit(parseFloat(left), Math.min(parseFloat(top), editFoot() - editMenu.offsetHeight));
    focus().focus({ preventScroll: true });
    if (isCalm()) return;
    const how = { duration: EDIT_TURN, easing: "cubic-bezier(.22, .8, .24, 1)" };
    editMenu.classList.add("is-turning");
    const mine = (editTurns = editMenu.animate([was, size()], how));
    mine.onfinish = () => mine === editTurns && editMenu.classList.remove("is-turning");
    for (const node of nodes) node.animate([{ opacity: 0, transform: `translateX(${way * 14}px)` }, { opacity: 1, transform: "none" }], how);
  };
  turn([editHead(head, () => turn(before, -1, () => row)), ...rows()], 1, () => editMenu.querySelector("button:not(.menu-back)") || editMenu.querySelector("button"));
}

// The second press of a double click is not for what has come under it meanwhile.
editMenu.addEventListener("click", (event) => event.detail > 1 && event.stopPropagation(), true);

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
  const rows = [...editMenu.querySelectorAll("button:enabled")], at = rows.indexOf(document.activeElement);
  const to = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: rows.length - 1 }[event.key], back = editMenu.querySelector(".menu-back");
  if (event.key === "Tab") closeEdit(true);
  else if (event.key === "Escape") closeEdit(true);
  else if (event.key === "ArrowLeft" && back) back.click();
  else if (event.key === "ArrowRight" && rows[at]?.matches("[aria-haspopup]")) rows[at].click();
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
// `kind` is "online" for one that needs a connection, "apart" for the first of the next group, "danger" for a red one. With `there`,
// for a list of songs, the key "Play there" comes after the one that adds them to the queue (there.js).
function signKeys(all, there) {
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
    if (there && sign === "playLast") line.append(thereKey(there));
  }
  return line;
}
