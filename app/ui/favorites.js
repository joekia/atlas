// Favorites: every song that is loved in one wide band, and under it the albums and the artists. And the heart
// that an album and an artist have on their own page.
//
// What is loved has Navidrome's star, so every other player shows the same. Read after app.js and before
// library.js, whose functions it uses once things are pressed.
"use strict";

// ---- Hearts

// The heart of an album or an artist. `thing` is what the page shows of it.
function loveKey(kind, thing) {
  const key = press("ma-icon online-only love-key", async () => {
    key.disabled = true;
    try {
      thing.loved = (await tauri.core.invoke("love_mark", { kind, id: thing.id, on: !thing.loved })).loved;
      if (kind === "album") markAlbums(thing.id, thing.loved);
      lovesChanged();
    } catch (why) {
      said("library-said", String(why), true);
    }
    key.disabled = false;
    draw();
  });
  const draw = () => buttonIcon(key, thing.loved ? "loved" : "love", thing.loved ? "Loved. Press to take it back" : `Love this ${kind}`);
  draw();
  return key;
}

// The hearts on the cards of an album, on every page that is kept for Back.
function markAlbums(id, loved) {
  for (const node of [...view.childNodes, ...trail.flatMap((was) => was.nodes || [])]) {
    for (const card of node.querySelectorAll(".card[data-album]")) {
      if (card.dataset.album === id) card.classList.toggle("is-loved", loved);
    }
  }
}

// The heart of a song's row. The song that plays has its own on the player bar, and this one does what that one does.
// `row.heart` draws how the song stands now.
function songHeart(row, song) {
  const key = press("mini track-heart", async (event) => {
    event.stopPropagation();
    if (!lineUp) return;
    if (current() && current().id === song.id) {
      pressLove();
      return;
    }
    const on = !song.loved;
    key.disabled = true;
    try {
      took(await tauri.core.invoke("love_song", { id: song.id, on }));
      markSongs(song.id, on);
      lovesChanged();
      note(`love: "${song.title}" is ${on ? "loved now" : "not loved any more"}. Navidrome was told`);
    } catch (why) {
      said("library-said", String(why), true);
    }
    key.disabled = false;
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
  for (const node of [view, ...trail.flatMap((was) => was.nodes || [])]) {
    for (const row of node.querySelectorAll(".track[data-song]")) {
      if (row.dataset.song === id && row.heart) row.heart(loved);
    }
  }
}

// Something is loved now, or not any more. The page of what is loved is asked for again, now or once it is back.
function lovesChanged() {
  for (const was of trail) {
    if (was.place.kind === "favorites") was.place.stale = true;
  }
  if (here && here.kind === "favorites") refresh(true);
}

// ---- The page

// How many covers the band's colours are taken from.
const BAND_COVERS = 8;
const FROM_LOVED = { kind: "favorites", name: "Favorites" };

// Every song that is loved: its name, its keys, and the songs side by side. They are scrolled sideways.
function favoriteSongs(songs, seconds) {
  const band = el("section", "fav-band");
  const top = el("div", "fav-top"), words = el("div");
  words.append(el("h2", "fav-name", "Favorites"), el("p", "ma-data", [plural(songs.length, "song", "songs"), seconds && longClock(seconds), "every song you love"].filter(Boolean).join("  //  ")));
  const keys = el("div", "artist-keys");
  for (const [icon, label, act] of [
    ["play", "Play", () => playSongs(songs, 0, FROM_LOVED)],
    ["shuffle", "Shuffle", async () => {
      await playSongs(songs, Math.floor(Math.random() * songs.length), FROM_LOVED);
      setShuffle(true);
    }],
    ["playLast", "Play Last", () => addToQueue(songs, false)],
  ]) {
    const key = press("ma-icon", act);
    buttonIcon(key, icon, `${label} · Favorites`);
    key.classList.toggle("is-main", icon === "play");
    keys.append(key);
  }
  top.append(words, keys);
  const strip = el("div", "fav-strip");
  strip.append(...songs.map((song, at) => {
    const one = press("fav-song", () => {
      if (!lineUp && !savedIds.has(song.id)) said("library-said", "This song needs a connection.", false);
      else playSongs(songs, at, FROM_LOVED);
    });
    one.title = `Play "${song.title || "No title"}"`;
    one.append(songCover(song), el("span", "card-title", song.title || "No title"), el("span", "small", song.artist));
    return one;
  }));
  band.append(top, strip);
  boxLight(band, [...new Set(songs.map((song) => song.cover).filter(Boolean))].slice(0, BAND_COVERS));
  return band;
}

// Does something once an element comes near what is on show.
function onceNear(thing, act) {
  const eye = new IntersectionObserver((all) => {
    if (all.some((one) => one.isIntersecting)) {
      eye.disconnect();
      act();
    }
  }, { root: scroller(), rootMargin: "300px" });
  eye.observe(thing);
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
  const got = await tauri.core.invoke("favorites", { have: have ? have[0] : null });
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
  const empty = "Nothing is loved yet. The heart on the player bar is for the song that plays. Albums and artists have one on their page.";
  return { title: "Favorites", nodes, empty: nodes.length ? "" : empty, marks: [got.mark] };
}
