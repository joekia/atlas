// The light of covers behind a page, for an artist and for an album. And an artist's page: the colours of the
// artist's covers over the whole window, a video or a photo of the artist at the top of it, the artist's logo or else the name as large as it fits, and the releases under it.
//
// Read after library.js, whose functions it uses once something is pressed.
"use strict";

// The order an artist's releases are in: "newest" or "oldest" by year, or "name". It is kept from one artist
// to the next.
let artistOrder = "newest";

// ---- The light

// How many covers the colours are taken from.
const LIGHT_COVERS = 8;

// Covers from all over the artist's years: the first and the last, and some in between.
function lightCovers(albums) {
  const all = [...new Set(albums.map((album) => album.cover).filter(Boolean))];
  const count = Math.min(LIGHT_COVERS, all.length);
  return Array.from({ length: count }, (unused, at) => all[count === 1 ? 0 : Math.round((at * (all.length - 1)) / (count - 1))]);
}

// One soft light: a small round picture that fades to nothing, which the stylesheet makes as large as it wants.
function glow(colour) {
  const canvas = el("canvas");
  canvas.width = canvas.height = 128;
  const pen = canvas.getContext("2d");
  const [red, green, blue] = colour.match(/\d+/g);
  const round = pen.createRadialGradient(64, 64, 0, 64, 64, 64);
  for (let at = 0; at <= 1; at += 0.125) {
    round.addColorStop(at, `rgba(${red}, ${green}, ${blue}, ${((1 + Math.cos(Math.PI * at)) / 2).toFixed(3)})`);
  }
  pen.fillStyle = round;
  pen.fillRect(0, 0, 128, 128);
  return canvas;
}

// What shines for the colours of some covers: `{ground, shines, tint}`, the colour under it all and five over it.
// `tint` is for keys, and empty when the covers have no colour.
function shadesOf({ found, cast, light: bright }) {
  // Where no colour stands out, the soft one that lies over it all. Sleeves in black and white shine a cool white.
  const colours = found.length ? found : [cast || { hue: 0.72, strength: 0 }];
  const plain = !found.length, soft = cast ? Math.min(0.075, Math.max(0.035, cast.strength * 3.2)) : 0.012;
  // Dark sleeves make a darker page than light ones.
  const mood = Math.min(0.03, Math.max(-0.1, (bright - 0.5) * 0.4));
  const shine = (one, lighter) => (plain ? shade(0.42 + mood + lighter, soft, one.hue) : shining(one, mood + lighter));
  return {
    ground: plain ? shade(0.2, soft * 0.8, colours[0].hue) : shade(0.33 + mood, 0.085, colours[0].hue),
    // With fewer colours than lights they come round again, a shade lighter or darker.
    shines: [0, 1, 2, 3, 0].map((which, at) => shine(colours[which % colours.length], [0, 0, -0.03, 0, 0.05][at])),
    tint: !plain || cast ? keyColour(colours[0]) : "",
  };
}

// The same with a light for each: `{ground, lights, tint}`.
function shineOf(colours) {
  const { ground, shines, tint } = shadesOf(colours);
  return { ground, lights: shines.map(glow), tint };
}

// The same light inside a box of a page, behind what stands in it: a pinned playlist, the songs that are loved.
function boxLight(box, covers, turn) {
  const light = el("div", "box-light");
  box.classList.add("is-boxed");
  box.prepend(light);
  if (covers.length) {
    coverColours(covers, turn).then((colours) => {
      // Another light may have come into the box while these covers were read.
      if (!colours.read || box.querySelector(":scope > .box-light") !== light) return;
      const { ground, lights, tint } = shineOf(colours);
      light.style.backgroundColor = ground;
      light.append(...lights.slice(0, 4));
      if (tint) box.style.setProperty("--tint", tint);
      light.classList.add("is-lit");
    });
  }
  return light;
}

