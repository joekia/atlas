// What the wishlist and the new releases are drawn with: the cards, rows and keys on the Inbox's tabs Wanted, Releases and
// Arrived (inbox-page.js). And at the end of an artist's page, what of theirs is not in the library.
//
// It is Atlas's own wishlist, the one on its web pages. What is new, whose it is and every date are told by the Rust side
// (engine/src/wishes.rs). Read after app.js and before library.js, whose functions it uses once something is on show.
"use strict";

// How often it is looked whether something came, and whether Atlas is done looking for releases, in ms.
const NEWS_EVERY = 15 * 60 * 1000, LOOKING_EVERY = 12 * 1000;
// How often it is looked how far a download is, while one is on its way and on show, in ms.
const MOVING_EVERY = 30 * 1000;
// How many cards a list starts with, and how many More adds.
const WISH_CARDS = 24, MISSING_CARDS = 12;

// Which of the new ones are on show.
let wishShows = "fresh";
// What came since the tab with it was last open, by its places on the list. They are marked until the app is closed.
const wishNews = new Set();
// How many of them nobody has looked at yet.
let newsWaits = 0;

const askWishes = (have) => tauri.core.invoke("wishes", { now: Math.floor(Date.now() / 1000), ahead: -new Date().getTimezoneOffset(), have: have || null });

// ---- A sleeve, and the keys on it

// The cover of an album that may not be in the library, by MusicBrainz's id for it (`one.id`). Without one, the cover of
// what the library has of it (`one.album`). Without that too, its name stands where a cover would.
function sleeveImage(one, size) {
  const box = el("span", "wish-sleeve"), picture = el("img", "cover");
  const bare = () => {
    if (one.album) {
      const theirs = coverImage(one.album, 0, one.album);
      theirs.addEventListener("error", () => theirs.replaceWith(el("span", "wish-bare", one.title)));
      box.replaceChildren(theirs);
    } else {
      box.replaceChildren(el("span", "wish-bare", one.title));
    }
  };
  if (!one.id) {
    bare();
    return box;
  }
  picture.alt = "";
  picture.loading = "lazy";
  picture.decoding = "async";
  picture.addEventListener("load", () => picture.classList.add("is-lit"));
  picture.addEventListener("error", bare);
  picture.src = `${mediaBase}/sleeve/${one.id}/${size}`;
  box.append(picture);
  return box;
}

// Every key for the same release, on every page that is kept for Back, says the same.
function tellWanted(release, wanted) {
  for (const node of [...view.childNodes, ...trail.flatMap((was) => was.nodes || [])]) {
    for (const key of node.querySelectorAll(".want-key")) {
      if (release && key.dataset.release === release) key.drawWanted(wanted);
    }
  }
}

// Something was put on the wishlist or taken off. An Inbox that is kept for Back is asked for again once it is back.
function wishesChanged() {
  for (const was of trail) {
    if (was.place.kind === "inbox") was.place.stale = true;
  }
}

// The key that puts a release on the wishlist, and takes it off again.
function wantKey(one, source) {
  const key = press("ma-icon online-only want-key", async () => {
    key.disabled = true;
    try {
      if (one.wanted) {
        await tauri.core.invoke("want_remove", { id: one.wanted });
        one.wanted = null;
      } else {
        one.wanted = (await tauri.core.invoke("want_add", { what: { ...one, source } })).id;
      }
      tellWanted(one.id, one.wanted);
      wishesChanged();
      await wishesAgain();
    } catch (why) {
      said("library-said", String(why), true);
    }
    key.disabled = false;
    key.drawWanted(one.wanted);
  });
  if (one.id) key.dataset.release = one.id;
  key.drawWanted = (wanted) => {
    one.wanted = wanted;
    buttonIcon(key, wanted ? "wanted" : "want", wanted ? `On your wishlist. Press to take it off · ${one.title}` : `Want it · ${one.title}`);
    key.classList.toggle("is-on", Boolean(wanted));
    key.setAttribute("aria-pressed", String(Boolean(wanted)));
  };
  key.drawWanted(one.wanted);
  return key;
}

// The key that leaves a release out from now on. Its card says so until the page is drawn again, with a way back.
function ignoreKey(one, card) {
  const tell = async (on) => {
    try {
      await tauri.core.invoke("release_ignore", { what: one, on });
      card.classList.toggle("is-left-out", on);
    } catch (why) {
      said("library-said", String(why), true);
    }
  };
  const key = press("ma-icon online-only wish-ignore wish-late", () => tell(true)), undo = press("ma-btn wish-undo", () => tell(false));
  buttonIcon(key, "out", `Not for me · ${one.title}`);
  undo.textContent = "Bring back";
  card.append(undo);
  return key;
}

