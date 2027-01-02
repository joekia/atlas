"use strict";

/* The opening: the first time the map is on show after the app has started, the wordmark stands in a river of
   grain, the cover's colours pass over it, and the songs ride from the letters to their places. The header,
   the player bar and the map's own words come in at its end. It plays once: the session's store lives as long
   as the app runs, also over a reload of the pages by an update (updates.js), and is empty at the next start.
   Joey, Dec 31, 2026: it is "a bit annoying each time". So it plays the first time that ATLAS runs after a start of
   the computer, or every time, or never, as the Settings say. Which run it is the Rust side knows (`first_run`).
   While the library is on its way the header and the bar wait out of sight, so that they do not show, go and
   come again; they wait a little while only, and not at all if no map comes. */
const MAP_OPENED = "map-opened";
// Pages that an update has loaded anew are no start of the app, whatever the pages before them wrote down:
// the ones that knew no opening yet left no word of it. updates.js says where this page came from.
if (cameFrom) sessionStorage.setItem(MAP_OPENED, "1");
const mapOpening = { waits: 0, when: keptChoice("map-opening", "first") };
const MAP_OPENS = [["every", "Every time"], ["first", "After a restart"], ["never", "Never"]];
if (!MAP_OPENS.some(([when]) => when === mapOpening.when)) mapOpening.when = "first";
function setMapOpening(when) {
  mapOpening.when = when;
  keepChoice("map-opening", when);
  drawSettings();
}
/* The map over the whole window, without the frame and its scales (Settings). Joey, Dec 27, 2026: "Orbits and genres fill the whole
   screen (iOS; an option like it elsewhere)". What is another then on the map is the look's (`whole` in orbit-look.js), and what is
   another on the page is in orbits.css (`map-whole`). */
let mapWhole = false;
function wearWhole(on) {
  mapWhole = on;
  byId("page").classList.toggle("map-whole", on);
  document.querySelector("atlas-orbits")?.measure();
}
function setMapWhole(on) {
  wearWhole(on);
  keepChoice("map-whole", on ? "on" : "off");
  drawSettings();
}
wearWhole(keptChoice("map-whole") === "on");
// Asked as soon as the page is read, so that the answer is there before anything is on show. Chosen anew, it holds from the next start.
const mapOpens = mapOpening.when === "first" ? tauri.core.invoke("first_run").catch(() => true) : mapOpening.when === "every";
// What the map has written into the record about how fast it drew (`clocked`): how many lines, and when the last one.
const mapClocked = { lines: 0, at: -1e9 };
function awaitOpening(on) {
  clearTimeout(mapOpening.waits);
  document.body.classList.toggle("map-opens", on);
  if (on) mapOpening.waits = setTimeout(awaitOpening, 2500, false);
}

// The map is every song there is. Some music comes in and nobody tells of it here, and some goes. So one that is this old, in ms,
// is asked for again when somebody comes back to it.
const MAP_LASTS = 60 * 60000;
const mapIsOld = (place) => Date.now() - place.told > MAP_LASTS;
// Music came in. The map that is on show is asked for again at once, behind it, and one that was left when it is back.
let mapWaits = 0;
function mapGrows() {
  stales("orbits");
  clearTimeout(mapWaits);
  if (here?.kind !== "orbits" || !lineUp) return;
  // One that is being asked for right now may have been read before that: once more, when it is here.
  if (!shown || again === here) {
    mapWaits = setTimeout(mapGrows, 5000);
    return;
  }
  here.stale = false;
  refresh(true);
}

