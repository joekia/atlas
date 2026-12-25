"use strict";

// Only a complete, account-scoped library response may become a map. The
// recording object goes straight back to the same commands used by Songs.
async function orbitPlace(place, have) {
  // A tour through the tabs should not allocate a new copy of the full
  // library on each visit. Refresh and reconnect still ask for changes.
  if (!have) {
    const prior = trail.findLast(entry => entry.place.kind === "orbits" && !entry.place.stale);
    if (prior) place.camera = prior.place.camera;
    if (prior?.nodes?.[0].isConnected === false) {
      return { title: "Orbits", nodes: prior.nodes, marks: prior.place.marks, empty: "" };
    }
  }
  const got = await tauri.core.invoke("orbit_library", { have: have?.[0] ?? null });
  if (got.same) return null;
  if (!got.page.length) {
    return { title: "Orbits", nodes: [], marks: [got.mark], empty: "No playable songs in this library yet." };
  }
  const tracks = got.page.map(({ song, plays, year, family, g }) => ({
    key: song.id, albumKey: song.album_id || song.id, name: song.title || "Untitled",
    artist: song.artist, song, plays, year, g,
    genre: OrbitMap.genres.indexOf(OrbitMap.webFamilies[family] || "Other"),
  }));
  const map = document.createElement("atlas-orbits");
  map.prepare(OrbitMap.mapModel(tracks), place);
  return { title: "Orbits", nodes: [map], marks: [got.mark], empty: "" };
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
  prepare(model, place) {
    const songs = model.songs;
    const selected = songs.findIndex(t => t.key === (place.camera?.follow || current()?.id));
    const tag = selected < 0 ? songs.reduce((best, t, i) => t.plays > songs[best].plays ? i : best, 0) : selected;
    const state = this.state = {
      mode: "rings", ordered: false, motion: false, palette: "genre", labels: true, genre: -1,
      ...OrbitMap.homeCamera("rings"), ...place.camera, tag,
    };
    if (!model.groups[state.genre]?.indices.includes(tag)) state.genre = -1;
    place.camera = state;
    const canvas = this.canvas = el("canvas");
    canvas.tabIndex = 0;
    canvas.setAttribute("aria-label", "Music map. Click a dot to play its song, twice for its album. Arrows rotate, Shift and arrows pan. Plus and minus zoom. Home resets. Enter plays the selection.");
    const frame = this.frame = OrbitMap.createOrbitFrame(canvas.getContext("2d", {alpha: false}), model, state);
    const heading = this.heading = el("div", "orbit-count");
    const total = el("strong"), noun = el("span"), totals = el("p"), caption = el("p");
    heading.append(total, noun, totals, caption);
    const facts = el("div", "orbit-facts");
    const title = el("strong"), artist = el("span"), plays = el("span");
    const callout = this.callout = press("orbit-song", event => event.detail ? pressed(state.tag) : play());
    callout.append(title, artist, plays);
    const actions = el("div", "orbit-actions");
    const tools = this.tools = el("div", "orbit-tools");
    const hint = el("div", "hover-song");
    hint.hidden = true;
    const guide = el("div", "orbit-guide");
    guide.append(el("span", "", "Click a song to play it"), el("span", "", "Click twice for its album"), el("span", "", "Right-click to select it"),
      el("span", "", "Drag to rotate"), el("span", "", "Shift + drag to pan"), el("span", "", "Scroll to zoom"), el("span", "", "H to hide all but the map"));
    this.append(canvas, hint, heading, facts, guide, callout, actions, tools, el("p", "orbit-return", "H or Esc brings the rest back"));

    const chosen = () => songs[state.tag].song;
    const play = () => playSongs([chosen()], 0);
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
      last = { i, at: performance.now(), wait: setTimeout(() => playSongs([song], 0), 300) };
    };
    // A key with a word on it, or with one of the signs in app.js. `letter` is the key that does the same.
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
    const playKey = control(actions, "Play song", play);
    playKey.classList.add("ma-pill");
    const next = control(actions, "Next", () => addToQueue([chosen()], true), "playNext");
    const add = control(actions, "Add to queue", () => addToQueue([chosen()], false), "playLast");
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
    const years = control(tools, "Order rings by year", shapes.y, "years", "Y");
    const out = control(tools, "Zoom out", () => zoom(.8), "less");
    const inward = control(tools, "Zoom in", () => zoom(1.25), "more");
    control(tools, "Reset camera", () => reset(), "centre");
    control(tools, "Hide all but the map", () => mapOnly(true), "hide", "H");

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
      const left = OrbitMap.clamp(flip ? x - room.w : x, 12, frame.cam.w - room.w - 12);
      const top = OrbitMap.clamp(y - 14, room.ceiling, room.floor - room.h);
      callout.style.transform = `translate(${Math.round(left)}px, ${Math.round(top)}px)`;
      callout.style.textAlign = flip ? "right" : "left";
      callout.style.opacity = alpha;
      callout.style.visibility = alpha < .05 ? "hidden" : "visible";
      callout.disabled = i !== state.tag;
    };
    OrbitMap.bindMap(canvas, frame, select, pressed, reset, play, redraw, () => mapOnly(!byId("page").classList.contains("map-only")));
    facts.setAttribute("aria-live", "polite");
    describe();
    select(tag);
  }

  connectedCallback() {
    this.reduced = matchMedia("(prefers-reduced-motion: reduce)");
    this.resize = new ResizeObserver(this.measure);
    this.resize.observe(this);
    this.resize.observe(this.heading);
    this.reduced.addEventListener("change", this.measure);
    document.addEventListener("visibilitychange", this.measure);
    // A canvas draws in another face until its own has been read.
    document.fonts.ready.then(this.measure);
    this.measure();
  }

  disconnectedCallback() {
    this.resize.disconnect();
    this.reduced.removeEventListener("change", this.measure);
    document.removeEventListener("visibilitychange", this.measure);
    cancelAnimationFrame(this.next);
    this.next = 0;
    this.visible = false;
    this.frame.arrive();
    this.frame.hover = -1;
    this.querySelector(".hover-song").hidden = true;
    this.canvas.width = 1;
  }

  measure = () => {
    if (!this.isConnected) return;
    const {clientWidth: width, clientHeight: height} = this;
    this.visible = width > 0 && height > 0 && !document.hidden && !newsIsOpen();
    if (!this.visible) {
      cancelAnimationFrame(this.next);
      this.next = 0;
      return;
    }
    const ratio = this.ratio = Math.min(2, devicePixelRatio || 1);
    // The canvas is as wide as the window, whatever the queue covers of it. A new one for each width would
    // cost more than the picture on it while the queue slides.
    const [wide, high] = [innerWidth, height].map((length) => Math.round(length * ratio));
    if (this.canvas.width !== wide || this.canvas.height !== high) Object.assign(this.canvas, { width: wide, height: high });
    const box = this.heading;
    const bare = byId("page").classList.contains("map-only");
    this.frame.room = {
      bare, deck: byId("bar").offsetHeight,
      keep: [box.offsetLeft, box.offsetTop, box.offsetLeft + box.offsetWidth, box.offsetTop + box.offsetHeight],
      ceiling: bare ? 24 : byId("top").offsetHeight + 12, floor: bare ? height - 24 : this.tools.offsetTop - 12,
      w: this.callout.offsetWidth, h: this.callout.offsetHeight,
    };
    this.paint();
  };

  // `soon`: the next picture may show it, when one is on its way. A scroll can say more often than that.
  paint(soon) {
    if (!this.visible || !this.isConnected) return;
    const f = this.frame;
    f.update(this.clientWidth, this.clientHeight, this.ratio, this.reduced.matches);
    if (!soon || !this.next) f.draw();
    if (f.active && !this.next) {
      this.last = performance.now();
      this.next = requestAnimationFrame(this.tick);
    }
  }

  tick = now => {
    this.next = 0;
    if (!this.visible || !this.isConnected || document.hidden) return;
    this.frame.advance((now - this.last) / 1000);
    this.last = now;
    this.frame.draw();
    if (this.frame.active) this.next = requestAnimationFrame(this.tick);
  };
}

customElements.define("atlas-orbits", LibraryOrbits);
