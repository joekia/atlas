// Several songs at once, and the menu of a song (Joey, Dec 30, 2026: "I want to be able to drag select multiple songs in any
// submenu … There should also be a right click menu"). In every list of songs in the library, and the same on the Mac, the
// iPhone and the iPad (swift/):
//
// - Pressed in a row and pulled over others, all from the first to the one under the pointer are picked. Ctrl and a click
//   pick one more or let it go, Shift and a click all up to there, Ctrl+A the whole list, and Escape lets go of them. Where a
//   page has several lists, each of these keeps to one of them.
// - A finger holds a song to pick it, and taps or pulls over the others.
// - While some are picked, a click on a row picks it or lets it go. It plays again once none is.
// - In a playlist the number in front of a row still moves the song (playlists.js), and all that are picked with it.
//
// What can be done with them stands in a bar at the foot of the page, and in the menu of a row that is picked. The queue has
// its own menu, and pulling moves a song there (queue.js).
//
// Read before app.js, which tells it of every page that is drawn, and may do so before the last script is read. What it uses of
// the others it uses once something is pressed.
"use strict";

// How far up or down, and to the side, the mouse goes before a press is a pull. How long a finger holds, in ms, and how far it may
// slip meanwhile. How near an end of the page a pull scrolls it, and by how much. How long the bar says what was done.
const SEVERAL_FROM = [8, 24], SEVERAL_HOLD = 420, SEVERAL_SLIPS = 10, SEVERAL_EDGE = 44, SEVERAL_SCROLLS = 14, SEVERAL_SAYS = 8000;
// `rows` are picked. Shift goes on from `last`. `pull` is under way. Until `spent` a click is only the end of a pull.
const severalView = document.getElementById("view");
const several = { rows: new Set(), last: null, pull: null, spent: 0, says: 0 };

// The page is there and nothing lies over it, so that its keys are its own.
const pageIsFree = () => Boolean(here) && shown && byId("settings").hidden && !byId("ask").open && !nowIsOpen() && !watchIsOpen() && !roomIsOver();

// Says of a row which song it is, and what a press does. In a playlist that can be changed `list` is that playlist. Of a song
// of the past only the names are known, and the rest is asked for when it is needed (`past`).
const isSong = (row, song, about) => Object.assign((row.several ||= {}), { song }, about);

const severalRows = () => [...view.querySelectorAll(".track[data-song]")].filter((row) => row.several && row.checkVisibility());
const severalPicked = () => severalRows().filter((row) => several.rows.has(row));
// What the list of a row is in. The years of On this day play one after the other, and so do the albums of who made a song.
const severalBox = (row) => (["thisday", "person"].includes(here.kind) ? view : row.parentElement);
const severalList = (row) => severalRows().filter((other) => severalBox(other) === severalBox(row));

// All of them can be taken out of the playlist they are in.
const severalListed = (rows) => rows.length > 0 && rows.every((row) => row.several.list);

// The list that Ctrl+A is for: where some are picked, or the one pointed at, or the longest.
function severalMeant() {
  const lists = [...Map.groupBy(severalRows(), severalBox).values()].sort((one, other) => other.length - one.length);
  return lists.find((list) => list.some((row) => several.rows.has(row))) || lists.find(([row]) => severalBox(row).matches(":hover")) || lists[0];
}

// The songs of some rows, whole, each once: the same one can be in the past many times. In a playlist it may stand twice.
async function severalSongs(rows) {
  if (!rows.some((row) => row.several.past)) return rows.map((row) => row.several.song);
  return pastSongs({ ids: [...new Set(rows.map((row) => row.several.song.id))] });
}

// Picks these rows and no others.
function severalPick(rows) {
  for (const row of several.rows) if (!rows.has(row)) severalMark(row, false);
  for (const row of rows) if (!several.rows.has(row)) severalMark(row, true);
  several.rows = rows;
  if (rows.size) several.said = null;
  if (!rows.size) several.last = null;
  drawSeveral();
}

function severalMark(row, on) {
  row.classList.toggle("is-picked", on);
  const title = row.querySelector(".track-title");
  if (on) title.setAttribute("aria-pressed", "true");
  else title.removeAttribute("aria-pressed");
}

