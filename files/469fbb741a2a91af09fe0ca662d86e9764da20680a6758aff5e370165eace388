// The mini player: a small window of its own (mini.html), over all others. It plays nothing and decides nothing. The large
// window's page says how things stand (pop.js), a few times a second while something changes, and does what is pressed here.
// That page is there for as long as this one: closed, it is only out of sight (windows_go, app/src/main.rs).
//
// Its scripts are not the large window's, so nothing of those is known here. All of it stands in one block, so that its
// names are no clash with theirs.
"use strict";
{
  const { core, event } = window.__TAURI__;
  const byId = (id) => document.getElementById(id);
  const mini = byId("mini"), seek = byId("mini-seek");
  document.documentElement.classList.toggle("is-windows", navigator.userAgent.includes("Windows"));
  const isCalm = () => matchMedia("(prefers-reduced-motion: reduce)").matches;
  // How long another song takes to come over the one before, and how long what is on the window takes to go before it
  // gets its other form, and at most to come back, all in ms.
  const OVER = 420, AWAY = 110, BACK = 700;

  // What was said last, the signs for the keys, and what is on show of it: the song, the cover, its colours.
  let told = {}, signs = null, song = "", cover = "", light = "";
  // Whether it is pinned: then it stays when ATLAS is hidden. The Rust side keeps that.
  let pinned = false;
  // Where the line is held, or was let go of: until the music is there, it stays where the hand put it.
  let held = null, letGo = 0;

  const press = (what, more) => event.emitTo("main", "mini-press", { press: what, ...more }).catch(() => {});

  const make = (tag, name) => Object.assign(document.createElement(tag), { className: name });

  // Something new comes over what was there, and that goes. Pictures lie under the new one until it is there whole, words
  // go while the new ones come.
  function comesOver(box, fresh, picture) {
    const old = [...box.children];
    box.append(fresh);
    if (!old.length || isCalm()) {
      for (const one of old) one.remove();
      return;
    }
    const came = fresh.animate([{ opacity: 0 }, { opacity: 1 }], { duration: OVER, easing: "ease-in-out", fill: "backwards" });
    for (const one of old) if (!picture) one.animate([{ opacity: getComputedStyle(one).opacity }, { opacity: 0 }], { duration: OVER * 0.6, easing: "ease-out", fill: "forwards" });
    came.finished.catch(() => {}).then(() => old.forEach((one) => one.remove()));
  }

  function sign(id, name, words) {
    const key = byId(id);
    if (signs && key.dataset.sign !== name) {
      key.dataset.sign = name;
      key.innerHTML = `<svg viewBox="0 0 14 14" aria-hidden="true">${signs[name]}</svg>`;
    }
    if (key.title === words) return;
    key.title = words;
    key.setAttribute("aria-label", words);
  }

  const clock = (seconds) => {
    const all = Math.max(0, Math.floor(seconds)), two = (part) => String(part).padStart(2, "0");
    const [hours, minutes] = [Math.floor(all / 3600), Math.floor(all / 60) % 60];
    return hours ? `${hours}:${two(minutes)}:${two(all % 60)}` : `${minutes}:${two(all % 60)}`;
  };

  function drawSong() {
    const now = told.song, said = make("div", "mini-said"), title = make("p", "mini-title");
    title.textContent = now ? now.title || "No title" : "Nothing is playing";
    said.title = now ? [now.title, now.artist, now.album].filter(Boolean).join("\n") : "";
    said.append(title);
    if (now && now.artist) {
      const by = make("p", "mini-by");
      by.textContent = now.artist;
      said.append(by);
    }
    comesOver(byId("mini-song"), said);
  }

  // The cover, and once its moving one is here, that over it. A cover that can't be had leaves an empty sleeve.
  async function drawCover() {
    const mine = cover, sleeve = make("div", "mini-sleeve"), { moves } = told;
    sleeve.innerHTML = signs ? `<svg viewBox="0 0 14 14">${signs.songs}</svg>` : "";
    if (cover) {
      const picture = make("img", "");
      picture.alt = "";
      picture.src = cover;
      if (await picture.decode().then(() => true, () => false)) sleeve.append(picture);
    }
    if (mine !== cover) return;
    comesOver(byId("mini-cover"), sleeve, true);
    if (moves && !isCalm()) moveCover(sleeve, moves);
  }

  async function moveCover(sleeve, album) {
    const file = await core.invoke("moving_small", { id: album }).catch(() => null);
    if (!file || !sleeve.isConnected) return;
    const video = Object.assign(make("video", ""), { muted: true, defaultMuted: true, loop: true, playsInline: true, disablePictureInPicture: true, disableRemotePlayback: true, preload: "auto" });
    video.addEventListener("loadeddata", () => {
      if (!sleeve.isConnected) return;
      sleeve.append(video);
      video.animate([{ opacity: 0 }, { opacity: 1 }], { duration: OVER, easing: "ease-in-out" });
      moveOrHold();
    }, { once: true });
    video.src = `${told.media}/moving/${file}`;
    video.load();
  }

  // It goes with the music, and rests while nobody can see it.
  function moveOrHold() {
    for (const video of mini.querySelectorAll("video")) {
      if (told.going && !document.hidden) video.play().catch(() => {});
      else video.pause();
    }
  }

  // Five lights over a ground, in places and times of their own.
  const PLACES = [["18%", "10%", "23s"], ["82%", "24%", "29s"], ["34%", "94%", "26s"], ["96%", "88%", "34s"], ["58%", "44%", "31s"]];

  function drawLight() {
    const lit = make("div", "mini-lit"), { ground, shines } = told.light || { ground: "#121314", shines: [] };
    lit.style.setProperty("--ground-lit", ground);
    lit.append(...shines.map((shine, at) => {
      const one = make("i", ""), [x, y, long] = PLACES[at % PLACES.length];
      for (const [name, value] of Object.entries({ shine, x, y, long })) one.style.setProperty(`--${name}`, value);
      return one;
    }));
    comesOver(byId("mini-light"), lit, true);
  }

  function drawLine() {
    const { at = 0, length = 0 } = told;
    // Let go of, it waits for the music to be there, but not for long.
    if (held !== null && letGo && (Math.abs(at - held) < 2 || performance.now() - letGo > 1500)) [held, letGo] = [null, 0];
    const now = held ?? at, whole = Math.floor(length);
    seek.max = String(whole);
    seek.disabled = !told.jumps || !whole;
    if (held === null) seek.value = String(Math.floor(now));
    seek.setAttribute("aria-valuetext", `${clock(now)} of ${clock(length)}`);
    byId("mini-done").style.setProperty("--done", length > 0 ? Math.min(1, now / length).toFixed(4) : 0);
    byId("mini-at").textContent = clock(now);
    byId("mini-all").textContent = clock(length);
    mini.classList.toggle("is-long", length >= 3600);
  }

  function drawKeys() {
    const { going, song: now, can = {} } = told, tall = innerHeight >= 260;
    mini.classList.toggle("is-going", Boolean(going));
    for (const what of ["previous", "play", "next", "love"]) byId(`mini-${what}`).disabled = !can[what];
    sign("mini-play", going ? "pause" : "play", going ? "Pause" : "Play");
    sign("mini-previous", "previous", "Previous");
    sign("mini-next", "next", "Next");
    sign("mini-love", now && now.loved ? "loved" : "love", now && now.loved ? "Loved. Press to take it back" : "Love");
    sign("mini-turn", tall ? "shrink" : "whole", tall ? "Smaller" : "Larger, with the cover");
    sign("mini-back", "popBack", "Back to ATLAS");
    sign("mini-close", "out", "Close the mini player");
    drawPin();
    moveOrHold();
  }

  function drawPin() {
    byId("mini-pin").setAttribute("aria-pressed", String(pinned));
    sign("mini-pin", pinned ? "pinned" : "pin", pinned ? "Pinned: it stays when you hide ATLAS. Press to let it go" : "Pin: it stays when you hide ATLAS");
  }

  function pin(now) {
    pinned = now;
    drawPin();
  }

  function draw(state) {
    told = state;
    if (state.signs && !signs) ({ signs } = state);
    const [nowSong, nowCover] = [JSON.stringify(state.song && [state.song.id, state.song.title, state.song.artist]), state.cover || ""];
    if (nowSong !== song) {
      song = nowSong;
      [held, letGo] = [null, 0];
      drawSong();
    }
    if (nowCover !== cover || !byId("mini-cover").childElementCount) {
      cover = nowCover;
      drawCover();
    }
    // Null is not known yet: the light of the song before stays for that long.
    if (state.light !== null && JSON.stringify(state.light) !== light) {
      light = JSON.stringify(state.light);
      drawLight();
    }
    drawLine();
    drawKeys();
  }

  for (const what of ["previous", "play", "next", "love"]) byId(`mini-${what}`).addEventListener("click", () => press(what));
  const close = () => core.invoke("mini_toggle").catch(() => {});
  byId("mini-close").addEventListener("click", close);
  byId("mini-back").addEventListener("click", () => core.invoke("mini_back").catch(() => {}));
  byId("mini-pin").addEventListener("click", () => {
    const now = !pinned;
    pin(now);
    core.invoke("mini_pin", { pinned: now }).catch(() => pin(!now));
  });

  // The window changes at once, and everything on it stands elsewhere then: it goes before, and comes back after.
  let turns = 0;
  const cameBack = () => {
    clearTimeout(turns);
    drawKeys();
    mini.classList.remove("is-turning");
  };
  byId("mini-turn").addEventListener("click", () => {
    if (mini.classList.contains("is-turning")) return;
    mini.classList.add("is-turning");
    setTimeout(() => core.invoke("mini_turn").catch(cameBack), isCalm() ? 0 : AWAY);
    turns = setTimeout(cameBack, BACK);
  });
  addEventListener("resize", () => requestAnimationFrame(cameBack));

  seek.addEventListener("input", () => {
    [held, letGo] = [Number(seek.value), 0];
    drawLine();
  });
  seek.addEventListener("change", () => {
    [held, letGo] = [Number(seek.value), performance.now()];
    press("jump", { seconds: held });
  });

  // The keys of the large window that make sense here. Space is play and pause, whichever key was pressed last.
  addEventListener("keydown", (pressed) => {
    const command = pressed.metaKey || pressed.ctrlKey;
    if (command && pressed.shiftKey && !pressed.altKey && !pressed.repeat && pressed.key.toLowerCase() === "m") return close();
    const does = pressed.code === "Space" && !command ? "play" : command && pressed.key === "ArrowRight" ? "next" : command && pressed.key === "ArrowLeft" ? "previous" : "";
    if (!does || pressed.altKey || pressed.shiftKey) return;
    pressed.preventDefault();
    if (!pressed.repeat) press(does);
  });
  addEventListener("keyup", (pressed) => pressed.code === "Space" && pressed.preventDefault());
  addEventListener("contextmenu", (pressed) => pressed.preventDefault());
  document.addEventListener("visibilitychange", moveOrHold);

  core.invoke("mini_pinned").then((now) => pin(now === true)).catch(() => {});
  // From here on it hears how things stand. The signs for the keys come with the first answer.
  event.listen("mini-state", ({ payload }) => draw(payload)).then(() => press("hello"));
}