// Only a complete, account-scoped library response may become a map. The
// recording object goes straight back to the same commands used by Songs.
async function orbitPlace(place, have) {
  // (a map that was left stands there still: `stoodAs` in library.js)
  if (!have && !sessionStorage.getItem(MAP_OPENED) && !isCalm()) {
    if (await mapOpens) awaitOpening(true);
    else sessionStorage.setItem(MAP_OPENED, "1");
  }
  // The map opens from what this computer has of it, at once. What is new is asked for behind it (`go` in
  // library.js). (Joey, Dec 25: "It took 35 seconds to load": it stood empty until Navidrome had told of every song.)
  let got = null, saved = false;
  try {
    if (!have) {
      got = await tauri.core.invoke("orbit_library", { have: null, saved: true });
      saved = Boolean(got);
      if (!got && lineUp && here === place) said("library-said", "Reading your whole library for the first time. This can take a minute.", false);
    }
    got ||= await tauri.core.invoke("orbit_library", { have: have?.[0] ?? null, saved: false });
    place.told = Date.now();
  } catch (why) {
    awaitOpening(false);
    throw why;
  }
  // (into the record: which part of it took long)
  if (got.took) {
    const { songs, asks, atlas, kept } = got.took;
    note(`map: the songs came in ${songs} ms, in ${plural(asks, "part", "parts")}, and what Atlas knows of them in ${atlas} ms${kept ? ". Atlas did not tell all of it: the map keeps what it had" : ""}`);
  }
  if (got.same) return null;
  if (!got.page.length) {
    awaitOpening(false);
    return { title: "Orbits", nodes: [], marks: [got.mark], empty: "No playable songs in this library yet." };
  }
  // `accent`: the main colour of the song's album as ATLAS worked it out from the cover, or null. (`colour`
  // on a track would be its genre's: see mapModel.)
  const tracks = got.page.map(({ song, plays, year, family, g, colour }) => ({
    key: song.id, albumKey: song.album_id || song.id, name: song.title || "Untitled",
    artist: song.artist, song, plays, year, g, accent: colour || null,
    genre: OrbitMap.genres.indexOf(OrbitMap.webFamilies[family] || "Other"),
  }));
  // Something is new, and a map is on show. Most often a song was played, and nothing has to be drawn anew.
  // Else the new map takes the old one's place, with the camera where it is, once no hand is on it.
  // An answer for a map that has been left meanwhile is let go: `refresh` asks again when the map is back.
  if (have && here !== place) return null;
  const old = have && view.querySelector("atlas-orbits");
  if (old) {
    if (old.takes(tracks)) {
      place.marks = [got.mark];
      place.saved = false;
      return null;
    }
    while (old.isConnected && old.busy) await new Promise((done) => setTimeout(done, 200));
    if (here !== place || !old.isConnected) return null;
  }
  const map = document.createElement("atlas-orbits");
  map.prepare(OrbitMap.mapModel(tracks), place);
  map.hadKeys = Boolean(old) && document.activeElement === old.canvas;
  return { title: "Orbits", nodes: [map], marks: [got.mark], empty: "", saved };
}

// The music has started or stopped (drawBar in app.js): while it plays the map drifts and its grain runs.
function mapHears() {
  document.querySelector("atlas-orbits")?.hear();
}

/* A note on the map: what the page has just said there asks for nothing ("1 song added to the queue."). So it
   takes no pointer, and it leaves by itself as the bar's notes do (saidForNow in app.js): after 2.6 seconds,
   the last 0.8 of them fading (orbits.css). Whatever is said in its place meanwhile is no note, and stays. */
let noteOver = null;
function mapNote() {
  const box = byId("library-said"), words = box.textContent;
  noteOver?.();
  // (read once, so that a second note begins anew and does not take over what is left of the first one's time)
  void box.offsetWidth;
  box.classList.add("is-note");
  const sees = new MutationObserver(() => noteOver?.());
  const goes = setTimeout(() => {
    noteOver?.();
    if (box.textContent === words) said("library-said", "", false);
  }, 2600);
  noteOver = () => {
    noteOver = null;
    clearTimeout(goes);
    sees.disconnect();
    box.classList.remove("is-note");
  };
  sees.observe(box, { childList: true, characterData: true, subtree: true });
}

// The map alone: the header, the count, the keys and the player bar go, and nothing else changes. What is
// drawn on the map itself stays, so a ring still has its decade and the selected song its name. The class
// only counts while the map is on show, and leaving the map takes it off (drawBack).
function mapOnly(on) {
  const root = byId("page");
  if (root.classList.contains("map-only") === on) return;
  root.classList.toggle("map-only", on);
  const map = document.querySelector("atlas-orbits");
  // The key that was pressed is gone now. The map takes the keyboard, and draws in the room it has.
  if (on) map?.canvas.focus({ preventScroll: true });
  map?.measure();
}