const severalLetGo = () => severalPick(new Set());

// The page was drawn again: what was picked is picked in it too, by the song and its place.
function severalAgain() {
  if (!several.rows.size || [...several.rows].every((row) => view.contains(row))) return;
  const left = severalRows(), same = (a, b) => a.dataset.song === b.dataset.song && a.dataset.at === b.dataset.at;
  const found = [...several.rows].flatMap((row) => {
    const at = left.findIndex((one) => same(one, row));
    return at < 0 ? [] : left.splice(at, 1);
  });
  several.last = found.find((row) => several.last && same(row, several.last)) || null;
  const told = several.said;
  severalPick(new Set(found));
  several.said = told;
  drawSeveral();
}

// Another page comes, or something over this one.
function severalOver() {
  severalPull(null);
  clearTimeout(several.says);
  several.said = null;
  if (several.rows.size) severalLetGo();
  else drawSeveral();
}

// ---- By pulling

// Every row between the first and the one that is meant does as the first one did: they are picked, or let go when it was
// picked already.
function severalReach(pull) {
  const room = scroller().getBoundingClientRect(), line = view.getBoundingClientRect(), foot = Math.min(room.bottom, byId("bar").getBoundingClientRect().top);
  const x = Math.min(Math.max(pull.at[0], line.left + 2), line.right - 2), y = Math.min(Math.max(pull.at[1], room.top + 2), foot - 2);
  const row = document.elementFromPoint(x, y)?.closest(".track"), at = pull.rows.indexOf(row);
  if (at < 0 || at === pull.to) return;
  pull.to = at;
  const rows = new Set(pull.was);
  for (const one of pull.rows.slice(Math.min(at, pull.from), Math.max(at, pull.from) + 1)) pull.on ? rows.add(one) : rows.delete(one);
  severalPick(rows);
}

function severalStep(pull) {
  if (several.pull !== pull) return;
  if (scrollsAtEdge(pull.at[1])) severalReach(pull);
  requestAnimationFrame(() => severalStep(pull));
}

// A pull that is this far down, near an end of the page, scrolls it on by a step. True when it is.
function scrollsAtEdge(y) {
  const room = scroller(), { top, bottom } = room.getBoundingClientRect(), foot = Math.min(bottom, byId("bar").getBoundingClientRect().top);
  const by = y < top + SEVERAL_EDGE ? -1 : y > foot - SEVERAL_EDGE ? 1 : 0;
  if (by) room.scrollTop += by * SEVERAL_SCROLLS;
  return by !== 0;
}

function severalBegin(pull) {
  const rows = severalList(pull.row);
  Object.assign(pull, { goes: true, rows, from: rows.indexOf(pull.row), to: -1, was: new Set(several.rows), on: !several.rows.has(pull.row) });
  several.last = pull.row;
  document.body.classList.add("is-picking");
  severalReach(pull);
  requestAnimationFrame(() => severalStep(pull));
}

// It is over. With `voided`, what was picked before is picked again.
function severalPull(pull, voided) {
  const was = several.pull;
  if (was) {
    clearTimeout(was.hold);
    document.body.classList.remove("is-picking");
    if (was.goes) several.spent = performance.now() + 60;
    if (was.goes && voided) severalPick(was.was);
  }
  several.pull = pull;
}

severalView.addEventListener("pointerdown", (event) => {
  several.spent = 0;
  severalPull(null);
  const row = event.target.closest(".track"), key = event.target.closest("button, a, input");
  if (!row?.several || (key && !key.matches(".track-title")) || event.button || !event.isPrimary || event.shiftKey || !pageIsFree()) return;
  const at = [event.clientX, event.clientY], pull = { row, at, begun: at, id: event.pointerId, finger: event.pointerType !== "mouse" };
  severalPull(pull);
  if (pull.finger) pull.hold = setTimeout(() => several.pull === pull && severalBegin(pull), SEVERAL_HOLD);
});