// The light behind an artist's page or an album's: the colours that stand out on the covers, five lights that
// drift past each other. It stands on the page with the rest, so it goes and comes back with it. `page` gets the
// colour for its keys. When the page of the same one (`id`) is drawn again it keeps its light, and with it a video
// that plays. `lightFrom` lights it.
function sleeveLight(id, page) {
  const old = byId("view").querySelector(".sleeve-light");
  // (one that Back leads to, and that only stays until this one is there, keeps its own)
  if (old && old.dataset.of === id && !trail.includes(stays)) {
    old.page = page;
    page.style.setProperty("--tint", old.dataset.tint || "");
    return old;
  }
  const light = el("div", "sleeve-light");
  light.dataset.of = id;
  light.page = page;
  return light;
}

// How long a new light, or a new picture, takes to come over the old one, and a little more.
const OVER = 900;

// Lights a page in the colours of these covers. Where it was lit in others, these come over them.
async function lightFrom(light, covers) {
  const from = covers.join("\n");
  if (!from || light.dataset.from === from) return;
  light.dataset.from = from;
  const colours = await coverColours(covers);
  if (light.dataset.from !== from) return;
  if (!colours.read) {
    delete light.dataset.from;
    // What it had of the page before goes, unless it has a light of its own by now.
    const before = light.querySelector(".is-before");
    if (before && !before.matches(":has(~ .lights)")) {
      light.classList.remove("is-lit");
      setTimeout(() => before.remove(), OVER);
    }
    return;
  }
  const { ground, lights, tint } = shineOf(colours);
  const old = [...light.querySelectorAll(".lights")], over = el("div", "lights");
  over.style.backgroundColor = ground;
  over.append(...lights);
  if (old.length) {
    old.at(-1).after(over);
    // Only what was once drawn without it fades in.
    over.getBoundingClientRect();
    setTimeout(() => old.forEach((one) => one.remove()), OVER);
  } else {
    light.prepend(over);
  }
  over.classList.add("is-lit");
  light.dataset.tint = tint;
  light.page.style.setProperty("--tint", tint);
  light.classList.add("is-lit");
}

// In the new look the light of one page turns into the next one's, and is not dark between the two. The next one begins with the
// colours that are on show, drawn again at the place they have drifted to, and its own come over them. Called just before `nodes`
// take the place of what is on show, with the light that is lit there (`was`). A page whose covers can't be read does not get the
// colours of another.
function lightGoesOn(was, nodes) {
  const old = [...was.querySelectorAll(":scope > .lights")].at(-1), next = nodes.find((node) => node.matches?.(".sleeve-light"));
  if (!old || !next || next === was || !next.dataset.from) return;
  const before = el("div", "lights is-before is-lit"), own = next.querySelector(":scope > .lights");
  before.style.backgroundColor = old.style.backgroundColor;
  const drifts = [...old.children].map((canvas) => {
    const copy = el("canvas");
    [copy.width, copy.height] = [canvas.width, canvas.height];
    copy.getContext("2d").drawImage(canvas, 0, 0);
    before.append(copy);
    return canvas.getAnimations()[0]?.currentTime;
  });
  next.prepend(before);
  next.classList.add("is-lit");
  own?.classList.remove("is-lit");
  // Once it is on the page, in the same turn and before anything of it is drawn.
  queueMicrotask(() => {
    [...before.children].forEach((copy, at) => copy.getAnimations().forEach((one) => (one.currentTime = drifts[at] ?? 0)));
    if (!own) return;
    own.getBoundingClientRect();
    own.classList.add("is-lit");
    setTimeout(() => before.remove(), OVER);
  });
}

// ---- The video or the photo, and the logo
//
// Atlas finds them (they are what Apple Music's own artist page shows, or Wikimedia's) and the Rust side keeps
// them. An artist who has none keeps the colours and the name in letters. What is picked by hand (picks.js) comes
// from the Rust side in their place.

// How long the page waits for them before it is shown without. They are put in when they come.
const LOOK_WAIT = 400;

// The covers a page takes its colours from. A picture that was added by hand is one too: "pick:" and its file.
function lookCovers(look, albums) {
  const from = look && look.light;
  return from ? [from.own ? `pick:${from.own}` : from.cover] : lightCovers(albums);
}

const inTime = (wanted) => Promise.race([wanted, new Promise((done) => setTimeout(done, LOOK_WAIT))]);

