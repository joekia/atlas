// Explore: the first page. The daily mix up front, then what was played on this day in other years (thisday.js), then a
// few albums: picked for the day, played last, added last, played most. What is in the mix is decided by the Rust side
// (engine/src/daily.rs), once a day.
//
// Read after app.js and before library.js, whose functions it uses once things are pressed.
"use strict";

// Today as "2026-12-16", where the person is.
function today() {
  const now = new Date();
  const two = (number) => String(number).padStart(2, "0");
  return `${now.getFullYear()}-${two(now.getMonth() + 1)}-${two(now.getDate())}`;
}

function askExplore(have, again = false) {
  return tauri.core.invoke("explore", { day: today(), again, have });
}

// Makes another mix for today, and shows it.
async function anotherMix(event) {
  const key = event.currentTarget;
  key.disabled = true;
  said("library-said", "Making another mix.", false);
  try {
    await askExplore(null, true);
    // Explore may lie under the mix's own page. It shows the new mix when it comes back.
    trail.filter((was) => was.place.kind === "explore" || was.place.kind === "mix").forEach((was) => (was.place.stale = true));
    refresh();
  } catch (why) {
    said("library-said", String(why), true);
    key.disabled = false;
  }
}

// Where the mix's songs come from, for the queue to say.
const fromMix = (songs) => ({ kind: "mix", name: "Daily mix", cover: songs[0].cover });

// Up to four covers of the songs, each once. With something to `open`, they are pressed.
function mixCovers(songs, open) {
  const covers = open ? press("mix-covers", open) : el("div", "mix-covers");
  const once = new Map(songs.filter((song) => song.cover).map((song) => [song.album_id || song.cover, song]));
  for (const song of [...once.values()].slice(0, 4)) covers.append(songCover(song));
  return covers;
}

// The mix's covers, its name and its keys, as a playlist has them. `whole` is true on the mix's own page: elsewhere its
// name and its covers open that.
function mixHead(page, whole) {
  const songs = page.mix;
  const about = el("div", "about");
  const day = new Date(`${page.day}T12:00:00`).toLocaleDateString("en-US", { weekday: "long", month: "long", day: "numeric" });
  const seconds = songs.reduce((sum, song) => sum + (song.seconds || 0), 0);
  const open = () => go({ kind: "mix" }), title = el("h2", "display-m", whole || !songs.length ? "Daily mix" : "");
  if (!title.textContent) {
    const name = press("open-name", open);
    name.textContent = "Daily mix";
    title.append(name);
  }
  about.append(el("p", "ma-label", day), title);
  if (songs.length) {
    about.append(el("p", "ma-data", `${plural(songs.length, "song", "songs")}  //  ${longClock(seconds)}`));
    if (!whole) {
      const artists = [...new Set(songs.map((song) => song.artist).filter(Boolean))];
      about.append(el("p", "small", `${artists.slice(0, 4).join(", ")}${artists.length > 4 ? " and more" : ""}`));
    }
    about.append(signKeys([
      ["play", "Play · Daily mix", () => playSongs(songs, 0, fromMix(songs))], ["playNext", "Play Next", () => addToQueue(songs, true)], ["playLast", "Play Last", () => addToQueue(songs, false)],
      ["again", "Get a new one", anotherMix, "online apart"], ["listAdd", "Keep as playlist", () => addToPlaylist(songs), "online"],
    ]));
  } else {
    about.append(el("p", "body", "There are no songs to make a mix from yet."));
  }
  const head = el("div", "album-head");
  const covers = mixCovers(songs, whole || !songs.length ? null : open);
  if (!whole && songs.length) {
    covers.title = "Open the daily mix";
    covers.setAttribute("aria-label", covers.title);
  }
  head.append(covers, about);
  return head;
}

async function explorePlace(place, have) {
  // Asked for beside it, and not waited for.
  const thisDay = thisDayCard(place), on = today();
  const got = await askExplore(have ? have[0] : null);
  // Only now: a new day whose answer failed is asked for again (thisday.js).
  place.askedOn = on;
  if (got.same) {
    return null;
  }
  const nodes = [mixHead(got.page, false), vibeBand()], pair = [chainBand()];
  for (const row of [{ label: "Picked for today", albums: got.page.albums }, ...got.page.rows]) {
    if (row.albums.length) {
      // One row of them, as many as fit.
      const grid = el("div", "grid one-row");
      grid.append(...row.albums.map((album) => albumCard(album, true)));
      nodes.push(el("p", "ma-label", row.label), grid);
      // The two of the day come after the first row.
      nodes.push(...pair.splice(0));
    }
  }
  nodes.push(...pair);
  // It is there before the albums, unless the listens still have to come from Atlas. Then it goes to the end, where it
  // pushes nothing away when it comes, and stays there for as long as this page does.
  if (place.day !== got.page.day) Object.assign(place, { day: got.page.day, thisDayLast: thisDay.hidden });
  nodes.splice(place.thisDayLast ? nodes.length : 2, 0, thisDay);
  return { title: "Explore", nodes, empty: "", marks: [got.mark] };
}

async function mixPlace(place, have) {
  const got = await askExplore(have ? have[0] : null);
  if (got.same) {
    return null;
  }
  const songs = got.page.mix;
  const rows = el("div", "tracks");
  songs.forEach((song, at) => {
    rows.append(songRow(song, at + 1, [song.artist, song.album].filter(Boolean).join(" · "), () => playSongs(songs, at, fromMix(songs))));
  });
  return { title: "Daily mix", nodes: [mixHead(got.page, true), rows], empty: "", marks: [got.mark] };
}
