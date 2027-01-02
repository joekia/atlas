// New music, from a search on Soulseek to its place in the library: the cards and rows for what waits to be imported, what is
// on its way and what just came in, which stand on the Inbox (inbox-page.js), and a page for a search and for a folder that
// needs a look.
//
// Atlas asks on Soulseek and Library Doctor has the Inbox. What everything means and what is best is told by the Rust side
// (engine/src/inbox.rs). A search, a download and an import only ever follow a press. While something moves, the pages ask
// again by themselves and change in place, so that nothing jumps under the pointer.
// Read after library.js, wishes.js and tabs.js.
"use strict";

// How often a page asks again while something moves and while nothing does, and how often the tab's number is, in ms.
const TRAY_SOON = 2000, TRAY_LATER = 15000, TRAY_COUNT = 3 * 60 * 1000;
// How many of the copies a search found are there at first. More shows the rest.
const SEEK_ROWS = 20;
const SEEK_SORTS = [["best", "Best first"], ["quality", "Quality"], ["size", "Size"], ["speed", "Speed"]];
let seekSort = "best";
// What may be done with a copy that is in the library already: what the key says, and what happens.
const TRAY_COPIES = {
  replace: ["Replace it", "Import and replace", (days) => `What you have goes to the trash for ${days} days. Undo brings it back.`],
  merge: ["Add what is missing", "Add what is missing", (days) => `Only the songs your album lacks are added to it. The others go to the trash for ${days} days. This has no Undo.`],
  keep: ["Keep both", "Import beside it", () => "Both stay in your library."],
};
// A copy that has every song that comes in: nothing is missing to add, and the folder can go.
const TRAY_HERE = "Nothing in this folder is new. It can go to the trash.";

const trayClock = () => ({ now: Math.floor(Date.now() / 1000), ahead: -new Date().getTimezoneOffset() });
const trayKey = (words, onPress, more = "") => press(`ma-btn online-only ${more}`.trim(), onPress, words);
const trayIcon = (sign, words, onPress, more = "") => {
  const key = press(`ma-icon online-only ${more}`.trim(), onPress);
  buttonIcon(key, sign, words);
  return key;
};

// Rows that stay the ones they are while what they say changes: `name` says which is which, `make` makes one, and its own
// `tell` says what is on it. With `steady`, they also keep their order for as long as the pointer is among them, with new
// ones after them: a key must not become another row's under the pointer.
function keepRows(box, all, name, make, steady = false) {
  const times = new Map();
  let rows = all.map((one) => {
    const id = name(one), nth = times.get(id) || 0;
    times.set(id, nth + 1);
    return [nth ? `${id} ${nth}` : id, one];
  });
  const stay = new Set(rows.map(([id]) => id));
  for (const row of [...box.children]) if (!stay.has(row.dataset.row)) row.remove();
  const were = new Map([...box.children].map((row, at) => [row.dataset.row, { row, at }]));
  if (steady && box.matches(":hover")) {
    const place = ([id]) => (were.has(id) ? were.get(id).at : were.size);
    rows = rows.sort((a, b) => place(a) - place(b));
  }
  let last = null;
  for (const [id, one] of rows) {
    const row = were.has(id) ? were.get(id).row : make(one);
    row.dataset.row = id;
    row.tell(one);
    const next = last ? last.nextSibling : box.firstChild;
    if (next !== row) box.insertBefore(row, next);
    last = row;
  }
}

const tellText = (node, words) => {
  if (node.textContent !== words) node.textContent = words;
  node.hidden = !words;
};

// Says what Doctor could not do, once: it is told of for some minutes, and must not take the place of an answer that came
// after it.
function trayWent(line, failed) {
  if ((line.dataset.failed || "") === failed) return;
  line.dataset.failed = failed;
  tellText(line, failed);
  line.classList.toggle("is-wrong", Boolean(failed));
}

// What a key does, and with what: rows have the same keys, and a screen reader has to tell them apart.
const nameKey = (key, words, title) => key.setAttribute("aria-label", `${words} · ${title}`);

// Does something a key asked for, and says in `line` what became of it. The key rests meanwhile. What is on show is asked
// for again right after.
async function trayDoes(key, line, act) {
  key.disabled = true;
  try {
    const answer = await act();
    tellText(line, (answer && answer.said) || "");
    line.classList.remove("is-wrong");
    traySoon();
    return true;
  } catch (why) {
    tellText(line, String(why));
    line.classList.add("is-wrong");
    return false;
  } finally {
    key.disabled = false;
  }
}
const trayTell = (what) => tauri.core.invoke("inbox_tell", { what });
// The same for what Doctor does a moment later. Should it fail for the same reason as the last time, that is said anew.
async function trayJob(key, line, what) {
  const went = await trayDoes(key, line, () => trayTell(what));
  if (went) line.dataset.failed = "";
  return went;
}

// ---- Search

let seeking = false;

// Searches Soulseek for what was typed (`{words}`), or for something by somebody (`{artist, title}`), and shows what is
// found as it comes.
async function soulseekFor(what) {
  if (seeking) {
    said("library-said", "Soulseek is still being asked for the search before this one. Try again in a moment.", true);
    return;
  }
  seeking = true;
  const from = asked;
  said("library-said", "Asking Soulseek.", false);
  let found = null;
  try {
    found = await tauri.core.invoke("soulseek_search", { what });
  } catch (why) {
    said("library-said", String(why), true);
  }
  seeking = false;
  if (!found) return;
  // It can take a while. Whoever went on to something else stays there.
  if (from === asked && byId("settings").hidden && !nowIsOpen()) {
    go({ kind: "soulseek", id: found.id, words: found.words });
  } else {
    traySoon();
    said("library-said", `The search for "${found.words}" is in the Inbox.`, false);
  }
}