// The artist of a release: a way to their page when they have one.
function wishArtist(one) {
  if (!one.artist_id) return el("span", "small", one.artist);
  const name = press("wish-artist small", () => go({ kind: "artist", id: one.artist_id }));
  name.textContent = one.artist;
  return name;
}

// The cover of a release. It opens the album when the library has it.
function wishCover(one, size) {
  const sleeve = sleeveImage(one, size);
  if (!one.album) return sleeve;
  const open = press("wish-open", () => go({ kind: "album", id: one.album }));
  open.setAttribute("aria-label", `Open ${one.title}`);
  open.append(sleeve);
  return open;
}

// ---- What comes out, and what is new

// Something that is not out yet: its day, in the light of its cover.
function comingCard(one) {
  const card = el("article", "wish-out"), words = el("div", "wish-words"), keys = el("div", "wish-keys"), day = el("p", "wish-date", one.day);
  day.title = one.far || "The day is not known yet";
  words.append(day, el("h4", "wish-title", one.title), wishArtist(one));
  const more = [one.kind !== "Album" && one.kind, one.album && "Some of its songs are here"].filter(Boolean).join(" · ");
  if (more) words.append(el("p", "ma-data", more));
  if (!one.album) keys.append(ignoreKey(one, card));
  keys.append(wantKey(one, "releases"));
  card.append(wishCover(one, 500), words, keys);
  // An album whose sleeve nobody has yet is lit by the songs that are here, or not at all.
  coverColours([`sleeve:${one.id}`]).then(({ read }) => {
    if (read || one.album) boxLight(card, [read ? `sleeve:${one.id}` : one.album]);
  });
  return card;
}

// A release in a grid. `withArtist` is false where everything is by the same one.
function releaseCard(one, { withArtist = true, ignore = true, source = "releases" } = {}) {
  const card = el("article", "wish-card"), top = el("div", "wish-top");
  top.append(wishCover(one, 500));
  if (!one.album) {
    const keys = el("div", "wish-keys"), find = findKey(one);
    // The bookmark is there at once, the others when it is pointed at.
    find.classList.add("wish-late");
    if (ignore) keys.append(ignoreKey(one, card));
    keys.append(find, wantKey(one, source));
    top.append(keys);
  }
  card.append(top, el("h4", "card-title", one.title));
  card.lastChild.title = one.title;
  if (withArtist) card.append(wishArtist(one));
  card.append(el("p", "ma-data", one.album ? "In your library" : [one.day, one.kind !== "Album" && one.kind].filter(Boolean).join(" · ")));
  return card;
}

// Cards in a grid, so many at first. More shows the rest, as many again at a time.
function wishGrid(all, card, first) {
  const part = el("div", "wish-part"), grid = el("div", "wish-grid"), more = press("ma-btn", () => add());
  let shown = 0;
  const add = () => {
    grid.append(...all.slice(shown, shown + first).map(card));
    shown = Math.min(all.length, shown + first);
    more.hidden = shown >= all.length;
    more.textContent = `More · ${all.length - shown}`;
  };
  add();
  part.append(grid, more);
  return part;
}

// A heading with keys beside it, one for each list that has something in it, and the list that is chosen under it.
function wishLists(title, lists, chosen, draw) {
  const some = lists.filter((list) => list.all.length), part = el("section", "wish-lists"), head = el("div", "artist-kind"), keys = el("div", "line");
  head.append(el("h3", "", title), keys);
  part.append(head);
  const pick = (which) => {
    for (const key of keys.children) {
      key.classList.toggle("is-on", key.dataset.list === which.name);
      key.setAttribute("aria-pressed", String(key.dataset.list === which.name));
    }
    part.querySelector(".wish-part")?.remove();
    part.append(draw(which));
  };
  keys.append(...some.map((list) => {
    const key = press("ma-btn", () => pick(list));
    key.dataset.list = list.name;
    key.textContent = `${list.label} ${list.all.length}`;
    return key;
  }));
  const first = some.find((list) => list.name === chosen) || some[0];
  if (first) pick(first);
  keys.hidden = some.length < 2 && (!first || first === lists[0]);
  return part;
}

// ---- What is wanted

