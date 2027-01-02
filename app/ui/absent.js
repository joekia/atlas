// The songs of an imported playlist, or of an album's release, that are not in the library yet: greyed, each where it belongs, with how
// it stands on the wishlist and a key that gets it. They are in no list that is played. What is missing, where it goes and what is said
// of it are told by the Rust side (engine/src/absent.rs).
//
// Read after playlists.js and wishes.js, and before library.js and story.js, whose functions it uses once things are pressed.
"use strict";

// How often it is looked how far they are, while one is on its way and on show, in ms.
const ABSENT_EVERY = 30 * 1000;
let absentTimer = 0;

// Hidden and shown in the menu under Show.
let absentShown = keptChoice("absent-songs") !== "hidden";

// What is missing as it is now: with its playlist, or by itself on an album's page.
const absentAgain = () => (here?.whole ? here.whole.ask() : refresh(true));

// One change to the wishlist, and then what is missing as it is now. A refusal is said, and nothing changes. `done` is called once it
// is taken, before the rest is asked for again.
async function absentAsk(key, command, about, done = () => {}) {
  key.disabled = true;
  try {
    const answer = await tauri.core.invoke(command, about);
    done();
    wishesChanged();
    await absentAgain();
    return answer || {};
  } catch (why) {
    said("library-said", String(why), true);
    return null;
  } finally {
    // When nothing came of it the row stands as it did, with this same key.
    key.disabled = false;
  }
}

// How one stands, in a few words. What waits in the Inbox leads there, and what is on another album to that one.
function absentLine(one, words = one.line) {
  const line = el("span", "small absent-line"), to = one.elsewhere ? { kind: "album", id: one.elsewhere.album_id } : one.stands === "here" && { kind: "inbox", tab: "waiting" };
  const way = to && press("link", () => go(to), words);
  // (for the menu of a right click, several.js)
  if (one.elsewhere) [way.dataset.sign, way.inMenu] = ["albums", "Go to the album"];
  line.append(way || words);
  line.title = one.more || words;
  return line;
}

function absentRetry(id, title) {
  const again = press("ma-icon online-only", async () => {
    const answer = await absentAsk(again, "want_again", { id });
    if (answer && answer.said) said("library-said", answer.said, false);
  });
  buttonIcon(again, "again", `Have deepcrate look once more · ${title}`);
  return again;
}

// The bookmark: filled when it is on the wishlist, and a press takes it off. A song that comes with its album can't be taken off by itself.
function absentMark(one) {
  const title = one.title || "No title";
  const key = press("ma-icon online-only absent-mark", () => (one.wanted
    ? absentAsk(key, "want_remove", { id: one.wanted }, () => draw(false))
    : absentAsk(key, "want_add", { what: one.again }, () => draw(true))));
  const draw = (on) => {
    buttonIcon(key, on ? "wanted" : "want", one.with_album ? `It comes with the album · ${title}` : on ? `Take it off your wishlist · ${title}` : `Want it · ${title}`);
    lightKey(key, on);
  };
  draw(Boolean(one.wanted || one.with_album));
  key.disabled = Boolean(one.with_album);
  return key;
}

function absentTitle(one) {
  const title = el("span", "absent-title", one.title || "No title");
  title.title = title.textContent;
  return title;
}

// How far it is, as a line at the foot of its row.
function absentFar(one) {
  const far = el("span", "absent-far");
  far.hidden = one.far === null;
  far.style.setProperty("--far", one.far || 0);
  return far;
}

function absentRow(one) {
  const row = el("div", "absent"), how = el("div", "absent-how");
  row.dataset.stands = one.stands;
  how.append(absentLine(one));
  if (one.retry) how.append(absentRetry(one.retry, one.title));
  if (one.wanted) {
    how.append(absentMark(one));
  } else if (!one.line) {
    const get = press("ma-btn online-only", () => absentAsk(get, "want_add", { what: one.again }), "Get it");
    get.setAttribute("aria-label", `Get it · ${one.title}`);
    get.title = "Put it on your wishlist, where deepcrate looks for it";
    how.append(get);
  }
  row.append(el("span"), el("span", "cover past-none"), absentTitle(one), el("span", "small absent-artist", [one.artist, one.album].filter(Boolean).join(" · ")), how, absentFar(one));
  return row;
}