// The key on something that is not in the library.
function findKey(one) {
  return trayIcon("search", `Find it on Soulseek · ${one.title}`, () => soulseekFor({ artist: one.artist || "", title: one.title }), "find-key");
}

function seekField(words) {
  const form = el("form", "past-ask online-only"), key = el("button", "ma-icon");
  const field = textField("Search Soulseek", { maxLength: 200, value: words, placeholder: "Search Soulseek" });
  key.type = "submit";
  buttonIcon(key, "search", "Search Soulseek");
  form.append(field, key);
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    if (field.value.trim()) soulseekFor({ words: field.value });
  });
  return form;
}

// ---- What stands on the Inbox

// An album that waits: lit by its cover, with how it stands and what can be done. In a bundle it is a row, without a light.
function trayCard(first) {
  const card = el("article", "tray-card"), words = el("div", "tray-words"), state = el("p", "tray-state ma-label"), title = press("tray-title", () => look());
  const artist = el("p", "tray-artist"), into = el("p", "tray-into"), facts = el("p", "ma-data"), line = el("p", "small"), keys = el("div", "tray-keys");
  let one = first;
  const look = () => go({ kind: "review", id: one.key });
  const cover = press("tray-cover", look);
  cover.tabIndex = -1;
  cover.setAttribute("aria-hidden", "true");
  // A song of a playlist can go in alone (Joey, Jan 2, 2027: "Yes"). Its row is small, so its key is a sign.
  const inRow = Boolean(first.bundle), takeIt = () => trayJob(take, line, { act: inRow ? "bundle" : "ready", keys: [one.key] });
  const take = inRow ? trayIcon("more", "Import", takeIt) : trayKey("Import", takeIt, "is-on");
  const see = trayKey("Look at it", look);
  const out = trayIcon("bin", "Throw it out", async () => {
    if (await throwOut(one.title)) trayJob(out, line, { act: "out", keys: [one.key] });
  }, "is-danger");
  keys.append(take, see, out);
  words.append(state, title, artist, into, facts, line);
  card.append(cover, words, keys);
  // The other button of the mouse has the keys of a song in words.
  if (inRow) card.addEventListener("contextmenu", (event) => {
    event.preventDefault();
    const box = card.getBoundingClientRect(), at = event.clientX || event.clientY ? { x: event.clientX, y: event.clientY } : { x: box.left + 48, y: box.bottom };
    const all = [["more", "Import", take], ["tray", "Look at it", see], ["bin", "Throw it out", out]].filter(([, , key]) => !key.hidden && !key.disabled && key.checkVisibility());
    if (all.length) openEdit(all[0][2], `"${one.title}"`, all.map(([sign, does, key]) => [sign, does, () => key.click()]), at);
  });
  let lit;
  card.tell = (now) => {
    one = now;
    if (lit !== one.sleeve) {
      lit = one.sleeve;
      cover.replaceChildren(sleeveImage({ id: one.sleeve, title: one.title }, 500));
      card.querySelector(".box-light")?.remove();
      if (lit && !one.bundle) boxLight(card, [`sleeve:${lit}`]);
    }
    state.textContent = one.doing || [one.words, one.percent !== null && `${one.percent}%`].filter(Boolean).join(" · ");
    card.classList.toggle("is-ready", one.bundle ? one.goes : one.state === "ready");
    card.classList.toggle("is-doing", Boolean(one.doing) || one.state === "waiting");
    title.textContent = one.title;
    title.title = one.folder;
    tellText(artist, one.artist || "");
    // The album a song of a bundle goes into (Joey, Dec 30, 2026: "Yes, show it").
    tellText(into, one.into || "");
    into.title = one.into || "";
    // A line ends between two of them, not within one.
    facts.textContent = one.facts.split(" · ").map((fact) => fact.replaceAll(" ", "\u00a0")).join(" · ");
    if (one.doing) tellText(line, "");
    trayWent(line, one.failed);
    nameKey(take, "Import", one.title);
    nameKey(see, "Look at it", one.title);
    nameKey(out, "Throw it out", one.title);
    take.hidden = Boolean(one.doing) || !(inRow ? one.goes : one.state === "ready");
    // One that Doctor has not checked yet can't be opened, imported or thrown out.
    const early = one.state === "coming";
    see.hidden = Boolean(one.doing) || early || one.state === "empty";
    out.hidden = Boolean(one.doing) || early;
    title.disabled = cover.disabled = early;
  };
  tellText(line, "");
  return card;
}