// H, G, R and Y, wherever the keyboard is while the map is on show. Esc brings everything back.
document.addEventListener("keydown", event => {
  const root = byId("page");
  const map = document.querySelector("atlas-orbits");
  if (!map || !root.classList.contains("on-map") || byId("bar").hidden || byId("ask").open) return;
  if (event.defaultPrevented || event.repeat || event.metaKey || event.ctrlKey || event.altKey || event.shiftKey) return;
  // In a list of choices a letter goes to the choice that starts with it.
  if (isTyping(event.target) || event.target.tagName === "SELECT") return;
  const bare = root.classList.contains("map-only");
  const does = event.key === "Escape" ? bare && (() => mapOnly(false)) : { h: () => mapOnly(!bare), ...map.shapes }[event.key.toLowerCase()];
  if (!does) return;
  event.preventDefault();
  does();
});

// Back reattaches the original element. Stop drawing when detached, in the
// background, or under Settings, Now playing or the screen after an update.
// Keep only the camera state.
class LibraryOrbits extends HTMLElement {
  // What a picture looks like is the look's (orbit-look.js); the layers under this canvas are its own.
  // The picture that has been asked of the browser (0: none, the map rests or cannot be seen).
  next = 0;
  // When the picture before this one began, if that picture itself asked for this one (0: the map had rested, or
  // something else asked). And the move of the camera that is being clocked now, if any, and where the camera
  // stood before the picture that is being drawn moved it. See `clocked`.
  before = 0;
  pace = null;
  stood = { zoom: 1, x: 0, y: 0, turn: 0 };

