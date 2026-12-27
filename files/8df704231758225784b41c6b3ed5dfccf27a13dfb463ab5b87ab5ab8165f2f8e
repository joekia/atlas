// The Library tab: a row of the albums that came last, a row of the artists who are played most, and the songs that are.
// Each part leads to the whole list, which has its orders and its Show menu (library.js, artists.js).
//
// What is on it is told by the Rust side (engine/src/library.rs). Read after app.js and before library.js.
"use strict";

// A part of the page: its name, how many there are in all, and the way to all of them.
function shelf(name, count, all, place, things) {
  const part = el("section", "shelf"), head = el("header", "shelf-head"), title = el("h2", "shelf-name", name), more = press("shelf-all", () => go(place));
  more.textContent = all;
  // The name leads there too. The keyboard has the words at the right for it.
  title.addEventListener("click", () => go(place));
  head.append(title, el("span", "ma-data", count === null ? "" : count.toLocaleString("en-US")), more);
  part.append(head, things);
  return part;
}

// One row, of as many as fit.
function shelfRow(cards) {
  const row = el("div", "grid one-row");
  row.append(...cards);
  return row;
}

async function libraryPlace(place, have) {
  const got = await tauri.core.invoke("library", { have: have ? have[0] : null });
  if (photosShown) askPhotos();
  if (got.same) return null;
  const { albums, artists, songs } = got.page, rows = el("div", "tracks");
  const from = { kind: "songs", id: "plays", name: "Most played" };
  rows.append(...songs.most.map((song, at) => songOfAny(song, () => playSongs(songs.most, at, from))));
  const nodes = [
    albums.newest.length && shelf("Albums", albums.count, "All albums", { kind: "albums", order: "newest" }, shelfRow(albums.newest.map((album) => albumCard(album, true)))),
    artists.often.length && shelf("Artists", artists.count, "All artists", { kind: "artists" }, photosShown ? shelfRow(artists.often.map((artist) => artistCard(artist, ""))) : artistNames([{ letter: "", artists: artists.often }])[1]),
    songs.most.length && shelf("Songs", songs.count, "All songs", { kind: "songs", order: "title" }, rows),
  ].filter(Boolean);
  return { title: "", nodes, empty: nodes.length ? "" : "Navidrome lists no music yet.", marks: [got.mark] };
}