// What "Get all" of a playlist asked for: one key takes in every song of it that needs no look. The folders are under it.
function trayBundle(first) {
  const card = el("article", "tray-bundle"), head = el("div", "tray-card"), words = el("div", "tray-words"), state = el("p", "tray-state ma-label"), facts = el("p", "ma-data");
  const line = el("p", "small"), wrong = el("p", "small"), keys = el("div", "tray-keys"), songs = el("div", "tray-bundle-songs");
  let one = first, lit;
  const look = () => go({ kind: "playlist", id: one.list, name: one.name, cover: one.list });
  const title = press("tray-title", look), cover = press("tray-cover", look);
  cover.tabIndex = -1;
  cover.setAttribute("aria-hidden", "true");
  const take = trayKey("Import", () => trayDoes(take, line, () => trayTell({ act: "bundle", keys: one.keys })), "is-on");
  const unfold = press("ma-btn", () => {
    songs.hidden = !songs.hidden;
    draw();
  });
  songs.hidden = true;
  keys.append(take, unfold);
  words.append(state, title, facts, line, wrong);
  head.append(cover, words, keys);
  card.append(head, songs);
  const draw = () => {
    unfold.textContent = songs.hidden ? "Show the songs" : "Hide the songs";
    unfold.setAttribute("aria-expanded", String(!songs.hidden));
    nameKey(unfold, unfold.textContent, one.name);
    if (!songs.hidden) keepRows(songs, one.songs, (song) => song.key, trayCard, true);
  };
  card.tell = (now) => {
    one = now;
    const sleeve = (one.songs.find((song) => song.sleeve) || {}).sleeve, light = one.list || (sleeve ? `sleeve:${sleeve}` : "");
    if (lit !== light) {
      lit = light;
      cover.replaceChildren(one.list ? coverImage(one.list) : sleeveImage({ id: sleeve, title: one.name }, 500));
      head.querySelector(".box-light")?.remove();
      if (lit) boxLight(head, [lit]);
    }
    state.textContent = one.doing || "Playlist";
    head.classList.toggle("is-ready", one.keys.length > 0);
    head.classList.toggle("is-doing", Boolean(one.doing));
    title.textContent = one.name;
    title.disabled = cover.disabled = !one.list;
    facts.textContent = one.words.split(" · ").map((fact) => fact.replaceAll(" ", "\u00a0")).join(" · ");
    trayWent(wrong, one.failed);
    take.textContent = `Import ${one.keys.length}`;
    take.hidden = !one.keys.length;
    nameKey(take, take.textContent, one.name);
    unfold.hidden = !one.songs.length;
    songs.hidden ||= !one.songs.length;
    draw();
  };
  for (const said of [line, wrong]) tellText(said, "");
  return card;
}

let trayDays = 14;
const throwOut = (title) => askSure(`${title} goes to the trash and stays there for ${trayDays} days. Until then it can be put back.`, "Throw it out", "Throw it out?");

// Something on its way: how far it is, and under it every file of it once it is opened.
function trayLoad(first) {
  const row = el("article", "tray-load"), head = el("div", "box-row"), cover = el("div", "tray-load-cover"), words = el("div", "tray-load-words"), files = el("div", "tray-files"), keys = el("div", "tray-keys");
  const artist = el("p", "small"), line = el("p", "tray-state ma-label"), facts = el("p", "ma-data"), some = el("div"), wrong = el("p", "small"), bar = el("span", "tray-bar");
  let one = first, open = false, sleeve;
  const title = press("tray-load-title", () => {
    open = !open;
    title.setAttribute("aria-expanded", String(open));
    row.classList.toggle("is-open", open);
    drawFiles();
  });
  title.setAttribute("aria-expanded", "false");
  const does = (act, sign, says) => {
    const key = trayIcon(sign, says, () => trayDoes(key, wrong, () => tauri.core.invoke("soulseek_change", { act, user: one.user, dir: one.dir })));
    return key;
  };
  const stop = does("stop", "out", "Stop it"), again = does("again", "again", "Ask again for what did not come"), off = does("off", "out", "Take it off the list. No file is touched.");
  keys.append(again, stop, off);
  words.append(title, artist);
  head.append(cover, words, line, keys);
  files.append(facts, some);
  row.append(head, wrong, files, bar);
  const drawFiles = () => {
    files.hidden = !open;
    if (!open) return;
    keepRows(some, one.files, (file) => file.name, () => {
      const file = el("p", "tray-file"), name = el("span", "tray-file-name"), size = el("span", "ma-data"), how = el("span", "ma-data");
      file.append(name, size, how);
      file.tell = (now) => {
        name.textContent = now.name;
        size.textContent = now.size;
        how.textContent = now.words;
        file.dataset.state = now.state;
      };
      return file;
    });
  };
  row.tell = (now) => {
    one = now;
    const moves = one.state === "active" || one.state === "queued";
    if (sleeve !== one.sleeve) {
      sleeve = one.sleeve;
      cover.replaceChildren(sleeveImage({ id: sleeve, title: one.title }, 500));
    }
    title.textContent = one.title;
    // Without an artist it goes by the name of its folder, which mostly has both.
    artist.textContent = one.artist || one.facts;
    line.textContent = one.words;
    facts.textContent = one.facts;
    facts.hidden = !one.artist;
    row.dataset.state = one.state;
    row.style.setProperty("--far", one.percent / 100);
    nameKey(stop, "Stop it", one.title);
    nameKey(again, "Ask again for what did not come", one.title);
    nameKey(off, "Take it off the list", one.title);
    stop.hidden = !moves;
    again.hidden = moves || one.state === "done";
    off.hidden = moves;
    drawFiles();
  };
  tellText(wrong, "");
  return row;
}

// Something that came into the library. It opens the album once Navidrome has it.
function trayCame(first) {
  const card = el("article", "tray-came"), title = el("p", "card-title"), artist = el("p", "small"), day = el("p", "ma-data"), more = el("p", "small tray-how"), wrong = el("p", "small"), top = el("div", "wish-top");
  let one = first, album;
  const undo = trayIcon("again", "Undo this import", async () => {
    if (await askSure(`${one.title} goes back to the Inbox, out of your library.`, "Undo it")) trayJob(undo, wrong, { act: "undo", id: one.id });
  });
  const keys = el("div", "wish-keys");
  keys.append(undo);
  card.append(top, title, artist, day, more, wrong);
  card.tell = (now) => {
    one = now;
    if (album !== one.album) {
      album = one.album;
      top.replaceChildren(wishCover({ id: null, album, title: one.title }, 500), keys);
    }
    title.textContent = one.title;
    title.title = one.title;
    artist.textContent = one.artist;
    day.textContent = one.doing || (one.news ? `New · ${one.day}` : one.day);
    card.classList.toggle("is-news", Boolean(one.news));
    tellText(more, one.words);
    if (one.doing) tellText(wrong, "");
    trayWent(wrong, one.failed);
    nameKey(undo, "Undo this import", one.title);
    undo.hidden = !one.undo;
  };
  tellText(wrong, "");
  return card;
}