addEventListener("pointermove", (event) => {
  const pull = several.pull;
  if (!pull || event.pointerId !== pull.id) return;
  // The button was let go where the window did not hear of it.
  if (!pull.finger && !event.buttons) return severalPull(null);
  pull.at = [event.clientX, event.clientY];
  const [aside, along] = pull.at.map((to, n) => Math.abs(to - pull.begun[n]));
  if (pull.goes) return severalReach(pull);
  if (pull.finger) {
    // It scrolls the page.
    if (Math.max(aside, along) > SEVERAL_SLIPS) severalPull(null);
  } else if (along >= SEVERAL_FROM[0] || aside >= SEVERAL_FROM[1]) severalBegin(pull);
});
addEventListener("pointerup", (event) => several.pull?.id === event.pointerId && severalPull(null));
addEventListener("pointercancel", (event) => several.pull?.id === event.pointerId && severalPull(null));
addEventListener("blur", () => severalPull(null));
// The page would scroll under the finger that picks.
severalView.addEventListener("touchmove", (event) => several.pull?.goes && event.cancelable && event.preventDefault(), { passive: false });
severalView.addEventListener("dragstart", (event) => event.target.closest?.(".track") && event.preventDefault());

// ---- By clicks and keys

severalView.addEventListener("click", (event) => {
  const row = event.target.closest(".track"), key = event.target.closest("button, a, input");
  if (event.isTrusted && performance.now() < several.spent) {
    event.stopPropagation();
    event.preventDefault();
    return;
  }
  if (!row?.several || (key && !key.matches(".track-title, .grip")) || !(event.ctrlKey || event.metaKey || event.shiftKey || several.rows.size)) return;
  event.stopPropagation();
  event.preventDefault();
  const rows = new Set(several.rows), all = severalList(row), from = event.shiftKey ? all.indexOf(several.last) : -1, to = all.indexOf(row);
  if (from >= 0) all.slice(Math.min(from, to), Math.max(from, to) + 1).forEach((one) => rows.add(one));
  else if (!rows.delete(row)) rows.add(row);
  if (from < 0) several.last = row;
  severalPick(rows);
}, true);

addEventListener("keydown", (event) => {
  if (!editMenu.hidden || !byId("shows-menu").hidden || document.querySelector(".in-hand") || event.altKey || isTyping(event.target) || !pageIsFree()) return;
  const command = event.ctrlKey || event.metaKey;
  let does = null;
  if (event.key === "Escape" && several.pull?.goes) does = () => severalPull(null, true);
  else if (event.key === "Escape" && several.rows.size) does = severalLetGo;
  else if (command && !event.shiftKey && event.key.toLowerCase() === "a" && severalRows().length) does = () => severalPick(new Set([...several.rows, ...severalMeant()]));
  else if (event.key === "Delete" && !command && !event.repeat && lineUp && severalListed(severalPicked())) does = () => severalOut(severalPicked());
  if (!does) return;
  event.preventDefault();
  event.stopImmediatePropagation();
  does();
}, true);

// ---- What can be done with them

// Each lets go of the songs once it is done. A box that was closed without an answer leaves them picked.
async function severalDo(rows, act) {
  const songs = await severalSongs(rows);
  if (songs.length && (await act(songs)) && rows.length > 1) saidAtFoot();
}

// Takes these songs out of the playlist they are in. The bar has an Undo then, and Ctrl+Z does the same (carry.js).
const severalOut = (rows) => takeTurn(async () => {
  const { list } = rows[0].several, songs = rows.map((row) => ({ at: Number(row.dataset.at), song: row.dataset.song }));
  const done = await changeList("playlist_take", { id: list.id, songs });
  if (done === undefined) return;
  const drawn = refresh();
  const move = carryKept(["playlist_back", { id: list.id, songs, left: done?.left }], list.id);
  severalSay(songs.length > 1 ? `${songs.length} songs taken out` : `"${rows[0].several.song.title || "No title"}" taken out`, () => carryBack(move));
  await drawn;
});

// What goes for one song as for many: sign, words, what it does, whether it needs a connection.
const severalWays = (rows) => [
  ["playNext", "Play next", () => severalDo(rows, (songs) => addToQueue(songs, true))],
  ["playLast", "Add to queue", () => severalDo(rows, (songs) => addToQueue(songs, false))],
  ...severalThere(rows),
  ["listAdd", "Add to playlist", () => severalDo(rows, addToPlaylist), true],
  ...(severalListed(rows) ? [["out", "Take out of the playlist", () => severalOut(rows), true]] : []),
];