// Puts the picture of a look behind the page. One that is there already stays as it is, playing. Another one comes
// over it.
function dressStage(look, light) {
  const what = JSON.stringify([look.video && look.video.f, look.still]);
  if (light.dataset.stage === what) return Promise.resolve();
  light.dataset.stage = what;
  const old = [...light.querySelectorAll(".artist-stage")];
  return artistStage(look, light).then(() => {
    old.forEach((one) => one.classList.remove("is-lit"));
    setTimeout(() => old.forEach((one) => one.remove()), OVER);
  });
}

// The picture at the top of the page, fading into the colours below. It moves off with the page. A wide one
// fills the window from side to side, a square one stands on the right.
function artistStage(look, light) {
  if (!look.still && !look.video) return Promise.resolve();
  const stage = el("div", "artist-stage");
  stage.classList.toggle("is-photo", !look.video && look.still.kind === "photo");
  stage.style.setProperty("--up", `${-Math.max(0, scroller().scrollTop)}px`);
  light.append(stage);
  if (look.video && !matchMedia("(prefers-reduced-motion: reduce)").matches) artistFilm(stage, look.video);
  if (!look.still) return Promise.resolve();
  const picture = el("img");
  picture.alt = "";
  picture.src = lookAddress(look.still);
  stage.prepend(picture);
  return picture.decode().then(() => stage.classList.add("is-lit"), () => {
    picture.remove();
    if (!look.video) stage.remove();
  });
}

// The video plays over the photo, with no sound, round and round, once all of it is here. It stands still
// while nobody can see it: another page is on show, this one is scrolled down, the window is hidden, or the picture
// for the whole screen (room.js) is over it. `wanted` says whether there is still a use for it once it is fetched.
// True when it was put in.
async function artistFilm(stage, film, wanted = () => true) {
  try {
    await tauri.core.invoke("look_bring", { file: film.f });
  } catch (why) {
    note(`An artist's video could not be fetched: ${why}`);
    return false;
  }
  if (!wanted()) return false;
  const video = el("video");
  Object.assign(video, { muted: true, defaultMuted: true, loop: true, playsInline: true, disablePictureInPicture: true, disableRemotePlayback: true, preload: "auto" });
  video.addEventListener("playing", () => {
    video.classList.add("is-lit");
    stage.classList.add("is-lit");
  }, { once: true });
  video.addEventListener("error", () => {
    note(`An artist's video can't be played: ${video.error ? `${video.error.code} ${video.error.message}` : "no reason given"}`);
    video.remove();
  });
  video.src = lookAddress(film);
  stage.append(video);
  stage.tend = () => (stage.isSeen && !document.hidden && (!roomIsOpen() || stage.closest("#room")) ? letMove(video, "artist's video") : video.pause());
  filmsEye.observe(stage);
  return true;
}

// One for all of them: an observer or a listener of its own would keep every page with a video that is left behind.
const filmsEye = new IntersectionObserver((all) => {
  for (const { target, isIntersecting } of all) {
    target.isSeen = isIntersecting;
    target.tend();
  }
});

// Has the videos at the top of a page, and those across the room, look again whether they can be seen.
function tendFilms() {
  for (const stage of document.querySelectorAll(".artist-stage, .room-reel")) if (stage.tend) stage.tend();
}
document.addEventListener("visibilitychange", tendFilms);

document.addEventListener("scroll", (event) => {
  const stage = event.target === scroller() && document.querySelector(".artist-stage");
  if (stage) stage.style.setProperty("--up", `${-Math.max(0, event.target.scrollTop)}px`);
}, { capture: true, passive: true });

// The logo in place of the name. Logos come in every shape: each gets about as much room as the others,
// however wide or high it is.
async function artistLogo(head, name, logo) {
  const mark = el("img");
  mark.alt = name;
  mark.src = lookAddress(logo);
  try {
    await mark.decode();
  } catch {
    return;
  }
  head.replaceChildren(mark);
  head.classList.add("has-logo");
  head.classList.toggle("is-white", Boolean(logo.white));
  head.style.setProperty("--wide", (logo.w / logo.h).toFixed(3));
  head.style.setProperty("--even", Math.sqrt(logo.w / logo.h).toFixed(3));
}

// ---- The name