  prepare(model, place) {
    const songs = model.songs;
    const selected = songs.findIndex(t => t.key === (place.camera?.follow || current()?.id));
    const tag = selected < 0 ? songs.reduce((best, t, i) => t.plays > songs[best].plays ? i : best, 0) : selected;
    const state = this.state = {
      mode: "rings", ordered: false, genre: -1,
      ...OrbitMap.homeCamera("rings"), ...place.camera, tag, motion: false,
    };
    if (!model.groups[state.genre]?.indices.includes(tag)) state.genre = -1;
    place.camera = state;
    const canvas = this.canvas = el("canvas");
    canvas.tabIndex = 0;
    canvas.setAttribute("aria-label", "Music map. Click a dot to play its song, twice for its album. Arrows rotate, Shift and arrows pan. Plus and minus zoom. Home resets. Enter plays the selection.");
    const frame = this.frame = OrbitMap.createOrbitFrame(canvas, model, state, OrbitLook());
    const heading = this.heading = el("div", "orbit-count");
    const total = el("strong"), noun = el("span"), totals = el("p"), caption = el("p");
    heading.append(total, noun, totals, caption);
    const facts = el("div", "orbit-facts");
    const title = el("strong"), artist = el("span"), plays = el("span");
    const callout = this.callout = press("orbit-song", event => event.detail ? pressed(state.tag) : play());
    callout.append(title, artist, plays);
    const actions = el("div", "orbit-actions");
    const tools = this.tools = el("div", "orbit-tools");
    const guide = el("div", "orbit-guide");
    guide.append(el("span", "", "Click a song to play it"), el("span", "", "Click twice for its album"), el("span", "", "Right-click to select it"),
      el("span", "", "Drag to rotate"), el("span", "", "Shift + drag to pan"), el("span", "", "Scroll to zoom"), el("span", "", "H for only the map"));
    this.append(canvas, heading, facts, guide, callout, actions, tools, el("p", "orbit-return", "H or Esc brings the rest back"));

    const chosen = () => songs[state.tag].song;
    const play = () => playSongs([chosen()], 0);
    // What the app says when the songs have joined the queue asks for nothing: on the map it is a note.
    const queue = async (list, next) => { if (await addToQueue(list, next)) mapNote(); };
    // Joey, Dec 24: one click on a song plays it, two in quick succession go to its album. So the first one selects
    // the song and waits a moment before it plays. A second one that is slower than that still goes to the album.
    let last = {};
    const pressed = i => {
      const song = songs[i].song;
      const again = last.i === i && performance.now() - last.at < 600 && song.album_id;
      clearTimeout(last.wait);
      last = {};
      if (again) {
        go({ kind: "album", id: song.album_id });
        return;
      }
      if (i !== state.tag) select(i);
      // (`wait`: the timer while the song waits, also while it is held back; 0 once it plays)
      const begin = () => { last.wait = 0; playSongs([song], 0); };
      last = { i, at: performance.now(), begin, wait: setTimeout(begin, 300) };
    };
    // A key with a word on it, or with one of the signs in app.js. `letter` is the key that does the same.
    // The iPhone and the iPad press these keys by their names (`data-does`): Map/MapModel.swift and MapKey.swift have the same.
    const control = (parent, label, handle, icon, letter) => {
      const key = press("orbit-key", handle);
      if (icon) buttonIcon(key, icon, label);
      else key.textContent = label;
      key.dataset.does = label;
      key.setAttribute("aria-label", label);
      key.title = letter ? label + " · " + letter : label;
      if (letter) key.setAttribute("aria-keyshortcuts", letter);
      parent.append(key);
      return key;
    };
    control(actions, "Daily mix", () => go({ kind: "mix" })).classList.add("is-page");
    const playKey = control(actions, "Play this song", play);
    playKey.classList.add("ma-pill");
    const next = control(actions, "Play next", () => queue([chosen()], true), "playNext");
    const add = control(actions, "Add to queue", () => queue([chosen()], false), "playLast");
    const filter = el("select", "orbit-key");
    filter.setAttribute("aria-label", "Filter by genre");
    filter.add(new Option("All genres", "-1"));
    for (const group of model.groups) {
      if (group.indices.length) filter.add(new Option(group.name, String(group.genre)));
    }
    filter.value = String(state.genre);
    tools.append(filter);
    const shapes = this.shapes = {
      r: () => mode("rings"),
      g: () => mode("genres"),
      y: () => {
        state.ordered = !state.ordered;
        mode("rings");
      },
    };
    const rings = control(tools, "Rings", shapes.r, "rings", "R");
    const genres = control(tools, "Genres", shapes.g, "genres", "G");
    const years = control(tools, "Years", shapes.y, "years", "Y");
    const out = control(tools, "Zoom out", () => zoom(.8), "less");
    const inward = control(tools, "Zoom in", () => zoom(1.25), "more");
    control(tools, "Center", () => reset(), "centre");
    control(tools, "Only the map", () => mapOnly(true), "hide", "H");

    const redraw = () => {
      out.disabled = state.zoom <= .45;
      inward.disabled = state.zoom >= 12;
      this.paint(true);
    };
    const reset = () => {
      frame.go(OrbitMap.homeCamera(state.mode, state.ordered));
      redraw();
    };
    const zoom = amount => {
      frame.zoomBy(Math.log(amount));
      redraw();
    };
    const mode = shape => {
      state.mode = shape;
      if (shape === "genres") state.ordered = false;
      describe();
      reset();
    };
    const select = i => {
      state.tag = i;
      state.follow = songs[i].key;
      for (const button of [playKey, next, add, callout]) {
        const words = (button === callout ? "Play" : button.dataset.does) + " · " + songs[i].name;
        button.setAttribute("aria-label", words);
        if (button !== callout) button.title = words;
      }
      facts.replaceChildren();
      const t = songs[i];
      for (const [key, value] of [["Selected", t.name], ["Artist", t.artist], ["Genre", OrbitMap.genres[t.genre]], ["Year", t.year || "Undated"]]) {
        const line = el("div");
        line.append(el("span", "", key), el("b", "", value));
        facts.append(line);
      }
      canvas.setAttribute("aria-description", t.name + " · " + t.artist);
      redraw();
    };
    function describe() {
      const active = state.genre === -1 ? songs : model.groups[state.genre].indices.map(i => songs[i]);
      const count = name => new Set(active.map(t => t.song[name]).filter(Boolean)).size;
      const hours = Math.round(active.reduce((sum, t) => sum + (t.song.seconds || 0), 0) / 3600);
      total.textContent = active.length.toLocaleString("en-US");
      noun.textContent = active.length === 1 ? "Song" : "Songs";
      totals.textContent = [plural(count("album_id"), "album", "albums"), plural(count("artist_id"), "artist", "artists"),
        plural(hours, "hour", "hours")].join("  /  ");
      const grouped = active.some(t => t.g) ? "Grouped by sound" : "Grouped by album and genre";
      caption.textContent = state.mode === "genres" ? grouped : state.ordered ? "Orbits by year" : "Orbits by decade, oldest at the centre";
      rings.setAttribute("aria-pressed", String(state.mode === "rings"));
      genres.setAttribute("aria-pressed", String(state.mode === "genres"));
      years.setAttribute("aria-pressed", String(state.ordered));
    }
    filter.addEventListener("change", () => {
      state.genre = Number(filter.value);
      const group = model.groups[state.genre];
      if (group && !group.indices.includes(state.tag)) select(group.indices[0]);
      describe();
      reset();
    });
    frame.onTag = (i, x, y, flip, alpha) => {
      const room = frame.room;
      if (callout.dataset.for !== songs[i].key) {
        const t = songs[i];
        callout.dataset.for = t.key;
        title.textContent = t.name;
        artist.textContent = t.artist;
        plays.textContent = clock(t.song.seconds || 0) + "  /  " + plural(t.plays, "play", "plays");
        callout.title = t.name + " · " + t.artist;
      }
      // (room.left and room.right: the frame that the look draws, which the label keeps inside)
      const left = OrbitMap.clamp(flip ? x - room.w : x, room.left, room.right - room.w);
      const top = OrbitMap.clamp(y - 14, room.ceiling, room.floor - room.h);
      callout.style.transform = `translate(${Math.round(left)}px, ${Math.round(top)}px)`;
      callout.style.textAlign = flip ? "right" : "left";
      callout.style.opacity = alpha;
      callout.style.visibility = alpha < .05 ? "hidden" : "visible";
      callout.disabled = i !== state.tag;
    };
    frame.onHover = i => { canvas.style.cursor = i >= 0 ? "pointer" : ""; };
    frame.onFrame = () => { if (this.opens) this.usher(); };
    // The look asks for another picture when something it waited for has come (a cover).
    frame.ask = () => this.paint(true);
    // The song whose first click still waits for a second one: the map says so to a click that lands beside it.
    frame.pending = () => last.i !== undefined && performance.now() - last.at < 600 ? last.i : -1;
    // The button of that second click has gone down before the song began to play. A press takes a moment,
    // and the song must not start in it and then give way to its album: it is held back for as long as the
    // press can still be that click, which is until the 0.6 s are up at the most. A click then opens the
    // album (`pressed`). Anything else the press turns out to be (it turns the map, it carries the song off,
    // a second finger comes) lets the song play when its 0.3 s are up.
    frame.holdBack = (on) => {
      if (!last.wait) return;
      clearTimeout(last.wait);
      last.wait = setTimeout(last.begin, Math.max(0, (on ? 600 : 300) - (performance.now() - last.at)));
    };
    // The song's name does what its dot does: the button of a second click on it holds the waiting song back too.
    callout.addEventListener("pointerdown", event => { if (!event.button && last.i === state.tag) frame.holdBack(true); });
    // The same songs in the same places and colours, told anew: their plays, their names. The map takes that over as
    // it stands. (How large a much played dot is waits for the next start.) False, and nothing done, when a song
    // came, went, or belongs somewhere else.
    this.takes = (tracks) => {
      const place = (t) => JSON.stringify([t.key, t.albumKey, t.year, t.g, t.genre, t.accent]);
      if (tracks.length !== songs.length || tracks.some((t, i) => place(t) !== place(songs[i]))) return false;
      tracks.forEach((t, i) => Object.assign(songs[i], t));
      callout.dataset.for = "";
      describe();
      this.paint(true);
      return true;
    };
    OrbitMap.bindMap(canvas, frame, select, pressed, reset, play, redraw, () => mapOnly(!byId("page").classList.contains("map-only")),
      i => queue([songs[i].song], false));
    facts.setAttribute("aria-live", "polite");
    describe();
    select(tag);
  }

