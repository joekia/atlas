// A playlist for every month, on top of the Playlists page: this month's with its songs, what was played most this
// month to add to it, and the other months small under it, side by side. What was played most also stands at the end
// of this month's own page.
//
// The playlists are ordinary ones of Navidrome's. Which month one is for is told by the Rust side from its name
// (engine/src/months.rs), as is what a new one is called. Nothing is made before it is asked for. Read after app.js and
// before library.js, whose functions it uses once something is on show.
"use strict";

// Can be switched off under Show: the months are among the other playlists then.
let monthsShown = keptChoice("months") !== "hidden";

// How long what was played most is good for, in ms, and how many of it the band shows.
const PLAYED_GOOD = 10 * 60 * 1000, PLAYED_IN_BAND = 12;
const monthPlayed = { month: "", at: 0, songs: null };
// A song that was just added, to have it come into the band instead of being there at once, and how far the band's
// strip of other songs was scrolled then.
const monthAdded = { song: "", scroll: 0 };

// This month, as the Rust side writes one: "2026-12". And its name.
function monthNow() {
  const day = new Date();
  return `${day.getFullYear()}-${String(day.getMonth() + 1).padStart(2, "0")}`;
}
const monthName = (month) => new Date(`${month}-15T12:00:00`).toLocaleString("en", { month: "long" });

// The songs played most since this month began, or null when Atlas can't say.
async function playedMost() {
  const month = monthNow();
  if (monthPlayed.month !== month || !monthPlayed.songs || performance.now() - monthPlayed.at > PLAYED_GOOD) {
    const since = new Date(Number(month.slice(0, 4)), Number(month.slice(5)) - 1, 1);
    try {
      const { page } = await tauri.core.invoke("month_played", { month, since: Math.floor(since.getTime() / 1000) });
      Object.assign(monthPlayed, { month, at: performance.now(), songs: page });
    } catch (why) {
      note(`months: what was played most is not known. ${why}`);
      return null;
    }
  }
  return monthPlayed.songs;
}

const FROM_MONTH = { kind: "month", name: "Played most this month" };

// Puts a song into this month's playlist, and makes that first when there is none.
async function addToMonth(song, list, chip) {
  const strip = chip.closest(".month-strip");
  const done = list ? await changeList("playlist_add", { id: list.id, songs: [song.id] }) : await changeList("month_make", { month: monthNow(), songs: [song.id] });
  if (done === undefined) return false;
  Object.assign(monthAdded, { song: song.id, scroll: strip ? strip.scrollLeft : 0 });
  if (!isCalm()) await chip.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 180, easing: "ease-in", fill: "forwards" }).finished.catch(() => {});
  await refresh(true);
  return true;
}

function plusKey(song, list, chip) {
  const key = press("mini online-only", async (event) => {
    event.stopPropagation();
    key.disabled = true;
    if (!(await addToMonth(song, list, chip()))) key.disabled = false;
  });
  buttonIcon(key, "more", `Add to ${list ? list.name : monthName(monthNow())} · ${song.title || "No title"}`);
  return key;
}

// A song in the band: its cover, its title and a line under it. Pressed, it plays.
function monthSong(song, under, play) {
  const chip = el("div", "month-song"), open = press("month-play", () => {
    if (!lineUp && !savedIds.has(song.id)) said("library-said", "This song needs a connection.", false);
    else play();
  });
  chip.dataset.song = song.id;
  const words = el("span", "month-words");
  words.append(el("span", "card-title", song.title || "No title"), el("span", "small", under));
  open.title = `Play "${song.title || "No title"}"`;
  open.append(songCover(song), words);
  chip.append(open);
  return chip;
}

// What was played most and is not in the playlist yet, for the band.
function monthMore(list, songs) {
  const more = el("div", "month-more"), strip = el("div", "month-strip is-one");
  more.append(el("p", "ma-label", "Played most this month"), strip);
  const had = new Set(songs.map((song) => song.id));
  const fill = (played, late) => {
    const all = (played || []).filter((song) => !had.has(song.id)).slice(0, PLAYED_IN_BAND);
    strip.replaceChildren(...all.map((song, at) => {
      const chip = monthSong(song, `${song.heard} · ${song.artist}`, () => playSongs(all, at, FROM_MONTH));
      chip.append(plusKey(song, list, () => chip));
      return chip;
    }));
    if (!all.length) strip.append(el("p", "small", !played ? "Atlas can't say just now." : played.length ? "All of it is in the playlist." : "Nothing yet."));
    if (late) comeIn(strip, 400);
  };
  // What is known already is there at once.
  const known = monthPlayed.month === monthNow() && monthPlayed.songs;
  if (known) fill(known);
  playedMost().then((played) => (!known || (played && played !== known)) && fill(played, true));
  return more;
}

