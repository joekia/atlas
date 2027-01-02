// What a search says of files: "24/96", "96 kHz", "radiohead flac". The songs and the albums that are so stand under what was found by
// its name, under a line that says how many they are. What is understood and what is found is told by the Rust side
// (engine/src/catalogue/formats.rs). Read before library.js, which has the rest of a search.
"use strict";

// One of the two lists, and More while there is more. The songs go on by themselves when the end comes near, as all songs do. The
// albums have the songs under them, so they wait for a press.
function formList(which, words, first, thing) {
  const box = el("div", which === "albums" ? "grid" : "tracks"), had = new Set();
  let next = null;
  const more = press("ma-btn", () => does(more, longer), "More");
  const draw = (part) => {
    box.append(...part[which].filter(({ id }) => !had.has(id) && had.add(id)).map(thing));
    next = part.next;
    more.hidden = next === null;
    if (which === "songs" && next !== null) onceNear(more, () => does(more, longer), NEXT_PART);
  };
  const longer = async () => {
    draw((await tauri.core.invoke("search", { words, more: { list: which, from: next } })).page);
    markPlaying();
  };
  draw(first);
  return [box, more];
}

// The part of the page for `form`, as the answer to a search has it.
function formPart(words, form) {
  const head = el("div", "form-head"), nodes = [head], { artists, albums, songs } = form;
  head.append(el("p", "body", form.line));
  if (songs.total) {
    const from = { kind: "search", id: words, name: form.name };
    const all = async () => (await tauri.core.invoke("search", { words, more: { list: "songs", all: true } })).page.songs;
    // A Play that is still getting its songs gives way to one that was pressed after it.
    const plays = async (act) => {
      const mine = (playsAsked += 1), some = await all();
      if (mine === playsAsked) await act(some);
    };
    const keys = signKeys([
      ["play", "Play", () => does(keys.children[0], () => plays((some) => playSongs(some, 0, from)))],
      ["shuffle", "Shuffle", () => does(keys.children[1], () => plays(async (some) => {
        if ((await playSongs(some, Math.floor(Math.random() * some.length), from)) !== false) setShuffle(true);
      }))],
      ["playNext", "Play Next", () => does(keys.children[2], async () => addToQueue(await all(), true))],
      ["playLast", "Play Last", () => does(keys.children[3], async () => addToQueue(await all(), false))],
    ], { name: form.name, given: async (there) => there(await all(), from) });
    head.append(keys);
    if (artists.length) nodes.push(el("p", "ma-label", "Artists"), artistNames([{ letter: "", artists }])[1]);
    if (albums.total) nodes.push(el("p", "ma-label", "Albums"), ...formList("albums", words, albums, (album) => albumCard(album, true)));
    // A press lines all of them up, and starts at that song.
    nodes.push(el("p", "ma-label", "Songs"), ...formList("songs", words, songs, (song) => songOfAny(song, () => plays((some) => {
      const at = some.findIndex(({ id }) => id === song.id);
      return at < 0 ? playSongs([song], 0) : playSongs(some, at, from);
    }).catch((why) => said("library-said", String(why), true)))));
  }
  return nodes;
}