  connectedCallback() {
    this.reduced = matchMedia("(prefers-reduced-motion: reduce)");
    // (from now the map is loading for a moment: see `clocked`)
    this.opened = performance.now();
    this.frame.start();
    this.state.motion = this.frame.env.playing = isGoing();
    this.resize = new ResizeObserver(this.measure);
    this.resize.observe(this);
    this.resize.observe(this.heading);
    // The listening room and a video lie over the page and leave its size alone: each says so with `hidden`.
    this.covered = new MutationObserver(this.measure);
    for (const id of ["room", "watch"]) this.covered.observe(byId(id), { attributes: true, attributeFilter: ["hidden"] });
    this.reduced.addEventListener("change", this.measure);
    document.addEventListener("visibilitychange", this.measure);
    // A canvas draws in another face until its own has been read.
    document.fonts.ready.then(this.measure);
    this.measure();
    if (this.hadKeys) this.canvas.focus({ preventScroll: true });
  }

  // Is the opening on, or a hand at work here: does the camera move, is a song held, does a click wait for a second?
  get busy() {
    const f = this.frame;
    return Boolean(this.opens || f.dragging || f.gliding || f.hand.down || f.hand.held >= 0 || f.hand.maybe >= 0 || f.pending() >= 0);
  }

  // Off the page the map keeps its camera and nothing else. The look's layers go back to orbit-map.js, which
  // keeps those with a WebGL context for the next map on the page: a web view gives a page only so many.
  disconnectedCallback() {
    this.resize.disconnect();
    this.covered.disconnect();
    this.reduced.removeEventListener("change", this.measure);
    document.removeEventListener("visibilitychange", this.measure);
    cancelAnimationFrame(this.next);
    this.next = 0;
    this.pace = null;
    this.visible = false;
    this.closeOpening();
    this.frame.arrive();
    this.frame.end();
    this.canvas.width = 1;
  }

