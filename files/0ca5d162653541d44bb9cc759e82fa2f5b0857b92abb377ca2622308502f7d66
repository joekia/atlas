// The notes at the bottom left, and the list behind the bell at the top right (Joey, Dec 31, 2026: "stackable notifications that
// appear in the bottom left ... And maybe a notification hub in the top right next to history?"). By the drawing in
// hub/notifications-draft; the numbers and the rules for the Mac, the iPhone and the iPad are in docs/NOTICES.md.
//
// - The notes stand over the player bar, the newest lowest, three at most. One that asks something waits: the update. The others
//   leave by themselves, and the line at their foot says when. Nothing leaves while the pointer is on them, or while they can't be seen.
// - The list has what came in and what is new, for 30 days. What is in it, what is new and every word of it comes from the engine
//   (engine/src/notices.rs). Which kinds get a note as well is chosen in Settings.
//
// Read after library.js, wishes.js and inbox.js.
"use strict";

// Three notes at most. How long one stays, in ms: one of a few words with an Undo, and one that says what came.
const NOTES_MOST = 3, NOTE_SHORT = 5000, NOTE_STAYS = 8000;
// How often the engine is asked, in ms. It asks the others when it is time.
const NOTICES_EVERY = 30000;

// ---- The notes

const noteStack = byId("notes");
// Those that stand, the oldest first: `{node, clock, high}`. `clock` is the line that runs out, null on one that waits, and `high` how
// far over the foot of them all it stands.
let notesOpen = [];

// After one came or went the others slide to their new places. Songs that are picked have their keys above them (several.css).
function stackSettles() {
  const foot = noteStack.getBoundingClientRect().bottom;
  for (const one of notesOpen) {
    const seen = one.node.getBoundingClientRect().bottom;
    one.move?.cancel();
    const rest = one.node.getBoundingClientRect().bottom, high = foot - rest;
    const by = one.high === undefined ? 14 : high - one.high + seen - rest;
    one.high = high;
    if (Math.abs(by) > 0.5 && !isCalm()) one.move = one.node.animate([{ transform: `translateY(${by}px)` }, { transform: "none" }], { duration: 320, easing: "cubic-bezier(.22, .8, .24, 1)" });
  }
  const [highest] = notesOpen;
  document.body.style.setProperty("--notes-high", `${highest ? Math.ceil(highest.high) + highest.node.offsetHeight + 8 : 0}px`);
}

// Their time stands still while one is pointed at or has the keyboard, and while nobody can see them.
function stackHolds() {
  const holds = document.hidden || !barOnShow() || watchIsOpen() || noteStack.matches(":has(> :hover)") || Boolean(noteStack.querySelector(":focus-visible"));
  for (const { clock } of notesOpen) {
    if (holds && clock?.playState === "running") clock.pause();
    else if (!holds && clock?.playState === "paused") clock.play();
  }
}

// From now on it stays for so long, and the line at its foot says so.
function noteRuns(one, stays) {
  const line = el("i", "note-left");
  one.node.append(line);
  one.clock = line.animate([{ transform: "none" }, { transform: "scaleX(0)" }], { duration: stays, fill: "forwards" });
  one.clock.onfinish = () => stackGoes(one.node);
}

// Puts a note on the stack, for so long, or until it is sent away. When there are too many, the oldest that asks nothing leaves.
function stackComes(node, stays = 0) {
  if (notesOpen.some((one) => one.node === node)) return;
  node.querySelector(".note-left")?.remove();
  node.classList.remove("is-going");
  node.style.removeProperty("bottom");
  for (const old of node.getAnimations()) old.cancel();
  const one = { node, clock: null };
  if (stays) noteRuns(one, stays);
  noteStack.append(node);
  node.classList.add("is-on");
  notesOpen.push(one);
  while (notesOpen.length > NOTES_MOST) {
    const old = notesOpen.find((other) => other.clock && other !== one);
    if (!old) break;
    stackGoes(old.node);
  }
  stackSettles();
  stackHolds();
  if (!isCalm()) node.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 260, easing: "ease-out" });
}