// "Play there" (there.js). Of a song of the past only the names are known, and it has none. What was picked is let go of once it plays,
// unless others were picked meanwhile.
function severalThere(rows) {
  if (!rows.length || rows.some((row) => row.several.past)) return [];
  const songs = rows.map((row) => row.several.song), was = several.rows;
  if (songs.length === 1) return thereRow(thereSong(songs[0]));
  return thereRow({ name: plural(songs.length, "song", "songs"), plays: "play", given: async (plays) => (await plays(songs)) && several.rows === was && severalLetGo() });
}

// Loves a song, or takes that back, where no key of its own says why it can't be: the player says it.
const loveOrSay = (song, on) => loveSong(song, on).catch((why) => saidForNow(String(why), REFUSED_STAYS, true));

// Where one song leads: in the menu of its row, and in the queue's. Not to the page that is on show.
const isOnShow = (kind, id) => pageIsFree() && here.kind === kind && here.id === id;
const songLeads = (song, cover, whole = async () => song) => [
  ...(hasVideo(song) ? [["video", "Watch the video", async () => openWatch(await whole(), { from: cover })]] : []),
  ...(song.album_id && !isOnShow("album", song.album_id) ? [["albums", "Go to the album", () => goTo({ kind: "album", id: song.album_id })]] : []),
  ...(song.artist_id && !isOnShow("artist", song.artist_id) ? [["artists", "Go to the artist", () => goTo({ kind: "artist", id: song.artist_id })]] : []),
  ...(lineUp ? [["radio", "Song radio", async () => songRadio(await whole())]] : []),
];

function severalMenu(row, at) {
  const picked = several.rows.has(row) ? severalPicked() : [], rows = picked.length > 1 ? picked : [row], { song, play, past } = row.several, title = row.querySelector(".track-title") || row;
  const ways = severalWays(rows).filter(([, , , online]) => lineUp || !online);
  if (rows.length > 1) return openEdit(title, plural(rows.length, "song", "songs"), [["play", "Play", () => severalPlay(rows)], ...ways, ["less", "Let them go", severalLetGo]], at);
  const pick = picked.length ? ["less", "Let it go", severalLetGo] : ["more", "Pick several", () => {
    several.last = row;
    severalPick(new Set([...several.rows, row]));
  }];
  // Of a song of the past it is not known whether it is loved. Only in a list of songs can it be picked: not beside the page, and
  // not in the band of Favorites.
  const heart = lineUp && !past ? [[song.loved ? "loved" : "love", song.loved ? "Take the heart back" : "Love", () => loveOrSay(song, !song.loved)]] : [];
  openEdit(title, `"${song.title || "No title"}"`, [["play", "Play", play], ...ways, ...heart, ...songLeads(song, row.querySelector(".cover"), async () => (await severalSongs([row]))[0]), ...(row.matches(".track") ? [pick] : [])], at);
}

// They play in the order they stand in, in the place of what was lined up.
const severalPlay = (rows) => severalDo(rows, async (songs) => {
  saidHere("");
  return (await playSongs(songs, 0)) !== false;
});

document.addEventListener("contextmenu", (event) => {
  const row = event.target.closest?.(".track, .absent, .yours-row, .fav-song");
  if (!row) return;
  event.preventDefault();
  // A finger that holds a song picks it, where it can be picked.
  if ((event.pointerType === "touch" && row.matches(".track")) || several.pull?.goes) return;
  // From the keyboard it comes without a place.
  const box = row.getBoundingClientRect(), at = event.clientX || event.clientY ? { x: event.clientX, y: event.clientY } : { x: box.left + 48, y: box.bottom };
  if (row.several) return severalMenu(row, at);
  // A song that is not here: what its own keys do, and no more. A key that says how things stand has its words for here in `inMenu`.
  const keys = [...row.querySelectorAll("button:enabled")].filter((key) => key.checkVisibility());
  if (keys.length) openEdit(keys[0], "this song", keys.map((key) => [key.dataset.sign || (key.matches(".link") ? "tray" : "want"), key.inMenu || (key.dataset.sign ? key.title : key.textContent).split(" · ")[0], () => key.click()]), at);
});

