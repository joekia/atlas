// Favorites: every song that is loved in one wide band, and under it the albums and the artists. And the heart
// that an album and an artist have on their own page.
//
// What is loved has Navidrome's star, so every other player shows the same. Read after app.js and before
// library.js, whose functions it uses once things are pressed.
"use strict";

// ---- Hearts

// The heart of an album or an artist, right after Play in the row of keys (Joey, Jan 2, 2027). `thing` is what the page shows of it.
// Every page of it that is kept for Back says the same.
function loveKey(kind, thing) {
  const key = press("ma-icon online-only love-key", () => does(key, async () => {
    const { loved } = await tauri.core.invoke("love_mark", { kind, id: thing.id, on: !thing.loved });
    key.drawLove(loved);
    for (const other of everywhere(".love-key")) if (other.dataset.love === key.dataset.love) other.drawLove(loved);
    if (kind === "album") markAlbums(thing.id, loved);
    lovesChanged();
  }));
  key.dataset.love = `${kind} ${thing.id}`;
  key.drawLove = (loved) => {
    thing.loved = loved;
    buttonIcon(key, loved ? "loved" : "love", loved ? "Loved. Press to take it back" : `Love this ${kind}`);
  };
  key.drawLove(Boolean(thing.loved));
  return key;
}

// The hearts on the cards of an album, on every page that is kept for Back.
function markAlbums(id, loved) {
  for (const card of everywhere(".card[data-album]")) if (card.dataset.album === id) card.classList.toggle("is-loved", loved);
}

// Loves a song, or takes that back. An error is thrown, but for the one that plays: the player bar says that one's.
async function loveSong(song, on) {
  if (current()?.id === song.id) {
    if (Boolean(current().loved) !== on) await pressLove();
    return Boolean(current()?.loved) === on;
  }
  took(await tauri.core.invoke("love_song", { id: song.id, on }));
  markSongs(song.id, on);
  lovesChanged();
  note(`love: "${song.title}" is ${on ? "loved now" : "not loved any more"}. Navidrome was told`);
  return true;
}

// The heart of a song's row. The song that plays has its own on the player bar, and this one does what that one does.
// `row.heart` draws how the song stands now.
function songHeart(row, song) {
  const key = press("mini track-heart", (event) => {
    event.stopPropagation();
    if (lineUp) does(key, () => loveSong(song, !song.loved));
  });
  row.heart = (loved) => {
    song.loved = loved;
    row.classList.toggle("is-loved", loved);
    buttonIcon(key, loved ? "loved" : "love", `${loved ? "Loved. Press to take it back" : "Love"} · ${song.title || "No title"}`);
  };
  row.heart(Boolean(song.loved));
  return key;
}

// How a song stands now, on every row of it: on show and on the pages that are kept for Back.
function markSongs(id, loved) {
  for (const node of [view, ...drawn().flatMap((was) => was.nodes || [])]) {
    for (const row of node.querySelectorAll(".track[data-song]")) {
      if (row.dataset.song === id && row.heart) row.heart(loved);
    }
  }
}

// Something is loved now, or not any more. The pages of what is loved are asked for again, now or once they are back.
function lovesChanged() {
  stales("favorites", "loved");
  if (here && ["favorites", "loved"].includes(here.kind)) refresh(true);
}

// ---- The page

// How many covers the band's colours are taken from.
const BAND_COVERS = 8;
const FROM_LOVED = { kind: "favorites", name: "Favorites" };

// The light of every song that is loved, with its name and its keys. `more` comes after the facts.
function favoriteBand(songs, seconds, ...more) {
  const band = el("section", "fav-band"), top = el("div", "fav-top"), words = el("div"), keys = el("div", "artist-keys");
  words.append(el("h2", "fav-name", "Favorites"), el("p", "ma-data", [plural(songs.length, "song", "songs"), seconds && longClock(seconds), "every song you love"].filter(Boolean).join("  //  ")), ...more);
  keys.append(...playKeys("Favorites", FROM_LOVED, (act) => () => act(songs)));
  top.append(words, keys);
  band.append(top);
  boxLight(band, [...new Set(songs.map((song) => song.cover).filter(Boolean))].slice(0, BAND_COVERS));
  return band;
}

// On Favorites the songs stand in it side by side, and are scrolled sideways. Its name and the words under it lead to all of them.
function favoriteSongs(songs, seconds) {
  const all = press("shelf-all", () => go({ kind: "loved" }), "All loved songs"), band = favoriteBand(songs, seconds, all), name = band.querySelector(".fav-name");
  name.classList.add("is-way");
  name.addEventListener("click", () => all.click());
  const strip = el("div", "fav-strip");
  strip.append(...songs.map((song, at) => {
    const one = el("button", "fav-song");
    one.type = "button";
    pressPlays(one, song, () => playSongs(songs, at, FROM_LOVED));
    one.title = `Play "${song.title || "No title"}"`;
    one.append(songCover(song), el("span", "card-title", song.title || "No title"), el("span", "small", song.artist));
    return one;
  }));
  band.append(strip);
  return band;
}