// A row of the wishlist: what it is, how it stands, and its keys. `tell` gives it what is known now. Taken off, it stays
// where it is until the page is left, and Undo puts it back as it was.
function wantRow(first, rows) {
  const row = el("div", "want-row box-row"), words = el("div", "want-words"), line = el("p", "small want-line"), keys = el("div", "wish-keys"), bar = el("span", "want-far");
  let one = first, id = one.id;
  const open = one.again.why === "replace" && one.album;
  const sleeve = wishCover({ id: one.sleeve, album: open ? one.album : null, title: one.title }, 500);
  words.append(el("p", "want-title", one.title), el("p", "small", [one.artist, one.kind === "song" ? "Song" : one.year].filter(Boolean).join(" · ")));
  // What a press does with this one. A refusal is said, and nothing changes.
  const does = async (key, act) => {
    key.disabled = true;
    try {
      await act();
    } catch (why) {
      said("library-said", String(why), true);
    }
    key.disabled = false;
  };
  const again = press("ma-icon online-only want-again", () => does(again, async () => {
    const answer = await tauri.core.invoke("want_again", { id });
    said("library-said", (answer && answer.said) || "", false);
    await wishesAgain();
  }));
  const over = press("ma-icon online-only want-over", () => does(over, async () => {
    await tauri.core.invoke("want_hand_over", { id, mine: one.list !== "mine" });
    await wishesAgain();
  }));
  const key = press("ma-icon online-only want-key is-on", () => does(key, async () => {
    if (id) {
      await tauri.core.invoke("want_remove", { id });
      rows.delete(id);
      id = null;
    } else {
      id = (await tauri.core.invoke("want_add", { what: one.again })).id;
      rows.set(id, row);
    }
    tellWanted(one.sleeve, id);
    draw();
    await wishesAgain(false);
  }));
  const draw = () => {
    row.classList.toggle("is-off", !id);
    row.dataset.stands = id ? one.stands : "";
    if (id && one.stands === "here") {
      const there = press("link", () => go({ kind: "inbox", tab: "waiting" }));
      there.textContent = one.line;
      line.replaceChildren(there);
    } else {
      // That it is on the list is all there is to say of most of them. Since when is said when the row is pointed at.
      line.textContent = !id ? "Taken off your wishlist" : one.quiet ? "" : one.line;
      line.title = line.textContent;
    }
    words.title = id && one.quiet ? one.line : "";
    bar.hidden = !id || one.far === null;
    row.style.setProperty("--far", one.far || 0);
    again.hidden = !id || !one.retry;
    buttonIcon(again, "again", `Have deepcrate look once more · ${one.title}`);
    over.hidden = !id || !(row.hunting || one.list === "mine");
    if (one.list === "mine") buttonIcon(over, "crate", `Send it to deepcrate · ${one.title}`);
    else buttonIcon(over, "artists", `Do it myself · ${one.title}`);
    buttonIcon(key, id ? "wanted" : "want", id ? `Take it off your wishlist · ${one.title}` : `Put it back · ${one.title}`);
    key.classList.toggle("is-on", Boolean(id));
  };
  row.tell = (now, hunting) => {
    [one, id, row.hunting] = [now, now.id, hunting];
    draw();
  };
  keys.append(again, findKey(one), over, key);
  row.append(sleeve, words, line, keys, bar);
  return row;
}