// One that waited says in its own place what came of it, and leaves after that.
function stackTurns(node, next, stays) {
  const one = notesOpen.find((other) => other.node === node);
  if (!one) return stackComes(alone(next), stays);
  const wide = node.offsetWidth;
  node.replaceWith(next);
  next.classList.add("is-on");
  one.node = next;
  noteRuns(one, stays);
  stackSettles();
  stackHolds();
  if (isCalm()) return;
  const how = { duration: 260, easing: "ease-out" };
  next.animate([{ width: `${wide}px` }, { width: `${next.offsetWidth}px` }], how);
  for (const part of next.querySelectorAll(".note-title, .note-keys")) part.animate([{ opacity: 0 }, { opacity: 1 }], how);
}

// To the left, out of the window. One that was made for this is gone then.
function stackGoes(node) {
  const one = notesOpen.find((other) => other.node === node);
  if (!one) return;
  notesOpen = notesOpen.filter((other) => other !== one);
  if (one.clock) one.clock.onfinish = null;
  one.move?.cancel();
  const gone = () => {
    if (notesOpen.some((other) => other.node === node)) return;
    node.classList.remove("is-going");
    if (!node.id) node.remove();
  };
  const slides = !isCalm() && node.checkVisibility();
  if (slides) node.style.bottom = `${noteStack.clientHeight - node.offsetTop - node.offsetHeight}px`;
  node.classList.remove("is-on");
  if (slides) {
    node.classList.add("is-going");
    node.animate([{ opacity: 1, transform: "none" }, { opacity: 0, transform: "translateX(-56px)" }], { duration: 260, easing: "ease-in" }).finished.then(gone, () => {});
  } else {
    gone();
  }
  stackSettles();
}

setInterval(stackHolds, 200);
for (const happening of ["pointerover", "pointerleave", "focusin", "focusout"]) noteStack.addEventListener(happening, () => requestAnimationFrame(stackHolds));
document.addEventListener("visibilitychange", stackHolds);
// What the player says comes and goes under them by itself (`said`).
new MutationObserver(stackSettles).observe(byId("bar-said"), { childList: true, characterData: true, subtree: true });

const signOf = (name, size = 14, more = "") => `<svg${more} width="${size}" height="${size}" viewBox="0 0 14 14" aria-hidden="true">${SIGNS[name]}</svg>`;

// What was just done, in one line: words, a name and words, and one key when there is something to do, its way back as a rule. A second
// one about the same thing takes the first one's place. With `wrong` it says why it was not done, in as many lines as it needs. With
// `wide` it is as wide as its words, within reason.
function shortNote({ icon, before = "", name, words, wrong, wide, about, key, act }) {
  const node = el("article", `note is-short${wide ? " is-wide" : ""}`), lead = el("span", "note-lead"), line = el("p", `note-title${wrong ? " is-wrong" : ""}`, wrong), keys = el("div", "note-keys");
  lead.innerHTML = signOf(icon, 14, icon === "loved" ? ' class="is-loved"' : "");
  if (!wrong) line.append(...(before ? [el("span", "", before), " "] : []), el("b", "", name), ...(words ? [" ", el("span", "", words)] : []));
  keys.append(press("ma-btn", () => {
    stackGoes(node);
    act();
  }, key));
  node.append(lead, line, ...(act ? [keys] : []));
  node.dataset.about = about;
  return node;
}

const stackSays = ({ undo, ...what }) => stackComes(alone(shortNote({ ...what, key: "Undo", act: undo })), NOTE_SHORT);

// Another note about the same thing leaves its place to this one.
function alone(node) {
  for (const one of notesOpen.filter((other) => other.node.dataset.about === node.dataset.about)) stackGoes(one.node);
  return node;
}

// ---- What came in, and what is new

// The kinds, where each of them is, and its sign where it has no cover.
const NOTICE_KINDS = {
  arrived: { to: () => go({ kind: "inbox", tab: "arrived" }), sign: "albums" },
  release: { to: () => go({ kind: "inbox", tab: "releases" }), sign: "albums" },
  waiting: { to: () => go({ kind: "inbox", tab: "waiting" }), sign: "tray" },
  fixes: { to: () => go({ kind: "inbox", tab: "fixes" }), sign: "flag" },
  album: { to: ({ album }) => goTo({ kind: "album", id: album }), sign: "albums" },
  updated: { to: () => openSettings() },
  update: { to: () => openUpdate() },
};
// Which kinds have a note of their own, as kept on this computer.
const NOTICE_POPS = [["arrived", "Arrived"], ["release", "New releases"], ["waiting", "Waiting"], ["fixes", "Fixes"]];
const noticePops = new Set((keptChoice("notices-pop") ?? "arrived").split(","));

