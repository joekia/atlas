// The Wishlist tab: what your artists have coming out, what they have just put out, the albums you want, and the ones
// that came. And at the end of an artist's page, what of theirs is not in the library.
//
// It is Atlas's own wishlist, the one on its web pages. What is new, whose it is and every date are told by the Rust side
// (engine/src/wishes.rs). Read after app.js and before library.js, whose functions it uses once something is on show.
"use strict";

// How often it is looked whether something came, and whether Atlas is done looking for releases, in ms.
const NEWS_EVERY = 15 * 60 * 1000, LOOKING_EVERY = 12 * 1000;
// How many cards a list starts with, and how many More adds.
const WISH_CARDS = 24, MISSING_CARDS = 12;

// Which of the new ones are on show.
let wishShows = "fresh";
// What came since the Wishlist was last open, by its places on the list. They are marked until the app is closed.
const wishNews = new Set();
let lookingTimer = 0;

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

// Something was put on the wishlist or taken off. A Wishlist that is kept for Back is asked for again once it is back.
function wishesChanged() {
  for (const was of trail) {
    if (was.place.kind === "wishlist") was.place.stale = true;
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
      await wantsAgain();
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
  const key = press("ma-icon online-only wish-ignore", () => tell(true)), undo = press("ma-btn wish-undo", () => tell(false));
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

// Something that is not out yet: its day in large letters, in the light of its cover.
function comingCard(one) {
  const card = el("article", "wish-out"), day = el("div", "wish-day"), words = el("div", "wish-words"), keys = el("div", "wish-keys");
  day.append(el("p", "wish-date", one.day), el("p", "ma-data", one.far || "The day is not known yet"));
  words.append(el("h4", "wish-title", one.title), wishArtist(one), el("p", "ma-data", [one.kind, one.album && "Some of its songs are here"].filter(Boolean).join("  //  ")));
  keys.append(wantKey(one, "releases"));
  if (!one.album) keys.append(ignoreKey(one, card));
  const foot = el("div", "wish-foot");
  foot.append(words, keys);
  card.append(day, wishCover(one, 1200), foot);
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
    const keys = el("div", "wish-keys");
    if (ignore) keys.append(ignoreKey(one, card));
    keys.append(findKey(one), wantKey(one, source));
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

// A row of the wishlist: what it is, how it stands, and a key that takes it off. Undo puts it back as it was.
function wantRow(one) {
  const row = el("div", "want-row"), words = el("div", "want-words");
  const open = one.again.why === "replace" && one.album;
  const sleeve = wishCover({ id: one.sleeve, album: open ? one.album : null, title: one.title }, 500);
  const line = el("p", "small want-line", one.line);
  words.append(el("p", "want-title", one.title), el("p", "small", [one.artist, one.kind === "song" ? "Song" : one.year].filter(Boolean).join(" · ")), line);
  let id = one.id;
  const key = press("ma-icon online-only want-key is-on", async () => {
    key.disabled = true;
    try {
      if (id) {
        await tauri.core.invoke("want_remove", { id });
        id = null;
      } else {
        id = (await tauri.core.invoke("want_add", { what: one.again })).id;
      }
      row.classList.toggle("is-off", !id);
      line.textContent = id ? one.line : "Taken off your wishlist";
      tellWanted(one.sleeve, id);
      draw();
    } catch (why) {
      said("library-said", String(why), true);
    }
    key.disabled = false;
  });
  const draw = () => {
    buttonIcon(key, id ? "wanted" : "want", id ? `Take it off your wishlist · ${one.title}` : `Put it back · ${one.title}`);
    key.classList.toggle("is-on", Boolean(id));
  };
  draw();
  const keys = el("div", "wish-keys");
  keys.append(findKey(one), key);
  row.append(sleeve, words, keys);
  return row;
}

// What has not come yet: what is missing on one side, and clean copies of what is here but broken on the other.
function wantsPart(page) {
  const part = el("section", "wish-wants"), columns = el("div", "want-columns");
  const clean = page.wants.filter((one) => one.again.why === "replace"), missing = page.wants.filter((one) => one.again.why !== "replace");
  const side = (title, all, under) => {
    const box = el("div", "want-side"), head = el("div", "artist-kind"), rows = el("div", "want-rows");
    head.append(el("h3", "", title), el("span", "ma-data", all.length || ""));
    rows.append(...all.map(wantRow));
    box.append(head, el("p", "small", under), rows);
    return box;
  };
  const hunting = page.hunting ? "deepcrate looks for these on Soulseek." : "deepcrate is switched off on Atlas, so nothing is looked for by itself.";
  columns.append(side("What you want", missing, missing.length ? hunting : "Nothing yet. The bookmark on an album puts it here."));
  if (clean.length) columns.append(side("Clean copies you want", clean, "Albums you have that miss songs or skip."));
  part.append(columns);
  return part;
}

// The same part again after a press somewhere else on the page.
async function wantsAgain() {
  if (!here || here.kind !== "wishlist" || !shown) return;
  const place = here, got = await askWishes(), old = view.querySelector(".wish-wants");
  if (here !== place || !old) return;
  old.replaceWith(wantsPart(got.page));
  place.marks = [got.mark];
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

// Says on the tab that something wanted has come. `open` is true once it is looked at.
function drawNews(arrived, open) {
  const newest = arrived.length ? arrived[0].came : 0, seen = wishSeen();
  // The first time, all that came until now is nothing new.
  if (!seen) keepChoice("wish-seen", String(newest || 1));
  const news = seen ? arrived.filter((one) => one.came > seen) : [];
  for (const one of news) wishNews.add(one.id);
  if (open && newest > seen) keepChoice("wish-seen", String(newest));
  const tab = byId("go-wishlist"), waits = !open && news.length > 0;
  tab.classList.toggle("has-news", waits);
  if (waits) tab.setAttribute("aria-label", `Wishlist. ${plural(news.length, "album", "albums")} you wanted came`);
  else tab.removeAttribute("aria-label");
}

// Looks whether something came. While the Wishlist is on show it is drawn again when anything has changed.
async function lookForNews() {
  if (!lineUp || !byId("starting").hidden || byId("top").hidden) return;
  if (here && here.kind === "wishlist" && shown) {
    refresh(true);
    return;
  }
  try {
    drawNews((await askWishes()).page.arrived, false);
  } catch (why) {
    note(`wishlist: whether something came is not known. ${why}`);
  }
}
setInterval(lookForNews, NEWS_EVERY);

// ---- The page

// When Atlas looked for releases, and a key to have it look now.
function lookedLine(page) {
  const line = el("div", "wish-looked"), words = el("p", "small", page.looking ? "Atlas is looking for new releases. It takes a couple of minutes." : `${page.looked}.`);
  const key = press("ma-btn online-only", async () => {
    key.disabled = true;
    try {
      await tauri.core.invoke("releases_look");
      refresh(true);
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

async function wishlistPlace(place, have) {
  const got = await askWishes(have && have[0]);
  clearTimeout(lookingTimer);
  const lookLater = () => {
    lookingTimer = setTimeout(() => here && here.kind === "wishlist" && refresh(true), LOOKING_EVERY);
  };
  if (got.same) {
    if (place.looking) lookLater();
    return null;
  }
  const page = got.page;
  place.looking = page.looking;
  if (page.looking) lookLater();
  drawNews(page.arrived, true);
  wishesChanged();

  const coming = el("section", "wish-coming"), head = el("div", "artist-kind");
  head.append(el("h3", "", "Coming out"));
  coming.append(head);
  if (page.coming.length) {
    const cards = el("div", "wish-outs");
    cards.append(...page.coming.map(comingCard));
    coming.append(cards);
  } else {
    coming.append(el("p", "small", "Nobody in your library has announced anything yet."));
  }

  const fresh = wishLists("New", [
    { name: "fresh", label: "Your artists", all: page.fresh },
    { name: "guests", label: "Guests on your songs", all: page.guests },
    { name: "singles", label: "Singles", all: page.singles },
    { name: "ignored", label: "Not for me", all: page.ignored },
  ], wishShows, (list) => {
    wishShows = list.name;
    return wishGrid(list.all, (one) => {
      const card = releaseCard(one);
      card.classList.toggle("is-left-out", list.name === "ignored");
      return card;
    }, WISH_CARDS);
  });
  if (!fresh.querySelector(".wish-part")) fresh.append(el("p", "small", "Nothing new in the last three months."));

  const nodes = [coming, fresh, wantsPart(page)];
  if (page.arrived.length) {
    const came = el("section", "wish-arrived"), top = el("div", "artist-kind");
    top.append(el("h3", "", "Arrived"), el("span", "ma-data", page.arrived.length));
    came.append(top, wishGrid(page.arrived, cameCard, MISSING_CARDS));
    // Something that has just come stands first.
    if (page.arrived.some((one) => wishNews.has(one.id))) nodes.unshift(came);
    else nodes.push(came);
  }
  const all = el("div", "wish-page");
  all.append(...nodes, lookedLine(page));
  return { title: "Wishlist", nodes: [all], empty: "", marks: [got.mark] };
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