// Puts the ones that are not here between the rows of the ones that are.
function putAbsent(rows, songs) {
  const behind = new Map([...rows.querySelectorAll(".track[data-at]")].map((row) => [Number(row.dataset.at), row]));
  for (const one of songs) {
    const row = absentRow(one), last = behind.get(one.after);
    if (last) last.after(row);
    else if (one.after) rows.append(row);
    else rows.prepend(row);
    // The next one behind the same song comes behind this one.
    behind.set(one.after, row);
  }
}

// What is said of them under the playlist's name, with a key that gets all that nobody looks for yet, and its Undo.
function absentTold(list, place) {
  const { id, songs } = list.absent, open = songs.filter((one) => !one.line).length;
  const part = el("div", "absent-told"), many = plural(songs.length, "song is", "songs are");
  part.append(el("p", "small", place.gotAll ? `${plural(place.gotAll.length, "song", "songs")} went on your wishlist.` : `${many} not here yet. Each goes in its place once it is in your library.`));
  if (place.gotAll) {
    const undo = press("ma-btn online-only", async () => {
      const ids = place.gotAll;
      place.gotAll = null;
      if (!(await absentAsk(undo, "want_none", { ids }))) place.gotAll = ids;
    }, "Undo");
    part.append(undo);
  } else if (open > 1) {
    const all = press("ma-btn online-only", async () => {
      all.disabled = true;
      try {
        place.gotAll = (await tauri.core.invoke("want_all", { list: id })).ids;
        wishesChanged();
        await refresh(true);
      } catch (why) {
        said("library-said", String(why), true);
      }
      all.disabled = false;
    }, open === songs.length ? `Get all ${open}` : `Get the other ${open}`);
    part.append(all);
  }
  return part;
}

// While one is on its way, or nobody knows yet which are missing, it is asked for again now and then: an album says in how many
// seconds (`place.absentMoves`). Not while a song of it is held.
function lookForAbsent(place) {
  clearTimeout(absentTimer);
  if (!place.absentMoves) return;
  absentTimer = setTimeout(async () => {
    if (here === place && shown && !document.hidden && lineUp && !view.querySelector(".track.is-held")) await absentAgain();
    // Also after a time that nobody answered.
    if (here === place) lookForAbsent(place);
  }, typeof place.absentMoves === "number" ? place.absentMoves * 1000 : ABSENT_EVERY);
}

const drawAbsent = () => byId("library").classList.toggle("hides-absent", !absentShown);
drawAbsent();

function setAbsent(on) {
  absentShown = on;
  drawAbsent();
  keepChoice("absent-songs", on ? "shown" : "hidden");
}
const absentSwitch = () => switchRow("Songs that are not here yet", absentShown, setAbsent);

// ---- An album's page, with the songs of its release that are not here

// What was told of the last forty albums, by their number and their songs: it is there at once when the page is drawn again, and what is
// new comes behind it.
const wholeAlbums = new Map(), WHOLE_KEPT = 40;
// How long a page that is drawn again waits for what it lacks when that is not kept, in ms. Without it the songs would jump twice.
const WHOLE_WAIT = 900;

// A missing song in an album: its number, title and length where the others have theirs, and its bookmark at the end, always in sight.
function albumAbsentRow(one) {
  const row = el("div", "absent"), name = el("div", "absent-name"), how = el("div", "absent-how");
  row.dataset.stands = one.stands;
  row.classList.toggle("is-wanted", Boolean(one.wanted || one.with_album));
  name.append(absentTitle(one));
  if (one.who) name.append(el("span", "small absent-artist", one.who));
  if (one.line) how.append(absentLine(one));
  if (one.retry) how.append(absentRetry(one.retry, one.title));
  row.append(el("span", "ma-data track-number", one.number), name, how, el("span", "ma-data absent-time", one.seconds ? clock(one.seconds) : ""),
    one.wanted || one.with_album || one.again ? absentMark(one) : el("span"), absentFar(one));
  return row;
}