function setNoticePop(kind, on) {
  if (on) noticePops.add(kind);
  else noticePops.delete(kind);
  // With none of them it is not empty: that would be the same as never chosen.
  keepChoice("notices-pop", NOTICE_POPS.map(([one]) => one).filter((one) => noticePops.has(one)).join(",") || "none");
  drawSettings();
}

let noticesTold = { new: 0, waits: [], days: [] };
// Whether what was kept from the last time is here yet. It comes at once, before anybody is asked.
let noticesAsked = 0, noticesAsking = false, noticesHere = false;
// Counts what the engine was told. A list that was asked for before that is an old one.
let noticesTurn = 0;
async function tellNotices(act, ids) {
  noticesTurn += 1;
  await tauri.core.invoke("notices_tell", { act, ids }).finally(() => (noticesTurn += 1));
}

const atlasLogo = () => (updates?.canary ? "logo-canary.png" : "logo.png");

// The picture of one: the album's cover, the cover of a release, ATLAS's own sign, or the sign of where it is.
function noticeLead({ kind, album, sleeve, cover, covers = [] }) {
  const lead = el("span", "note-lead"), sign = () => {
    lead.className = "note-lead is-sign";
    lead.innerHTML = signOf(NOTICE_KINDS[kind].sign);
  };
  const picture = (id) => {
    if (["arrived", "album"].includes(kind)) return coverImage((id === album && cover) || id, 0, id);
    const made = el("img", "cover");
    [made.alt, made.src] = ["", `${mediaBase}/sleeve/${id}/500`];
    return made;
  };
  const all = album || sleeve ? [album || sleeve] : covers;
  if (kind === "update" || kind === "updated") {
    const logo = el("img");
    [logo.alt, logo.src] = ["", atlasLogo()];
    lead.classList.add("is-logo");
    lead.append(logo);
  } else if (all.length) {
    lead.classList.toggle("is-some", all.length > 1);
    // The newest lies on top.
    lead.append(...all.map(picture).reverse());
    lead.addEventListener("error", sign, true);
  } else {
    sign();
  }
  return lead;
}

// Plays an album that came in, from its first song.
async function noticePlays({ album, title }) {
  const { page } = await tauri.core.invoke("album", { id: album, have: null });
  await playSongs(songsOf(page), 0, { kind: "album", id: album, name: title, cover: page.cover });
}

function noticeNote(one) {
  const node = el("article", "note"), words = el("div", "note-words"), keys = el("div", "note-keys"), shut = press("ma-icon", () => seenNotices(one.ids, node));
  const open = () => {
    seenNotices(one.ids, node);
    NOTICE_KINDS[one.kind].to(one);
  };
  words.append(el("p", "ma-label", one.label), el("p", "note-title", one.title));
  if (one.more) words.append(el("p", "note-more", one.more));
  if (one.kind === "arrived" && one.album) {
    const play = press("ma-icon note-do", () => does(play, () => noticePlays(one)));
    buttonIcon(play, "play", `Play · ${one.title}`);
    keys.append(play);
  } else if (one.wants) {
    const want = wantKey({ ...one.wants }, "releases");
    want.classList.add("note-do");
    keys.append(want);
  } else {
    keys.append(press("ma-btn", open, "Show"));
  }
  buttonIcon(shut, "out", "Close");
  keys.append(shut);
  node.append(noticeLead(one), words, keys);
  // (a key may have drawn itself anew by now: what was pressed is looked up as it was)
  node.addEventListener("click", (event) => event.composedPath().some((one) => one.tagName === "BUTTON") || open());
  node.notice = one;
  const cover = one.album || (one.sleeve && `sleeve:${one.sleeve}`);
  if (cover) tintNotice(node, cover);
  return node;
}