  /* Can the map be seen? All of it is said from here to the fourth line of `measure`, and nowhere else.
     What takes the map's size away (Settings, Now playing, another tab) or hides the window is read there.
     What lies over the map and leaves its size alone is asked here, of whatever `measure` has found: the
     listening room and a video. Each of those two says with `hidden` when it comes and goes (`covered`). */
  set visible(sized) { this.seen = sized && !roomIsOpen() && !watchIsOpen(); }
  get visible() { return this.seen; }

  measure = () => {
    if (!this.isConnected) return;
    const {clientWidth: width, clientHeight: height} = this;
    this.visible = width > 0 && height > 0 && !document.hidden && !newsIsOpen();
    if (!this.visible) {
      cancelAnimationFrame(this.next);
      this.next = 0;
      // (a move that the map was covered in is not clocked: its pictures stopped for another reason than a slow computer)
      this.pace = null;
      this.closeOpening();
      return;
    }
    const ratio = this.ratio = Math.min(2, devicePixelRatio || 1);
    // The canvases are as wide as the window, whatever the queue covers of it. New ones for each width would
    // cost more than the picture on them while the queue slides.
    this.frame.size(...[innerWidth, height].map(length => Math.round(length * ratio)));
    const box = this.heading, shown = node => node.offsetParent !== null;
    const bare = byId("page").classList.contains("map-only"), deck = bare ? 0 : byId("bar").offsetHeight;
    this.frame.look.whole = mapWhole;
    this.frame.setRoom({
      bare, deck,
      keep: shown(box) ? [box.offsetLeft, box.offsetTop, box.offsetLeft + box.offsetWidth, box.offsetTop + box.offsetHeight] : null,
      ceiling: bare ? 24 : byId("top").offsetHeight + 12,
      floor: shown(this.tools) ? this.tools.offsetTop - 12 : height - (bare ? 24 : deck + 12),
      w: this.callout.offsetWidth, h: this.callout.offsetHeight,
    });
    if (!sessionStorage.getItem(MAP_OPENED)) this.open();
    this.paint();
  };

  // The music has started or stopped.
  hear() {
    const going = isGoing();
    if (this.state.motion === going) return;
    this.state.motion = this.frame.env.playing = going;
    this.paint(true);
  }