function trayOut(first) {
  const row = el("div", "tray-out"), words = el("div", "tray-load-words"), title = el("p", "tray-load-title"), facts = el("p", "ma-data"), wrong = el("p", "small");
  let one = first;
  const back = trayKey("Put it back", () => trayJob(back, wrong, { act: "restore", id: one.id }));
  words.append(title, facts, wrong);
  row.append(words, back);
  row.tell = (now) => {
    one = now;
    title.textContent = one.title;
    facts.textContent = one.doing || one.words;
    if (one.doing) tellText(wrong, "");
    trayWent(wrong, one.failed);
    nameKey(back, "Put it back", one.title);
    back.hidden = Boolean(one.doing);
  };
  tellText(wrong, "");
  return row;
}

function seekChip(first) {
  const chip = el("div", "tray-chip"), open = press("tray-chip-open", () => go({ kind: "soulseek", id: one.id, words: one.words })), line = el("span", "ma-data"), name = el("span", "tray-chip-name");
  let one = first;
  const off = trayIcon("out", "Forget this search", () => does(off, async () => {
    await tauri.core.invoke("soulseek_clear", { what: one.id });
    chip.remove();
  }));
  open.append(name, line);
  chip.append(open, off);
  chip.tell = (now) => {
    one = now;
    name.textContent = one.words;
    line.textContent = one.line;
    nameKey(off, "Forget this search", one.words);
    chip.classList.toggle("is-running", one.running);
  };
  return chip;
}

// A part of the page with its heading: out of sight while there is nothing in it.
function trayPart(name, title) {
  const part = el("section", `tray-part ${name}`), head = el("div", "artist-kind"), count = el("span", "ma-data"), keys = el("div", "line"), box = el("div", `${name}-box`);
  head.append(el("h3", "", title), count, keys);
  part.append(head, box);
  part.hidden = true;
  return { part, count, keys, box, head };
}

// ---- What a search found

// A copy that somebody has: what it is worth first, then whose and how soon.
function seekRow(first, search) {
  const row = el("article", "seek-row"), kind = el("p", "seek-kind"), words = el("div", "tray-load-words"), who = el("div", "seek-who"), keys = el("div", "tray-keys"), files = el("div", "tray-files"), wrong = el("p", "small");
  const facts = el("p", "ma-data"), free = el("p", "seek-free"), user = el("p", "ma-data"), state = el("p", "tray-state ma-label");
  const [name, ...numbers] = first.quality.split(" ");
  let one = first, open = false, all = null, asked = "";
  kind.append(el("b", "", numbers.join(" ") || name), el("span", "", numbers.length ? name : ""));
  row.classList.toggle("is-lossy", !first.lossless);
  const title = press("tray-load-title", () => {
    open = !open;
    title.setAttribute("aria-expanded", String(open));
    row.classList.toggle("is-open", open);
    drawFiles();
  });
  title.setAttribute("aria-expanded", "false");
  title.append(el("span", "seek-parent", first.parent ? `${first.parent} / ` : ""), first.title || "A folder without a name");
  const get = trayKey("Get", async () => {
    const whole = Boolean(all);
    if (await trayDoes(get, wrong, () => tauri.core.invoke("soulseek_take", { user: one.user, dir: one.dir, search, whole }))) {
      asked = "queued";
      draw();
    }
  }, "seek-get");
  const more = trayKey("See all of the folder", async () => {
    if (await trayDoes(more, wrong, async () => ((all = await tauri.core.invoke("soulseek_folder", { user: one.user, dir: one.dir })), null))) draw();
  });
  const drawFiles = () => {
    files.hidden = !open;
    if (!open) return;
    files.replaceChildren(...[...(all ? all.list : one.list), ...(all ? all.others : [])].map((file) => {
      const line = el("p", "tray-file");
      line.append(el("span", "tray-file-name", file.name), el("span", "ma-data", file.size), el("span", "ma-data", file.time));
      return line;
    }));
    if (!all) files.append(more);
  };
  const draw = () => {
    const now = asked || one.state;
    facts.textContent = all ? `${all.facts} · the whole folder` : one.facts;
    tellText(state, { active: "On its way", queued: "Asked for", done: "Here", partial: "Some of it came", failed: "It did not come" }[now] || "");
    get.hidden = ["active", "queued", "done"].includes(now);
    nameKey(get, "Get", `${one.title} · ${one.quality} · ${one.user}`);
    get.title = all ? `Get all ${all.files} files of the folder` : `Get the ${plural(one.files, "file", "files")} the search found in it`;
    drawFiles();
  };
  free.append(el("span"));
  who.append(free, user);
  keys.append(state, get);
  words.append(title, facts);
  const head = el("div", "seek-head");
  head.append(kind, words, who, keys);
  row.append(head, wrong, files);
  row.tell = (now) => {
    one = now;
    if (one.state) asked = "";
    free.firstChild.textContent = one.line;
    free.classList.toggle("is-free", one.free);
    user.textContent = one.user;
    draw();
  };
  tellText(wrong, "");
  return row;
}