// What the NAS did to an album, as it was asked to (album.js): a short one, with its way back, or the way to the album.
function albumNote(one) {
  const { sign, before, name, after } = one.says, show = () => NOTICE_KINDS.album.to(one);
  const undo = () => tauri.core.invoke("album_set_undo", { job: one.undo }).then(knowJob, (why) => said("library-said", String(why), true));
  const node = shortNote({ icon: sign, before, name, words: after, about: `album ${one.album}`, key: one.undo ? "Undo" : "Show", act: () => {
    seenNotices(one.ids);
    (one.undo ? undo : show)();
  } });
  node.notice = one;
  return node;
}

// The colour of its cover, faintly, behind it.
async function tintNotice(node, cover) {
  const { found, cast } = await coverColours([cover]), one = found[0] || cast;
  if (!one) return;
  node.style.setProperty("--tint", shade(0.62, Math.min(0.16, Math.max(0.05, one.strength)), one.hue));
  node.classList.add("is-tinted");
}

// A note for what came since the last time. What stands open of the same kind is in it, and leaves its place to it. What came in is
// told first, and comes last: it is the lowest, and the last to leave when there are too many. What was done to an album was asked for
// here, so it is said whatever is chosen.
function popNotices(all) {
  for (const one of [...all].reverse()) {
    if (one.kind === "album") {
      stackComes(alone(albumNote(one)), one.undo ? NOTE_SHORT : NOTE_STAYS);
      continue;
    }
    if (!noticePops.has(one.kind)) continue;
    for (const { node } of notesOpen.filter((other) => other.node.notice?.kind === one.kind)) stackGoes(node);
    stackComes(noticeNote(one), NOTE_STAYS);
  }
}

// These were seen: in the list, or as a note that was pressed or sent away. One that left by itself is still new.
async function seenNotices(ids, node = null) {
  if (node) stackGoes(node);
  const rows = [...noticesTold.waits, ...noticesTold.days.flatMap((day) => day.rows)];
  for (const row of rows) if (row.ids.every((id) => ids.includes(id))) row.new = false;
  noticesTold.new = rows.filter((row) => row.new).length;
  drawHubKey();
  if (ids.length) await tellNotices("seen", ids).catch((why) => note(`notices: what was seen could not be kept. ${why}`));
}

const noticeUpdate = (one) => (one.number ? { number: one.number, words: versionWords(one) } : null);

async function lookForNotices() {
  if (noticesAsking || byId("top").hidden || !byId("starting").hidden || (noticesHere && (!lineUp || (noticesAsked && performance.now() - noticesAsked < NOTICES_EVERY)))) return;
  noticesAsking = true;
  const kept = !noticesHere, asked = performance.now();
  noticesAsked = kept ? 0 : asked;
  noticesHere = true;
  try {
    const turn = noticesTurn, ready = updateReady(), open = notesOpen.flatMap(({ node }) => node.notice?.ids || []);
    const told = await tauri.core.invoke("notices", {
      now: Math.floor(Date.now() / 1000), ahead: -new Date().getTimezoneOffset(), ready: ready && noticeUpdate(ready),
      running: updates && noticeUpdate({ version: updates.version, number: updates.running }), open, kept,
    });
    // (the Inbox's own page may have counted since)
    if (told.waiting !== null && trayDrawn < asked) drawTrayCount(told.waiting);
    // A note is told only once, so it is shown also when the list with it is an old one. Those that stood when the page before this
    // one was changed are still to be read.
    popNotices([...(kept && cameFrom?.notes || []), ...told.notes]);
    // (an album is told of once Navidrome has it)
    if (told.notes.some(({ kind }) => kind === "arrived")) mapGrows();
    if (turn === noticesTurn) noticesTold = told;
    else noticesSoon();
    drawHubKey();
    // Not under a hand that presses one of its rows.
    if (hubIsOpen() && !pressed && hubDrawn !== hubWords()) drawHub();
  } catch (why) {
    note(`notices: the list did not come. ${why}`);
  }
  noticesAsking = false;
}
setInterval(lookForNotices, 1000);
// Asked for at once: an update is ready, or the list is opened.
const noticesSoon = () => (noticesAsked = 0);

// ---- The list

const hub = byId("hub");
const hubIsOpen = () => !hub.hidden;
// What was new when it was opened keeps its square until it is shut.
let hubFresh = new Set();
// What it was drawn from last.
let hubDrawn = "";
const hubWords = () => JSON.stringify([noticesTold.waits, noticesTold.days]);