// This month's playlist, open. `songs` are what is in it. Without a playlist, the key that makes it.
function monthBand(list, songs) {
  const band = el("section", "month"), month = monthNow(), name = list ? list.name : monthName(month);
  const inside = el("div", "month-in"), top = el("div", "month-top"), words = el("div"), keys = el("div", "artist-keys");
  let cover;
  if (list) {
    cover = press("month-cover", () => go({ kind: "playlist", id: list.id }));
    cover.append(largeCover(list.cover, list.turn));
    cover.title = `Open ${name}`;
    cover.setAttribute("aria-label", cover.title);
    makeDraggable(cover, listInHand(list));
    const title = press("month-name", () => go({ kind: "playlist", id: list.id }), name);
    words.append(title, el("p", "ma-data", [month.slice(0, 4), listFacts(list)].join("  //  ")));
    const play = press("ma-icon is-main", () => playSongs(songs, 0, fromList(list)));
    play.disabled = !songs.length;
    buttonIcon(play, "play", `Play · ${name}`);
    keys.append(play, editKey("ma-icon", name, () => listEdits(list)));
  } else {
    let asks = false;
    const make = async () => {
      if (asks) return;
      asks = true;
      if ((await changeList("month_make", { month, songs: [] })) !== undefined) await refresh(true);
      asks = false;
    };
    cover = press("month-cover is-new online-only", make);
    cover.innerHTML = `<svg viewBox="0 0 14 14" aria-hidden="true">${SIGNS.more}</svg>`;
    cover.title = `Make the playlist for ${name}`;
    cover.setAttribute("aria-label", cover.title);
    words.append(el("p", "month-name", name), el("p", "ma-data", `${month.slice(0, 4)}  //  no playlist yet`));
    const key = press("ma-btn online-only", make, "Make it");
    keys.append(key);
  }
  top.append(words, keys);
  const strip = el("div", "month-strip");
  if (songs.length) strip.append(...songs.map((song, at) => monthSong(song, song.artist, () => playSongs(songs, at, fromList(list)))));
  else strip.append(el("p", "small", list ? "Nothing in it yet. What you play most is one press away." : "Make it empty, or press the plus of a song below: it is made with that song in it."));
  inside.append(top, strip);
  band.append(cover, inside);
  if (!list || !list.fixed) band.append(monthMore(list, songs));
  boxLight(band, list ? [...new Set([...songs.map((song) => song.cover), list.cover].filter(Boolean))].slice(0, BAND_COVERS) : [], list && list.turn);
  // Once it is on the page: the song that was just added comes in, where it can be seen. A band that was overtaken by a newer
  // one never gets there.
  if (monthAdded.song) {
    requestAnimationFrame(() => {
      const { song, scroll } = monthAdded;
      if (!song || !band.isConnected) return;
      monthAdded.song = "";
      const added = [...strip.children].find((chip) => chip.dataset.song === song), others = band.querySelector(".month-more .month-strip");
      if (others) others.scrollLeft = scroll;
      if (!added) return;
      strip.scrollLeft = strip.scrollWidth;
      comeIn(added, 500);
    });
  }
  return band;
}

// Another month: its cover at the left, its name at the right.
function monthOld(list) {
  const spot = el("div", "month-old"), open = press("month-open", () => go({ kind: "playlist", id: list.id }));
  const words = el("span", "month-words");
  words.append(el("span", "month-old-name", list.name), el("span", "ma-data", [list.month.slice(0, 4), list.counted].join("  //  ")));
  open.append(coverImage(list.cover, list.turn), words);
  makeDraggable(open, listInHand(list));
  spot.append(open, editKey("mini", list.name, () => listEdits(list)));
  return spot;
}

// The months out of all playlists: what goes on the page, and which playlists have their place there.
// What is in this month's playlist, or nothing yet when it is not on this computer.
async function monthSongs(list, saved) {
  const kept = saved && (await tauri.core.invoke("playlist", { id: list.id, have: null, saved }));
  return (kept || (await tauri.core.invoke("playlist", { id: list.id, have: null }))).page.tracks;
}

// Is what they show of another month, or from before what was played most was asked for last?
const monthsOld = (place) => monthsShown && (place.month !== monthNow() || performance.now() - monthPlayed.at > PLAYED_GOOD);

// With `saved` it is what this computer has of it.
async function monthsPlace(place, lists, saved = false) {
  if (!monthsShown) return { nodes: [], theirs: [] };
  const month = (place.month = monthNow());
  const list = lists.find((one) => one.month === month);
  const others = lists.filter((one) => one.month && one !== list).sort((one, other) => (one.month < other.month ? 1 : -1));
  const songs = list && list.songs ? await monthSongs(list, saved) : [];
  const nodes = [monthBand(list, songs)];
  if (others.length) {
    const row = el("div", "months-old");
    row.append(...others.map(monthOld));
    nodes.push(row);
  }
  return { nodes, theirs: [list, ...others].filter(Boolean) };
}

// The end of this month's own page: what was played most and is not in it yet, each with a plus.
function monthEnd(list, songs) {
  const end = el("div", "month-end");
  const had = new Set(songs.map((song) => song.id));
  const fill = (played, late) => {
    const all = (played || []).filter((song) => !had.has(song.id));
    if (!all.length) return end.replaceChildren();
    const rows = el("div", "tracks");
    rows.append(...all.map((song, at) => {
      const row = numberedSong(song, at + 1, `${song.heard} · ${song.artist}`, () => playSongs(all, at, FROM_MONTH));
      ownKey(row, plusKey(song, list, () => row));
      return row;
    }));
    end.replaceChildren(kindHead("Played most this month", `not in ${list.name} yet`), rows);
    markPlaying();
    if (late) comeIn(end, 400);
  };
  const known = monthPlayed.month === monthNow() && monthPlayed.songs;
  if (known) fill(known);
  playedMost().then((played) => (!known || (played && played !== known)) && fill(played, true));
  return end;
}