// What has not come yet, on the lists of who finds it: deepcrate, you, and deepcrate again for clean copies of what is here
// but broken. A row that is on another list than before glides there.
function wantsPart() {
  const rows = new Map(), part = el("div", "want-lists");
  let away = new Set(), page = null;
  const list = (name, title) => {
    const box = el("section", `want-side is-${name}`), head = el("div", "artist-kind"), count = el("span", "ma-data"), under = el("p", "small"), some = el("div", "want-rows"), heading = el("h3", "", title);
    head.append(heading, count);
    box.append(head, under, some);
    box.tell = (all, words) => {
      const mine = all.filter((one) => rows.has(one.id)), left = mine.filter((one) => !away.has(one.id)).length;
      count.textContent = left || "";
      under.textContent = words;
      under.hidden = !words;
      for (const one of mine) rows.get(one.id).hidden = away.has(one.id);
      // All that is on it is on its way.
      box.hidden = mine.length > 0 && !left;
    };
    box.fill = (all) => some.replaceChildren(...all.map((one) => rows.get(one.id)));
    return Object.assign(box, { heading });
  };
  const theirs = list("theirs", ""), mine = list("mine", "Do it myself"), clean = list("clean", "Clean copies");
  clean.heading.title = "Albums you have that miss songs or skip";
  part.append(theirs, mine, clean);
  const on = (name) => page.wants.filter((one) => one.list === name);
  const lists = () => {
    theirs.heading.textContent = page.hunting ? "deepcrate looks for these" : "What you want";
    theirs.tell(on("theirs"), on("theirs").length ? (page.hunting ? "" : "deepcrate is switched off on Atlas, so nothing is looked for by itself.") : "Nothing. The bookmark on an album puts it here.");
    mine.tell(on("mine"), on("mine").length ? "" : "Nothing. The person on a row brings it here.");
    if (!page.hunting && !on("mine").length) mine.hidden = true;
    clean.tell(on("clean"), "");
    if (!on("clean").length) clean.hidden = true;
  };
  const tell = (now) => {
    page = now;
    const held = part.contains(document.activeElement) ? document.activeElement : null;
    const were = new Map([...rows].filter(([, row]) => row.isConnected && row.offsetParent).map(([id, row]) => [id, row.getBoundingClientRect()]));
    for (const id of [...rows.keys()]) if (!page.wants.some((one) => one.id === id)) rows.delete(id);
    for (const one of page.wants) {
      if (!rows.has(one.id)) rows.set(one.id, wantRow(one, rows));
      rows.get(one.id).tell(one, page.hunting);
    }
    for (const [name, list] of [["theirs", theirs], ["mine", mine], ["clean", clean]]) list.fill(on(name));
    lists();
    // A row that is on the other list now takes the keyboard with it.
    if (held && held.isConnected) held.focus({ preventScroll: true });
    if (isCalm()) return;
    for (const [id, was] of were) {
      const row = rows.get(id), now = row && row.isConnected ? row.getBoundingClientRect() : null;
      if (now && (Math.abs(was.left - now.left) > 1 || Math.abs(was.top - now.top) > 1)) row.animate([{ transform: `translate(${was.left - now.left}px, ${was.top - now.top}px)` }, { transform: "none" }], GLIDE);
    }
  };
  // Those that are shown as on their way, by their places on the list.
  const moving = (ids) => {
    if (ids.size === away.size && [...ids].every((id) => away.has(id))) return;
    away = ids;
    if (page) lists();
  };
  return { part, tell, moving, moves: () => Boolean(page) && page.wants.some((one) => one.stands === "moving"), forget: () => rows.clear() };
}

// ---- What came

function cameCard(one) {
  const card = press("card wish-came", () => go({ kind: "album", id: one.album })), title = el("span", "card-title", one.title);
  card.dataset.album = one.album;
  card.append(coverImage(one.album, 0, one.album), title, el("span", "small", one.artist), el("span", "ma-data", wishNews.has(one.id) ? `New · ${one.day}` : one.day));
  card.classList.toggle("is-news", wishNews.has(one.id));
  return card;
}

// When the newest of what came was last looked at, as the Rust side counts time. 0 when it never was.
function wishSeen() {
  try {
    return Number(localStorage.getItem("wish-seen")) || 0;
  } catch (unused) {
    return 0;
  }
}

// Finds what came since the tab with it was last looked at, and says on the Inbox that there is something. `open` is true
// while it is looked at.
function drawNews(arrived, open) {
  const newest = arrived.length ? arrived[0].came : 0, seen = wishSeen();
  // The first time, all that came until now is nothing new.
  if (!seen) keepChoice("wish-seen", String(newest || 1));
  const news = seen ? arrived.filter((one) => one.came > seen) : [];
  for (const one of news) wishNews.add(one.id);
  if (open && newest > seen) keepChoice("wish-seen", String(newest));
  newsWaits = open ? 0 : news.length;
  drawInboxKey();
}

// Looks whether something came. The Inbox does so itself while it is on show.
async function lookForNews() {
  // At the start this may come before the scripts that are read after this one.
  await scriptsRead();
  if (!lineUp || !byId("starting").hidden || byId("top").hidden || trayIsOn(here)) return;
  try {
    drawNews((await askWishes()).page.arrived, false);
  } catch (why) {
    note(`wishlist: whether something came is not known. ${why}`);
  }
}
setInterval(lookForNews, NEWS_EVERY);

// ---- The parts of the page