  /* The opening begins: the map is on show for the first time since the app started. With less motion asked
     for there is none, and none later either. A press or a key anywhere runs it out (those on the map itself
     are bindMap's), and does what it always does.
     The header, the bar and the map's own words have not been on show yet, and the first time the browser
     draws them costs it more than any picture after (fonts, signs, the bar's cover). That must not fall
     into the opening's end, where they come in: the opening stood still there. So they are drawn once
     before the opening's clock starts, too faint to be seen (`primes`: for so many pictures; see `tick`),
     and the opening's first picture, which is dark, stands that long. */
  open() {
    // (the header and the bar were on show already if the library took long to come: they go softly then)
    const wasIn = !document.body.classList.contains("map-opens"), f = this.frame;
    sessionStorage.setItem(MAP_OPENED, "1");
    awaitOpening(false);
    if (this.reduced.matches) return;
    f.update(this.clientWidth, this.clientHeight, this.ratio, false);
    f.startIntro(f.look.seconds);
    const skip = event => { if (event.target !== this.canvas && f.skipIntro()) this.paint(true); };
    for (const kind of ["keydown", "pointerdown"]) document.addEventListener(kind, skip, true);
    this.opens = { wasIn, skip, primes: 2 };
    this.usher();
  }
  // Each picture of the opening: how far the header, the bar and the map's own words have come in.
  usher() {
    const f = this.frame, far = f.intro, { smooth } = OrbitMap.util;
    if (far >= 1) { this.closeOpening(); return; }
    const words = smooth(f.look.chromeFrom, 1, far), rest = Math.max(words, this.opens.wasIn ? 1 - smooth(0, .07, far) : 0);
    // (while they are drawn for the first time: one part in 250, which no screen shows)
    const faint = this.opens.primes ? .004 : 0;
    for (const node of [byId("top"), byId("bar")]) Object.assign(node.style, { transition: "none", opacity: Math.max(rest, faint).toFixed(3) });
    this.style.setProperty("--chrome", Math.max(words, faint).toFixed(3));
  }
  // The opening is over, or the map went out of sight while it played: nothing of it stays on the page.
  closeOpening() {
    if (!this.opens) return;
    for (const kind of ["keydown", "pointerdown"]) document.removeEventListener(kind, this.opens.skip, true);
    // The header and the bar came in together, and end together. The header has a soft change of its own
    // (orbits.css) and the bar has none: so both take their full strength first, and the header's own rule
    // is let back only when the browser has taken that in. Run out by a press, the opening's last picture
    // can still have them faint, and the header would come a third of a second after the bar.
    for (const node of [byId("top"), byId("bar")]) node.style.removeProperty("opacity");
    void getComputedStyle(byId("top")).opacity;
    for (const node of [byId("top"), byId("bar"), this]) {
      for (const what of ["transition", "--chrome"]) node.style.removeProperty(what);
      if (!node.getAttribute("style")) node.removeAttribute("style");
    }
    this.opens = null;
    this.frame.endIntro();
  }

  // `soon`: the next picture may show it, when one is on its way. A scroll can say more often than that.
  // One is on its way, too, when a wheel, a pinch or a key has just told a camera at rest where to go
  // (`gliding`): the camera has not moved yet, and the picture of this refresh (`tick`) is the first that shows
  // it move. A picture drawn here as well would be the one that is on the screen already. (Until Dec 25, 2026
  // it was drawn: every zoom began with a whole picture for nothing. With less motion asked for the camera
  // is where it was sent at once, never glides, and the picture is drawn here.)
  paint(soon) {
    if (!this.visible || !this.isConnected) return;
    const f = this.frame;
    f.env.now = performance.now() / 1000;
    if (this.clientWidth !== f.W) this.slides();
    f.update(this.clientWidth, this.clientHeight, this.ratio, this.reduced.matches);
    if (!soon || !(this.next || f.gliding)) f.draw();
    if (f.active && !this.next) {
      this.last = performance.now();
      this.before = 0;
      this.next = requestAnimationFrame(this.tick);
    }
  }

  // The map's right edge moves with the queue beside it. Where it will stand tells the camera where it goes (`slidesTo`).
  slides() {
    const ends = (one) => parseFloat(one.effect?.getKeyframes().at(-1)?.right);
    // One that is over, or whose end can't be told (WebKit, as it is taken away), is none.
    const slide = this.getAnimations().find((one) => one.transitionProperty === "right" && one.playState !== "finished" && Number.isFinite(ends(one)));
    const end = slide && ends(slide);
    this.frame.slidesTo(slide && this.clientWidth + innerWidth - this.getBoundingClientRect().right - end, slide !== this.slid);
    this.slid = slide;
  }

  tick = () => {
    this.next = 0;
    if (!this.visible || !this.isConnected || document.hidden) return;
    const f = this.frame, now = performance.now();
    f.env.now = now / 1000;
    // Before the opening's clock starts: the browser draws the header and the bar for the first time (see
    // `open`). The picture that is asked for after that one comes when it is done.
    if (this.opens?.primes) {
      this.opens.primes -= 1;
      this.last = now;
      this.next = requestAnimationFrame(this.tick);
      return;
    }
    const stood = this.stood;
    stood.zoom = f.zoom; stood.x = f.cam.x; stood.y = f.cam.y; stood.turn = f.eye.rotation + f.eye.sky + f.eye.disc;
    f.advance((now - this.last) / 1000);
    this.last = now;
    // Has the map's size changed since its last picture (the queue slides beside it, the window is made
    // larger or smaller)? Then the browser tells `measure` so later in this same frame, and that draws the
    // picture, for the size it is now: one picture a frame, not two.
    if (this.clientWidth === f.W && this.clientHeight === f.H) f.draw();
    this.clocked(now, performance.now() - now);
    if (f.active) this.next = requestAnimationFrame(this.tick);
    this.before = this.next ? now : 0;
  };