const NOTHING_LOVED = "Nothing is loved yet. The heart on the player bar is for the song that plays. Albums and artists have one on their page.";

// Every song that is loved, one under the other as in the other lists of songs.
async function lovedPlace(place, have) {
  const got = await atHand(place, {}, have, "favorites");
  if (got.same) return null;
  const { songs, seconds } = got.page, rows = el("div", "tracks");
  rows.append(...songs.map((song, at) => songOfAny(song, () => playSongs(songs, at, FROM_LOVED))));
  return { title: "Favorites", nodes: songs.length ? [favoriteBand(songs, seconds), rows] : [], empty: songs.length ? "" : NOTHING_LOVED, marks: [got.mark], saved: got.saved };
}

// Does something once an element of the library comes near what is on show. One observer looks for all that are as near: with one of
// its own, a page that was left before that stays in memory for good.
const nearEyes = new Map(), nearActs = new WeakMap();
function onceNear(thing, act, near = "300px") {
  const root = libraryScrolls(), which = `${root.id} ${near}`, eye = nearEyes.get(which) || new IntersectionObserver((all) => {
    for (const { target, isIntersecting } of all) {
      const does = isIntersecting && nearActs.get(target);
      if (!does) continue;
      nearActs.delete(target);
      eye.unobserve(target);
      does();
    }
  }, { root, rootMargin: near });
  nearEyes.set(which, eye);
  // (looked at already, it is told of anew)
  eye.unobserve(thing);
  nearActs.set(thing, act);
  eye.observe(thing);
  return { disconnect: () => nearActs.delete(thing) && eye.unobserve(thing) };
}

// An artist who is loved: a wide photo with the logo or the name on it. Without a photo, the colours of the
// covers. Both are asked for once the row comes near.
function favoriteArtist(artist) {
  const row = press("fav-artist", () => go({ kind: "artist", id: artist.id }));
  const name = el("span", "fav-artist-name", artist.name || "No name");
  name.style.setProperty("--letters", Math.max(6, letters(artist.name || "No name")));
  const words = el("span", "fav-artist-words");
  const releases = artist.albums ? plural(artist.albums, "release", "releases") : "", facts = el("span", "ma-data", releases);
  words.append(name, facts);
  row.append(words);
  row.setAttribute("aria-label", artist.name || "No name");
  onceNear(row, async () => {
    try {
      const { albums } = (await tauri.core.invoke("artist", { id: artist.id, have: null })).page;
      const look = await artistLook({ ...artist, albums });
      const font = await fontOf(look);
      if (font) {
        writeIn(name, font);
        name.style.setProperty("--letters", Math.max(6, font.width(name.textContent)));
      }
      if (look && look.still) {
        const still = el("img", "fav-still");
        still.alt = "";
        still.src = lookAddress(look.still);
        row.classList.add("is-boxed");
        row.prepend(still);
        still.decode().then(() => still.classList.add("is-lit"), () => still.remove());
      } else {
        boxLight(row, lookCovers(look, albums));
      }
      if (look && look.logo) await artistLogo(name, artist.name, look.logo);
      // Not every logo can be read as a name.
      if (name.classList.contains("has-logo")) facts.textContent = [artist.name, releases].filter(Boolean).join("  //  ");
    } catch (why) {
      note(`favorites: the look of ${artist.name}: ${why}`);
    }
  });
  return row;
}

async function favoritesPlace(place, have) {
  const got = await atHand(place, {}, have);
  if (got.same) {
    return null;
  }
  const { songs, seconds, albums, artists } = got.page;
  const nodes = [];
  if (songs.length) nodes.push(favoriteSongs(songs, seconds));
  if (albums.length || artists.length) {
    const columns = el("div", "fav-columns");
    const column = (label, all, box, none) => {
      const part = el("section");
      if (all.length) box.append(...all);
      part.append(kindHead(label, all.length), all.length ? box : el("p", "small", none));
      columns.append(part);
    };
    column("Albums", albums.map((album) => albumCard(album, true)), el("div", "grid"), "None yet. An album has a heart on its page.");
    column("Artists", artists.map(favoriteArtist), el("div", "fav-artists"), "None yet. An artist has a heart on their page.");
    nodes.push(columns);
  }
  return { title: "Favorites", nodes, empty: nodes.length ? "" : NOTHING_LOVED, marks: [got.mark], saved: got.saved };
}