// ---- The bar

// Made when it is first needed. The wrapper is as wide as the page, and nobody feels it.
let severalFoot = null, severalBar = null;
function makeSeveralBar() {
  [severalFoot, severalBar] = [el("div", "several"), el("div", "several-bar")];
  severalFoot.id = "several";
  severalBar.setAttribute("role", "toolbar");
  severalBar.setAttribute("aria-label", "What to do with these songs");
  severalFoot.append(severalBar);
  byId("library").append(severalFoot);
}

function drawSeveral() {
  const many = several.rows.size, words = several.said?.words || (many ? plural(many, "song", "songs") : "");
  if (!severalFoot && !words) return;
  if (!severalFoot) makeSeveralBar();
  severalFoot.hidden = !words;
  if (!words) return severalBar.replaceChildren();
  const list = severalListed([...several.rows]), drawn = JSON.stringify([many > 0, list, severalThere([...several.rows]).length, Boolean(several.said?.undo)]);
  // Only the number changes while the hand still picks.
  if (severalBar.dataset.drawn !== drawn || !severalBar.children.length) {
    severalBar.dataset.drawn = drawn;
    const said = el("p", "several-said");
    said.setAttribute("role", "status");
    severalBar.replaceChildren(said, ...(many ? severalKeys(list) : several.said.undo ? [press("ma-btn", () => several.said?.undo(), "Undo")] : []));
  }
  severalBar.firstElementChild.textContent = words;
  severalBar.firstElementChild.classList.toggle("is-wrong", Boolean(several.said?.wrong));
}

function severalKeys(list) {
  const keys = severalWays([...several.rows]).filter(([sign]) => sign !== "out" || list).map(([sign, words, , online]) => {
    const key = press(`several-key several-${sign}${online ? " online-only" : ""}`, () => {
      const rows = severalPicked(), does = severalWays(rows).find(([one]) => one === sign)?.[2];
      if (typeof does === "object") openEdit(key, plural(rows.length, "song", "songs"), does);
      else does?.();
    });
    key.innerHTML = `<svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true">${SIGNS[sign]}</svg>`;
    key.append(el("span", "", words));
    key.title = words;
    return key;
  });
  const off = press("several-key several-off", severalLetGo);
  buttonIcon(off, "out", "Let go of them (Esc)");
  return [...keys, off];
}

// Says for a while what was done, with an Undo when there is one, and lets go of what was picked, unless it `keeps` them.
function severalSay(words, undo, { wrong = false, keeps = false } = {}) {
  clearTimeout(several.says);
  const said = { words, wrong, undo: undo && (() => {
    severalOver();
    undo();
  }) };
  several.said = said;
  if (keeps) drawSeveral();
  else severalLetGo();
  const goes = () => {
    if (several.said !== said) return;
    if (severalBar.matches(":hover, :focus-within")) return (several.says = setTimeout(goes, 1000));
    several.said = null;
    drawSeveral();
  };
  several.says = setTimeout(goes, undo ? SEVERAL_SAYS : SEVERAL_SAYS / 2);
}

// What came of something that was pressed on the page is said over it, or at its foot when the top is out of sight. Over Now
// playing the player says it.
function saidHere(words, wrong = false) {
  if (words && nowIsOpen()) return saidForNow(words, wrong ? REFUSED_STAYS : SEVERAL_SAYS / 2, wrong);
  // (on the map it has a place of its own, in sight)
  const below = words && byId("settings").hidden && here?.kind !== "orbits" && view.getBoundingClientRect().top < scroller().getBoundingClientRect().top;
  said("library-said", below ? "" : words, wrong);
  if (below) return severalSay(words, null, { wrong, keeps: true });
  if (words || several.said?.undo) return;
  several.said = null;
  drawSeveral();
}

// What was said last goes to the foot, where the hand is.
function saidAtFoot(undo) {
  const top = byId("library-said"), words = top.textContent || several.said?.words || "", wrong = top.textContent ? top.classList.contains("is-wrong") : Boolean(several.said?.wrong);
  said("library-said", "", false);
  severalSay(words, undo, { wrong });
}