  /* The map says how fast it drew. Nobody but Joey can see how the map runs on Joey's Mac. So after a move of
     the camera (a zoom, a turn, a pan) that was slow, one line goes into the record at the foot of Settings,
     where it can be read and copied: how many pictures the move had and how fast they came, how many points
     the grain was made of, and how long the page itself worked on a picture (the rest of a picture's time is
     the browser's and the graphics chip's). Slow is: 20 ms or more from one picture to the next on average (a
     screen shows one every 16.7 ms), or one picture that took longer than 50 ms, in a move of ten pictures
     or more. Only numbers are written, and which view it was: no name of a song, an artist or an album.
     Never while the camera moves, for writing into the record is work too; not for a move that began in the
     opening, or in the two seconds after it or after the map came onto the page, when the app is still
     loading; at most one line every ten seconds, and twenty for as long as the pages are loaded. Counting is
     a few sums a picture.
     The move began where the camera stood before its first picture (`stood`, noted in `tick`): the first
     picture of a zoom has moved the camera a good way already. A picture that took longer than two seconds
     is left out: the browser stood still then and did not say so (the computer slept), and no computer draws
     that slowly. A move that the map was covered in or taken off the page in is not clocked at all (`measure`).
     `now`: when this picture began. `own`: how long the page worked on it. Both in ms. */
  clocked(now, own) {
    const f = this.frame;
    if (f.intro < 1) this.opened = now;
    let p = this.pace;
    if (f.gliding || f.dragging) {
      if (!p) p = this.pace = { ...this.stood, pictures: 0, time: 0, slowest: 0, own: 0, grains: 0, loading: now - this.opened < 2000 };
      // (only a picture that the one before it asked for: how long a picture takes to come after a rest says
      // how slow the hand was, not the computer)
      if (!this.before) return;
      const took = now - this.before;
      if (took > 2000) return;
      p.pictures += 1; p.time += took; p.slowest = Math.max(p.slowest, took); p.own += own; p.grains += f.look.grains;
      return;
    }
    if (!p) return;
    this.pace = null;
    const n = p.pictures, seconds = p.time / 1000;
    if (p.loading || n < 10 || !(p.time / n >= 20 || p.slowest > 50)) return;
    if (mapClocked.lines >= 20 || now - mapClocked.at < 10000) return;
    mapClocked.lines += 1;
    mapClocked.at = now;
    // What the move was, by what it changed. One that changed nothing is a push against the end of the zoom.
    const grew = Math.log(f.zoom / p.zoom), at = f.zoom.toFixed(1);
    const move = Math.abs(grew) > .02 ? `a zoom ${grew > 0 ? "in" : "out"} from ${p.zoom.toFixed(1)} to ${at}`
      : Math.hypot(f.cam.x - p.x, f.cam.y - p.y) > 2 ? `a pan at zoom ${at}`
      : Math.abs(f.eye.rotation + f.eye.sky + f.eye.disc - p.turn) > .002 ? `a turn at zoom ${at}` : `a move at zoom ${at}`;
    const line = `map: ${move} drew ${n} pictures in ${seconds.toFixed(1)} s (${Math.round(n / seconds)} a second, the slowest took ${(p.slowest / 1000).toFixed(2)} s); ` +
      `${Math.round(p.grains / n).toLocaleString("en-US")} grain points a picture, the page's own work ${(p.own / n).toFixed(1)} ms a picture; ` +
      `${this.state.mode === "rings" ? "Rings" : "Genres"}, ${f.W} by ${f.H} at ${Number(f.dpr.toFixed(2))}`;
    // (written once the camera has stood still for a moment: another move may follow this one at once, and
    // it has begun as soon as the camera is told where to go, before its first picture. A map that cannot be
    // seen draws nothing, so the line is written there at once: the wait would not end until the map is back)
    const write = () => { if (this.visible && (this.pace || f.gliding || f.dragging)) setTimeout(write, 700); else note(line); };
    setTimeout(write, 700);
  }
}

customElements.define("atlas-orbits", LibraryOrbits);