// When Atlas looked for releases, and a key to have it look now.
function lookedLine(page) {
  const line = el("div", "wish-looked"), words = el("p", "small", page.looking ? "Atlas is looking for new releases. It takes a couple of minutes." : `${page.looked}.`);
  const key = press("ma-btn online-only", async () => {
    key.disabled = true;
    try {
      await tauri.core.invoke("releases_look");
      await wishesAgain();
    } catch (why) {
      said("library-said", String(why), true);
      key.disabled = false;
    }
  });
  key.textContent = "Look again now";
  key.hidden = page.looking;
  line.append(words, key);
  return line;
}

// What came, by when it did, the last ones first.
function arrivedParts(all) {
  return [...new Set(all.map((one) => one.when))].map((when) => {
    const some = all.filter((one) => one.when === when), part = el("section", "wish-arrived"), head = el("div", "artist-kind");
    head.append(el("h3", "", when), el("span", "ma-data", some.length));
    part.append(head, wishGrid(some, cameCard, WISH_CARDS));
    return part;
  });
}

function comingPart(page) {
  if (!page.coming.length) return [];
  const head = el("div", "artist-kind"), cards = el("div", "wish-outs");
  head.append(el("h3", "", "Coming out"), el("span", "ma-data", page.coming.length));
  cards.append(...page.coming.map(comingCard));
  return [head, cards];
}

// What is new, one list at a time: a key at the right says which, and has the others under it.
function newPart(page) {
  const lists = [
    { name: "fresh", label: "Your artists", all: page.fresh },
    { name: "guests", label: "Guests on your songs", all: page.guests },
    { name: "singles", label: "Singles", all: page.singles },
    { name: "ignored", label: "Not for me", all: page.ignored },
  ].filter((list) => list.all.length);
  const part = el("section", "wish-lists"), head = el("div", "artist-kind"), count = el("span", "ma-data"), box = el("div", "wish-pick"), key = press("ma-btn wish-pick-key", () => open());
  head.append(el("h3", "", "New"), count, box);
  part.append(head);
  if (!lists.length) {
    part.append(el("p", "small", "Nothing new in the last three months."));
    return part;
  }
  box.append(key);
  key.setAttribute("aria-expanded", "false");
  const pick = (list) => {
    wishShows = list.name;
    key.textContent = list.label;
    count.textContent = list.all.length;
    part.querySelector(".wish-part")?.remove();
    part.append(wishGrid(list.all, (one) => {
      const card = releaseCard(one);
      card.classList.toggle("is-left-out", list.name === "ignored");
      return card;
    }, WISH_CARDS));
  };
  const open = () => smartMenu(box, key, "wish-picks", lists.map((list) => {
    const row = press("chain-name", () => {
      shutSmart();
      pick(list);
      key.focus({ preventScroll: true });
    });
    row.classList.toggle("is-on", list.name === wishShows);
    row.append(el("span", "chain-name-words", list.label), el("span", "ma-data", list.all.length));
    return row;
  }));
  pick(lists.find((list) => list.name === wishShows) || lists[0]);
  return part;
}

// ---- What of an artist is not here

// How long an answer may take before it is said that there is a wait, in ms.
const SAY_WAIT = 700;

// At the end of an artist's page, asked for once somebody comes near it: MusicBrainz may take a while.
function missingPart(artist, page) {
  const part = el("section", "missing");
  page.append(part);
  const ask = async () => {
    const waiting = setTimeout(() => part.replaceChildren(el("p", "small", "Asking MusicBrainz what else there is.")), SAY_WAIT);
    let found;
    try {
      found = await tauri.core.invoke("artist_missing", { id: artist.id, name: artist.name || "", albums: artist.albums.map((album) => album.id) });
    } catch (why) {
      const again = press("ma-btn", ask);
      again.textContent = "Try again";
      part.replaceChildren(el("p", "small", String(why)), again);
      return;
    } finally {
      clearTimeout(waiting);
    }
    part.replaceChildren();
    if (!found) return;
    const lists = [{ name: "albums", label: "Albums and EPs", all: found.albums }, { name: "singles", label: "Singles", all: found.singles }, { name: "others", label: "Live, demos, remixes", all: found.others }];
    if (!lists.some((list) => list.all.length)) return;
    part.append(wishLists("Not in your library", lists, "albums", (list) => wishGrid(list.all, (one) => releaseCard(one, { withArtist: false, ignore: false, source: "discography" }), MISSING_CARDS)));
    comeIn(part, 500);
  };
  onceNear(part, ask);
}
