// The library: artists, albums, an album's songs, and what a search finds.
//
// Everything shown here is asked of the Rust side, which asks Navidrome. The page gets names and ids. It
// makes a cover's address from an id (media://...), and the Rust side answers that too.
//
// One thing is on show at a time, in the box with id "view". Where the person has been is kept as it was
// drawn, so Back puts it on show again without asking Navidrome, and at the place it was scrolled to.
//
// Asking again for what is on show (Ctrl+R, a press on Library while it is on show, Search pressed
// twice) does not draw it again unless something has changed. Each answer comes with a mark. The page sends
// the marks of what it shows back, and the Rust side says whether Navidrome's answer is still the same.
"use strict";

const view = byId("view");
// Where Back goes: what was on show before, each as it was drawn.
const trail = [];
// Where Forward goes: what Back left, the last of it first, until somebody goes anywhere new.
const ahead = [];
// The tabs and the whole lists as they were left, by their kind: `{place, nodes, title, scroll}`, as in `trail`. A press on one puts it back at once,
// and what is new is asked for behind it (Joey, Dec 27: "Clicking between tabs takes 1 second and is not instant").
const stood = new Map();
const STANDS = ["orbits", "explore", "library", "albums", "songs", "artists", "playlists", "favorites", "loved", "inbox", "history"];
// Everything that is drawn and out of sight.
const drawn = () => [...new Set([...trail, ...ahead, ...stood.values()])];

// How many pages Back and Forward keep as they were drawn, each way. ATLAS is open for weeks: what is further off is let go, and
// asked for again when somebody gets there (`returnTo`), as after an update of the pages.
const KEPT_DRAWN = 20;
function letsGo() {
  const near = new Set([here, ...[...trail.slice(-KEPT_DRAWN), ...ahead.slice(-KEPT_DRAWN), ...stood.values()].map((was) => was.place)]);
  for (const was of [...trail, ...ahead]) if (was.nodes && !near.has(was.place)) Object.assign(was, { nodes: null, place: bare(was.place) });
}

// What is on show, to be put back later. A tab is kept for the next press on it too.
function keepsShown() {
  const kept = { place: here, nodes: [...view.childNodes], title: byId("where").textContent, scroll: scroller().scrollTop };
  if (STANDS.includes(here.kind) && !here.id && !here.words && !hasImports(here)) stood.set(here.kind, kept);
  return kept;
}

// The tab of `place` as it was left, when it can stand there again. In the Inbox what waits to be imported comes first.
function stoodAs(place) {
  const was = stood.get(place.kind);
  if (!was || !samePlace(was.place, place) || (place.kind === "inbox" && !place.tab && trayWaits > 0 && was.place.tab !== "waiting")) return null;
  return was;
}

// Something of these kinds was changed since it was drawn: it is asked for again once it is back.
function stales(...kinds) {
  for (const { place } of drawn()) if (kinds.includes(place.kind)) place.stale = true;
}

// The first look at a tab since the start (`have` is null then): what this computer has of it, or else the answer. Where one
// is led to after a change (`leave`), only the answer will do.
async function atHand(place, given, have, what = place.kind) {
  const saved = !have && !place.anew && lineUp ? await tauri.core.invoke(what, { ...given, have: null, saved: true }) : null;
  return saved ? { ...saved, saved: true } : tauri.core.invoke(what, { ...given, have: have ? have[0] : null, saved: false });
}
// What is on show: { kind: "artists" }, { kind: "artist", id }, { kind: "albums", order }, { kind: "album", id }
// or { kind: "search", words }. Once it is drawn it also has `marks`, the marks that came with what is on
// show, and `empty`, the sentence that says nothing is there.
let here = null;
// What is being asked for again, so that pressing over and over asks once at a time: `{place, quiet, lit, more, done}`. `more` says that it
// was asked for once more meanwhile, and `done` is over once it is drawn.
let again = null;
// Counts what has been asked for, so an answer that comes late, for something left behind, is dropped.
let asked = 0;
// True when what `here` names is drawn and on show. False while it is being asked for, and after it failed.
let shown = false;
// In the new look what is on show stays until the next page answers, or the window would be black between the two: as in `trail`,
// and for STAYS ms at the most. Then the next one says itself what it waits for. Meanwhile `here` is the next one already:
// what is pressed goes by `here`, and what belongs to the page that is seen by `pageSeen`.
let stays = null, staysFor = 0;
const STAYS = 1000;
const pageSeen = () => (stays ? stays.place : here);
function endStay() {
  clearTimeout(staysFor);
  stays = null;
}
// Called just before what stayed is taken away. A menu of the player bar or the queue has nothing to do with it.
function stayIsOver() {
  if (!stays) return;
  endStay();
  drawSeen();
  severalOver();
  if (view.contains(editFrom)) closeEdit();
}
// True once a failed cover has been looked into for what is on show. One is enough to say why.
let coverTold = false;
// The search box, and the wait that starts a search a moment after the last key.
const searchBox = byId("search");
let typing = 0;

// What scrolls when the library is scrolled: the library's own box. In a narrow window the queue is under
// the library and the two scroll together, in the box around them. The window itself never scrolls.
function scroller() {
  const shown = nowIsOpen() ? byId("now") : byId("settings").hidden ? byId("library") : byId("settings");
  return getComputedStyle(shown).overflowY === "visible" ? byId("rest") : shown;
}

// The same for the library, also while Now playing or the Settings stand in its place.
const libraryScrolls = () => (getComputedStyle(byId("library")).overflowY === "visible" ? byId("rest") : byId("library"));

// Makes an element with a class and, if given, text.
function el(tag, className, text) {
  const made = document.createElement(tag);
  if (className) {
    made.className = className;
  }
  if (text !== undefined && text !== null) {
    made.textContent = String(text);
  }
  return made;
}

// A button that is not a bracket button: a name, an album, a song.
function press(className, onPress, text) {
  const made = el("button", className, text);
  made.type = "button";
  made.addEventListener("click", onPress);
  return made;
}

// A key that is one of several, or that switches something: whether it is the one, for the eye and for a screen reader.
function lightKey(key, on) {
  key.classList.toggle("is-on", Boolean(on));
  key.setAttribute("aria-pressed", String(Boolean(on)));
}

// The orders a list can be in, a key for each. Another order takes this page's place: Back does not walk through orders.
function orderKeys(orders, now, place) {
  const line = el("div", "line");
  for (const [order, label] of orders) {
    const key = press("ma-btn", () => go({ ...place, order }, false), label);
    key.classList.toggle("is-on", order === now);
    line.append(key);
  }
  return line;
}

// A field to type in. `more` is what else it has: a placeholder, a value, the most it takes.
function textField(label, more, className = "field") {
  const field = Object.assign(el("input", className), { type: "text", autocomplete: "off", spellcheck: false }, more);
  field.setAttribute("autocapitalize", "off");
  field.setAttribute("autocorrect", "off");
  field.setAttribute("aria-label", label);
  return field;
}