function drawHubKey() {
  const fresh = hubIsOpen() ? 0 : noticesTold.new, key = byId("go-notices");
  sign("go-notices", "bell", fresh ? `Notifications. ${fresh} new` : "Notifications");
  key.classList.toggle("has-news", fresh > 0);
  key.classList.toggle("is-on", hubIsOpen());
  key.setAttribute("aria-expanded", hubIsOpen());
}

function drawHubRow(one) {
  const row = press("hub-row", () => {
    shutHub();
    NOTICE_KINDS[one.kind].to(one);
  }), words = el("span", "note-words");
  row.classList.toggle("is-new", one.ids.some((id) => hubFresh.has(id)));
  row.dataset.ids = one.ids.join();
  words.append(el("span", "note-title", one.title), el("span", `note-more${one.kind === "update" ? " ma-data" : ""}`, one.more));
  row.append(noticeLead(one), words, one.kind === "update" ? el("span", "ma-btn", "See it") : el("span", "ma-data", one.when));
  return row;
}

function drawHub() {
  const { waits, days } = noticesTold, parts = [...(waits.length ? [{ name: "Waits for you", rows: waits }] : []), ...days], list = byId("hub-list"), was = list.scrollTop, on = document.activeElement?.closest("#hub .hub-row")?.dataset.ids;
  hubDrawn = hubWords();
  for (const { rows } of parts) for (const row of rows) if (row.new) row.ids.forEach((id) => hubFresh.add(id));
  const fresh = parts.flatMap(({ rows }) => rows).filter((row) => row.ids.some((id) => hubFresh.has(id))).length;
  byId("hub-new").textContent = fresh ? `${fresh} new` : "";
  byId("hub-clear").hidden = !days.length;
  list.replaceChildren(...parts.flatMap(({ name, rows }) => [el("p", "ma-label", name), ...rows.map(drawHubRow)]), ...(parts.length ? [] : [el("p", "body hub-none", "No notifications")]));
  list.scrollTop = was;
  if (on) [...list.querySelectorAll(".hub-row")].find((row) => row.dataset.ids === on)?.focus({ preventScroll: true });
  placeHub();
}

// Under its key, in line with the last key of the row, and not over the player bar.
function placeHub() {
  if (!hubIsOpen()) return;
  const key = byId("go-notices").getBoundingClientRect(), edge = byId("go-settings").getBoundingClientRect(), top = key.bottom + 10;
  hub.style.top = `${top}px`;
  hub.style.right = `${document.documentElement.clientWidth - edge.right}px`;
  hub.style.maxHeight = `${byId("bar").getBoundingClientRect().top - top - 12}px`;
}

function openHub() {
  hubFresh = new Set();
  hub.hidden = false;
  drawHub();
  drawHubKey();
  noticesSoon();
  hub.focus({ preventScroll: true });
  if (!isCalm()) hub.animate([{ opacity: 0, transform: "translateY(-6px)" }, { opacity: 1, transform: "none" }], { duration: 180, easing: "ease-out" });
}

function shutHub() {
  if (!hubIsOpen()) return;
  hub.hidden = true;
  seenNotices([...hubFresh]);
}

async function clearHub() {
  await tellNotices("clear");
  for (const { node } of notesOpen.filter((one) => one.node.notice)) stackGoes(node);
  noticesTold = { ...noticesTold, days: [], new: noticesTold.waits.filter((row) => row.new).length };
  drawHub();
}

byId("go-notices").addEventListener("click", () => (hubIsOpen() ? shutHub() : openHub()));
byId("hub-clear").addEventListener("click", () => does(byId("hub-clear"), clearHub));
byId("hub-settings").addEventListener("click", async () => {
  shutHub();
  await openSettings();
  document.querySelector("#set-notices-pop").scrollIntoView({ behavior: isCalm() ? "auto" : "smooth", block: "center" });
});
window.addEventListener("resize", placeHub);
window.addEventListener("pointerdown", (event) => {
  if (hubIsOpen() && !event.target.closest?.("#hub, #go-notices")) shutHub();
}, true);
window.addEventListener("keydown", (event) => {
  if (event.key !== "Escape" || !hubIsOpen() || byId("ask").open) return;
  event.preventDefault();
  event.stopImmediatePropagation();
  shutHub();
  byId("go-notices").focus({ preventScroll: true });
}, true);
drawHubKey();