function drawSeekPage(place) {
  const root = el("div", "tray"), head = el("header", "tray-head"), about = el("div", "tray-about"), told = el("p", "ma-data"), lists = el("div", "seek-lists"), sorts = el("div", "line seek-sorts"), nothing = el("p", "body tray-nothing");
  about.append(el("h2", "tray-name", place.words), told);
  head.append(about, seekField(place.words));
  const lossless = trayPart("seek-lossless", "Lossless"), lossy = trayPart("seek-lossy", "MP3 and the like");
  let page = null, later = null, unfolded = null;
  // Rows stay where they are while the pointer is among them. What came meanwhile takes its place once it has left, or
  // when it is asked for.
  const newer = press("ma-btn", () => drawLists());
  const many = { lossless: SEEK_ROWS, lossy: SEEK_ROWS };
  const mores = {};
  for (const [name, part] of [["lossless", lossless], ["lossy", lossy]]) {
    mores[name] = press("ma-btn", () => {
      many[name] += SEEK_ROWS * 2;
      drawLists();
    });
    part.part.append(mores[name]);
  }
  const unfold = press("ma-btn", () => {
    unfolded = lossy.box.hidden;
    drawLists();
  });
  lossy.keys.append(unfold);
  sorts.append(el("span", "ma-label", "Sort"), ...SEEK_SORTS.map(([sort, words]) => {
    const key = press("ma-btn", () => {
      seekSort = sort;
      drawLists();
    }, words);
    key.dataset.sort = sort;
    return key;
  }));
  newer.hidden = true;
  sorts.append(newer);
  lists.append(sorts, lossless.part, lossy.part);
  root.append(head, nothing, lists);

  const drawLists = () => {
    if (later) page = later;
    later = null;
    newer.hidden = true;
    for (const key of sorts.querySelectorAll("[data-sort]")) {
      lightKey(key, key.dataset.sort === seekSort);
    }
    // Copies with a loss are folded as long as there is one without.
    const open = unfolded === null ? !page.lossless.length : unfolded;
    unfold.textContent = open ? "Hide" : "Show";
    unfold.setAttribute("aria-expanded", String(open));
    unfold.hidden = !page.lossless.length;
    sorts.hidden = page.lossless.length + page.lossy.length < 2;
    for (const [name, part] of [["lossless", lossless], ["lossy", lossy]]) {
      const all = seekSort === "best" ? page[name] : [...page[name]].sort((a, b) => a.order[seekSort] - b.order[seekSort]);
      const shows = name === "lossless" || open;
      part.part.hidden = !all.length;
      part.count.textContent = all.length;
      part.box.hidden = !shows;
      keepRows(part.box, shows ? all.slice(0, many[name]) : [], (one) => `${one.user}/${one.dir}`, (one) => seekRow({ ...one, lossless: name === "lossless" }, place.id));
      mores[name].hidden = !shows || all.length <= many[name];
      mores[name].textContent = `More · ${all.length - many[name]}`;
    }
    const none = !page.lossless.length && !page.lossy.length;
    tellText(nothing, !none ? "" : page.running ? "Asking around. The first answers take a few seconds." : "Nobody who is on Soulseek just now has it. Fewer words find more, and it may be there tomorrow.");
  };
  lists.addEventListener("pointerleave", () => {
    if (later) drawLists();
  });
  root.tell = (now) => {
    told.textContent = [now.line, now.running && "still searching"].filter(Boolean).join("  //  ");
    root.classList.toggle("is-running", now.running);
    if (page && lists.matches(":hover")) {
      const more = now.lossless.length + now.lossy.length - page.lossless.length - page.lossy.length;
      later = now;
      newer.hidden = more < 1;
      newer.textContent = `Show ${more} more`;
      sorts.hidden = false;
      return;
    }
    later = now;
    drawLists();
  };
  return { title: "Inbox · Soulseek", root };
}

// ---- A folder that needs a look