// How wide a name is, in letters of the display face. It has none but Latin ones. The others come from a wider
// face, and those of Chinese, Japanese and Korean are as wide as they are high.
function letters(words) {
  return [...words].reduce((sum, letter) => sum + (letter < "\u0250" ? 1 : /[\u1100-\u11ff\u2e80-\ud7af\uf900-\ufaff\uff00-\uff60]/.test(letter) ? 2.3 : 1.6), 0);
}

// The name of an artist. A long one is set on two lines, broken where they come out most alike. The
// stylesheet makes it as large as the longest line leaves room for. `font` is the one that was picked, if any
// (`fontOf` in picks.js). `most` is how many letters stay on one line.
function artistName(name, font, most = 13) {
  const long = font ? font.width : letters;
  const words = name.split(" ");
  let lines = [name];
  if (long(name) > most && words.length > 1) {
    const breaks = words.slice(1).map((unused, at) => [words.slice(0, at + 1).join(" "), words.slice(at + 1).join(" ")]);
    const widest = (pair) => Math.max(...pair.map(long));
    lines = breaks.reduce((best, pair) => (widest(pair) < widest(best) ? pair : best));
  }
  const head = el("h2", "artist-name");
  lines.forEach((line, at) => {
    if (at) head.append(" ");
    head.append(el("span", "", line));
  });
  if (font) writeIn(head, font);
  head.classList.toggle("is-foreign", !font && [...name].some((letter) => letter > "\u024f" && !/[\u2000-\u206f]/.test(letter)));
  head.style.setProperty("--letters", Math.max(4, ...lines.map(long)));
  head.style.setProperty("--lines", lines.length);
  return head;
}

// ---- The songs

// The songs of an album as the queue takes them: one with no cover or album of its own has the album's.
function songsOf(album) {
  return album.tracks.map((track) => ({ ...track, cover: track.cover || album.cover, album: track.album || album.name }));
}

// All the songs of these albums, album by album, a few albums asked for at a time.
async function songsOfAll(albums) {
  const songs = [];
  for (let at = 0; at < albums.length; at += 6) {
    const some = await Promise.all(albums.slice(at, at + 6).map((album) => tauri.core.invoke("album", { id: album.id, have: null })));
    songs.push(...some.flatMap((got) => songsOf(got.page)));
  }
  return songs;
}

// ---- The look

// What an artist's page is dressed in, with what was picked by hand. Null when nothing is known.
function artistLook(artist) {
  return tauri.core.invoke("artist_look", { id: artist.id, name: artist.name || "", albums: artist.albums.map((album) => album.id) }).catch((why) => {
    note(`The look of an artist's page: ${why}`);
    return null;
  });
}

// Puts a look on an artist's page, over the one it has. The new name takes the old one's place once its font or
// its logo is here.
async function wear(worn, look) {
  const mine = (worn.look = look || {});
  picksWorn(worn);
  const name = async () => {
    const head = artistName(worn.artist.name || "No name", await fontOf(mine));
    if (mine.logo) await artistLogo(head, worn.artist.name, mine.logo);
    // Another one may have been picked while this one came.
    if (worn.look !== mine) return;
    worn.head.replaceWith(head);
    worn.head = head;
  };
  lightFrom(worn.light, lookCovers(look, worn.artist.albums));
  await Promise.all([dressStage(mine, worn.light), name()]);
}

// ---- The newest release, and the best known songs

// How many songs there are until More is pressed, and how long the best known ones are waited for before the ones that are played
// most stand there, in ms.
const BEST_FIRST = 5, BEST_WAIT = 900;
// What was told of the last forty artists, by their id: `{words, songs}`. It is there at once when the page is drawn again, in another
// order or later on, and what is new comes behind it.
const bestOf = new Map();

// One that is not in the library: in grey, with the key that puts it on the wishlist. On this day has such rows too (thisday.js), with
// the key of History, or with none (`null`).
function missingSong(one, number, key = wantKey(one, "top-songs")) {
  const row = el("div", "absent"), how = el("div", "absent-how"), line = el("span", "small absent-line", "Not in your library");
  const title = el("span", "absent-title", one.title || "No title"), draws = key?.drawWanted;
  title.title = title.textContent;
  row.dataset.stands = "";
  how.append(line);
  if (key) {
    key.drawWanted = (wanted) => {
      draws(wanted);
      line.textContent = wanted ? "On your wishlist" : "Not in your library";
    };
    key.drawWanted(one.wanted);
    how.append(key);
  }
  row.append(el("span", "ma-data track-number", number), el("span", "cover past-none"), title, el("span", "small absent-artist", one.of), how);
  return row;
}