// Everything of one kind, on show and on the pages that are kept for Back.
const everywhere = (selector) => [view, ...drawn().flatMap((was) => was.nodes || [])].flatMap((node) => [...node.querySelectorAll(selector)]);

// What a press asks for: the key rests until it is done. A refusal is said, and nothing changes.
async function does(key, act) {
  key.disabled = true;
  try {
    await act();
  } catch (why) {
    said("library-said", String(why), true);
  }
  key.disabled = false;
}

// Play, Shuffle and Play Last for the songs of `name`, and Play there. `pressed` turns what a key does with
// songs into what its press does.
function playKeys(name, from, pressed) {
  return [...[
    ["play", "Play", (all) => playSongs(all, 0, from)],
    ["shuffle", "Shuffle", async (all) => {
      if ((await playSongs(all, Math.floor(Math.random() * all.length), from)) !== false) setShuffle(true);
    }],
    ["playLast", "Play Last", (all) => addToQueue(all, false)],
  ].map(([icon, label, act]) => {
    const key = press(`ma-icon${icon === "play" ? " is-main" : ""}`, pressed(act));
    buttonIcon(key, icon, `${label} · ${name}`);
    return key;
  }), thereKey({ name, given: (plays) => pressed((all) => plays(all, from))() })];
}

// Puts the keyboard on something it does not stop at by itself, so that the next Tab goes on from there.
function focusOn(node) {
  node.tabIndex = -1;
  node.addEventListener("blur", () => node.removeAttribute("tabindex"), { once: true });
  node.focus({ preventScroll: true });
}

// Where a cover is asked for. An id goes into an address with every mark that means something there written out
// of the way. `turn` is a mark of when it last changed, for a cover that keeps its id when it does (a playlist's).
const coverAddress = (id, turn) => `/cover/${encodeURIComponent(id)}/400${turn ? `/v${turn}` : ""}`;

// A cover by its id, or an empty square when there is none. It is asked for only once it comes near view. With the
// `album` it is of, it moves when that album's cover does (moving.js).
function coverImage(id, turn, album) {
  const picture = el("img", "cover");
  picture.alt = "";
  picture.loading = "lazy";
  picture.decoding = "async";
  if (!id) {
    picture.classList.add("is-missing");
    return picture;
  }
  const path = coverAddress(id, turn);
  picture.addEventListener("error", () => coverFailed(picture, path));
  picture.src = mediaBase + path;
  if (album) coverMoves(picture, album);
  return picture;
}

const songCover = (song) => coverImage(song.cover, 0, song.album_id);

// A cover that is drawn large. The small one is there first: the grid it was pressed in has mostly fetched it. The
// picture as it is in the library takes its place once it is ready to be shown.
const wholeAddress = (id, turn) => `/cover/${encodeURIComponent(id)}/whole${turn ? `/v${turn}` : ""}`;

function largeCover(id, turn) {
  const small = coverImage(id, turn);
  small.loading = "eager";
  if (id) wholeCover(id, turn).then((whole) => whole && small.replaceWith(whole));
  return small;
}

// The picture as it is, ready to be shown, or null when it can't be had: the small one stays then.
async function wholeCover(id, turn) {
  const whole = el("img", "cover");
  whole.alt = "";
  whole.src = mediaBase + wholeAddress(id, turn);
  return whole.decode().then(() => whole, () => null);
}

// A page is not told why a picture failed. The Rust side can say what it answers for that address.
async function coverFailed(picture, path) {
  picture.classList.add("is-missing");
  if (!lineUp || coverTold || !picture.isConnected) {
    return;
  }
  coverTold = true;
  let why;
  try {
    why = await tauri.core.invoke("look", { path });
  } catch (failed) {
    why = String(failed);
  }
  if (picture.isConnected) {
    said("library-said", `A cover did not load. Asked again by command, the Rust side answers: ${why}`, true);
  }
}

function plural(count, one, many) {
  return `${count} ${count === 1 ? one : many}`;
}

// One album in a grid: its cover, its name, and under it the artist (when asked for) and the year.
function albumCard(album, withArtist) {
  const card = press("card", () => go({ kind: "album", id: album.id }));
  card.dataset.album = album.id;
  const under = [withArtist ? album.artist : "", album.year].filter(Boolean).join(" · "), title = el("span", "card-title", album.title || album.name || "No name");
  if (album.disambig) title.replaceChildren(el("span", "", title.textContent), " ", el("span", "disambig", album.disambig));
  card.classList.toggle("is-loved", Boolean(album.loved));
  card.append(
    coverImage(album.cover, 0, album.id),
    title,
    el("span", "small", under),
    factsLine("album", album.facts, [["genres", "genres"], ["songs", "songs"], ["plays", "plays"]]),
  );
  // How many of its songs are what was looked for, when not all are (formats.js).
  if (album.some) card.children[2].after(el("span", "small", album.some));
  return card;
}

// Adds songs to the queue, right after the current one (`next`) or at the end, and says so, and how many of them it was when the
// others need a connection. A refusal is said by `change`. True when they were added and that was said.
async function addToQueue(songs, next) {
  const many = songs.length;
  if (!lineUp) {
    songs = await savedSongs(songs);
    if (!songs.length) return false;
  }
  if (await addSongs(songs, next)) {
    const some = songs.length < many;
    saidHere(`${some ? `${songs.length} of ` : ""}${plural(many, "song", "songs")} added to the queue${next ? ", to play next" : ""}.${some ? " The others need a connection." : ""}`);
    return true;
  }
  return false;
}

// Song Radio: the song plays, or plays on, and songs like it by genre and tempo take the place of what was lined up.
async function songRadio(song) {
  if (!lineUp || radioFor) return;
  radioFor = song.id;
  const done = asking();
  const from = { kind: "radio", id: song.id, name: `${song.title || "No title"} radio`, cover: song.cover };
  farBack();
  await change(tauri.core.invoke("song_radio", { id: song.id, from }));
  done();
  radioFor = null;
}
let radioFor = null;

// A row of `songRow` with a key of its own at its end, in place of the one that adds the song to any playlist.
function ownKey(row, key) {
  row.querySelector('[data-sign="listAdd"]').remove();
  row.append(key);
}

// Something on show, or for the queue, is asked for: the light under the tabs runs until what this answers with is called, and only
// over the page it is for.
const asks = [];
function asking() {
  const page = here, light = () => byId("asking").classList.toggle("is-on", asks.includes(here));
  asks.push(page);
  light();
  return () => {
    asks.splice(asks.indexOf(page), 1);
    light();
  };
}

// A press on the row plays the song, and so does its menu (several.js).
function pressPlays(row, song, play, about) {
  const plays = () => (!lineUp && !savedIds.has(song.id) ? said("library-said", "This song needs a connection.", false) : play());
  row.addEventListener("click", plays);
  isSong(row, song, { play: plays, ...about });
}