// A key with the bookmark before its words.
function wholeKey(sign, words, onPress) {
  const key = press("ma-btn online-only whole-key", onPress, words), mark = el("span", "whole-sign");
  mark.innerHTML = `<svg width="12" height="12" viewBox="0 0 14 14" aria-hidden="true">${SIGNS[sign]}</svg>`;
  key.prepend(mark);
  return key;
}

// The songs an album's page lacks. The page is drawn without them: they come in softly when they are told, between the rows it has, which
// stay as they are. `rows` has the rows of `songs`, and `songs` is what the page plays: it stays the same list, in the order on show.
// `under` is the line under the keys, and `none` the one under the songs when nobody knows which release it is.
function wholeAlbum({ place, album, facts, rows, songs, under, none }) {
  const ids = songs.map(({ id }) => id), name = [album.id, ...ids].join(" "), plain = [...rows.childNodes];
  const songOf = new Map(songs.map((song) => [song.id, song])), rowOf = new Map(plain.filter((row) => row.dataset.song).map((row) => [row.dataset.song, row]));
  let away = new Map(), on = null, turn = 0;

  // The rows in their order. Those that say the same as before stay.
  function listed(page) {
    const nodes = [], was = away, left = page.more && !place.allAbsent, songsOn = (disc) => page.rows.some((row) => row.disc === disc && row.song);
    let disc = null, isShort = false;
    away = new Map();
    for (const row of page.rows) {
      const one = row.absent, own = row.disc !== null;
      if (one?.late && left) {
        if (!isShort) nodes.push(allOfThem(page));
        isShort = true;
        continue;
      }
      if (own ? page.discs > 1 && row.disc !== disc : disc !== undefined) {
        disc = own ? row.disc : undefined;
        const head = el("p", "ma-label", own ? `Disc ${disc}` : "Not on this release");
        head.classList.toggle("absent-head", own && !songsOn(disc));
        nodes.push(head);
      }
      if (one) {
        const key = [row.disc, one.number, one.title].join(" "), told = JSON.stringify(one), before = was.get(key);
        away.set(key, before?.told === told ? before : { told, row: albumAbsentRow(one) });
        nodes.push(away.get(key).row);
      } else {
        nodes.push(rowOf.get(row.song));
      }
    }
    return nodes;
  }

  function allOfThem(page) {
    const box = el("div", "absent-rest");
    box.append(press("ma-btn", () => {
      const before = new Set(away.keys());
      place.allAbsent = true;
      draw(page);
      [...away].find(([key]) => !before.has(key))?.[1].row.querySelector("button")?.focus({ preventScroll: true });
    }, page.more));
    return box;
  }

  function draw(page) {
    const first = !away.size, held = [...away].find(([, { row }]) => row.contains(document.activeElement))?.[0];
    // What was there stays where it is on the screen, also when something comes in above it.
    const box = here === place && shown && rows.isConnected && scroller(), edge = box && box.getBoundingClientRect().top;
    const mark = box && box.scrollTop > 0 && plain.find((row) => row.dataset.song && row.getBoundingClientRect().bottom > edge), at = mark && mark.getBoundingClientRect().top;
    const nodes = page.rows.length ? listed(page) : ((away = new Map()), plain), stays = new Set(nodes);
    for (const node of [...rows.childNodes]) if (!stays.has(node)) node.remove();
    let next = rows.firstChild;
    for (const node of nodes) {
      if (node === next) next = next.nextSibling;
      else rows.insertBefore(node, next);
    }
    const order = page.rows.length ? page.rows.flatMap(({ song }) => song || []) : ids;
    songs.splice(0, songs.length, ...order.map((id) => songOf.get(id)));
    rows.classList.toggle("has-absent", away.size > 0);
    facts.textContent = [album.year, page.count || plural(ids.length, "song", "songs"), album.seconds ? clock(album.seconds) : ""].filter(Boolean).join("  //  ");
    tells(page);
    if (held && !rows.contains(document.activeElement)) [...(away.get(held)?.row.querySelectorAll("button:enabled") || [])].at(-1)?.focus({ preventScroll: true });
    if (mark) {
      box.style.overflowAnchor = "none";
      box.scrollTop += mark.getBoundingClientRect().top - at;
      requestAnimationFrame(() => requestAnimationFrame(() => (box.style.overflowAnchor = "")));
    } else if (box && first && slides()) {
      rowsOpen([under, none, ...rows.querySelectorAll(".absent, .absent-rest, .absent-head")]);
    }
  }

  function tells(page) {
    const isNone = page.state === "none", nodes = [];
    if (page.line && !isNone) nodes.push(absentLine({ stands: page.stands, line: page.line }));
    if (page.all) {
      const key = wholeKey("want", page.all.words, () => absentAsk(key, "want_add", { what: page.all.what }));
      key.title = "Puts the album on your wishlist as one, where deepcrate looks for it";
      nodes.push(key);
    }
    if (page.retry) nodes.push(absentRetry(page.retry, album.name));
    if (page.off) {
      const key = wholeKey("wanted", page.off.words, () => absentAsk(key, "want_remove", { id: page.off.id }));
      key.title = "Takes the album off your wishlist";
      nodes.push(key);
    }
    const isHeld = under.contains(document.activeElement);
    under.dataset.stands = page.stands;
    under.replaceChildren(...nodes);
    if (isHeld) (under.querySelector("button.whole-key") || rows.querySelector("button:enabled"))?.focus({ preventScroll: true });
    none.replaceChildren(...(isNone ? [el("span", "small", page.line), press("ma-btn online-only", () => go({ kind: "reimport", id: album.id }), "Pick the release")] : []));
  }

  // What is missing now. When that can't be told, or is what stands there, the page stays as it is.
  async function ask() {
    const mine = ++turn;
    let got;
    try {
      got = await tauri.core.invoke("album_songs", { id: album.id, songs: ids, have: on && on.mark });
    } catch (why) {
      return note(`page: which songs ${album.name} lacks was not told. ${why}`);
    }
    if (mine !== turn) return;
    if (!got.same && !(on && got.page.state === "unsure")) show(got);
    const { mark, page } = on;
    place.absentMoves = page.again_in;
    if (here === place) lookForAbsent(place);
    // One of them came in since the page was drawn.
    if (page.anew && place.cameIn !== mark && here === place && shown) {
      place.cameIn = mark;
      refresh(true);
    }
  }

  function show(got) {
    on = got;
    wholeAlbums.delete(name);
    if (got.page.state !== "unsure") wholeAlbums.set(name, got);
    if (wholeAlbums.size > WHOLE_KEPT) wholeAlbums.delete(wholeAlbums.keys().next().value);
    draw(got.page);
  }

  place.whole = { ask };
  const kept = lineUp && wholeAlbums.get(name);
  if (kept) show(kept);
  const asked = ask();
  // (drawn again with what it had, or with it a moment later)
  return { soon: () => (kept ? null : Promise.race([asked, new Promise((done) => setTimeout(done, WHOLE_WAIT))])) };
}

// Rows open to their height, so that what is under them moves on and does not jump.
function rowsOpen(nodes) {
  const closed = { height: "0px", minHeight: "0px", paddingBlock: "0px", marginBlock: "0px", opacity: 0 };
  const high = nodes.map((node) => [node, node.childNodes.length ? node.offsetHeight : 0]).filter(([, height]) => height);
  for (const [node, height] of high) {
    node.classList.add("is-sliding");
    const comes = node.animate([closed, { height: `${height}px`, opacity: 1 }], { duration: 320, easing: "cubic-bezier(.2, .7, .2, 1)" });
    comes.finished.catch(() => {}).then(() => node.classList.remove("is-sliding"));
  }
}
