// The playlists from Apple Music that are not in Navidrome yet: a tab of its own on Playlists, there for as long as one is
// left to import or delete. An import is made in Navidrome by Library Doctor, with the songs that are here; the others stand
// greyed in it (absent.js). What is listed and what is said of it come from the Rust side (engine/src/imports.rs).
//
// Read after playlists.js, and before library.js, whose functions it uses once things are pressed.
"use strict";

// How often it is looked whether one is made, while that is awaited, in ms.
const IMPORTS_EVERY = 10 * 1000;
// For how long the tab stays once nothing is left on it, so that the last one deleted can still be brought back.
const IMPORTS_STAY = 8 * 1000;
let importsTimer = 0, importsLeave = 0;
// How many playlists there are, for the other tab.
let ownLists = null;

const hasImports = (place) => place.kind === "playlists" && place.tab === "apple";

// The two tabs, when there is a second one. `open` is the name of the one on show.
function listTabs(open, imports) {
  const tabs = el("div", "past-views wish-tabs list-tabs");
  for (const [name, words, many] of [["own", "Playlists", ownLists], ["apple", "Apple Music", imports]]) {
    const tab = press("past-view", async () => {
      if (name === open) return;
      const place = name === "apple" ? { kind: "playlists", tab: "apple" } : { kind: "playlists" };
      await go(place, false);
      if (here === place) comeIn(view, 220);
    });
    tab.dataset.tab = name;
    tab.append(el("span", "", words), el("span", "ma-data", many || ""));
    tab.classList.toggle("is-on", name === open);
    tab.classList.toggle("online-only", name === "apple");
    tab.setAttribute("aria-pressed", String(name === open));
    tabs.append(tab);
  }
  return tabs;
}

// Its own cover when Atlas has one, else four of its albums, one, or its first letter.
function importCover(list) {
  const box = el("span", "import-cover");
  const letter = () => box.replaceChildren(el("b", "", ([...(list.name || "").trim()][0] || "?").toUpperCase()));
  const albums = () => {
    if (!list.faces.length) return letter();
    box.classList.toggle("is-four", list.faces.length === 4);
    box.replaceChildren(...(list.faces.length === 4 ? list.faces : list.faces.slice(0, 1)).map((id) => coverImage(id)));
  };
  if (!list.art) {
    albums();
    return box;
  }
  const picture = el("img", "cover");
  picture.alt = "";
  picture.loading = "lazy";
  picture.decoding = "async";
  picture.addEventListener("error", albums);
  picture.src = mediaBase + list.art;
  box.append(picture);
  return box;
}

// ---- What a press does. Each says what went wrong by itself, and hands back whether it went. `place.page` is told: the
// tab may have been drawn anew meanwhile.

async function importsBring(ids, place) {
  const answer = await changeList("imports_bring", { ids });
  if (answer) place.page.came(answer.ids);
  return Boolean(answer);
}

async function importsDelete(ids, place) {
  const answer = await changeList("imports_delete", { ids });
  if (answer) place.page.went(answer.ids);
  return Boolean(answer);
}

async function importsBack(ids, place) {
  if ((await changeList("imports_back", { ids })) !== undefined) place.page.back(ids);
}

// ---- The tab

// One playlist on it. One that was just deleted is a thin line with the way back.
function importRow(list, place) {
  const row = el("div", "import");
  row.dataset.id = list.id;
  row.dataset.stands = list.stands;
  if (list.gone) {
    row.classList.add("is-gone");
    const undo = press("ma-btn online-only", () => importsBack([list.id], place));
    undo.textContent = "Undo";
    undo.setAttribute("aria-label", `Undo · ${list.name}`);
    row.append(el("span", "small", `Deleted “${list.name}”`), undo);
    return row;
  }
  const open = press("import-open", () => go({ kind: "import", id: list.id }));
  const about = el("span", "import-about");
  about.append(el("span", "import-name", list.name || "No name"), el("span", "ma-data", list.line.join("  //  ")));
  if (list.copy && !list.stands) about.append(el("span", "small import-copy", "All its songs are in another one by this name"));
  open.append(importCover(list), about);
  row.append(open);
  if (list.stands) {
    const said = el("span", "small import-said", list.said);
    said.title = list.said;
    row.append(said);
    return row;
  }
  const keys = el("div", "import-keys");
  const once = (act) => async () => {
    for (const key of keys.children) key.disabled = true;
    if (!(await act([list.id], place))) for (const key of keys.children) key.disabled = false;
  };
  const bring = press("ma-btn online-only", once(importsBring)), bin = press("ma-icon online-only is-danger", once(importsDelete));
  bring.textContent = "Import";
  bring.setAttribute("aria-label", `Import · ${list.name}`);
  buttonIcon(bin, "bin", `Delete · ${list.name}`);
  keys.append(bring, bin);
  row.append(keys);
  return row;
}