// One song in a list: its number (or none), title, who, its heart, what kind of file, how long, and four small
// keys that add it to the queue or to a playlist, or play songs like it. Pressing the row anywhere else does `play`. The title is a button, so the row
// can be reached and pressed from the keyboard.
function songRow(song, number, who, play) {
  const row = el("div", "track");
  // The id lets the player mark this row while the song plays.
  row.dataset.song = song.id;
  markFiles();
  pressPlays(row, song, play);
  const title = el("button", "track-title", song.title || "No title");
  title.type = "button";
  const next = press("mini", (event) => {
    event.stopPropagation();
    addToQueue([song], true);
  });
  const last = press("mini", (event) => {
    event.stopPropagation();
    addToQueue([song], false);
  });
  const list = press("mini online-only", (event) => {
    event.stopPropagation();
    addToPlaylist([song]);
  });
  const radio = press("mini online-only", (event) => {
    event.stopPropagation();
    songRadio(song);
  });
  for (const [key, icon, label] of [[next, "playNext", "Next"], [last, "playLast", "Add to queue"], [list, "listAdd", "Add to playlist"], [radio, "radio", "Song radio"]]) {
    buttonIcon(key, icon, label + " · " + title.textContent);
  }
  const name = el("div", "track-name");
  name.append(title, factsLine("song", song.facts, [["genres", "genres"], ["tempo", "tempo"], ["bitrate", "rate"], ["plays", "plays"], ["size", "size"], ["year", "year"]]));
  row.append(
    el("span", "ma-data track-number", number),
    name,
    el("span", "small track-artist", who),
    songHeart(row, song),
    el("span", "ma-data track-rate", song.readout),
    el("span", "ma-data track-time", song.seconds ? clock(song.seconds) : ""),
    next,
    last,
    list,
    radio,
  );
  keyOf(row);
  return row;
}

// A song in a list of songs from everywhere: its cover stands where an album's songs have their number.
function songOfAny(song, play) {
  const row = songRow(song, "", [song.artist, song.album].filter(Boolean).join(" · "), play);
  row.classList.add("has-cover");
  row.firstElementChild.replaceWith(songCover(song));
  return row;
}

// The same with its number in front of the cover, where the order counts: in playlists and in the daily mix (Joey, Dec 30, 2026).
function numberedSong(song, number, who, play) {
  const row = songRow(song, number, who, play);
  row.classList.add("has-cover", "has-number");
  row.firstElementChild.after(songCover(song));
  return row;
}

// What a list can show beside a name. Each is switched on and off in the menu under Show, which has the lists of
// the page it is opened on and no others. The choice is kept for the next time the app is opened. Everything is in the page from the start, and the stylesheet
// shows what is switched on, so a switch draws nothing again.
const SHOWS = [
  ["Songs", [["song-genres", "Genres"], ["song-tempo", "BPM and key"], ["song-rate", "Sample rate and bitrate"], ["song-plays", "Plays"], ["song-loved", "Loved"], ["song-size", "Download size"], ["song-year", "Year"]]],
  ["Albums", [["album-genres", "Genres"], ["album-plays", "Plays"], ["album-songs", "How many songs"], ["album-loved", "Loved"]]],
];
// The lists each kind of page has. A page that is not here has nothing to choose, and no key for it.
const LISTS_ON = {
  artists: ["Artists"], songs: ["Songs"], album: ["Songs", "Absent"], person: ["Songs"], playlist: ["Songs", "Absent"], mix: ["Songs"], thisday: ["Songs", "Absent"], vibe: ["Songs"], chain: ["Songs"], smart: ["Songs"], albums: ["Albums"], artist: ["Songs", "Albums"],
  explore: ["Albums"], favorites: ["Albums"], loved: ["Songs"], search: ["Songs", "Albums"], playlists: ["Playlists"],
};
const SHOWN_AT_FIRST = ["song-rate", "song-loved", "album-loved"];
let shows = new Set(SHOWN_AT_FIRST);
try {
  const kept = JSON.parse(localStorage.getItem("shows"));
  if (Array.isArray(kept)) {
    shows = new Set(kept);
  }
} catch (unused) {
  // Nothing was kept, or it can't be read: what is shown at first.
}

// AudioMuse's playlists are left out by the Rust side, so that the folders count right: this switch asks again.
let audiomuseShown = keptChoice("audiomuse-playlists") !== "hidden";

function keepChoice(name, value) {
  try {
    localStorage.setItem(name, value);
  } catch (why) {
    note(`page: what lists show could not be kept for next time. ${why}`);
  }
}

function drawShows() {
  for (const [, all] of SHOWS) {
    for (const [name] of all) {
      byId("library").classList.toggle(`shows-${name}`, shows.has(name));
    }
  }
}

// Something to switch on and off: its name, a line under it when it needs one, and the switch at the right.
function switchRow(words, on, change, more) {
  const row = el("label", "switch-row");
  const box = el("input", "switch");
  box.type = "checkbox";
  box.setAttribute("role", "switch");
  box.checked = on;
  box.addEventListener("change", () => change(box.checked));
  // Space plays and pauses, wherever the keyboard is. Enter works the switch.
  box.addEventListener("keydown", (event) => event.key === "Enter" && box.click());
  const name = el("span", "switch-name", words);
  if (more) name.append(el("span", "small", more));
  row.append(name, box);
  return row;
}

function fillShowsMenu(kinds) {
  byId("shows-menu").replaceChildren();
  const column = (kind, rows) => {
    const part = el("div", "menu-part");
    part.append(el("p", "ma-label", `${kind} show`), ...rows);
    byId("shows-menu").append(part);
  };
  for (const [kind, all] of SHOWS.filter(([name]) => kinds.includes(name))) {
    column(kind, all.map(([name, words]) => switchRow(words, shows.has(name), (on) => setShow(name, on))));
  }
  if (kinds.includes("Absent") && view.querySelector(".absent")) column({ album: "Albums", thisday: "Years" }[pageSeen().kind] || "Playlists", [absentSwitch()]);
  if (kinds.includes("Artists")) column("Artists", [switchRow("Photos", photosShown, setPhotos)]);
  if (kinds.includes("Playlists")) column("Playlists", [switchRow("AudioMuse playlists", audiomuseShown, setAudiomuse), switchRow("Your months", monthsShown, setMonths)]);
}

// What lists show, as it is set in their own menu and in the settings (settings.js).
function setShow(name, on) {
  if (on) shows.add(name);
  else shows.delete(name);
  drawShows();
  keepChoice("shows", JSON.stringify([...shows]));
  drawSettings();
}

function setPhotos(on) {
  photosShown = on;
  keepChoice("artist-photos", on ? "shown" : "hidden");
  // The artists are the same ones: what is on show is drawn again all the same, and so is a Library that is kept.
  drawAnew("artists", "library");
}