// A row that holds the place of a song that is on its way: as high as the others, and nobody sees or reaches it.
function awaitedSong() {
  const row = numberedSong({ title: "\u00a0", facts: { bitrate: "\u00a0" } }, "", "\u00a0", () => {});
  delete row.dataset.song;
  return row;
}

// Over the albums: the newest of them, and beside it the songs the artist is best known for. Atlas tells those, also the ones that are
// not in the library. Where it can't, they are the ones that were played most here. `place.allBest` is set once More was pressed.
function bestPart(artist, place) {
  const part = el("section", "artist-best"), box = el("div", "artist-best-songs"), newest = artist.albums.length > 1 && artist.albums[artist.newest];
  if (newest) {
    const one = el("div", "artist-newest");
    one.append(peopleHead("Newest"), albumCard(newest, false));
    part.append(one);
  }
  part.append(box);
  let best = bestOf.get(artist.id) || { words: "", songs: [] };
  // How many songs can have been played here at the most.
  const played = artist.albums.filter((album) => Number.parseInt(album.facts?.plays, 10) > 0).reduce((sum, album) => sum + (album.songs || 0), 0);
  // With songs that are awaited (`awaits`) it has the room they will take, so that the albums stay where they are.
  const put = (words, songs, awaits) => {
    const head = peopleHead(words), rows = el("div", "tracks");
    head.append(press("shelf-all", () => {
      place.allBest = true;
      draw();
      rowsOf()[BEST_FIRST].querySelector("button").focus({ preventScroll: true });
    }, "More"));
    head.lastChild.hidden = !awaits && songs.length >= best.songs.length;
    rows.append(...songs);
    box.replaceChildren(head, rows);
    box.inert = awaits;
    part.hidden = false;
  };
  const rowsOf = () => box.querySelectorAll(".track, .absent");
  const draw = () => {
    const shown = place.allBest ? best.songs : best.songs.slice(0, BEST_FIRST), ours = shown.flatMap(({ song }) => song || []);
    const from = { kind: "artist", id: artist.id, name: artist.name, cover: ours.length ? ours[0].cover : null };
    put(best.words, shown.map(({ song, release }, at) => (song ? numberedSong(song, at + 1, song.album, () => playSongs(ours, ours.indexOf(song), from)) : missingSong(release, at + 1))), false);
    markPlaying();
  };
  const tell = (words, told) => {
    const songs = told?.songs || [];
    if (!songs.length || JSON.stringify([words, songs]) === JSON.stringify([best.words, best.songs])) return songs.length > 0;
    best = { words, songs };
    bestOf.set(artist.id, best);
    if (bestOf.size > 40) bestOf.delete(bestOf.keys().next().value);
    draw();
    return true;
  };
  const ask = async () => {
    const asks = (name, given) => tauri.core.invoke(name, { id: artist.id, ...given }).catch((why) => note(`${name}, ${artist.name}: ${why}`));
    let known = false;
    const top = asks("artist_top", { name: artist.name || "", albums: artist.albums.map((album) => album.id) }).then((told) => (known = tell("Top songs", told)));
    await Promise.race([top, new Promise((done) => setTimeout(done, BEST_WAIT))]);
    if (!known && played && best.words !== "Top songs") {
      const most = await asks("artist_most");
      // The best known ones came first after all.
      if (!known) tell("Most played", most);
    }
    await top;
    // There are none.
    if (!best.songs.length) box.replaceChildren();
    part.hidden = !newest && !best.songs.length;
  };
  if (best.songs.length) draw();
  else if (played) put("\u00a0", Array.from({ length: Math.min(BEST_FIRST, played) }, awaitedSong), true);
  else part.hidden = !newest;
  ask();
  return part;
}

// ---- The page