// The tab, for as long as it is open. A press changes the row it is on, and nothing else moves.
function importsPage(place, lists) {
  const root = el("div", "imports"), rows = el("div", "import-rows");
  let tabs = el("div"), head = el("div");
  root.append(tabs, head, rows);
  const all = new Map(lists.map((list) => [list.id, list]));
  const rowOf = (id) => [...rows.children].find((row) => row.dataset.id === id);
  const left = () => [...all.values()].filter((list) => !list.gone && !list.stands);
  place.page = {
    came: (ids) => change(ids, { stands: "moving", said: "On its way to your playlists" }),
    went: (ids) => {
      place.binned = ids.length > 1 ? ids : null;
      change(ids, { gone: true });
    },
    back: (ids) => {
      place.binned = null;
      change(ids, { gone: false });
    },
  };
  const change = (ids, what) => {
    for (const id of ids) {
      if (!all.has(id)) continue;
      Object.assign(all.get(id), what);
      const list = all.get(id), row = importRow(list, place);
      // Many at once leave no lines behind: one key above brings them all back.
      row.hidden = Boolean(list.gone && place.binned);
      rowOf(id).replaceWith(row);
    }
    place.gone = [...all.values()].filter((list) => list.gone);
    drawHead();
    lookForImports(place);
    // Which are copies depends on which others are there, so it is asked for again.
    clearTimeout(place.soon);
    place.soon = setTimeout(() => here === place && shown && refresh(true), 500);
  };
  const drawHead = () => {
    const open = left(), copies = open.filter((list) => list.copy), there = [...all.values()].filter((list) => !list.gone).length;
    const now = listTabs("apple", there), part = el("div", "import-head"), keys = el("div", "line release-actions");
    tabs.replaceWith(now);
    tabs = now;
    part.append(el("p", "small", open.length ? "Import makes the playlist in Navidrome with the songs you have. The others stand greyed in it, each with its own “Get it”. Nothing in Apple Music changes."
      : there ? "Nothing is left to choose. This tab goes once these are in your playlists." : "Nothing is left here, so this tab goes away."));
    if (open.length > 1) {
      const every = press("ma-btn online-only", async () => {
        const empty = open.filter((list) => !list.here).length;
        const more = [copies.length && `${plural(copies.length, "is a copy", "are copies")} of another one.`, empty && `${plural(empty, "starts", "start")} out empty, as none of its songs are here yet.`].filter(Boolean).join(" ");
        if (await askSure(`Import all ${open.length} playlists? They come in within a few minutes. ${more}`.trim(), "Import them")) importsBring(open.map((list) => list.id), place);
      });
      every.textContent = `Import all ${open.length}`;
      keys.append(every);
      if (copies.length) {
        const same = press("ma-btn online-only", async () => {
          // As they are now: a copy whose other one was deleted a moment ago is the only one left.
          same.disabled = true;
          const now = await tauri.core.invoke("imports", { have: null }).then((got) => got.page.copies, (why) => (said("library-said", String(why), true), []));
          if (!now.length || !(await importsDelete(now, place))) same.disabled = false;
        });
        same.textContent = `Delete ${plural(copies.length, "copy", "copies")}`;
        same.title = "The ones whose songs are all in another one by the same name";
        keys.append(same);
      }
      const bin = press("ma-icon online-only is-danger", async () => {
        if (await askSure(`Delete all ${open.length} from this list? Nothing in Apple Music, Navidrome or your library changes. You can undo it here right after, and later on Atlas's Playlists page, under Deleted.`, "Delete them", "Delete all of these")) importsDelete(open.map((list) => list.id), place);
      });
      buttonIcon(bin, "bin", `Delete all ${open.length}`);
      keys.append(bin);
    }
    if (place.binned) {
      const ids = place.binned, undo = press("ma-btn online-only", () => importsBack(ids, place));
      undo.textContent = "Undo";
      undo.setAttribute("aria-label", `Undo · ${ids.length} deleted`);
      keys.append(el("span", "small", `${ids.length} deleted.`), undo);
    }
    if (keys.children.length) part.append(keys);
    head.replaceWith(part);
    head = part;
  };
  rows.append(...lists.map((list) => {
    const row = importRow(list, place);
    row.hidden = Boolean(list.gone && place.binned);
    return row;
  }));
  drawHead();
  place.moves = () => [...all.values()].some((list) => list.stands && !list.gone);
  place.done = () => ![...all.values()].some((list) => !list.gone);
  return root;
}