function setAudiomuse(on) {
  audiomuseShown = on;
  keepChoice("audiomuse-playlists", on ? "shown" : "hidden");
  playlistsChanged();
  drawAnew("playlists");
}

function setMonths(on) {
  monthsShown = on;
  keepChoice("months", on ? "shown" : "hidden");
  playlistsChanged();
  drawAnew("playlists");
}

// Draws the page that is on show, or under the settings, again although it would be told the same.
function drawAnew(...kinds) {
  for (const { place } of drawn()) if (kinds.includes(place.kind)) Object.assign(place, { stale: true, marks: [] });
  if (!here || !kinds.includes(here.kind)) return;
  here.marks = [];
  refresh();
}

function openShows(open) {
  if (open) fillShowsMenu(LISTS_ON[pageSeen().kind] || []);
  byId("shows-menu").hidden = !open;
  byId("shows").setAttribute("aria-expanded", String(open));
  byId("shows").classList.toggle("is-on", open);
}

drawShows();
byId("shows").addEventListener("click", () => openShows(byId("shows-menu").hidden));
// A press anywhere else, or Esc, closes the menu.
document.addEventListener("pointerdown", (event) => {
  if (!byId("shows-menu").hidden && !event.target.closest(".where")) {
    openShows(false);
  }
});
document.addEventListener("keydown", (event) => {
  if (event.key === "Escape" && !byId("shows-menu").hidden) {
    openShows(false);
    byId("shows").focus();
  }
});

// The small line under a name: each fact in its turn. The stylesheet shows the ones switched on.
function factsLine(kind, facts, names) {
  const line = el("span", "facts ma-data");
  for (const [fact, under] of names) {
    if (facts && facts[fact]) {
      line.append(el("span", `fact is-${kind}-${under}`, facts[fact]));
    }
  }
  return line;
}

// The key each song is in, by the song's id. Atlas knows them, and is asked once after the sign-in.
let songKeys = {};

function keyOf(row) {
  const key = songKeys[row.dataset.song];
  const line = row.querySelector(".facts");
  if (key && line && !line.querySelector(".is-key")) {
    const fact = el("span", "fact is-song-tempo is-key", key);
    const after = line.querySelector(".is-song-tempo") || line.querySelector(".is-song-genres");
    if (after) {
      after.after(fact);
    } else {
      line.prepend(fact);
    }
  }
}

async function openKeys() {
  try {
    songKeys = await tauri.core.invoke("song_keys");
    note(`keys of songs: ${Object.keys(songKeys).length} from Atlas`);
    view.querySelectorAll(".track[data-song]").forEach(keyOf);
  } catch (why) {
    note(`keys of songs: none. ${why}`);
  }
}

// The line above one kind of thing a search found: "Albums · 24, the first ones. More words find fewer."
function foundLabel(kind, count, more) {
  return el("p", "ma-label", more ? `${kind} · the first ${count}. More words find fewer.` : `${kind} · ${count}`);
}

// How far before the end of a whole list the next part of it is asked for.
const NEXT_PART = "1600px";

// How many parts of it are asked for again, one question to Navidrome each. What is further down stays as it came.
const PARTS_AGAIN = 20;

// A whole list of the library: `place.kind` is the command for a part of it. The next part comes by itself when the end comes near,
// and from More when that went wrong. `look` says how it is drawn.
//
// What is on show of it is kept in `place.list`. Asked for again, it is told its first parts (`PARTS_AGAIN`, `list_again`), and draws only
// those that are another: it stays as long as it was, and where it was.
async function wholeList(place, have, look) {
  if (have && place.list) {
    const first = have.slice(0, PARTS_AGAIN), got = await tauri.core.invoke("list_again", { list: place.kind, order: place.order, have: first });
    if (got.same) return null;
    place.list.again(got.parts, first.length);
  } else {
    const got = await tauri.core.invoke(place.kind, { order: place.order, from: 0, have: null });
    place.list = listOf(place, look);
    place.list.draw([got]);
  }
  return place.list.told();
}

function listOf(place, look) {
  const box = el("div", look.box), orders = orderKeys(look.orders, place.order, { kind: place.kind }), more = press("ma-btn", () => longer(true), "More");
  // The parts on show, as they were told: `{mark, page}`, with what they have put in the page (`things` and their `nodes`).
  let parts = [], asks = false, eye = null;
  const next = () => parts.at(-1)?.page.next ?? null;
  const ids = (some) => some.flatMap(({ things }) => things.map(({ id }) => id));
  const marks = () => parts.map(({ mark }) => mark);

  // These are the parts now. The ones that are drawn already stay as they are.
  function draw(all) {
    const held = box.contains(document.activeElement);
    for (const { nodes } of parts) if (!all.some((part) => part.nodes === nodes)) for (const node of nodes) node.remove();
    parts = all;
    const had = new Set(ids(parts.filter(({ nodes }) => nodes)));
    for (const part of parts.filter(({ nodes }) => !nodes)) {
      // What came into the library meanwhile has moved the others on. What is on show already does not come twice.
      part.things = part.page[place.kind].filter(({ id }) => !had.has(id) && had.add(id));
      part.nodes = part.things.map((thing) => look.thing(thing, list));
      const after = parts.slice(parts.indexOf(part) + 1).find(({ nodes }) => nodes?.length);
      const some = document.createDocumentFragment();
      some.append(...part.nodes);
      box.insertBefore(some, after ? after.nodes[0] : null);
    }
    if (held && !box.contains(document.activeElement)) focusOn(view);
    more.hidden = next() === null;
    eye?.disconnect();
    eye = more.hidden ? null : onceNear(more, () => longer(false), NEXT_PART);
    markPlaying();
  }

  async function longer(pressed) {
    const last = parts.at(-1), from = next(), began = performance.now();
    if (asks || from === null) return;
    asks = more.disabled = true;
    try {
      const got = await tauri.core.invoke(place.kind, { order: place.order, from, have: null });
      // The end of it may be another one by now (`again`).
      if (parts.at(-1) === last) {
        draw([...parts, got]);
        place.marks = marks();
        note(`page: ${got.page[place.kind].length} more ${place.kind} after ${from}${pressed ? ", More was pressed" : ""}, answered in ${Math.round(performance.now() - began)} ms`);
      }
      if (pressed && box.isConnected) said("library-said", "", false);
    } catch (why) {
      note(`page: the ${place.kind} after ${from} did not come. ${why}`);
      if (pressed && box.isConnected) said("library-said", String(why), true);
    }
    asks = more.disabled = false;
  }

  const list = {
    draw,
    // The first `many` parts were asked for again. What has come behind them since stays, unless the list ends before it now.
    // (WebKit goes to the top when all the rows are others: how far down it is, is read before that, and put back)
    again: (told, many) => {
      const top = scroller().scrollTop;
      draw([...told.map((part, at) => (part.same ? parts[at] : part)), ...(told.length === many ? parts.slice(many) : [])]);
      if (here === place && shown) scroller().scrollTop = top;
    },
    things: () => parts.flatMap(({ things }) => things),
    next,
    told: () => ({ title: look.title(parts[0].page), nodes: [orders, box, more], empty: box.children.length ? "" : look.empty, marks: marks() }),
  };
  return list;
}