async function artistPlace(place, have) {
  const got = await tauri.core.invoke("artist", { id: place.id, have: have ? have[0] : null });
  if (got.same) {
    return null;
  }
  const artist = got.page;
  const looked = artistLook(artist);
  const told = tauri.core.invoke("artist_story", { name: artist.name || "", albums: artist.albums.map((album) => album.id) });
  const order = place.order || artistOrder;
  artistOrder = order;
  // The Rust side sorts the albums by kind of release (album, EP, single and the rest), from what the files
  // say, and each kind by year both ways. With no word on any album they are one group with no name.
  const groups = (artist.groups || []).map((set) => ({ label: set.label, albums: (set[order] || set.at).map((at) => artist.albums[at]).filter(Boolean) }));
  const inOrder = groups.flatMap((set) => set.albums);

  const hero = el("header", "artist-hero");
  const songs = artist.albums.reduce((sum, album) => sum + (album.songs || 0), 0);
  const seconds = artist.albums.reduce((sum, album) => sum + (album.seconds || 0), 0);
  const years = artist.albums.map((album) => album.year).filter(Boolean);
  const [first, last] = [Math.min(...years), Math.max(...years)];
  const facts = [plural(artist.albums.length, "release", "releases"), songs && plural(songs, "song", "songs"), seconds && longClock(seconds),
    years.length && (first === last ? first : `${first}–${last}`)];
  const head = artistName(artist.name || "No name");
  const page = el("div", "artist-page");
  // What of the page changes with its look (picks.js).
  const worn = { artist, head, light: sleeveLight(place.id, page) };
  hero.append(head, el("p", "ma-data", facts.filter(Boolean).join("  //  ")));
  if (inOrder.length) {
    const keys = el("div", "artist-keys");
    const from = { kind: "artist", id: artist.id || place.id, name: artist.name, cover: inOrder[0].cover };
    // The songs are asked for once a key is pressed: an artist can have a thousand.
    const withSongs = (act) => async () => {
      keys.querySelectorAll("button").forEach((key) => (key.disabled = true));
      said("library-said", `Getting the songs of ${artist.name}.`, false);
      try {
        const all = await songsOfAll(inOrder);
        said("library-said", "", false);
        if (all.length) await act(all);
      } catch (why) {
        said("library-said", String(why), true);
      } finally {
        keys.querySelectorAll("button").forEach((key) => (key.disabled = false));
      }
    };
    const [play, ...others] = playKeys(artist.name, from, withSongs);
    keys.append(play, loveKey("artist", artist), ...others, picksKey(worn));
    hero.append(keys);
  }

  const story = el("div", "story-place"), known = el("p", "ma-data artist-facts", artist.genre);
  if (artist.genre) hero.querySelector(".ma-data").after(known);
  const clips = el("div", "clips-place");
  page.append(hero, story);
  const read = Promise.all([clipsPlace(artist, clips, hero.querySelector(".artist-keys")), storyPlace(told, artist.name, story), told.then((all) => {
    known.textContent = [artist.genre, storyFacts(all)].filter(Boolean).join("  //  ");
    if (known.textContent) hero.querySelector(".ma-data").after(known);
  }, () => {})]);
  page.append(bestPart(artist, place));
  groups.forEach((set, at) => {
    const head = el("div", "artist-kind");
    if (set.label) {
      head.append(el("h3", "", set.label), el("span", "ma-data", set.albums.length));
    }
    if (at === 0 && artist.albums.length > 1) {
      head.append(orderKeys([["newest", "Newest first"], ["oldest", "Oldest first"], ["name", "A to Z"]], order, { kind: "artist", id: place.id }));
    }
    const grid = el("div", "grid");
    grid.append(...set.albums.map((album) => albumCard(album, false)));
    page.append(...(head.childNodes.length ? [head] : []), grid);
    // Their videos come after their albums, over what else there is.
    if (at === 0) page.append(clips);
  });
  // Somebody who is only a guest here has no albums.
  if (!groups.length) page.append(clips);
  missingPart(artist, page);
  connectedPart(artist, page);
  // Lit in the colours of all the covers when the look is slow to come: they are what most artists have.
  inTime(looked).then((look) => lightFrom(worn.light, lookCovers(look, artist.albums)));
  await inTime(Promise.all([looked.then((look) => wear(worn, look)), read]));
  return { title: "Artist", nodes: [worn.light, page], empty: artist.albums.length ? "" : "Navidrome lists no albums for this artist.", marks: [got.mark] };
}