function drawReviewPage(place) {
  const root = el("div", "tray tray-review");
  let page = null, at = 0;
  // What was picked: the release for each album in the folder, and what becomes of the copy that is here.
  const picked = {};
  let copies = null, had = "", files = false, lit = null;
  // While something that was pressed is on its way to Doctor, nothing else can be: a page drawn anew must not bring the
  // key back.
  let atIt = false;
  // One file after another can be thrown out, also while Doctor looks the folder up again: `goes` are on their way to the
  // trash, `went` are there, until the page says so itself.
  const goes = new Set(), went = new Set();
  const head = el("header", "tray-review-head"), cover = el("div", "tray-review-cover"), about = el("div", "tray-words");
  head.append(cover, about);
  const wrong = el("p", "small"), field = el("form", "past-ask online-only");
  tellText(wrong, "");
  const words = textField("Look it up by a MusicBrainz or Spotify link, or by artist and album", { maxLength: 300, placeholder: "MusicBrainz link, or Artist - Album" });
  const lookUp = el("button", "ma-icon");
  lookUp.type = "submit";
  buttonIcon(lookUp, "search", "Look it up");
  field.append(words, lookUp);
  const does = async (key, what) => {
    if (atIt) return false;
    atIt = true;
    const all = { key: page.key, ...what }, looks = what.act === "look";
    const went = await (looks ? trayDoes(key, wrong, () => trayTell(all)) : trayJob(key, wrong, all));
    // What it could not do before is over. Should it fail the same way again, the page has to come as if it were another.
    if (went && !looks) [page.failed, place.marks] = ["", []];
    atIt = false;
    draw();
    return went;
  };
  field.addEventListener("submit", async (event) => {
    event.preventDefault();
    if (!(await does(lookUp, { act: "look", words: words.value }))) return;
    for (const n of Object.keys(picked)) delete picked[n];
  });

  // Asks first, and is true when the folder is still the one that was asked about. Doctor may put it together with others
  // meanwhile.
  const stillIt = async (ask) => {
    const { key } = page;
    if (!(await ask())) return false;
    if (page.key === key) return true;
    tellText(wrong, "Doctor put this folder together with others meanwhile. Look at what is in it now.");
    wrong.classList.add("is-wrong");
    return false;
  };

  const optionOf = (album) => album.options.find((one) => one.id === (picked[album.n] ?? album.first)) || album.options[0];
  // Every copy that is here of what is picked, each once.
  const haveOf = () => [...new Map(page.albums.flatMap((album) => optionOf(album).have).map((one) => [one.id, one])).values()];
  // Doctor adds songs to an album only when there is one copy of it, and when it lacks one.
  const canMerge = () => page.albums.every((album) => optionOf(album).have.length < 2) && !(page.albums.length && page.albums.every((album) => optionOf(album).have.some((one) => one.whole)));
  // What is best for each of them. When that is not the same for all, nothing is thrown out unless it is picked. An album
  // that is not here yet ("skip") goes along with the others, but then not all of the folder is here.
  const dupOf = () => {
    const all = page.albums.map((album) => optionOf(album).dup), best = [...new Set(all.filter((dup) => dup !== "skip"))];
    return copies || (best.length > 1 || (best[0] === "here" && all.includes("skip")) ? "keep" : best[0] || "skip");
  };

  async function importIt(key, same = null) {
    const have = haveOf(), dup = same ? "merge" : have.length ? dupOf() : "skip";
    const goes = dup === "replace" ? have : [];
    if (goes.length > 1) {
      const names = goes.map((one) => `${one.artist} · ${one.title} (${one.facts})`).join("\n");
      if (!(await stillIt(() => askSure(`${plural(goes.length, "album", "albums")} you have go to the trash for ${trayDays} days:\n${names}`, "Replace them all", "Replace all of these?")))) return;
    }
    const picks = Object.fromEntries(page.albums.map((album) => [album.n, optionOf(album).id]));
    does(key, { act: "import", picks, dup, replace: goes.map((one) => String(one.id)), ...(same && { same }) });
  }

  function options(album) {
    const box = el("div", "tray-options"), chosen = optionOf(album);
    box.setAttribute("role", "group");
    box.setAttribute("aria-label", "Which release it is");
    box.append(...album.options.map((one) => {
      const key = press("tray-option", () => {
        picked[album.n] = one.id;
        draw();
      });
      lightKey(key, one === chosen);
      const about = el("span", "tray-option-words"), notes = el("span", "tray-notes");
      about.append(el("span", "tray-option-name", one.id === "asis" ? "As it is" : [one.artist, one.title].filter(Boolean).join(" · ")), el("span", "ma-data", one.id === "asis" ? [one.facts, [one.artist, one.title].filter(Boolean).join(" · ")].filter(Boolean).join(": ") : one.facts));
      notes.append(...[one.spotify && "From Spotify", ...one.notes].filter(Boolean).map((note) => el("span", "tray-note", note)));
      key.append(el("span", "tray-percent", one.percent === null ? "" : `${one.percent}%`), about, notes);
      return key;
    }));
    return box;
  }

  // The name of a copy that is here. It opens the album, and Back comes back to this page as it was.
  const copyName = (one, name) => (one.album ? press("link", () => go({ kind: "album", id: one.album }), name) : name);

  function copiesPart() {
    const have = haveOf(), part = el("section", "tray-part tray-copies"), head = el("div", "artist-kind"), box = el("div", "tray-ways");
    if (!have.length) return null;
    head.append(el("h3", "", "You have this already"));
    const dup = dupOf(), less = dup === "replace" && have.some((one) => one.more);
    const say = el("p", less ? "small is-wrong" : "small", `${less ? "What you have has more songs than what comes in. " : ""}${dup === "here" ? TRAY_HERE : TRAY_COPIES[dup][2](trayDays)}`);
    box.setAttribute("role", "group");
    box.append(...Object.entries(TRAY_COPIES).filter(([way]) => way !== "merge" || canMerge()).map(([way, [name]]) => {
      const key = press("ma-btn", () => {
        copies = way;
        draw();
      }, way === "replace" && have.length > 1 ? `Replace all ${have.length}` : name);
      lightKey(key, way === dup);
      return key;
    }));
    part.append(head, ...have.map((one) => {
      const line = el("p", "tray-have");
      const name = el("span", "tray-option-name");
      name.append(copyName(one, `${one.artist} · ${one.title}`));
      line.append(name, el("span", "ma-data", one.facts), ...(one.has ? [el("span", "tray-has", one.has)] : []));
      return line;
    }), box, say);
    return part;
  }

  // What Doctor could not tell when it was to add songs to the album.
  function askPart() {
    if (!page.ask || !page.ask.length || page.waits) return null;
    const part = el("section", "tray-part tray-ask"), head = el("div", "artist-kind"), many = page.ask.length > 1, keys = el("div", "tray-ways");
    head.append(el("h3", "", many ? "Are they the same songs?" : "Is it the same song?"));
    const yes = trayKey(many ? "Yes, the same songs" : "Yes, the same song", () => importIt(yes, page.ask.map((one) => one.id)), "is-on");
    yes.disabled = atIt || goes.size + went.size > 0;
    keys.append(yes);
    part.append(head, ...page.ask.map((one) => el("p", "small", one.says)), keys);
    return part;
  }

  function tracks(album) {
    const one = optionOf(album), part = el("section", "tray-part"), head = el("div", "artist-kind"), list = el("div", "tray-tracks");
    head.append(el("h3", "", one.id === "asis" ? "The files" : "Track by track"));
    const outKey = (file, name) => {
      const key = trayIcon("bin", `Throw this file out · ${name}`, async () => {
        if (!(await stillIt(() => throwOut(name))) || goes.has(file) || went.has(file)) return;
        goes.add(file);
        draw();
        if (await trayDoes(key, wrong, () => trayTell({ key: page.key, act: "out-file", file }))) went.add(file);
        goes.delete(file);
        draw();
      }, "is-danger tray-file-out");
      return key;
    };
    const row = (at, title, time, file, id, notes, out) => {
      const gone = out || went.has(id);
      const line = el("div", "tray-track"), name = el("span", "tray-track-file", gone ? "In the trash" : file || "Missing");
      line.classList.toggle("is-missing", !file || gone);
      line.classList.toggle("is-odd", notes.length > 0 && Boolean(file) && !gone);
      const song = el("span", "tray-track-title", title);
      song.append(...(gone ? [] : notes).map((note) => el("span", "tray-note", note)));
      line.append(el("span", "ma-data tray-track-at", at), song, el("span", "ma-data", time), name);
      if (id && !gone && !goes.has(id) && !page.busy && !atIt) line.append(outKey(id, file));
      return line;
    };
    list.append(...one.tracks.map((track) => row(track.at, track.title || track.file, track.time, track.file, track.id, [track.astray, track.off].filter(Boolean), track.gone)),
      ...one.others.map((file) => row("·", "Not on this release", file.time, file.file, file.id, [], file.gone)));
    part.append(head, list);
    return part;
  }

  function draw() {
    if (page.gone) {
      const back = press("ma-btn", () => leave({ kind: "inbox" }), "The Inbox");
      root.replaceChildren(el("p", "body", "This folder is not in the Inbox any more."), back);
      return;
    }
    at = Math.min(at, Math.max(0, page.albums.length - 1));
    // What was picked for the copies was for these ones.
    const copiesNow = haveOf().map((one) => one.id).join();
    if (copiesNow !== had || (copies === "merge" && !canMerge())) copies = null;
    had = copiesNow;
    const album = page.albums[at], one = album ? optionOf(album) : null, have = album ? haveOf() : [];
    const keys = el("div", "tray-keys"), title = (one && one.title) || page.folder, sleeve = one && one.sleeve;
    // What the keyboard is at, or what is being typed, is so again once the page is drawn anew.
    const was = document.activeElement, spot = was === words && [words.selectionStart, words.selectionEnd];
    const nameOf = (key) => key.getAttribute("aria-label") || key.textContent, held = !spot && root.contains(was) && nameOf(was);
    const throwIt = async (key) => {
      if (await stillIt(() => throwOut(page.folder))) does(key, { act: "out", keys: [page.key] });
    };
    const out = trayIcon("bin", "Throw the folder out", () => throwIt(out), "is-danger");
    // It is all in the library: then there is nothing to import, unless it is to take the other's place or stand beside it.
    const here = have.length > 0 && dupOf() === "here", take = here ? trayKey("Throw it out", () => throwIt(take)) : trayKey(have.length ? TRAY_COPIES[dupOf()][1] : "Import", () => importIt(take), "is-on");
    out.disabled = page.busy || atIt || goes.size > 0;
    take.disabled = here ? out.disabled : page.waits || !album || atIt || goes.size + went.size > 0;
    keys.append(take, ...(here ? [] : [out]));
    // Songs of one album that came one by one, put together by Doctor.
    let together = null;
    if (page.together) {
      const apart = press("link online-only", () => does(apart, { act: "apart" }), "Take apart");
      apart.title = "Each song goes back to the folder it came in";
      apart.disabled = page.waits || atIt;
      together = el("p", "small tray-together", `Put together from ${page.together} downloads of this album. `);
      together.append(apart);
    }
    const mine = have.map((copy) => {
      const line = el("p", "ma-data tray-mine", "In your library: ");
      line.append(copyName(copy, copy.title), ` · ${copy.facts}`);
      return line;
    });
    const state = el("p", "tray-state ma-label", page.doing || (one && one.percent !== null ? `${one.percent}% alike` : ""));
    about.replaceChildren(state, el("h2", "tray-name", title), el("p", "tray-artist", (one && one.artist) || ""), el("p", "ma-data", page.facts), el("p", "ma-data", `Folder: ${page.folder}`), ...mine, ...(together ? [together] : []), keys, wrong);
    head.classList.toggle("is-doing", Boolean(page.doing));
    if (lit !== (sleeve || title)) {
      lit = sleeve || title;
      cover.replaceChildren(sleeveImage({ id: sleeve, title }, 1200));
      head.querySelector(".box-light")?.remove();
      if (sleeve) boxLight(head, [`sleeve:${sleeve}`]);
    }
    trayWent(wrong, page.failed);
    const parts = [head];
    parts.push(askPart());
    if (page.albums.length > 1) {
      const tabs = el("div", "line");
      tabs.append(...page.albums.map((each, n) => {
        const key = press("ma-btn", () => {
          at = n;
          draw();
        }, each.name || `Album ${n + 1}`);
        lightKey(key, n === at);
        return key;
      }));
      parts.push(tabs);
    }
    const which = el("section", "tray-part"), asks = el("div", "artist-kind tray-which");
    asks.append(el("h3", "", "Which release is it?"), field);
    which.append(asks);
    if (page.why) which.append(el("p", "small is-wrong", page.why));
    if (album) which.append(options(album));
    parts.push(which);
    if (album) parts.push(copiesPart(), tracks(album));
    if (page.files.length) {
      const all = el("section", "tray-part"), box = el("div", "tray-files"), top = el("div", "artist-kind"), line = el("div", "line"), key = press("ma-btn", () => {
        files = !files;
        draw();
      }, files ? "Hide" : "Show");
      key.setAttribute("aria-expanded", String(files));
      line.append(key);
      top.append(el("h3", "", "All files"), el("span", "ma-data", page.files.length), line);
      box.hidden = !files;
      box.append(...page.files.map((file) => {
        const row = el("p", "tray-file");
        row.append(el("span", "tray-file-name", file.name), el("span", "ma-data", file.size), el("span"));
        return row;
      }));
      all.append(top, box);
      parts.push(all);
    }
    root.replaceChildren(...parts.filter(Boolean));
    if (spot) {
      words.focus();
      words.setSelectionRange(...spot);
    } else if (held) {
      [...root.querySelectorAll("button, input")].find((key) => nameOf(key) === held)?.focus({ preventScroll: true });
    }
  }

  root.tell = (now) => {
    // It was imported or thrown out while it was on show: back to the Inbox, where it says what became of it.
    if (now.gone && page && !page.gone) {
      leave({ kind: "inbox" });
      return;
    }
    if (!page && now.searched) words.value = now.searched;
    // What a press was answered with is over once Doctor is done with it.
    if (page && page.waits && !now.waits) tellText(wrong, "");
    if (!now.waits) went.clear();
    page = now;
    draw();
  };
  return { title: "Inbox", root };
}