// How each kind of thing is asked for and drawn. Each hands back a title for the top line, what to put on
// show, a sentence to say when there is nothing to show, and the marks that came with the answer. With
// `have`, the marks of what is on show already, each hands back null when nothing has changed.
const places = {
  // Both are in playlists.js.
  playlists: (place, have) => playlistsPlace(place, have),
  playlist: (place, have) => playlistPlace(place, have),
  // imports.js.
  import: (place) => importPlace(place),
  orbits: (place, have) => orbitPlace(place, have),
  // And these in explore.js.
  explore: (place, have) => explorePlace(place, have),
  // The two of favorites.js, history.js, inbox-page.js, and the two of inbox.js.
  favorites: (place, have) => favoritesPlace(place, have),
  loved: (place, have) => lovedPlace(place, have),
  history: (place, have) => historyPlace(place, have),
  inbox: (place, have) => inboxPlace(place, have),
  soulseek: (place, have) => trayPlace(place, have),
  review: (place, have) => trayPlace(place, have),
  mix: (place, have) => mixPlace(place, have),
  // This one is in thisday.js.
  thisday: (place, have) => thisDayPlace(place, have),
  // This one is in vibe.js.
  vibe: (place, have) => vibePlace(place, have),

  // This one is in artists.js, and the page that leads to it in shelves.js.
  artists: (place, have) => artistsPlace(place, have),
  library: (place, have) => libraryPlace(place, have),

  // This one is in people.js.
  person: (place, have) => personPlace(place, have),
  // This one is in chain.js.
  chain: (place, have) => chainPlace(place, have),
  // This one is in smart.js.
  smart: (place, have) => smartPlace(place, have),

  // This one is in reimport.js.
  reimport: (place, have) => reimportPlace(place, have),
  // This one is in artist.js.
  artist: (place, have) => artistPlace(place, have),

  albums: (place, have) => wholeList(place, have, {
    orders: [["newest", "Added last"], ["name", "A to Z"], ["artist", "By artist"]], box: "grid", thing: (album) => albumCard(album, true),
    title: () => "Albums", empty: "Navidrome lists no albums.",
  }),

  // Every song. Pressing one lines up the songs on show and starts there. The Rust side lines up the rest of that order behind them.
  songs: (place, have) => wholeList(place, have, {
    orders: [["title", "A to Z"], ["artist", "By artist"], ["newest", "Added last"], ["plays", "Most played"]], box: "tracks",
    thing: (song, list) => songOfAny(song, () => {
      const songs = list.things(), from = list.next();
      playSongs(songs, songs.indexOf(song), { kind: "songs", id: place.order, name: "Songs" }, from === null ? null : { order: place.order, from });
    }),
    title: ({ total }) => (total ? `Songs · ${total.toLocaleString("en-US")}` : "Songs"), empty: "Navidrome lists no songs.",
  }),

  async album(place, have) {
    const told = tauri.core.invoke("album_story", { id: place.id });
    told.catch(() => {});
    const got = await tauri.core.invoke("album", { id: place.id, have: have ? have[0] : null });
    if (got.same) {
      place.whole?.ask();
      return null;
    }
    const album = got.page;
    const about = el("div", "about");
    about.append(el("h2", "display-m", album.title || album.name || "No name"));
    if (album.disambig) about.append(el("p", "disambig", album.disambig));
    if (album.artist) {
      if (album.artist_id) {
        about.append(press("link", () => go({ kind: "artist", id: album.artist_id }), album.artist));
      } else {
        about.append(el("p", "body", album.artist));
      }
    }
    const facts = el("p", "ma-data", [album.year, plural(album.tracks.length, "song", "songs"), album.seconds ? clock(album.seconds) : ""].filter(Boolean).join("  //  "));
    about.append(facts);
    const songs = songsOf(album);
    const from = { kind: "album", id: album.id, name: album.name, cover: album.cover };
    const head = el("div", "album-head release"), page = { place, album, head };
    if (songs.length) {
      about.append(signKeys([
        ["play", "Play", () => playSongs(songs, 0, from)],
        loveKey("album", album),
        ["playNext", "Play Next", () => addToQueue(songs, true)],
        ["playLast", "Play Last", () => addToQueue(songs, false)],
        ["listAdd", "Add to playlist", () => addToPlaylist(songs), "online"],
        el("i", "keys-line online-only"),
        albumSetKey(page),
      ], { name: album.title || album.name || "No name", given: (plays) => plays(songs, from) }));
    }
    const sleeve = el("div", "release-cover");
    sleeve.append(largeCover(album.cover));
    head.append(sleeve, about);

    const rows = el("div", "tracks album-songs");
    let disc;
    for (const song of songs) {
      if (album.discs > 1 && song.disc !== disc) {
        disc = song.disc;
        rows.append(el("p", "ma-label", disc ? `Disc ${disc}` : "No disc number"));
      }
      // Pressing a song lines the whole album up and starts at that song.
      rows.append(songRow(song, song.track, song.artist && song.artist !== album.artist ? song.artist : "", () => playSongs(songs, songs.indexOf(song), from)));
    }
    // The songs of its release that are not here come in behind it (absent.js).
    place.whole = null;
    const under = el("div", "absent-told whole-told"), none = el("div", "absent-told whole-none"), whole = songs.length ? wholeAlbum({ place, album, facts, rows, songs, under, none }) : null;
    const story = el("div", "story-place");
    await Promise.all([storyPlace(told, `the album ${album.name}`, story), have && whole?.soon()]);
    const light = (page.light = sleeveLight(place.id, head));
    lightFrom(light, lightCovers([album]));
    albumSetOn(page);
    return { title: "Album", nodes: [light, head, under, story, rows, none], empty: album.tracks.length ? "" : "Navidrome lists no songs on this album.", marks: [got.mark] };
  },

  async search(place, have) {
    // The lyrics are Atlas's to look through. When that takes a while they come in behind the rest (lines.js).
    const late = (count) => {
      if (!count) return;
      place.empty = "";
      if (here === place && shown && byId("library-said").textContent.startsWith("Nothing found")) said("library-said", "", false);
      if (here === place) markPlaying();
    };
    const asked = have ? null : foundLines(place.words.trim(), late);
    const got = await tauri.core.invoke("search", { words: place.words, have: have ? have[0] : null });
    if (got.same) {
      return null;
    }
    const found = got.page, lines = await (asked || foundLines(place.words.trim(), late));
    const nodes = [];
    if (found.artists.length) {
      nodes.push(foundLabel("Artists", found.artists.length, found.more.artists), artistNames([{ letter: "", artists: found.artists }])[1]);
    }
    if (found.albums.length) {
      const grid = el("div", "grid");
      for (const album of found.albums) {
        grid.append(albumCard(album, true));
      }
      nodes.push(foundLabel("Albums", found.albums.length, found.more.albums), grid);
    }
    if (found.songs.length) {
      const rows = el("div", "tracks");
      for (const song of found.songs) {
        // A song that was found plays alone, in the queue's place.
        rows.append(songOfAny(song, () => playSongs([song], 0)));
      }
      nodes.push(foundLabel("Songs", found.songs.length, found.more.songs), rows);
    }
    // The songs and the albums that are what the words say of files (formats.js).
    if (found.form) nodes.push(...formPart(found.words, found.form));
    // Under a long list the way to the lyrics is on top.
    if (nodes.length) nodes.unshift(lines.jump);
    const empty = nodes.length || lines.box.querySelector(".track") ? "" : found.words ? `Nothing found for "${found.words}".` : "Type something to search for.";
    nodes.push(lines.box);
    if (found.words) {
      const further = press("ma-btn online-only", () => soulseekFor({ words: found.words }), "Search Soulseek for it");
      nodes.push(further);
    }
    return { title: found.words ? `Search · ${found.words}` : "Search", nodes, empty, marks: [got.mark] };
  },
};