// While one is being made it is looked now and then whether it is there. Once nothing is left the tab goes.
function lookForImports(place) {
  clearTimeout(importsTimer);
  clearTimeout(importsLeave);
  if (place.done && place.done()) {
    importsLeave = setTimeout(async () => {
      if (here !== place) place.stale = true;
      if (here !== place || !place.done()) return;
      await go({ kind: "playlists" }, false);
      if (here && here.kind === "playlists" && !here.tab) comeIn(view, 220);
    }, IMPORTS_STAY);
    return;
  }
  if (!place.moves || !place.moves()) return;
  importsTimer = setTimeout(async () => {
    if (here !== place) {
      // Back on it, it is asked for again.
      place.stale = true;
      return;
    }
    if (shown && !document.hidden && lineUp) await refresh(true);
    lookForImports(place);
  }, IMPORTS_EVERY);
}

async function importsPlace(place, have) {
  const got = await tauri.core.invoke("imports", { have: have ? have[0] : null });
  if (got.same) return null;
  // What was deleted a moment ago keeps its line, where it was, also when this answer is from just before that.
  const lists = got.page.lists, was = place.order || [];
  for (const gone of place.gone || []) {
    const still = lists.find((list) => list.id === gone.id);
    if (still) {
      still.gone = true;
      continue;
    }
    const at = lists.findIndex((list) => was.indexOf(list.id) > was.indexOf(gone.id));
    lists.splice(at < 0 ? lists.length : at, 0, gone);
  }
  place.order = lists.map((list) => list.id);
  // One that is made by now is on the other tab.
  playlistsChanged();
  const root = importsPage(place, lists);
  lookForImports(place);
  return { title: "Playlists", nodes: [root], empty: "", marks: [got.mark] };
}

// ---- One of them, opened: its songs, the ones that are not here greyed.

async function importPlace(place) {
  const list = await tauri.core.invoke("imports_one", { id: place.id });
  const head = el("div", "album-head"), about = el("div", "about"), keys = el("div", "line release-actions");
  // Back on the tab, it stands there as what became of it.
  const tab = trail.map((was) => was.place).filter(hasImports).pop();
  place.page = { came: () => {}, went: ([id]) => id && tab && (tab.gone = [...(tab.gone || []), { ...list, gone: true }]) };
  const done = (act) => async () => {
    for (const key of keys.children) key.disabled = true;
    if (await act([list.id], place)) leave(tab || { kind: "playlists", tab: "apple" });
    else for (const key of keys.children) key.disabled = false;
  };
  const bring = press("ma-btn online-only", done(importsBring)), bin = press("ma-icon online-only is-danger", done(importsDelete));
  bring.textContent = "Import";
  buttonIcon(bin, "bin", `Delete · ${list.name}`);
  if (!list.stands) keys.append(bring, bin);
  about.append(el("h2", "display-m", list.name || "No name"), el("p", "ma-data", list.line.join("  //  ")), keys);
  if (list.said) about.append(el("p", "small", list.said));
  const cover = importCover(list);
  cover.classList.add("is-large");
  head.append(cover, about);
  const rows = el("div", "import-songs");
  rows.append(...list.songs.map((song, at) => {
    const row = el("div", `import-song${song.here ? "" : " is-absent"}`);
    row.append(el("span", "ma-data", at + 1), el("span", "import-title", song.title || "No title"), el("span", "small", [song.artist, song.album].filter(Boolean).join(" · ")), el("span", "small import-here", song.here ? "" : "Not here yet"));
    return row;
  }));
  return { title: "Playlist from Apple Music", nodes: [head, rows], empty: list.songs.length ? "" : "There is no song in it.", marks: [] };
}