// ---- The pages, and asking again

const TRAYS = {
  soulseek: { ask: (place, have) => tauri.core.invoke("soulseek_found", { id: place.id, have }), draw: drawSeekPage, busy: (page) => page.running },
  review: { ask: (place, have) => tauri.core.invoke("inbox_review", { key: place.id, have }), draw: drawReviewPage, busy: (page) => page.waits },
};
// Whether one of these pages, or the Inbox, can be seen.
const trayIsOn = (place) => Boolean(place) && shown && !document.hidden && (place.kind === "inbox" || Object.hasOwn(TRAYS, place.kind)) && byId("settings").hidden && !nowIsOpen();
let trayAsked = 0, trayAsking = false, trayWrong = false, trayOn = null, trayTurn = 0;
// Something was pressed: it is asked for again at once, and an answer that is on its way since before counts for nothing.
function traySoon() {
  trayAsked = 0;
  trayTurn += 1;
  boxSoon();
}

// A search, or a folder. When it is asked for again it changes in place.
async function trayPlace(place, have) {
  const kind = TRAYS[place.kind], turn = trayTurn, got = await kind.ask(place, (have && have[0]) || null);
  if (have && turn !== trayTurn) return null;
  trayAsked = performance.now();
  trayOn = place;
  if (got.same) return null;
  place.busy = kind.busy(got.page);
  if (have) {
    const root = here === place && view.querySelector(".tray");
    if (root) {
      place.marks = [got.mark];
      root.tell(got.page);
    }
    return null;
  }
  const made = kind.draw(place);
  made.root.tell(got.page);
  return { title: made.title, nodes: [made.root], empty: "", marks: [got.mark] };
}