// True when two places are the same place. The Inbox without a tab named is the one that is open, whatever tab it is on.
function samePlace(one, other) {
  const tab = one.tab === other.tab || (one.kind === "inbox" && !(one.tab && other.tab));
  return one.kind === other.kind && one.id === other.id && tab && one.order === other.order && one.words === other.words;
}

// What is said while it is asked for.
const waitingFor = (place) => (!lineUp ? "Opening saved copy." : { orbits: "Loading your library…", history: "Getting what you listened to…", inbox: "Asking Atlas.", soulseek: "Asking Soulseek.", reimport: "Asking the NAS.", review: "Opening the folder.", import: "Asking Atlas." }[place.kind] || "Asking Navidrome.");

// Goes somewhere. With `keep`, what is on show now is kept for Back. Going to what is on show already (a
// press on its tab, or on the order the albums are in) goes to its top and asks whether anything has changed.
// It is not drawn again, and Back does not come back to it. From the Settings there is no page that could stay (`pageOn`).
async function go(place, keep = true, pageOn = byId("settings").hidden) {
  const mayStay = refreshOn && pageOn && place.kind !== "orbits";
  closeSettings();
  if (here && shown && samePlace(here, place)) {
    scroller().scrollTop = 0;
    return refresh();
  }
  // What was pressed is still there to be pressed again.
  if (keep && mayStay && stays && samePlace(here, place)) return;
  // To the page that is still seen: it is not left after all.
  if (stays && samePlace(stays.place, place)) {
    if (trail.at(-1) === stays) trail.pop();
    putBack(stays, 0);
    return refresh();
  }
  // Another order of it takes its place, and not that of what was asked for. More that is typed takes the place of the search
  // that is asked for, and not of the one that is seen.
  const isKin = (one) => one.kind === place.kind && one.id === place.id;
  if (!keep && stays && trail.at(-1) === stays && isKin(stays.place) && !isKin(here)) trail.pop();
  clearTimeout(typing);
  // The same kind of thing taking the place of what is on show (one search after another, another order of
  // albums, a refresh): what is on show stays until this one answers.
  const another = !keep && pageSeen()?.kind === place.kind && !trail.includes(stays);
  if (place.kind !== "search") {
    searchBox.value = "";
  }
  ahead.length = 0;
  let last = stays;
  // Only what was drawn is kept for Back. A place that was still being asked for, or that failed, is not.
  if (here && shown) {
    last = keepsShown();
    if (keep) trail.push(last);
  } else if (keep && stays && !trail.includes(stays)) trail.push(stays);
  const before = keep && stoodAs(place);
  if (before) {
    const from = performance.now(), { saved, stale } = before.place;
    thisDayUp(before);
    putBack(before, 0);
    followMoving();
    timed(`${here.kind} stood there still`, from);
    // (the map is the whole library: it is asked for again only when something was changed, or after a while)
    if (here.kind === "orbits" && !saved && !stale && !mapIsOld(here)) return;
    here.stale = false;
    return refresh(Boolean(saved), here.kind !== "orbits");
  }
  endStay();
  if (mayStay) stays = last;
  here = place;
  shown = false;
  asked += 1;
  const mine = asked;
  coverTold = false;
  byId("asking").classList.toggle("is-on", asks.includes(here));
  drawBack();
  const waits = () => {
    if (!another) {
      byId("where").textContent = "";
      view.replaceChildren();
    }
    said("library-said", waitingFor(place), false);
  };
  if (!stays) waits();
  else staysFor = setTimeout(() => {
    stayIsOver();
    waits();
  }, STAYS);
  const from = performance.now();
  try {
    const made = await places[place.kind](place);
    if (mine !== asked) {
      return;
    }
    const answered = performance.now();
    stayIsOver();
    byId("where").textContent = made.title;
    // (the first page can be there before artist.js is read: nothing is lit then)
    const lit = refreshOn && view.querySelector(":scope > .sleeve-light.is-lit");
    if (lit) lightGoesOn(lit, made.nodes);
    view.replaceChildren(...made.nodes);
    said("library-said", made.empty, false);
    place.marks = made.marks;
    place.empty = made.empty;
    place.answered = answered;
    shown = true;
    // What is new starts at its top, also when Now playing or the Settings were opened over it meanwhile.
    scroller().scrollTop = nowScrolledTo = scrolledTo = 0;
    markPlaying();
    followMoving();
    timed(`go to ${place.kind}: ${made.saved ? "had it saved" : "answered"} in ${Math.round(answered - from)} ms`, answered);
    // What is on show came from this computer: Navidrome is asked behind it. While the line is down that waits for
    // the line (`refreshLibrary`).
    place.saved = Boolean(made.saved);
    if (made.saved && lineUp) refresh(true, place.kind !== "orbits");
  } catch (why) {
    if (mine === asked) {
      stayIsOver();
      // What was left on show is not what was asked for now.
      byId("where").textContent = "";
      view.replaceChildren();
      said("library-said", String(why), true);
    }
  }
}

// Called by the player bar. Goes to an artist or an album, unless that is what is on show already.
function goTo(place) {
  const pageOn = byId("settings").hidden;
  closeSettings();
  if (here && shown && here.kind === place.kind && here.id === place.id && (here.words || "") === (place.words || "")) {
    return;
  }
  go(place, true, pageOn);
}

// Puts something on show again as it was drawn.
function putBack(was, scroll) {
  // It may be there still, when it had only stayed until the next one was there.
  const isThere = was.nodes.length === view.childNodes.length && was.nodes.every((node, at) => node === view.childNodes[at]);
  endStay();
  here = was.place;
  shown = true;
  searchBox.value = here.kind === "search" ? here.words : "";
  asked += 1;
  coverTold = false;
  byId("asking").classList.toggle("is-on", asks.includes(here));
  drawBack();
  byId("where").textContent = was.title;
  if (!isThere) view.replaceChildren(...was.nodes);
  markFiles();
  said("library-said", here.empty || "", false);
  markPlaying();
  scroller().scrollTop = scroll;
}

// Puts back what was on show before, as it was drawn and where it was scrolled to.
function back() {
  if (!byId("settings").hidden || nowIsOpen()) {
    closeSettings();
    return;
  }
  returnTo(trail, ahead);
}

// And what Back left.
function forward() {
  if (byId("settings").hidden && !nowIsOpen()) returnTo(ahead, trail);
}

// Puts on show the last of `from`. What is on show now is kept in `to`.
function returnTo(from, to) {
  const was = from.pop();
  if (!was) {
    return;
  }
  if (!was.nodes) {
    // It was drawn by the page before this one (updates.js), or so long ago that it was let go. It is asked for again.
    const left = here && shown ? [keepsShown()] : [], on = [...ahead];
    go(was.place, false).then(() => {
      if (here === was.place) scroller().scrollTop = was.scroll;
    });
    // (going anywhere new takes what Back left away)
    ahead.push(...on);
    to.push(...left);
    drawBack();
    return;
  }
  const began = performance.now();
  clearTimeout(typing);
  if (here && shown) to.push(keepsShown());
  putBack(was, was === stays ? scroller().scrollTop : was.scroll);
  timed(`${from === trail ? "back" : "forward"} to ${here.kind}`, began);
  // Something in it was changed since it was drawn.
  if (here.stale) {
    here.stale = false;
    refresh();
  } else if (here.saved && lineUp) {
    // It is still the copy from this computer: Navidrome had not answered when it was left.
    refresh(true);
  } else looksAgain();
}

// What is on show may have been changed on another device since it was drawn. These pages are asked for again behind it, when
// Back brings them and when ATLAS comes to the front, unless that was done just now. When nothing is new, nothing is drawn.
const LIVING = ["playlists", "playlist", "favorites"], JUST_NOW = 15 * 1000;
function looksAgain() {
  if (!pageIsFree() || !lineUp || document.querySelector(".in-hand")) return;
  // Of an album, which songs it lacks.
  if (here.whole) here.whole.ask();
  if (!LIVING.includes(here.kind)) return;
  if (here.absentMoves || performance.now() - here.answered > JUST_NOW) refreshUnasked();
}
// Nobody pressed for it, so nobody is told when it fails. The record has why.
async function refreshUnasked() {
  const place = here;
  place.unasked = true;
  await refresh(true);
  place.unasked = false;
}
// (a press that brings the window to the front is let go first)
addEventListener("focus", () => setTimeout(looksAgain, 400));

// Leaves what is on show for good, because it is gone: to `place`, or with none back to where one came from.
// Back does not lead to what is gone any more. When somebody went elsewhere meanwhile, that is all there is to do.
function leave(place, gone = here) {
  for (const all of [trail, ahead]) all.splice(0, all.length, ...all.filter((was) => !samePlace(was.place, gone)));
  if (!samePlace(here, gone)) return drawBack();
  // It is not kept for Forward either.
  shown = false;
  const last = trail[trail.length - 1];
  if (last && (!place || samePlace(last.place, place))) {
    back();
  } else {
    go({ ...(place || { kind: "playlists" }), anew: true }, false);
  }
}

// Puts in the record how long the page took over something: to put it in place, and until it was on screen
// (two pictures of the window later). With how many things and how many covers are on show.
function timed(what, from) {
  const placed = performance.now();
  requestAnimationFrame(() => requestAnimationFrame(() => {
    const things = view.getElementsByTagName("*").length;
    const covers = view.getElementsByTagName("img").length;
    note(`page: ${what}, put in place in ${Math.round(placed - from)} ms, on screen ${Math.round(performance.now() - from)} ms after. ${things} things, ${covers} covers`);
  }));
}

// Searches for what is in the search box. The first search can be gone back from. One typed after another
// takes its place, so Back does not walk through every letter typed. Typing does not ask again for the words
// that are on show. Pressing Search does (`again`), which is how to try once more after a failure.
function search(again) {
  clearTimeout(typing);
  const pageOn = byId("settings").hidden;
  closeSettings();
  const words = searchBox.value.trim();
  const searching = Boolean(here) && here.kind === "search";
  if (!words || (searching && here.words === words && !again)) {
    return;
  }
  if (searching && here.words === words) {
    refresh();
    return;
  }
  go({ kind: "search", words }, !searching, pageOn);
}

// Asks Navidrome again for what is on show. Only the light under the tabs tells of it: words would push the page down
// and up again (Joey, Dec 26). When nothing has changed, what is on show is left as it is: nothing is drawn again and no cover is asked for again. When something has, it is drawn
// again and put back where it was scrolled to. A song that is playing plays on. A failure is said, and what is on show stays.
// Asked for again while an answer is awaited: that answer may not know of what was done since, so it is let go, and another one is
// asked for behind it.
async function refresh(quiet = false, lit = !quiet) {
  if (!here) {
    return;
  }
  const place = here;
  // Nothing of it is on show, because it failed or is still being asked for: ask for all of it.
  if (!shown) {
    await go(place, false);
    return;
  }
  if (again?.place === place) {
    Object.assign(again, { more: true, quiet: again.quiet && quiet, lit: again.lit || lit });
    return again.done;
  }
  again = { place, quiet, lit, more: false };
  return (again.done = askAgain(again));
}

async function askAgain(own) {
  const { place, lit } = own;
  clearTimeout(typing);
  asked += 1;
  const mine = asked;
  const done = lit ? asking() : () => {};
  const from = performance.now();
  try {
    const made = await places[place.kind](place, [...place.marks]);
    if (mine !== asked || own.more) {
      return;
    }
    const answered = (place.answered = performance.now());
    place.saved = false;
    if (!made) {
      said("library-said", place.empty, false);
      note(`page: asked again for ${place.kind}: nothing new, answered in ${Math.round(answered - from)} ms. Nothing drawn again`);
      return;
    }
    const scroll = scroller().scrollTop;
    coverTold = false;
    byId("where").textContent = made.title;
    const on = document.activeElement, held = view.contains(on);
    // A whole list has put what is new of it in its place itself.
    if (made.nodes.length !== view.childNodes.length || !made.nodes.every((node, at) => node === view.childNodes[at])) view.replaceChildren(...made.nodes);
    // What was kept of this same place is old now.
    for (const old of drawn()) if (old.place === place && old.nodes) Object.assign(old, { nodes: made.nodes, title: made.title });
    // The keyboard stays where it was when that is still there, and otherwise in the page: not at the top of the window.
    // What had it only in passing (focusOn) has given up its place for it on the way, in Windows' web view.
    if (held && on !== document.activeElement && view.contains(on)) on.tabIndex < 0 && !on.hasAttribute("tabindex") ? focusOn(on) : on.focus({ preventScroll: true });
    if (held && !view.contains(document.activeElement)) focusOn(view);
    said("library-said", made.empty, false);
    place.marks = made.marks;
    place.empty = made.empty;
    scroller().scrollTop = scroll;
    markPlaying();
    followMoving();
    timed(`asked again for ${place.kind}: something new, answered in ${Math.round(answered - from)} ms`, answered);
  } catch (why) {
    // (nobody asked for what was asked behind a saved map: it stays, and the record has why)
    if (mine === asked && !own.more && !(own.quiet && (place.saved || place.unasked))) {
      said("library-said", String(why), true);
    }
    note(`page: asked again for ${place.kind}, and it failed: ${why}`);
    // The map on show is an old one, and nobody has been told: it is asked for once more in a while.
    if (place.saved) setTimeout(() => here === place && shown && place.saved && lineUp && refresh(true), 30000);
  } finally {
    if (again === own) {
      again = null;
    }
    let next = null;
    if (here === place && shown) {
      if (own.more) next = refresh(own.quiet, own.lit);
      // It was left and is back on show, and the answer that came meanwhile was let go.
      else if (mine !== asked && lineUp) refresh(true, lit);
    }
    // (the light goes on from one to the next)
    done();
    await next;
  }
}