// The number on the tab, and on the app's own icon.
let trayBadge = keptChoice("inbox-badge", "on") === "on", trayTold = -1, trayWaits = 0;

let trayDrawn = 0;
function drawTrayCount(count) {
  [trayWaits, trayDrawn] = [count, performance.now()];
  drawInboxKey();
  tellBadge(count);
}

// The Inbox's tab has the number of what waits. When nothing does, a square says that something wanted came.
function drawInboxKey() {
  const tab = byId("go-inbox"), box = here && boxes.get(here);
  let number = tab.querySelector(".tab-count");
  if (trayWaits && !number) tab.append((number = el("span", "tab-count")));
  if (!trayWaits && number) number.remove();
  if (trayWaits) number.textContent = trayWaits > 99 ? "99+" : trayWaits;
  tab.classList.toggle("has-news", newsWaits > 0 && !trayWaits);
  const says = [trayWaits && plural(trayWaits, "album waits", "albums wait"), newsWaits && `${plural(newsWaits, "album", "albums")} you wanted came`].filter(Boolean);
  if (says.length) tab.setAttribute("aria-label", `Inbox. ${says.join(". ")}`);
  else tab.removeAttribute("aria-label");
  if (!box) return;
  box.count("waiting", trayWaits);
  box.news(newsWaits > 0);
}

function tellBadge(count) {
  const shown = trayBadge ? count : 0;
  if (shown === trayTold) return;
  trayTold = shown;
  tauri.core.invoke("badge", { count: shown }).catch((why) => note(`inbox: no number on the app's icon. ${why}`));
}

async function trayLooks() {
  if (!lineUp || byId("top").hidden || !byId("starting").hidden) return;
  const now = performance.now(), place = here, on = trayIsOn(place);
  // What a press left as it was on the Inbox is drawn for whoever comes back to it.
  if (boxOn && boxOn !== place) boxes.get(boxOn).settle();
  if (on && place.kind === "inbox") {
    boxLooks(place);
    return;
  }
  boxOn = null;
  if (!on || trayAsking) return;
  // One that was gone back to is as it was when it was left.
  if (trayOn !== place) trayAsked = 0;
  if (trayAsked && now - trayAsked < (place.busy ? TRAY_SOON : TRAY_LATER)) return;
  trayAsking = true;
  try {
    await trayPlace(place, place.marks);
    if (here === place && trayWrong) said("library-said", "", false);
    trayWrong = false;
  } catch (why) {
    trayAsked = performance.now();
    trayOn = place;
    if (here === place) {
      trayWrong = true;
      said("library-said", String(why), true);
    }
  }
  trayAsking = false;
}
setInterval(trayLooks, 500);

// The number on the app's icon, from the settings.
function setTrayBadge(on) {
  trayBadge = on;
  keepChoice("inbox-badge", on ? "on" : "off");
  tellBadge(trayWaits);
}