// Keep offline startup immediately usable with an older Explore snapshot.
async function openLibrary() {
  trail.length = ahead.length = 0;
  stood.clear();
  endStay();
  here = null;
  byId("page").classList.remove("map-queue");
  openThisDay();
  if (await backToPlace()) return;
  const home = { kind: "orbits" };
  await go(home);
  if (here === home && !lineUp && !shown && !byId("top").hidden) {
    go({ kind: "explore" }, false);
  }
}

// Reload the visible page without disturbing playback or navigating away from lyrics.
function refreshLibrary() {
  wordsOf.clear();
  if (wordsOnShow()) drawNow();
  peopleAgain();
  for (const old of drawn()) old.place.stale = true;
  if (!here) return;
  const active = here;
  if (shown) {
    // Ask for a fresh rendering even if the metadata is identical. Missing
    // cover images also need to be fetched again. A whole list goes by how many marks there are: it stays as long as it is.
    active.marks = active.marks.map(() => "");
    refresh();
  } else if (!nowIsOpen() && byId("settings").hidden) {
    go(active, false);
  }
}

// The new look has a key for Forward beside the one for Back. The keyboard has it in both.
const forwardKey = press("ma-icon", () => turnPage(forward));
forwardKey.id = "sw-forward";
buttonIcon(forwardKey, "back", "Forward");
if (refreshOn) byId("back").after(forwardKey);

// Back can be pressed when there is somewhere to go back to. The key of the part of the library that is on
// show has a line round it.
function drawBack() {
  letsGo();
  keepPicks();
  keepAlbumSet();
  closeEdit();
  severalOver();
  // The settings and the Now playing view stand in the library's place: Back leaves them.
  const settings = !byId("settings").hidden || nowIsOpen();
  byId("back").disabled = trail.length === 0 && !settings;
  forwardKey.disabled = ahead.length === 0 || settings;
  const part = here && !settings ? { albums: "library", songs: "library", artists: "library", album: "library", reimport: "library", artist: "library", person: "library", playlist: "playlists", smart: "playlists", import: "playlists", mix: "explore", thisday: "explore", vibe: "explore", chain: "explore", loved: "favorites", soulseek: "inbox", review: "inbox" }[here.kind] || here.kind : "";
  drawSeen();
  for (const button of byId("top").querySelectorAll("nav button, #go-history")) {
    const active = button.id === "go-" + part;
    button.classList.toggle("is-on", active);
    if (active) button.setAttribute("aria-current", "page");
    else button.removeAttribute("aria-current");
  }
}

// What belongs to the page that is seen: its heading line, and the whole window for the map.
function drawSeen() {
  const seen = pageSeen(), map = seen?.kind === "orbits" && byId("settings").hidden && !nowIsOpen();
  // These two say what they are with their own headings.
  byId("where-line").hidden = ["library", "inbox"].includes(seen?.kind);
  const root = byId("page");
  root.classList.toggle("on-map", map);
  byId("shows").hidden = !(seen && LISTS_ON[seen.kind]) || hasImports(seen);
  byId("to-album").hidden = seen?.kind !== "reimport";
  openShows(false);
  followMoving();
  if (!map) root.classList.remove("map-only");
  drawSide();
}

byId("back").addEventListener("click", () => turnPage(back));
byId("go-orbits").addEventListener("click", () => go({ kind: "orbits" }));
byId("go-explore").addEventListener("click", () => go({ kind: "explore" }));
byId("go-favorites").addEventListener("click", () => go({ kind: "favorites" }));
byId("go-history").addEventListener("click", () => go({ kind: "history", words: "" }));
byId("go-inbox").addEventListener("click", () => go({ kind: "inbox" }));
byId("go-playlists").addEventListener("click", () => go({ kind: "playlists" }));
byId("go-library").addEventListener("click", () => go({ kind: "library" }));
byId("search-form").addEventListener("submit", (event) => {
  event.preventDefault();
  search(true);
});
// Ctrl+R, or Command+R on a Mac, refreshes what is on show. The web view's own reload would start the whole
// page again and stop the song, so the key is kept from it.
document.addEventListener("keydown", (event) => {
  if ((event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey && event.key.toLowerCase() === "r") {
    event.preventDefault();
    if (byId("settings").hidden) {
      refresh();
    } else {
      openSound();
    }
  }
});
// The window itself does not scroll, so the keys that scroll a page are passed on to the library: the up
// and down arrows, Page Up, Page Down, Home and End. Not while a field or a slider has the keyboard, and not
// with Shift, Command, Ctrl or Alt held, which mean other things.
document.addEventListener("keydown", (event) => {
  if (event.defaultPrevented || event.metaKey || event.ctrlKey || event.altKey || event.shiftKey || byId("top").hidden || byId("ask").open) {
    return;
  }
  if (["INPUT", "TEXTAREA", "SELECT"].includes(event.target.tagName)) {
    return;
  }
  const box = scroller();
  const page = box.clientHeight * 0.9;
  const by = { ArrowDown: 40, ArrowUp: -40, PageDown: page, PageUp: -page }[event.key];
  if (by) {
    box.scrollTop += by;
  } else if (event.key === "Home") {
    box.scrollTop = 0;
  } else if (event.key === "End") {
    box.scrollTop = box.scrollHeight;
  } else {
    return;
  }
  event.preventDefault();
});
// Typing searches too, once no key has been pressed for a moment.
searchBox.addEventListener("input", () => {
  clearTimeout(typing);
  typing = setTimeout(() => search(false), 400);
});

// Every script has been read. Start the page: ask who is signed in.
start();
startUpdates();
startNews();
