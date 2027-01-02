// What is looked at, in order.
//
// It is cut into parts, which run side by side (show.js): each stands between `if (part("name")) {` and `}`, not indented,
// and opens pages of its own. A part can go on further down under the same name. What two parts use stands between them.
"use strict";
module.exports = async ({ part, open, whole, is, shot }) => {
  const WIDE = { width: 1280, height: 800 };
  const shown = (page, id) => page.locator(`#${id}`).isVisible();
  const now300 = (page) => page.waitForTimeout(300);
  let page;
  if (part("start")) {
  page = await open(WIDE, "#signed-out");
  is("signed out: the sign-in form is on show", await shown(page, "sign-in"));
  await shot(page, "sign-in");
  await page.close();

  page = await open(WIDE, "#offline");
  is("offline startup leaves sign-in and shows the connection notice", await shown(page, "no-line") && !(await shown(page, "sign-in")) && !(await shown(page, "starting")));
  is("the saved queue is ready without starting playback", (await page.locator("#title").innerText()) === "Undertow" && (await page.locator("#play").getAttribute("aria-label")) === "Play");
  is("online requests wait for a connection", await page.evaluate(() => !window.FAKE_ASKED.some(([name]) => name === "song_keys")));
  // The marks come with a picture of the page, and here the map's first one takes seconds.
  await page.locator("#queue-box .on-disk").first().waitFor({ timeout: 9000 }).catch(() => {});
  is("the saved position, cover and audio availability are shown offline",
    (await page.locator("#time-at").innerText()) === "0:25" && (await page.locator("#queue-box .on-disk").count()) === 2 &&
    /c-1\/400$/.test(await page.locator("#cover").getAttribute("src")));
  await page.click("#open-now");
  await page.locator("#words .is-now").waitFor({ timeout: 5000 });
  is("lyrics open at the saved line", (await page.locator("#words .is-now").innerText()) === "The harbour lights are low");
  await page.click("#open-now");
  await whole(page, "albums");
  await page.locator("#view .card").first().click();
  await page.locator("#view .track.on-disk").first().waitFor({ timeout: 5000 });
  is("saved albums open and playlist edits are hidden offline", (await page.locator("#view .track").count()) === 10 &&
    (await page.locator("#view .online-only:visible").count()) === 0);
  await page.locator("#view .needs-download .track-title").first().click();
  is("an unavailable track leaves the queue alone", await page.evaluate(() => !window.FAKE_ASKED.some(([name]) => name === "queue_play")));
  await shot(page, "offline-start");
  await page.click("#play");
  await now300(page);
  is("only a press on Play starts it, and it goes on from the saved position", await page.evaluate(() => {
    const presses = window.FAKE_ASKED.filter(([name]) => name === "player_press");
    return presses.length === 1 && presses[0][1].what === "play" && isGoing() && byId("time-at").textContent === "0:25";
  }));
  await page.evaluate(() => { location.hash = "#connected"; });
  await page.waitForFunction(() => document.getElementById("no-line").hidden, null, { timeout: 10000 });
  await page.waitForFunction(() => window.FAKE_ASKED.filter(([name]) => name === "album").length === 2, null, { timeout: 5000 });
  is("reconnection opens the library without restarting the queue", !(await shown(page, "no-line")) && (await page.locator("#search").getAttribute("placeholder")) === "Search" &&
    await page.evaluate(() => window.FAKE_ASKED.filter(([name]) => name === "queue").length === 1));
  await page.close();

  // As it is on Windows, where the keys of the window take room in the row too.
  page = await open(WIDE, "#offline", false, { before: () => { window.FAKE_PC = { large: false, whole: false, front: true }; } });
  await page.getByRole("button", { name: "Play · Daily mix" }).click();
  is("offline mix playback includes complete files beyond the visible queue", await page.evaluate(() => {
    const request = window.FAKE_ASKED.find(([name]) => name === "queue_play");
    return request && request[1].songs.map(song => song.id).join(",") === "s-3,s-24";
  }));
  // The search goes on with what is here.
  const room = () => page.evaluate(() => {
    const [line, field, top] = ["no-line", "search-form", "top"].map((id) => byId(id).getBoundingClientRect());
    return line.top >= field.bottom && line.bottom <= top.bottom && Math.abs(line.right - field.right) < 1 && line.left >= document.querySelector(".top nav").getBoundingClientRect().right;
  });
  is("the search says that it looks through what is here, and that there is no connection stands under it", (await page.locator("#search").getAttribute("placeholder")) === "Search what is here" &&
    /^no connection\s+for \d:\d\d$/i.test((await page.locator("#no-line").innerText()).trim()) && await room());
  const fits = () => page.evaluate(() => {
    const field = byId("search"), look = getComputedStyle(field), pen = document.createElement("canvas").getContext("2d");
    pen.font = `${getComputedStyle(field, "::placeholder").fontSize} ${look.fontFamily}`;
    return pen.measureText(field.placeholder).width <= field.getBoundingClientRect().width - ["paddingLeft", "paddingRight", "borderLeftWidth", "borderRightWidth"].reduce((sum, side) => sum + parseFloat(look[side]), 0);
  });
  const widths = [];
  for (const width of [1080, 1240, 1280, 1536, 1680, 1920]) {
    await page.setViewportSize({ width, height: 800 });
    if (!(await fits())) widths.push(width);
  }
  is(`its words have room in it (too wide at: ${widths.join()})`, !widths.length);
  await shot(page, "offline-search-words");
  await page.setViewportSize(WIDE);
  await page.fill("#search", "under");
  await page.locator("#view .track.on-disk").first().waitFor({ timeout: 5000 });
  is("a search without a connection finds songs, and the ones that are not here are paler", (await page.locator("#view .track").count()) === 8 && (await page.locator("#view .track.on-disk").count()) === 2 &&
    await page.evaluate(() => {
      const shade = (which) => getComputedStyle(document.querySelector(`#view .${which} .track-title`)).color;
      return shade("needs-download") !== shade("on-disk") && !document.querySelector("#view .ma-btn.online-only").checkVisibility();
    }));
  await shot(page, "offline-search");
  const played = () => page.evaluate(() => window.FAKE_ASKED.filter(([name]) => name === "queue_play").length);
  const before = await played();
  await page.locator("#view .needs-download .track-title").first().click();
  is("one that is not here says so", (await page.locator("#library-said").innerText()) === "This song needs a connection." && (await played()) === before);
  await page.locator("#view .on-disk .track-title").first().click();
  await now300(page);
  is("one that is here plays", (await played()) === before + 1);
  await page.setViewportSize({ width: 900, height: 600 });
  await now300(page);
  is("both have room in the smallest window", await room());
  await page.fill("#search", "");
  await page.evaluate(() => document.activeElement.blur());
  await shot(page, "offline-search-small");
  await page.evaluate(() => { location.hash = "#signed-out"; });
  await page.locator("#sign-in").waitFor({ timeout: 10000 });
  is("a refused sign-in on reconnection hides the player", !(await shown(page, "bar")) && !(await shown(page, "side")));
  await page.close();

  page = await open(WIDE);
  await page.click("#go-settings");
  await page.evaluate(() => (window.FAKE_REFUSED = true));
  await page.locator("#sign-in").waitFor({ timeout: 10000 }).catch(() => {});
  is("a password that was changed somewhere else brings the sign-in, which says so", await shown(page, "sign-in") && !(await shown(page, "settings")) && !(await shown(page, "bar")) &&
    /no longer accepts the saved password/.test(await page.locator("#sign-in-said").innerText()) && (await page.locator("#user").inputValue()) === "someone");
  await page.close();

  // The player. What its keys do is decided and tested in the engine (engine/tests/player.rs). Here it is asked for what is
  // pressed, and what it tells is shown.
  page = await open(WIDE);
  const pressed = (what) => page.evaluate((what) => window.FAKE_ASKED.filter(([name, given]) => name === "player_press" && given.what === what).map(([, { to }]) => to), what);
  await page.click("#play");
  await now300(page);
  is("Play is asked for, and shows Pause once it goes", (await pressed("play")).length === 1 && (await page.locator("#play").getAttribute("aria-label")) === "Pause");
  await page.click("#seek");
  const [half] = await pressed("jump");
  is("a click halfway along the scale jumps there", Math.abs(half - 108.5) <= 2 && (await pressed("jump")).length === 1);
  is("a jump shows at once, and news from before it does not take it back", await page.evaluate(async () => {
    const at = () => byId("time-at").textContent, asked = jumpTo(72), seen = [at()];
    window.FAKE_PLAYER({ at: 10 });
    seen.push(at());
    await asked;
    seen.push(at());
    await jumpOnBar(timeOnBar().at + 5);
    return seen.join() === "1:12,1:12,1:12" && at() === "1:17";
  }));
  is("news that comes late is left out, and a queue that comes late is not", await page.evaluate(async () => {
    const ask = (name, given) => window.__TAURI__.core.invoke(name, given);
    const old = await ask("player_press", { what: "stand" }), line = await ask("queue_jump", { at: 3 }), { player } = await ask("player_press", { what: "jump", to: 7 });
    took({ player });
    took(line);
    took(old);
    return current().id === "s-3" && isGoing() && byId("time-at").textContent === "0:07" && byId("title").textContent === "Carousel";
  }));
  is("a song that waits for another one to follow has its name and its time, and no cover is fetched for it", await page.evaluate(() => {
    const src = () => cover.getAttribute("src").split("/").at(-2), before = src();
    window.FAKE_PLAYER({ goes: true, opening: true, settles: true, moves: false, can_jump: true }, { at: 2 });
    const while_ = [src(), byId("title").textContent, byId("time-all").textContent, seek.disabled].join();
    window.FAKE_PLAYER({ settles: false, opening: false, moves: true });
    return before === "c-3" && while_ === "c-3,Half Light,4:14,false" && src() === "c-2";
  }));
  is("a line of the player's stands on the bar, once, and one for a moment goes by itself", await page.evaluate(async () => {
    const line = () => byId("bar-said").textContent, seen = [];
    window.FAKE_PLAYER({ says: { number: 1, words: "For a moment", wrong: false, stays: 300 } });
    seen.push(line());
    // It fades, and that takes as long as the frames do on a busy NAS.
    const from = performance.now();
    while (line() && performance.now() - from < 8000) await new Promise((done) => setTimeout(done, 50));
    window.FAKE_PLAYER({ at: 9 });
    seen.push(line());
    window.FAKE_PLAYER({ says: { number: 2, words: "For good", wrong: true, stays: null } });
    seen.push(line(), byId("bar-said").classList.contains("is-wrong"));
    window.FAKE_PLAYER({ says: { number: 3, words: "", wrong: false, stays: null } });
    seen.push(line());
    return seen.join("|") === "For a moment||For good|true|";
  }));
  is("what a page wrote there itself goes with the next song", await page.evaluate(async () => {
    said("bar-said", "This song's video isn't on the NAS any more.", true);
    window.FAKE_PLAYER({ at: 10 });
    const before = byId("bar-said").textContent;
    await window.__TAURI__.core.invoke("queue_jump", { at: 1 }).then(took);
    const after = byId("bar-said").textContent;
    await window.__TAURI__.core.invoke("queue_jump", { at: 2 }).then(took);
    return before.startsWith("This song's video") && after === "";
  }));
  is("in the record a song's own line comes before what the page notes of it", await page.waitForFunction(() => {
    const at = (what) => noted.findLastIndex((line) => line.includes(what));
    return at("---- song") > 0 && at("---- song") < at("cover: ");
  }, null, { timeout: 5000 }).then(() => true, () => false));

  // The page's own player, for the songs the engine does not play. Its sound is stood in for: nothing is fetched here.
  await page.evaluate(() => {
    const how = (name, value) => Object.defineProperty(player, name, { value, writable: true, configurable: true });
    for (const [name, value] of Object.entries({ src: "", currentTime: 0, readyState: 0, paused: true, ended: false, duration: NaN, error: null })) how(name, value);
    window.LOADS = 0;
    player.load = () => { window.LOADS += 1; };
    player.play = () => { player.paused = false; return Promise.resolve(); };
    player.pause = () => { player.paused = true; };
    window.HAPPENS = (name, how = {}) => { Object.assign(player, how); player.dispatchEvent(new Event(name)); };
    window.FAKE_SAID = [];
    window.FAKE_OTHER(70);
  });
  is("it is given the song, and starts", await page.evaluate(() => player.src.endsWith("/song/s-2") && !player.paused && window.LOADS === 1 && byId("time-at").textContent === "1:10"));
  is("a jump made before it knows the song goes with the start", await page.evaluate(async () => {
    await jumpTo(97);
    const before = player.currentTime;
    window.HAPPENS("loadedmetadata", { readyState: 1, duration: 254.4 });
    const { at, stands, length } = window.FAKE_SAID.at(-1);
    return before === 0 && player.currentTime === 97 && at === 97 && stands === "waits" && length === 254.4;
  }));
  is("one after that is a jump in it", await page.evaluate(async () => {
    await jumpTo(20);
    window.HAPPENS("seeked");
    return player.currentTime === 20 && window.LOADS === 1 && window.FAKE_SAID.at(-1).stands === "jumped" && window.FAKE_SAID.at(-1).at === 20;
  }));
  is("it says when sound comes out, and when it waits for more", await page.evaluate(() => {
    window.HAPPENS("playing", { readyState: 4 });
    const plays = window.FAKE_SAID.at(-1).stands;
    window.HAPPENS("waiting", { readyState: 2 });
    return `${plays} ${window.FAKE_SAID.at(-1).stands}` === "plays waits";
  }));
  is("Pause pauses it, and that is not told back as somebody else's", await page.evaluate(async () => {
    await pressPlay();
    const held = player.paused, told = window.FAKE_SAID.length;
    window.HAPPENS("pause");
    await pressPlay();
    return held && !player.paused && window.FAKE_SAID.length === told;
  }));
  is("a pause of somebody else's is told", await page.evaluate(() => {
    window.HAPPENS("pause", { paused: true });
    return window.FAKE_SAID.at(-1).stands === "paused";
  }));
  is("the same song once more is not fetched again", await page.evaluate(() => {
    window.FAKE_OTHER(0);
    return window.LOADS === 1 && player.currentTime === 0 && !player.paused;
  }));
  is("its end is told, and nothing of a pause with it", await page.evaluate(() => {
    const told = window.FAKE_SAID.length;
    window.HAPPENS("pause", { paused: true, ended: true });
    window.HAPPENS("ended");
    return window.FAKE_SAID.slice(told).map((one) => one.stands).join() === "ended";
  }));
  is("a song it can't play is told with why", await page.evaluate(() => {
    window.HAPPENS("error", { error: { code: 4, message: "" } });
    const { stands, why } = window.FAKE_SAID.at(-1);
    return stands === "failed" && why === "this kind of file or address is not supported";
  }));
  is("and it lets go of the song when the engine has the next one", await page.evaluate(() => {
    window.FAKE_PLAYER({ by: "engine", other: null });
    const told = window.FAKE_SAID.length;
    window.HAPPENS("error");
    return web.number === 0 && player.paused && window.FAKE_SAID.length === told;
  }));
  await page.close();
  }

  // The map opens from what this computer has of it, and Navidrome is asked behind it. (Joey, Dec 25: "It took 35
  // seconds to load": it stood empty until Navidrome had told of every song.)
  if (part("map-saved")) {
  const map = () => page.locator("atlas-orbits");
  const told = () => page.waitForFunction(() => window.FAKE_TELL, null, { timeout: 20000 });
  const tell = (why) => page.evaluate((why) => window.FAKE_TELL(why), why);
  const record = (words) => page.waitForFunction((words) => byId("log").textContent.includes(words), words, { timeout: 20000 }).then(() => true, () => false);
  page = await open(WIDE, "#map-saved");
  await map().waitFor({ timeout: 20000 }).catch(() => {});
  await told();
  is("the map is on show before Navidrome has answered", await map().evaluate((m) => m.frame.model.songs.length === 4348, null, { timeout: 5000 }).catch(() => false));
  is("and nothing says that something is still on its way", (await page.locator("#library-said").innerText()) === "");
  const plays = await map().evaluate((m) => { window.FAKE_MAP = m; m.frame.zoomBy(.5); m.paint(); return m.frame.model.songs[m.state.tag].plays; });
  await tell();
  is("songs were played since: the map that is on show takes their plays over and is not drawn anew", await page.waitForFunction((plays) => {
    const m = document.querySelector("atlas-orbits");
    return m === window.FAKE_MAP && m.frame.model.songs[m.state.tag].plays === plays + 1000 && m.callout.textContent.includes((plays + 1000) + " plays");
  }, plays, { timeout: 20000 }).then(() => true, () => false));
  is("the record says which part of it took how long", await record("map: the songs came in 1830 ms, in 3 parts, and what Atlas knows of them in 40 ms"));
  await page.close();

  page = await open(WIDE, "#map-saved-new");
  await map().waitFor({ timeout: 20000 });
  await told();
  await map().evaluate((m) => { window.FAKE_MAP = m; m.frame.zoomBy(.5); m.paint(); m.frame.dragging = true; m.canvas.focus(); });
  await tell();
  await record("in 3 parts");
  await now300(page);
  is("songs came since: the new map waits while a hand is on the old one", await map().evaluate((m) => m === window.FAKE_MAP));
  await map().evaluate((m) => { m.frame.dragging = false; });
  is("then it takes the old one's place, with the camera where it was and the keyboard on it", await page.waitForFunction(() => {
    const m = document.querySelector("atlas-orbits");
    return m !== window.FAKE_MAP && m.frame.model.songs.length === 4348 && Math.abs(m.state.zoom - window.FAKE_MAP.state.zoom) < 1e-9 && m.state.zoom > 1.5 && document.activeElement === m.canvas;
  }, null, { timeout: 8000 }).then(() => true, () => false));
  await page.close();

  page = await open(WIDE, "#map-saved");
  await map().waitFor({ timeout: 20000 });
  await told();
  await tell("Navidrome did not answer.");
  is("a failure behind a saved map is in the record, and the map stays with nothing said", (await record("asked again for orbits, and it failed: Navidrome did not answer.")) &&
    (await map().count()) === 1 && (await page.locator("#library-said").innerText()) === "");
  await page.close();

  // The map is left for another place while Navidrome is still asked, and Back brings it back.
  page = await open(WIDE, "#map-saved-new");
  await map().waitFor({ timeout: 20000 });
  await told();
  const first = await page.evaluateHandle(() => window.FAKE_TELL);
  await page.evaluate(async () => { window.FAKE_CAMERA = here.camera; await go({ kind: "album", id: "al-1" }); });
  await tell();
  await record("in 3 parts");
  is("an answer that comes while another page is on show leaves the map's camera alone", await page.evaluate(() => trail.at(-1).place.camera === window.FAKE_CAMERA));
  await page.evaluate(() => back());
  await page.waitForFunction((first) => window.FAKE_TELL !== first, first, { timeout: 20000 }).catch(() => {});
  await tell();
  is("back on the map, it is asked for again, and the songs that came since are there", await page.waitForFunction(() =>
    document.querySelector("atlas-orbits")?.frame.model.songs.length === 4348, null, { timeout: 20000 }).then(() => true, () => false));
  await page.close();
  }

  if (part("map")) {
  page = await open({ width: 1440, height: 900 });
  const sky = page.locator("atlas-orbits");
  // The map's own canvas. Under it lie the layers on which its ground is drawn.
  const canvas = sky.locator("canvas:not(.under)");
  await canvas.waitFor({ timeout: 5000 });
  // The cover's colours come over the ground when the map is new. After that nothing moves, and nothing is drawn.
  await page.waitForFunction(() => { const m = document.querySelector("atlas-orbits"); return !m.frame.active && !m.next; }, null, { timeout: 20000 }).catch(() => {});
  is("online opens Orbits with exactly one pickable point per recording", await sky.evaluate(m =>
    m.frame.px.length === 4348 && new Set(m.frame.model.songs.map(t => t.key)).size === 4348 &&
    m.querySelector(".orbit-count strong").textContent === "4,348" && !m.next) &&
    await page.locator("#go-orbits.is-on").isVisible());
  await shot(page, "orbits");
  await page.keyboard.press("Control+k");
  is("the search shortcut focuses the existing search", await page.evaluate(() => document.activeElement === byId("search")));
  await page.keyboard.press("Escape");
  const spot = await sky.evaluate(m => {
    const f = m.frame;
    const i = f.px.findIndex((x, i) => i !== m.state.tag && f.pa[i] > .5 &&
      x > 570 && x < 880 && f.py[i] > 355 && f.py[i] < 590 &&
      !f.px.some((other, j) => j !== i && Math.hypot(other - x, f.py[j] - f.py[i]) < 3));
    return { x: f.px[i], y: f.py[i], id: f.model.songs[i].key };
  });
  await page.mouse.click(spot.x, spot.y, { button: "right" });
  await page.waitForTimeout(450);
  is("a right-click on a dot selects it and leaves playback and queue alone", await sky.evaluate((m, id) =>
    m.frame.model.songs[m.state.tag].key === id && !window.FAKE_ASKED.some(([n]) => n === "queue_play" || n === "queue_add"), spot.id));
  await sky.getByRole("button", { name: /^Play next ·/ }).click();
  await sky.getByRole("button", { name: /^Add to queue ·/ }).click();
  is("the map's keys are signs with their names for the pointer and a screen reader", await sky.evaluate(m => {
    const keys = [...m.querySelectorAll(".orbit-tools button, .orbit-actions button:not(.ma-pill, .is-page)")];
    return keys.length === 9 && keys.every(key => key.textContent === "" && key.querySelector("svg") && key.title && key.getAttribute("aria-label"));
  }));
  is("both map queue actions use the selected ID and do not play", await page.evaluate(id => {
    const adds = window.FAKE_ASKED.filter(([n]) => n === "queue_add");
    return adds.length === 2 && adds[0][1].next && !adds[1][1].next &&
      adds.every(([, data]) => data.songs.length === 1 && data.songs[0].id === id) &&
      !window.FAKE_ASKED.some(([n]) => n === "queue_play");
  }, spot.id));
  await canvas.press("Enter");
  is("Enter plays the selected recording exactly once", await page.evaluate(id => {
    const asks = window.FAKE_ASKED.filter(([n]) => n === "queue_play");
    return asks.length === 1 && asks[0][1].songs[0].id === id;
  }, spot.id));
  // The pretend engine never says a song is going, so what Space reaches is watched in place of the sound.
  await page.evaluate(() => {
    window.FAKE_PRESSES = 0;
    const press = window.pressPlay;
    window.pressPlay = () => { window.FAKE_PRESSES += 1; window.pressPlay = press; };
  });
  // A click beside every dot: it gives the map the keyboard and leaves the selection.
  const empty = await sky.evaluate(m => {
    for (let y = 300; y < 640; y += 5) for (let x = 20; x < 700; x += 5) {
      if (!m.frame.px.some((px, i) => Math.hypot(px - x, m.frame.py[i] - y) < 14) && document.elementFromPoint(x, y) === m.canvas) return { x, y };
    }
  });
  await page.mouse.click(empty.x, empty.y);
  await page.keyboard.press("Space");
  is("Space on the map is the player's Play and Pause, and starts nothing over", await page.evaluate(() =>
    document.activeElement.tagName === "CANVAS" && window.FAKE_PRESSES === 1 &&
    window.FAKE_ASKED.filter(([n]) => n === "queue_play").length === 1));
  const outline = () => canvas.evaluate(c => getComputedStyle(c).outlineStyle);
  is("a key pressed after a click draws no frame round the window", (await outline()) === "none");
  await canvas.evaluate(c => c.blur());
  await canvas.evaluate(c => { c.focus(); c.dispatchEvent(new KeyboardEvent("keyup", { key: "Tab" })); });
  is("Tab to the map still shows where the keyboard is", (await outline()) === "solid");
  await sky.getByRole("button", { name: "Genres", exact: true }).click();
  await page.waitForFunction(() => document.querySelector("atlas-orbits").frame.morph === 0, null, { timeout: 8000 });
  is("Genres keeps the selection when the shape changes", await sky.evaluate((m, id) => m.frame.model.songs[m.state.tag].key === id, spot.id));
  // (the frame is a little too low for the sound map in this window too: by a fiftieth)
  is("the sound map is made smaller about a point 360 from the map's right edge and 170 from its top", await sky.evaluate(m => {
    const f = m.frame, s = f.look.shrunk, [cx, cy] = f.centre.sky;
    return Boolean(s) && s[2] < 1 && Math.abs(s[0] - (cx + f.zoom * (f.W / 2 - 360))) < .01 && Math.abs(s[1] - (cy + f.zoom * (170 - f.H / 2))) < .01;
  }));
  await shot(page, "genres");
  await canvas.press("ArrowLeft");
  await canvas.press("Shift+ArrowRight");
  await canvas.press("=");
  is("map keys turn, pan and zoom without touching the transport", await sky.evaluate(m =>
    m.state.rotation < 0 && m.state.panX > 0 && m.state.zoom > 1 && !window.FAKE_ASKED.some(([n]) => n === "queue_previous")));
  await canvas.press("Home");
  await sky.locator("select").selectOption("1");
  await now300(page);
  is("genre filter counts only matching tracks and keeps a visible selection", await sky.evaluate(m => {
    const group = m.frame.model.groups[1];
    return m.state.zoom === 1 && m.state.rotation === 0 && m.state.panX === 0 && group.indices.includes(m.state.tag) &&
      m.querySelector(".orbit-count strong").textContent === group.indices.length.toLocaleString("en-US") &&
      m.frame.pa.every((a, i) => !a || m.frame.model.songs[i].genre === 1);
  }));
  // The map alone, and back.
  const rest = ["#top", "#bar", ".orbit-guide", ".orbit-count", ".orbit-facts", ".orbit-actions", ".orbit-tools"];
  const inSight = () => page.evaluate(all => all.filter(one => document.querySelector(one).getClientRects().length).length, rest);
  const camera = () => sky.evaluate(m => JSON.stringify([m.state.zoom, m.state.rotation, m.state.tilt, m.state.panX, m.state.panY, m.state.tag, m.state.genre, m.state.mode]));
  const stood = await camera();
  await sky.getByRole("button", { name: "Only the map" }).click();
  is("the eye hides everything but the map, which keeps the keyboard", (await inSight()) === 0 && (await page.locator(".orbit-song").isVisible()) &&
    await page.evaluate(() => document.activeElement.tagName === "CANVAS"));
  is("hiding the rest leaves the camera, the filter and the selection", (await camera()) === stood);
  await page.keyboard.press("Escape");
  is("Esc brings everything back as it was", (await inSight()) === rest.length && (await camera()) === stood);
  await page.keyboard.press("h");
  await page.keyboard.press("y");
  is("H hides it too, and Y goes to the years meanwhile", (await inSight()) === 0 && await sky.evaluate(m => m.state.ordered && m.state.mode === "rings"));
  await page.keyboard.press("r");
  await page.keyboard.press("g");
  await page.waitForFunction(() => document.querySelector("atlas-orbits").frame.morph === 0, null, { timeout: 8000 });
  await shot(page, "map-only");
  await page.evaluate(() => {
    const press = window.pressPlay;
    window.pressPlay = () => { window.FAKE_PRESSES += 1; window.pressPlay = press; };
  });
  await page.keyboard.press("Space");
  is("Space still pauses with everything hidden", await page.evaluate(() => window.FAKE_PRESSES === 2));
  await page.keyboard.press("Control+k");
  is("the search shortcut brings the search back and goes to it", (await inSight()) === rest.length && await page.evaluate(() => document.activeElement === byId("search")));
  // What is typed is searched for after a moment, and a busy NAS can need longer than that to take the letter out again.
  await page.evaluate(() => { window.FAKE_SEARCH = search; search = () => {}; });
  await page.keyboard.type("h");
  is("an H typed into the search is a letter", (await inSight()) === rest.length && (await page.inputValue("#search")) === "h");
  await page.fill("#search", "");
  await page.keyboard.press("Escape");
  await page.evaluate(() => { clearTimeout(typing); search = window.FAKE_SEARCH; });
  const clear = await sky.evaluate(m => {
    for (let y = 300; y < 640; y += 5) for (let x = 20; x < 1200; x += 5) {
      if (!m.frame.px.some((px, i) => m.frame.pa[i] && Math.hypot(px - x, m.frame.py[i] - y) < 14) && document.elementFromPoint(x, y) === m.canvas) return { x, y };
    }
  });
  await page.mouse.dblclick(clear.x, clear.y);
  is("a double click beside the dots hides it as well", (await inSight()) === 0);
  await page.mouse.dblclick(clear.x, clear.y);
  is("and another brings it back", (await inSight()) === rest.length);
  await page.keyboard.press("h");
  // (at the start the map was asked for twice: what this computer has of it, and the real one)
  await page.evaluate(() => { window.FAKE_MAP_ASKS = window.FAKE_ASKED.filter(([n]) => n === "orbit_library").length; });
  await page.evaluate(() => go({ kind: "songs", order: "title" }));
  await page.locator("#view .track").first().waitFor({ timeout: 5000 });
  is("leaving the map brings the header and the player back", await shown(page, "top") && await shown(page, "bar"));
  await page.click("#back");
  is("Back restores the same filtered map without another request", await sky.evaluate(m =>
    m.state.genre === 1 && m.state.mode === "genres" && window.FAKE_ASKED.filter(([n]) => n === "orbit_library").length === window.FAKE_MAP_ASKS));
  await whole(page, "albums");
  await page.locator("#view .card").first().waitFor({ timeout: 5000 });
  await page.click("#go-orbits");
  is("revisiting Orbits reuses the previous view and camera", await sky.evaluate(m =>
    m.state.genre === 1 && m.state.mode === "genres" && window.FAKE_ASKED.filter(([n]) => n === "orbit_library").length === window.FAKE_MAP_ASKS));
  await sky.locator("select").selectOption("-1");
  await page.keyboard.press("Escape");
  await sky.getByRole("button", { name: "Rings", exact: true }).click();
  await page.waitForFunction(() => document.querySelector("atlas-orbits").frame.morph === 1, null, { timeout: 8000 });
  // One click on a song plays it, two in quick succession open its album.
  {
    // A dot can only be aimed at once the map stands still, which takes a busy machine longer. The map's own
    // word for it comes first: on a machine that needs longer for one picture than the look below waits, a map
    // that still turns is where it was, and would be taken for one that stands.
    const dot = () => sky.evaluate(async m => {
      for (let tries = 0; (m.frame.active || m.next) && tries < 100; tries += 1) await new Promise((then) => setTimeout(then, 100));
      const where = () => m.frame.px.map((x, i) => `${x.toFixed(1)} ${m.frame.py[i].toFixed(1)}`).join() + m.callout.getBoundingClientRect().left;
      for (let was = "", now = where(), tries = 0; was !== now && tries < 40; tries += 1) {
        was = now;
        await new Promise((then) => setTimeout(then, 150));
        now = where();
      }
      const f = m.frame, name = m.callout.getBoundingClientRect();
      const i = f.px.findIndex((x, i) => i !== m.state.tag && f.pa[i] > .5 && f.model.songs[i].song.album_id && x > 500 && x < 900 && f.py[i] > 330 && f.py[i] < 590 &&
        !(x > name.left - 9 && x < name.right + 9 && f.py[i] > name.top - 9 && f.py[i] < name.bottom + 9) &&
        !f.px.some((other, j) => j !== i && Math.hypot(other - x, f.py[j] - f.py[i]) < 3));
      return { x: f.px[i], y: f.py[i], id: f.model.songs[i].key, album: f.model.songs[i].song.album_id };
    });
    const plays = () => page.evaluate(() => window.FAKE_ASKED.filter(([n]) => n === "queue_play").map(([, data]) => data.songs.map((song) => song.id).join()));
    let had = (await plays()).length;
    let on = await dot();
    // What the click has done at once is read in the page at the click itself: asked from here, a slow
    // machine's answer comes when the 0.3 s are over and the song has begun.
    await page.evaluate(() => document.addEventListener("pointerup", () => {
      const m = document.querySelector("atlas-orbits");
      const asked = () => window.FAKE_ASKED.filter(([n]) => n === "queue_play").length;
      window.FAKE_AT_ONCE = [m.frame.model.songs[m.state.tag].key, asked()];
      // and once more a moment later, by the page's own clock: the song has still not begun.
      setTimeout(() => window.FAKE_AT_ONCE.push(asked()), 120);
    }, { once: true }));
    await page.mouse.click(on.x, on.y);
    is("a click on a dot selects its song at once", await page.waitForFunction(() => window.FAKE_AT_ONCE?.length === 3, null, { timeout: 3000 }).then(() => true, () => false) &&
      await page.evaluate(([id, had]) => window.FAKE_AT_ONCE[0] === id && window.FAKE_AT_ONCE[1] === had && window.FAKE_AT_ONCE[2] === had, [on.id, had]));
    await page.waitForTimeout(700);
    is("and plays that song a moment later, once", JSON.stringify((await plays()).slice(had)) === JSON.stringify([on.id]) && await page.evaluate(() => here.kind === "orbits"));
    on = await dot();
    had = (await plays()).length;
    await page.mouse.dblclick(on.x, on.y);
    is("two quick clicks go to its album", await page.evaluate((id) => here.kind === "album" && here.id === id, on.album));
    await page.waitForTimeout(500);
    is("and leave alone what is playing", (await plays()).length === had);
    await page.click("#back");
    await canvas.waitFor({ timeout: 5000 });
    is("Back is the map, with that song selected", await sky.evaluate((m, id) => m.frame.model.songs[m.state.tag].key === id, on.id));
    await sky.locator(".orbit-song").click();
    await page.waitForTimeout(500);
    is("a click on the song's name plays it too", JSON.stringify((await plays()).slice(had)) === JSON.stringify([on.id]));
    await sky.locator(".orbit-song").dblclick();
    await page.waitForTimeout(500);
    is("and two go to the album", (await plays()).length === had + 1 && await page.evaluate((id) => here.kind === "album" && here.id === id, on.album));
    await page.click("#back");
    await canvas.waitFor({ timeout: 5000 });
  }
  // The decades are named on the scale along the top of the map's frame: what is written there in one picture,
  // from left to right, each with where it begins and ends.
  const names = (zoom) => sky.evaluate((m, zoom) => {
    Object.assign(m.state, { zoom, panX: 0, panY: 0 });
    m.frame.arrive();
    const pen = m.canvas.getContext("2d"), said = [];
    pen.fillText = (words, x, y) => { said.push([words, x, y, pen.measureText(words).width / 2]); CanvasRenderingContext2D.prototype.fillText.call(pen, words, x, y); };
    m.paint();
    delete pen.fillText;
    return said.filter(([words, , y]) => /^(\d{4}|Undated)$/.test(words) && y < m.frame.look.box[1]).map(([, x, , half]) => [x - half, x + half]).sort((p, q) => p[0] - q[0]);
  }, zoom);
  const far = await names(.5);
  await names(1.4);
  is("zoomed out, each decade that is named has room to itself", far.length >= 2 && far.length <= 16 &&
    far.every(([from], at) => at === 0 || from - far[at - 1][1] >= 2));
  await shot(page, "orbits-near");
  // The middle colour of a square of the map, which no single dot or line can change, and its brightest point.
  const ground = (x, y, wide, tall) => sky.evaluate((m, [x, y, wide, tall]) => {
    const k = m.canvas.width / m.clientWidth, dots = m.canvas.getContext("2d").getImageData(x * k, y * k, wide * k, tall * k).data;
    const lights = Array.from({ length: dots.length / 4 }, (unused, i) => dots[i * 4] + dots[i * 4 + 1] + dots[i * 4 + 2]).sort((p, q) => p - q);
    return { middle: lights[lights.length >> 1], top: lights.at(-1) };
  }, [x, y, wide, tall]);
  const [across, down, bar] = await sky.evaluate((m) => [m.clientWidth, m.clientHeight, byId("bar").offsetHeight]);
  const under = () => ground(0, down - bar + 2, across, bar - 4);
  // The cover's colours lie on a layer under the map's own canvas, drawn with WebGL, or without where there
  // is none: the middle colour of a square of that. WebGL can only be read right after it has drawn, and a
  // layer in which nothing has changed is drawn again only after a rest.
  const tint = (x, y, wide, tall) => page.locator("atlas-orbits").evaluate(async (m, box) => {
    for (let rested = 0, tries = 0; rested < 300 && tries < 300; tries += 1, rested = m.frame.active || m.next ? 0 : rested + 50) await new Promise((done) => setTimeout(done, 50));
    m.paint();
    const layer = m.querySelector("canvas.under"), gl = layer.getContext("webgl2"), [x, y, wide, tall] = box.map((length) => Math.round(length * m.canvas.width / innerWidth));
    const dots = gl ? new Uint8Array(wide * tall * 4) : layer.getContext("2d").getImageData(x, y, wide, tall).data;
    if (gl) gl.readPixels(x, layer.height - y - tall, wide, tall, gl.RGBA, gl.UNSIGNED_BYTE, dots);
    return Array.from({ length: dots.length / 4 }, (unused, i) => dots[i * 4] + dots[i * 4 + 1] + dots[i * 4 + 2]).sort((p, q) => p - q)[dots.length >> 3];
  }, [x, y, wide, tall]);
  is("no dots or rings are drawn under the player bar", (await under()).top < 90 && (await ground(0, down - 2 * bar, across, bar)).top > 150);
  await names(.6);
  const [among, beside] = [await tint(across * .58 + 120, down * .5 + 60, 50, 50), await tint(4, 100, 50, 50)];
  is("the cover's colours lie where the songs are, and there are none where there are no songs", among > beside + 12 && beside < 36);
  await names(.6);
  await shot(page, "orbits-far");
  // The camera's spring. Every picture that is drawn is measured: how large the map is, and where one dot is.
  await names(1);
  const pointed = await sky.evaluate(m => {
    const f = m.frame, i = f.px.findIndex((x, i) => f.pa[i] > .3 && x > 300 && x < 1000 && f.py[i] > 250 && f.py[i] < 550 &&
      document.elementFromPoint(x, f.py[i]) === m.canvas);
    return { i, x: f.px[i], y: f.py[i] };
  });
  const motion = (does) => sky.evaluate(async (m, [does, dot]) => {
    const f = m.frame, start = { size: f.cam.RS, x: f.cam.x };
    // The web view keeps only the whole dots of where a made-up event is. That is where the pointer is then, and
    // the song's dot lies a part of a dot beside it: by so much more as the map has grown. `off` is how far it
    // is from there.
    const hand = { x: Math.trunc(dot.x), y: Math.trunc(dot.y) };
    const wheel = (deltaY) => m.canvas.dispatchEvent(new WheelEvent("wheel", { deltaY, clientX: hand.x, clientY: hand.y, cancelable: true }));
    const seen = [];
    const next = () => {
      const size = f.cam.RS / start.size;
      seen.push({ size, x: f.cam.x - start.x, off: Math.hypot(f.px[dot.i] - hand.x - (dot.x - hand.x) * size, f.py[dot.i] - hand.y - (dot.y - hand.y) * size) });
      return new Promise(requestAnimationFrame);
    };
    if (does === "notch") wheel(-150);
    if (does === "key") m.canvas.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowRight", shiftKey: true }));
    if (does === "end") for (let n = 0; n < 40; n++) { wheel(-40); await next(); }
    // As a Mac's trackpad sends it: the fingers for a moment, then slower and slower by itself.
    if (does === "flick") {
      for (const by of [4, 8, 12, 14, 14]) { wheel(-by); await next(); }
      for (let by = 14; by >= 1; by *= .95) { wheel(-Math.round(by)); await next(); }
    }
    for (let n = 0; n < 240 && (f.active || n < 2); n++) await next();
    return { first: seen[0], most: Math.max(...seen.map(one => one.size)), far: Math.max(...seen.map(one => one.x)), off: Math.max(...seen.map(one => one.off)),
      last: { size: f.cam.RS / start.size, x: f.cam.x - start.x }, goal: m.state.zoom, rests: !f.active, frames: seen.length };
  }, [does, pointed]);
  const over = (one) => (Math.log(one.most) / Math.log(one.last.size) - 1) * 100;
  const notch = await motion("notch");
  is("a zoom starts softly and eases to a stop, with hardly a swing", notch.first.size < 1.1 && over(notch) < 2 && notch.frames > 15 &&
    notch.rests && Math.abs(notch.last.size - notch.goal) < .001 && Math.abs(notch.goal - Math.exp(.24)) < .001);
  is("the dot under the pointer stays there all the while", notch.off < .5);
  await names(1);
  const flick = await motion("flick");
  is("so does a trackpad's flick, that slows down by itself", flick.rests && flick.off < .5 && flick.most / flick.last.size < 1.01 && flick.last.size > 1.2);
  await names(11);
  const end = await motion("end");
  is("at the closest the map gives way and springs back", end.goal === 12 && end.rests && end.most * 11 > 12.15 && end.most * 11 < 13 && Math.abs(end.last.size * 11 - 12) < .01);
  await names(1);
  const step = await motion("key");
  is("a pan eases in and out too", step.first.x < 25 && step.far < 41 && step.frames > 15 && Math.abs(step.last.x - 40) < .01);
  // Dragged by hand, to the left and let go while it moves.
  const middle = () => sky.evaluate(m => m.frame.cam.x);
  const from = await middle();
  await page.keyboard.down("Shift");
  await page.mouse.move(700, 400);
  await page.mouse.down();
  await page.mouse.move(690, 400);
  for (let x = 680; x >= 540; x -= 10) { await page.mouse.move(x, 400); await page.waitForTimeout(16); }
  is("while it is held, the map stays under the pointer", Math.abs((await middle()) - from + 160) < .01);
  // The hand lets go while it still moves: its last moves and the letting go are sent in one go. Sent one
  // after another they come apart on a machine that draws slowly, as the NAS does, and that is no throw.
  // Chromium gets the letting go before the moves that way, so there they are sent to the browser itself, in their order.
  const wire = page.context().browser().browserType().name() === "chromium" ? await page.context().newCDPSession(page) : null;
  const tells = (type, x, shift) => wire.send("Input.dispatchMouseEvent", { type, x, y: 400, button: "left", buttons: type === "mouseMoved" ? 1 : 0, clickCount: 1, modifiers: shift ? 8 : 0 });
  const letGo = async (shift, ...last) => {
    if (wire) await Promise.all([...last.map((x) => tells("mouseMoved", x, shift)), tells("mouseReleased", last.at(-1), shift)]);
    await Promise.all([...(wire ? [] : last).map((x) => page.mouse.move(x, 400)), page.mouse.up()]);
  };
  // The page writes down what the map does from the moment the hand lets go. Asked for after that, a slow machine misses its
  // beginning, and a glide can be over before the first question.
  await sky.evaluate(m => {
    window.WENT = new Promise(done => window.addEventListener("pointerup", done, { once: true })).then(async () => {
      const seen = [];
      while (m.frame.active && seen.length < 240) { seen.push(m.frame.cam.x); await new Promise(requestAnimationFrame); }
      return { least: Math.min(...seen), last: m.frame.cam.x, frames: seen.length };
    });
  });
  await letGo(true, 520, 500);
  await page.keyboard.up("Shift");
  const thrown = await page.evaluate(() => window.WENT);
  is("let go, it goes on a little and eases to a stop", from - 200 - thrown.last > 15 && thrown.last - thrown.least < 2 && thrown.frames > 15);
  const turned = () => sky.evaluate(m => m.state.rotation);
  await page.mouse.move(700, 400);
  await page.mouse.down();
  for (let x = 700; x <= 780; x += 10) { await page.mouse.move(x, 400); await page.waitForTimeout(16); }
  // Five pictures later the map's own clock is stopped, until the hand is there: a glide takes about a second, and on a slow
  // machine the hand can take longer to come.
  await sky.evaluate(m => {
    window.WENT = new Promise(done => window.addEventListener("pointerup", done, { once: true })).then(() => new Promise(done => {
      const f = m.frame, own = m.tick, began = f.eye.rotation;
      let pictures = 0;
      window.GO_ON = () => { m.tick = own; if (m.next) own(); };
      m.tick = () => {
        if (f.gliding && pictures < 5) { pictures += 1; own(); return; }
        done({ pictures, gone: f.eye.rotation - began, left: m.state.rotation - f.eye.rotation });
      };
    }));
  });
  await letGo(false, 790, 800);
  is("a turn goes on as well", (await turned()) > .62);
  const caught = await page.evaluate(() => window.WENT);
  // Beside the name of the selected song: that lies over the map, goes along with it, and is a key of its own.
  // And beside every song, left of the map's frame: a press on a song waits to hold that song.
  const bareSpot = await sky.evaluate(m => {
    const name = m.callout.getBoundingClientRect();
    return [30, 800, 500, 300].map(x => ({ x, y: 400 })).find(({ x, y }) => (x < name.left - 60 || x > name.right + 60) && document.elementFromPoint(x, y) === m.canvas);
  });
  await page.mouse.move(bareSpot.x, bareSpot.y);
  is("it is still going when the hand comes", caught.pictures === 5 && caught.gone > .01 && caught.left > .01 && await sky.evaluate(m => m.frame.gliding));
  await page.mouse.down();
  // (the hand has the map. It drags it only once it moves: a press alone takes nothing up.)
  is("and a hand on the map stops it", await sky.evaluate(m => !m.frame.gliding && m.frame.hand.down && !m.frame.dragging));
  await page.evaluate(() => window.GO_ON());
  await page.waitForTimeout(120);
  await page.mouse.up();
  is("held still and let go, it stays", await sky.evaluate(m => !m.frame.gliding));
  await canvas.press("Home");
  is("home is a glide without the bounce", await sky.evaluate(async m => {
    const seen = [];
    while (m.frame.active && seen.length < 300) { seen.push(m.frame.cam.x); await new Promise(requestAnimationFrame); }
    const home = m.frame.cam.x;
    return seen.length > 10 && m.state.rotation === 0 && m.state.panX === 0 && seen.every(x => x <= home + .5);
  }));
  await page.evaluate(() => refresh());
  await now300(page);
  is("asked again with nothing new, the map says nothing", (await page.locator("#library-said").innerText()) === "");
  await names(1);
  // The queue's key: the queue slides, and the map gives way beside it, 12px apart at every place on the way.
  // How many of those places a picture shows hangs on how fast the machine draws: the NAS has no graphics chip,
  // and at its slowest drew three in the 0.36 s. So the slide's own clock is turned by hand here, in eight equal
  // steps over seven eighths of its time, and at each the queue and the map are measured and the map draws for
  // the room it has. The last eighth runs by itself, with the pictures the browser gives: at the end `drawn` is
  // the map's own answer to its size. At each of the eight steps a picture of the map's own is due too (`tick`),
  // as it is while music plays, and after it the browser says that the size has changed: `pictures` counts what
  // was drawn for the seven.
  const queueKey = () => sky.evaluate(async m => {
    const seen = [], start = performance.now(), side = byId("side"), place = () => [m.getBoundingClientRect().right, side.getBoundingClientRect().left, m.frame.cam.w];
    const draw = m.frame.draw;
    let pictures = 0;
    byId("toggle-queue").click();
    seen.push(place());
    const slides = document.getAnimations().filter(one => one.transitionProperty === "right" && [m, side].includes(one.effect.target));
    const long = Math.max(0, ...slides.map(one => one.effect.getComputedTiming().endTime));
    for (const one of slides) one.pause();
    for (let step = 1; step <= 7; step += 1) {
      for (const one of slides) one.currentTime = long * step / 8;
      m.frame.draw = () => { pictures += 1; draw(); };
      cancelAnimationFrame(m.next);
      m.tick();
      m.measure();
      m.frame.draw = draw;
      seen.push(place());
    }
    for (const one of slides) one.play();
    // (the end: the slide has run out, the page has taken back what made it slide, and a picture has come since.
    // The eight steps can have taken longer than the slide itself on a machine that draws slowly.)
    // (Going out of sight has a clock of its own, which starts after the eight steps.)
    await Promise.allSettled([...slides, ...side.getAnimations()].map(one => one.finished));
    while (performance.now() - start < 700 || (byId("page").classList.contains("queue-moves") && performance.now() - start < 5000)) await new Promise(requestAnimationFrame);
    await new Promise(requestAnimationFrame);
    seen.push(place());
    const [first, last] = [seen[0], seen[seen.length - 1]];
    const way = Math.sign(last[0] - first[0]);
    return { window: innerWidth, from: first[0], to: last[0], stops: new Set(seen.map(([map]) => Math.round(map))).size, way, slides: slides.length, pictures,
      steady: seen.every(([map], i) => !i || (map - seen[i - 1][0]) * way >= -.5), apart: Math.max(...seen.map(([map, side]) => Math.abs(side - map - 12))),
      drawn: seen.every(([map, , drawn], i) => !i || Math.abs(drawn - map) < 1) };
  });
  const comes = await queueKey();
  is("the queue slides in and the map gives way with it", comes.way === -1 && comes.slides === 2 && comes.stops > 7 && comes.steady && comes.apart < 1.5 && comes.drawn && await shown(page, "side"));
  const goes = await queueKey();
  is("the queue slides out the same way", goes.way === 1 && goes.slides === 2 && goes.stops > 7 && goes.steady && goes.apart < 1.5 && goes.drawn && goes.to === goes.window && !(await shown(page, "side")));
  if (goes.stops <= 7 || !goes.steady || goes.apart >= 1.5 || !goes.drawn || goes.to !== goes.window || (await shown(page, "side"))) console.log(`     ${JSON.stringify(goes)}, the queue ${(await shown(page, "side")) ? "is still on show" : "is gone"}`);
  is("and at each place on the way the map is drawn once, for the room it has there", comes.pictures === 7 && goes.pictures === 7);
  is("what comes after moves at once", await page.evaluate(() => !byId("page").classList.contains("queue-moves")));
  const apart = await sky.evaluate(m => {
    const [row, buttons] = [".orbit-tools", ".orbit-actions"].map(one => m.querySelector(one).getBoundingClientRect());
    return row.left - buttons.right;
  });
  is("the map's two rows of keys stand clear of each other", apart > 12);
  is("Daily mix stands to the left of Play this song", await sky.evaluate(m => {
    const [mix, play] = m.querySelectorAll(".orbit-actions button");
    return mix.textContent === "Daily mix" && play.classList.contains("ma-pill") && mix.getBoundingClientRect().right < play.getBoundingClientRect().left;
  }));
  await sky.getByRole("button", { name: "Daily mix", exact: true }).click();
  await page.locator(".tracks").first().waitFor({ timeout: 5000 });
  const opened = await page.evaluate(() => here.kind === "mix" && !byId("page").classList.contains("on-map"));
  await page.click("#back");
  await canvas.waitFor({ timeout: 5000 });
  is("it opens today's mix, and Back is the map again", opened && await page.evaluate(() => here.kind === "orbits"));
  await page.setViewportSize({width: 900, height: 600});
  await page.click("#toggle-queue");
  await page.waitForTimeout(600);
  is("the map, queue and global controls fit at minimum size", await sky.evaluate(m => {
    const row = m.querySelector(".orbit-tools").getBoundingClientRect();
    const buttons = m.querySelector(".orbit-actions").getBoundingClientRect();
    return row.right <= byId("side").getBoundingClientRect().left && row.bottom < buttons.top &&
      buttons.bottom < byId("bar").getBoundingClientRect().top && byId("top").scrollWidth <= byId("top").clientWidth;
  }));
  await page.close();

  // The home page's new look (Joey, Dec 24): every song in its album's colour inside a frame, the count small,
  // the cover's colours as the ground, and an opening once for each start of the app. And a music player
  // rests: the map draws nothing while nothing moves, and nothing while it cannot be seen.
  page = await open({ width: 1440, height: 900 });
  const home = () => page.locator("atlas-orbits");
  // True once nothing on the map moves and no picture has been asked of the browser.
  const rests = (most = 20000) => page.waitForFunction(() => { const m = document.querySelector("atlas-orbits"); return m && !m.frame.active && !m.next; }, null, { timeout: most }).then(() => true, () => false);
  // What the map does in so many milliseconds: the pictures it asks the browser for, the pictures it draws,
  // how far the music's drift has gone, and whether the page says the map can be seen.
  const pictures = (time) => home().evaluate(async (m, time) => {
    const ask = window.requestAnimationFrame, draw = m.frame.draw, from = m.frame.time;
    let asked = m.next ? 1 : 0, drawn = 0;
    window.requestAnimationFrame = (then) => { asked += then === m.tick; return ask.call(window, then); };
    m.frame.draw = () => { drawn += 1; draw(); };
    await new Promise((done) => setTimeout(done, time));
    window.requestAnimationFrame = ask;
    m.frame.draw = draw;
    return { asked, drawn, drift: m.frame.time - from, seen: m.visible };
  }, time);
  const asksOf = (name) => page.evaluate((name) => window.FAKE_ASKED.filter(([asked]) => asked === name).map(([, data]) => data), name);
  // A song to aim at, once the map stands still: its dot is clear of every other and of the selected song's
  // name. `far`: on the other side of the map from the selected song, so that the map turns a long way to it.
  const aim = async (far) => (await rests()) && home().evaluate((m, far) => {
    const f = m.frame, name = m.callout.getBoundingClientRect(), [middle] = f.centre.disc;
    const i = f.px.findIndex((x, i) => i !== m.state.tag && f.pa[i] > .5 && f.model.songs[i].song.album_id && (far ? x > 300 && x < middle - 150 && f.py[i] > 480 : x > 500 && x < 900 && f.py[i] > 330) && f.py[i] < 590 &&
      !(x > name.left - 9 && x < name.right + 9 && f.py[i] > name.top - 9 && f.py[i] < name.bottom + 9) &&
      !f.px.some((other, j) => j !== i && f.pa[j] && Math.hypot(other - x, f.py[j] - f.py[i]) < 12));
    return { i, x: f.px[i], y: f.py[i], id: f.model.songs[i].key, name: f.model.songs[i].name, album: f.model.songs[i].song.album_id, cover: f.model.songs[i].song.cover };
  }, far);
  await home().locator("canvas:not(.under)").waitFor({ timeout: 5000 });
  await rests();
  // The NAS draws slower than any Mac, and the map takes that for a slow computer: its guard takes grain away,
  // and it writes down how slowly it drew. So where a check is about what the map does with the time between
  // two pictures, the page's clock is in the hand (`FAKE_HAND`), and a picture comes when the check says so.
  // The line about a slow move is written 0.7 s after the move, by a timer: that timer is in the hand too.
  const handy = () => page.evaluate(() => {
    window.FAKE_HAND = () => {
      const m = document.querySelector("atlas-orbits"), timer = window.setTimeout, waits = [], hand = { at: performance.now(), timer: (...all) => timer(...all) };
      performance.now = () => hand.at;
      window.setTimeout = (does, ms, ...rest) => ms === 700 ? waits.push(does) : timer(does, ms, ...rest);
      hand.lines = () => byId("log").textContent.split("\n").filter((line) => line.includes("  map: "));
      // the moment after a move at which its line is written, or is put off once more
      hand.later = () => { for (const does of waits.splice(0)) does(); };
      hand.wheel = (by) => m.canvas.dispatchEvent(new WheelEvent("wheel", { deltaY: by, clientX: 450, clientY: 300, cancelable: true }));
      // one picture, `apart` ms after the one before; and the pictures of a move until the map rests
      hand.picture = (apart) => { cancelAnimationFrame(m.next); hand.at += apart; m.tick(); };
      hand.run = (apart) => { let pictures = 0; for (; m.next && pictures < 900; pictures += 1) hand.picture(apart); return pictures; };
      // the true clock and timer again, once the true clock has caught up with the hand's
      hand.back = async () => {
        window.setTimeout = timer;
        while (Performance.prototype.now.call(performance) < hand.at) await new Promise((done) => timer(done, 50));
        delete performance.now;
      };
      return hand;
    };
  });
  await handy();
  // From close by the grain is drawn again, further round its orbits, so that the ground stays full. Each of
  // those times is as much work as all the grain at home. So it is drawn as often as puts no more points into
  // the window than the window holds at home, wherever the camera is, and the last time only a share of it.
  // The graphics chip itself counts here: the grain's own shader is linked a second time, so that it gives
  // the points' places back and draws nothing, and every call that draws grain goes through it as well.
  // (Joey, Dec 25: "It's very laggy on zoom ins". The copies came all at once, and twice home's points were in
  // the window. Then they came by a curve over the zoom that was fitted to one library with the disc tilted as
  // at home: with the disc laid flat, or with these songs, a third more than at home.)
  await page.evaluate(() => {
    const m = document.querySelector("atlas-orbits"), f = m.frame, chip = m.querySelectorAll("canvas.under")[1].getContext("webgl2"), draws = chip.drawArraysInstanced;
    const room = chip.createBuffer();
    let twin = null, names = [], sent = 0, inside = 0;
    const counted = function (kind, first, count, times) {
      const own = chip.getParameter(chip.CURRENT_PROGRAM), points = count * times;
      if (!twin) {
        twin = chip.createProgram();
        for (const part of chip.getAttachedShaders(own)) {
          const copy = chip.createShader(chip.getShaderParameter(part, chip.SHADER_TYPE));
          chip.shaderSource(copy, chip.getShaderSource(part)); chip.compileShader(copy); chip.attachShader(twin, copy);
        }
        chip.transformFeedbackVaryings(twin, ["gl_Position"], chip.SEPARATE_ATTRIBS);
        chip.linkProgram(twin);
        names = Array.from({ length: chip.getProgramParameter(own, chip.ACTIVE_UNIFORMS) }, (_, k) => chip.getActiveUniform(own, k).name);
      }
      if (points) {
        // (the twin gets the numbers the grain's own shader has for this very call)
        const values = names.map((name) => chip.getUniform(own, chip.getUniformLocation(own, name)));
        chip.useProgram(twin);
        names.forEach((name, k) => { const to = chip.getUniformLocation(twin, name); if (to) { if (typeof values[k] === "number") chip.uniform1i(to, values[k]); else chip.uniform4fv(to, values[k]); } });
        chip.bindBuffer(chip.TRANSFORM_FEEDBACK_BUFFER, room);
        chip.bufferData(chip.TRANSFORM_FEEDBACK_BUFFER, points * 16, chip.STREAM_READ);
        chip.bindBufferBase(chip.TRANSFORM_FEEDBACK_BUFFER, 0, room);
        chip.enable(chip.RASTERIZER_DISCARD);
        chip.beginTransformFeedback(chip.POINTS);
        draws.call(chip, kind, first, count, times);
        chip.endTransformFeedback();
        chip.disable(chip.RASTERIZER_DISCARD);
        chip.bindBufferBase(chip.TRANSFORM_FEEDBACK_BUFFER, 0, null);
        const places = new Float32Array(points * 4);
        chip.bindBuffer(chip.TRANSFORM_FEEDBACK_BUFFER, room);
        chip.getBufferSubData(chip.TRANSFORM_FEEDBACK_BUFFER, 0, places);
        chip.bindBuffer(chip.TRANSFORM_FEEDBACK_BUFFER, null);
        // (a point that is not shown is put outside the window by the shader; the rest are in it when all three numbers are)
        for (let k = 0; k < places.length; k += 4) if (Math.abs(places[k]) <= 1 && Math.abs(places[k + 1]) <= 1 && Math.abs(places[k + 2]) <= 1) inside += 1;
        chip.useProgram(own);
        sent += points;
      }
      return draws.call(this, kind, first, count, times);
    };
    // One picture with the camera zoomed in about a place of the window, as the wheel does it (`tilt`: the disc
    // laid that flat first): how many points the grain was made of, and how many of them were in the window.
    window.FAKE_GRAIN = (zoom, x = .5, y = .5, tilt = null) => {
      const home = OrbitMap.homeCamera(m.state.mode, m.state.ordered);
      // (another camera first: a picture that is the same as the one before draws no grain)
      f.go({ ...home, zoom: 1.31 }); f.arrive(); m.paint();
      f.go({ ...home, tilt: tilt ?? home.tilt }); f.arrive();
      if (zoom !== 1) { f.zoomBy(Math.log(zoom), f.W * x, f.H * y); f.arrive(); }
      sent = inside = 0;
      chip.drawArraysInstanced = counted;
      m.paint();
      delete chip.drawArraysInstanced;
      return { sent, inside };
    };
    window.FAKE_GRAIN.home = () => { f.go(OrbitMap.homeCamera(m.state.mode, m.state.ordered)); f.arrive(); m.paint(); };
  });
  // The cameras: the window's middle at six zooms, the disc's rim and a place beside the middle, and the disc
  // laid as flat as it goes (Math.PI / 30, see `turnCamera`), which brings far more of it into the window.
  const CAMERAS = [[1], [1.05], [1.5], [2], [3], [6], [2, .78, .6], [3, .3, .35], [2.1, .5, .5, Math.PI / 30], [2.75, .5, .5, Math.PI / 30], [3.5, .4, .6, Math.PI / 30]];
  // (the clock stands still while they are drawn: picture after picture with nothing between is no slow computer)
  const count = (cameras) => page.evaluate(async (cameras) => {
    const hand = window.FAKE_HAND(), got = cameras.map((one) => window.FAKE_GRAIN(...one));
    window.FAKE_GRAIN.home();
    await hand.back();
    return got;
  }, cameras);
  const grains = await count(CAMERAS);
  is("from close by the grain puts no more points into the window than it holds at home, wherever the camera is and however the disc is tilted",
    grains[0].sent === 200000 && grains[0].inside > 150000 && grains.every((one) => one.inside <= grains[0].inside * 1.05));
  is("and the window stays full: just past home hardly a point more is drawn, at zoom 2 the window holds nine tenths of home's, and from close by all the copies are drawn",
    grains[1].sent < grains[0].sent * 1.02 && grains[3].inside > grains[0].inside * .9 && grains[3].sent > grains[0].sent * 1.3 && grains[5].sent === grains[0].sent * 4);
  await rests();
  // The map says how fast it drew, where Joey can read it and copy it: after a move of the camera that was slow,
  // one line in What happened, at the foot of Settings. The clock is turned by hand, a picture at a time: 16 ms
  // from one picture to the next is a quick zoom, 40 ms a slow one.
  const clocked = await home().evaluate(async (m) => {
    const { lines, later, wheel, run, picture, back } = window.FAKE_HAND(), had = lines().length;
    const zoom = (apart) => {
      wheel(-150);
      const pictures = run(apart);
      later();
      return { pictures, rests: !m.next && !m.frame.active, said: lines().slice(had) };
    };
    const quick = zoom(16);
    // A slow move, and before its line is written the next move begins: the wheel has turned, the camera has
    // been told where to go, and the picture that shows it move has not come yet.
    m.frame.go(OrbitMap.homeCamera("rings")); m.frame.arrive(); m.paint();
    wheel(-400);
    picture(40);
    const first = m.frame.zoom.toFixed(1);
    run(40);
    wheel(-150);
    cancelAnimationFrame(m.next);
    later();
    const early = lines().slice(had);
    run(16);
    later();
    const slow = { first, to: m.frame.zoom.toFixed(1), rests: !m.next && !m.frame.active, early, said: lines().slice(had) };
    const again = zoom(40);
    await back();
    m.frame.go(OrbitMap.homeCamera("rings")); m.frame.arrive(); m.paint();
    return { quick, slow, again };
  });
  const LINE = /^ *[\d.]+  map: (.+) drew (\d+) pictures in [\d.]+ s \((\d+) a second, the slowest took ([\d.]+) s\); [\d,]+ grain points a picture, the page's own work [\d.]+ ms a picture; Rings, \d+ by \d+ at [\d.]+$/;
  const told = clocked.slow.said.map((line) => line.match(LINE) || []);
  is("a quick move of the camera writes nothing into What happened", clocked.quick.rests && clocked.quick.pictures > 20 && clocked.quick.said.length === 0);
  is("a slow one writes one line there, of numbers only: what the move was, how fast its pictures came and how much grain they had", clocked.slow.rests && told.length === 1 &&
    told[0][3] === "25" && told[0][4] === "0.04");
  is("the line says where the camera stood when the move began, not where its first picture had brought it", clocked.slow.first !== "1.0" && told.length === 1 && told[0][1].startsWith("a zoom in from 1.0 to "));
  is("and it is not written while the next move has begun and has no picture yet, but after that move", clocked.slow.early.length === 0 && clocked.slow.said.length === 1);
  is("and not another within ten seconds", clocked.again.rests && clocked.again.said.length === 1);
  await rests();
  await home().evaluate((m) => m.shapes.y());
  await rests();
  const byYear = await count([[1], [1.5], [2], [3.8, .7, .12], [2.4, .5, .5, .2]]);
  is("and in order by year too", byYear.every((one) => one.inside <= byYear[0].inside * 1.05) && byYear[2].inside > byYear[0].inside * .9);
  await home().evaluate((m) => m.shapes.y());
  await rests();
  const worn = await home().evaluate(async (m) => {
    const f = m.frame, told = (await tauri.core.invoke("orbit_library", { have: null })).page, k = m.canvas.width / m.clientWidth, [left, top, right, bottom] = f.look.box;
    const hue = (red, green, blue) => { const [, a, b] = oklab(red, green, blue); return { turn: Math.atan2(b, a), much: Math.hypot(a, b) }; };
    const rgb = (hex) => [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16));
    const apart = (p, q) => Math.abs(Math.atan2(Math.sin(p.turn - q.turn), Math.cos(p.turn - q.turn)));
    // A dot that stands clear of every other, and is large enough for its middle to be all its own colour.
    const clear = (i) => i !== m.state.tag && f.pa[i] > .7 && f.ps[i] > 3 && f.px[i] > left + 20 && f.px[i] < right - 20 && f.py[i] > top + 20 && f.py[i] < bottom - 20 &&
      !f.px.some((x, j) => j !== i && f.pa[j] && Math.hypot(x - f.px[i], f.py[j] - f.py[i]) < 12);
    const drawn = (i) => hue(...m.canvas.getContext("2d").getImageData(Math.round(f.px[i] * k), Math.round(f.py[i] * k), 1, 1).data);
    const genre = (i) => hue(...rgb(f.model.colours[f.tracks[i].genre]));
    // A song whose album has a colour far from its genre's, and one whose album has none.
    const own = told.findIndex((one, i) => one.colour && clear(i) && hue(...rgb(one.colour)).much > .08 && apart(hue(...rgb(one.colour)), genre(i)) > 1);
    const bare = told.findIndex((one, i) => !one.colour && clear(i) && genre(i).much > .08);
    return { own, bare, album: apart(drawn(own), hue(...rgb(told[own].colour))), other: apart(drawn(own), genre(own)), genre: apart(drawn(bare), genre(bare)) };
  });
  is("a song is drawn in its album's colour, and one whose album has none in its genre's", worn.own >= 0 && worn.bare >= 0 && worn.album < .2 && worn.other > .6 && worn.genre < .2);
  is("the count is small, in the face of the data, inside the frame at the bottom left", await home().evaluate((m) => {
    const number = m.querySelector(".orbit-count strong"), face = getComputedStyle(number), at = m.querySelector(".orbit-count").getBoundingClientRect(), [left, top, right, bottom] = m.frame.look.box;
    return number.textContent === "4,348" && parseFloat(face.fontSize) === 34 && face.fontFamily.includes("IBM Plex Mono") &&
      at.left > left && at.bottom < bottom && at.right < (left + right) / 2 && at.top > (top + bottom) / 2;
  }));
  is("what the selected song is and how the map is worked is said to a screen reader, and not shown", await home().evaluate((m) => {
    const [facts, guide] = [".orbit-facts", ".orbit-guide"].map((one) => m.querySelector(one)), song = m.frame.model.songs[m.state.tag];
    const said = (one) => getComputedStyle(one).display !== "none" && getComputedStyle(one).visibility === "visible" && !one.closest("[aria-hidden], [hidden], [inert]");
    const unseen = (one) => one.getBoundingClientRect().width <= 1 && one.getBoundingClientRect().height <= 1;
    return said(facts) && said(guide) && unseen(facts) && unseen(guide) && facts.getAttribute("aria-live") === "polite" &&
      facts.textContent.includes(song.name) && facts.textContent.includes(song.artist) && guide.textContent.includes("Click a song to play it") &&
      m.canvas.getAttribute("aria-description") === `${song.name} · ${song.artist}`;
  }));
  const idle = await pictures(1000);
  is("with nobody at it and no music, the map asks for no picture and draws none", idle.asked === 0 && idle.drawn === 0 && idle.seen && await rests(1000));
  await page.mouse.move(700, 480);
  await page.mouse.move(760, 500, { steps: 4 });
  is("after the pointer has crossed it, it rests again", (await rests(8000)) && (await pictures(500)).drawn === 0);
  await page.mouse.move(700, 870);
  await page.click("#play");
  await page.waitForFunction(() => isGoing(), null, { timeout: 5000 });
  const going = await pictures(1500);
  is("while a song plays the map drifts", going.asked > 5 && going.drawn > 5 && going.drift > 0 && going.seen);
  {
  // A pointer that rests holds the map only where the songs are. In full screen there is no place beside the map to put it.
  // A place on the map: `near` and `far` are how close the nearest song may be and must be, in page dots.
  const restingPlace = (near, far, top = 0) => home().evaluate((m, [near, far, top]) => {
    const f = m.frame, box = m.canvas.getBoundingClientRect();
    for (let y = top || 90; y < (top ? top + 1 : 780); y += 6) for (let x = 60; x < box.width - 60; x += 6) {
      if (document.elementFromPoint(x + box.left, y + box.top) !== m.canvas) continue;
      let nearest = 1e9;
      for (let i = 0; i < f.N; i += 1) if (f.pa[i] >= .08) nearest = Math.min(nearest, Math.hypot(f.px[i] - x, f.py[i] - y));
      if (nearest >= near && nearest <= far) return [x + box.left, y + box.top];
    }
    return null;
  }, [near, far, top]);
  const handNow = () => home().evaluate((m) => ({ in: m.frame.hand.in, near: m.frame.hand.near, loose: m.frame.hand.loose, hover: m.frame.hover, glass: Boolean(m.frame.look.set), rest: m.frame.hand.rest }));
  const loosens = (most) => page.waitForFunction(() => document.querySelector("atlas-orbits").frame.hand.loose, null, { timeout: most }).then(() => true, () => false);
  const restOn = async ([x, y]) => { await page.mouse.move(x - 9, y); await page.mouse.move(x, y, { steps: 3 }); };
  await restOn(await restingPlace(80, 1e9));
  const beside = await loosens(8000), besideRuns = await pictures(1200);
  is("a pointer that rests on the map beside the songs does not hold it", beside && besideRuns.drift > .3 && (await handNow()).in);
  await page.mouse.move(700, 30);
  await now300(page);
  is("nor does one on the top row", !(await handNow()).in && (await pictures(800)).drift > .2);
  await page.keyboard.press("h");
  await restOn(await restingPlace(60, 1e9, 40));
  const alone = await loosens(8000), aloneRuns = await pictures(1200);
  is("nor does one at the top of the map alone, as in full screen", alone && aloneRuns.drift > .3 && (await handNow()).in);
  await page.keyboard.press("h");
  const between = await restingPlace(13, 28);
  await restOn(between);
  await page.waitForFunction(() => document.querySelector("atlas-orbits").frame.hand.rest > .6, null, { timeout: 8000 }).catch(() => {});
  const early = await pictures(500), first = await handNow();
  const holds = first.near && !first.loose && first.hover < 0 && !first.glass && early.drift < .05;
  is(`among the songs it holds the map, so that a song can be pressed${holds ? "" : ` ${JSON.stringify([between, early, first])}`}`, holds);
  const later = await loosens(25000);
  await now300(page);
  is("on no song it lets go after some seconds", later && (await pictures(1200)).drift > .3);
  // (a song that drifts by under it: the hand is put on one, without a move)
  const passing = await home().evaluate(async (m) => {
    const f = m.frame, from = f.time, i = f.px.findIndex((x, i) => i !== m.state.tag && f.pa[i] > .5 && x > 300 && x < 1100 && f.py[i] > 300 && f.py[i] < 700);
    let pointed = false;
    const until = performance.now() + 1200;
    while (performance.now() < until) { f.hand.x = f.px[i]; f.hand.y = f.py[i]; await new Promise(requestAnimationFrame); pointed ||= f.hover >= 0 || Boolean(f.look.set); }
    return { pointed, drift: f.time - from };
  });
  is("and a song that drifts by under it does not stop the map again", !passing.pointed && passing.drift > .3);
  const [onX, onY] = await home().evaluate((m) => {
    const f = m.frame, i = f.px.findIndex((x, i) => i !== m.state.tag && f.pa[i] > .5 && x > 300 && x < 1100 && f.py[i] > 300 && f.py[i] < 700 && document.elementFromPoint(x, f.py[i]) === m.canvas);
    return [f.px[i], f.py[i]];
  });
  await page.mouse.move(onX, onY);
  await page.waitForFunction(() => document.querySelector("atlas-orbits").frame.hover >= 0, null, { timeout: 8000 }).catch(() => {});
  await page.waitForTimeout(5500);
  const onSong = await handNow();
  const held = !onSong.loose && (onSong.hover >= 0 || onSong.glass) && (await pictures(700)).drift < .05;
  is(`a pointer that moves takes hold again, and on a song it holds the map for as long as it is there${held ? "" : ` ${JSON.stringify(onSong)}`}`, held);
  await page.mouse.move(700, 870);
  }
  // Whatever lies over the map, nothing of the map is drawn under it, and the music plays on. (A video holds
  // the music itself: there it is the page's word that counts, that the map cannot be seen.)
  for (const [what, comes, goes] of [
    ["Settings", () => page.click("#go-settings"), () => page.evaluate(() => closeSettings())],
    ["Now playing", () => page.evaluate(() => openNow()), () => page.evaluate(() => closeNow())],
    ["the listening room", () => page.evaluate(() => wantRoom(true, true)).then(() => page.waitForFunction(() => roomIsOpen() && byId("room-veil").hidden, null, { timeout: 8000 })),
      () => page.evaluate(() => wantRoom(false)).then(() => page.waitForFunction(() => !roomIsOpen() && !roomOn.running, null, { timeout: 8000 }))],
    ["a video", () => page.evaluate(() => { window.FAKE_VIDEOS = [1]; return openWatch(current()); }).then(() => page.waitForFunction(() => watchIsOpen() && !watchBox.hidden, null, { timeout: 8000 })),
      () => page.evaluate(() => closeWatch()).then(() => page.waitForFunction(() => !watchIsOpen() && isGoing(), null, { timeout: 8000 }))],
  ]) {
    await comes().catch(() => {});
    await page.waitForTimeout(400);
    const covered = await pictures(700);
    await goes().catch(() => {});
    const back = await page.waitForFunction(() => document.querySelector("atlas-orbits").next !== 0, null, { timeout: 8000 }).then(() => true, () => false);
    is(`under ${what} the map draws nothing, and it goes on when that is gone`, covered.asked === 0 && covered.drawn === 0 && !covered.seen && back);
  }
  await page.click("#play");
  const paused = await rests(10000), after = await pictures(700);
  is("paused, the map comes to rest again", paused && after.asked === 0 && after.drawn === 0 && await page.evaluate(() => !isGoing()));
  // A press that is held lifts the song. Carried to the player bar and let go there, it joins the queue.
  const lifted = await aim();
  await page.mouse.move(lifted.x, lifted.y);
  await page.mouse.down();
  await page.waitForFunction((i) => document.querySelector("atlas-orbits").frame.look.up === i && document.querySelector("atlas-orbits").frame.look.lift === 1, lifted.i, { timeout: 5000 }).catch(() => {});
  await page.waitForFunction((cover) => document.querySelector("atlas-orbits").frame.look.pictures.get(cover)?.naturalWidth > 0, lifted.cover, { timeout: 5000 }).catch(() => {});
  is("a press that is held lifts the song, with its cover", await home().evaluate((m, on) => m.frame.hand.held === on.i && m.frame.look.lift === 1 && m.frame.look.pictures.get(on.cover).naturalWidth > 0 && m.state.tag !== on.i, lifted));
  await page.mouse.move(lifted.x + 60, lifted.y - 40, { steps: 3 });
  await now300(page);
  await shot(page, "orbits-held");
  await page.mouse.move(lifted.x + 60, 860, { steps: 5 });
  await page.mouse.up();
  await now300(page);
  is("let go on the player bar, it is added to the queue, and neither played nor selected", await page.evaluate((id) => {
    const adds = window.FAKE_ASKED.filter(([name]) => name === "queue_add"), m = document.querySelector("atlas-orbits");
    return adds.length === 1 && adds[0][1].songs.length === 1 && adds[0][1].songs[0].id === id && !adds[0][1].next && !window.FAKE_ASKED.some(([name]) => name === "queue_play") &&
      m.frame.model.songs[m.state.tag].key !== id && m.frame.hand.held === -1 && byId("library-said").textContent === "1 song added to the queue.";
  }, lifted.id));
  // What the app says there asks for nothing. So it is a note: it stands inside the frame, a song under it can
  // still be pointed at, and it goes by itself.
  const note = await home().evaluate((m) => {
    const f = m.frame, box = byId("library-said"), at = box.getBoundingClientRect(), [left, top, right, bottom] = f.look.box;
    const under = f.px.findIndex((x, i) => i !== m.state.tag && f.pa[i] > .5 && x > at.left + 6 && x < at.right - 6 && f.py[i] > at.top + 6 && f.py[i] < at.bottom - 6);
    return { is: box.classList.contains("is-note") && getComputedStyle(box).pointerEvents === "none", inside: at.left > left && at.right < right && at.top > top && at.bottom < bottom && at.bottom > bottom - 40,
      under, x: f.px[under], y: f.py[under] };
  });
  await page.mouse.move(note.x - 30, note.y - 20);
  await page.mouse.move(note.x, note.y, { steps: 3 });
  const through = await page.waitForFunction((i) => document.querySelector("atlas-orbits").frame.hover === i && byId("library-said").textContent !== "", note.under, { timeout: 2000 }).then(() => true, () => false);
  const wentAway = await page.waitForFunction(() => byId("library-said").textContent === "" && !byId("library-said").classList.contains("is-note"), null, { timeout: 5000 }).then(() => true, () => false);
  await page.mouse.move(700, 870);
  is("what it says there is a note: a song under it can be pointed at, and it goes by itself", note.is && note.inside && note.under >= 0 && through && wentAway && (await rests(8000)) && (await pictures(500)).drawn === 0);
  // What says that something went wrong is no note. It stays, also when it comes while a note is on show.
  await home().getByRole("button", { name: /^Add to queue ·/ }).click();
  await page.waitForFunction(() => byId("library-said").classList.contains("is-note"), null, { timeout: 3000 }).catch(() => {});
  await page.evaluate(() => said("library-said", "The queue could not be reached.", true));
  await page.waitForTimeout(3200);
  is("and what says that something went wrong stays, and takes the pointer", await page.evaluate(() => {
    const box = byId("library-said");
    return box.textContent === "The queue could not be reached." && box.classList.contains("is-wrong") && !box.classList.contains("is-note") && getComputedStyle(box).pointerEvents !== "none" && getComputedStyle(box).opacity === "1";
  }));
  await page.evaluate(() => said("library-said", "", false));
  const short = await aim();
  await page.mouse.click(short.x, short.y);
  await page.waitForTimeout(700);
  is("a short click still plays the song, and the screen reader is told which", JSON.stringify((await asksOf("queue_play")).map((one) => one.songs.map((song) => song.id).join())) === JSON.stringify([short.id]) &&
    (await home().locator(".orbit-facts").textContent()).includes(short.name));
  // Made-up presses on the map, at the true pointer's place: for what hangs on a few hundredths of a second,
  // which a press sent from outside the page cannot keep to on a machine that draws slowly.
  await page.evaluate(() => {
    window.FAKE_PRESS = (kind, at, more) => document.querySelector("atlas-orbits").canvas.dispatchEvent(new PointerEvent(kind, { bubbles: true, cancelable: true, pointerId: 1, pointerType: "mouse", isPrimary: true,
      clientX: at.x, clientY: at.y, button: 0, buttons: kind === "pointerup" ? 0 : 1, ...more }));
  });
  const mapPlays = async () => (await asksOf("queue_play")).length;
  // A press holds its song a fifth of a second after the button went down, by the true clock. Here no picture
  // can be drawn for a quarter of a second, and the first one that comes finds the song held.
  const slow = await aim();
  await page.mouse.move(slow.x, slow.y);
  const heldLate = await home().evaluate(async (m, on) => {
    window.FAKE_PRESS("pointerdown", on);
    for (const until = performance.now() + 260; performance.now() < until;);
    await new Promise(requestAnimationFrame);
    const held = m.frame.hand.held;
    window.FAKE_PRESS("pointerup", on);
    return held;
  }, slow);
  is("a press holds its song a fifth of a second after the button went down, however slowly the pictures come", heldLate === slow.i);
  await page.waitForTimeout(700);
  // The second of two quick clicks takes a moment itself. While its button is down the first click's song does
  // not start: the album opens, and the song has not played in between. (On the followed song, which stays
  // where it is: the map does not turn under the press.)
  await rests();
  const had = await mapPlays();
  const waited = await home().evaluate(async (m) => {
    const on = { x: m.frame.px[m.state.tag], y: m.frame.py[m.state.tag] }, wait = (time) => new Promise((done) => setTimeout(done, time));
    const count = () => window.FAKE_ASKED.filter(([name]) => name === "queue_play").length, free = document.elementFromPoint(on.x, on.y) === m.canvas;
    window.FAKE_PRESS("pointerdown", on);
    window.FAKE_PRESS("pointerup", on);
    await wait(100);
    window.FAKE_PRESS("pointerdown", on);
    await wait(260);
    const meanwhile = count();
    window.FAKE_PRESS("pointerup", on);
    return { meanwhile, free };
  });
  is("a second click whose button is still down when the first one's song is due holds the song back, and opens the album", waited.free && waited.meanwhile === had &&
    await page.waitForFunction((id) => here.kind === "album" && here.id === id, slow.album, { timeout: 3000 }).then(() => true, () => false) && (await mapPlays()) === had);
  await page.click("#back");
  await home().locator("canvas:not(.under)").waitFor({ timeout: 5000 });
  // The song's name does the same as its dot.
  await rests();
  const named = await home().evaluate(async (m) => {
    const wait = (time) => new Promise((done) => setTimeout(done, time)), count = () => window.FAKE_ASKED.filter(([name]) => name === "queue_play").length;
    const click = (detail) => m.callout.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true, detail }));
    click(1);
    await wait(100);
    m.callout.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true, button: 0, pointerId: 1 }));
    await wait(260);
    const meanwhile = count();
    click(2);
    return meanwhile;
  });
  is("a second click on the song's name whose button is still down when the song is due holds it back too", named === had &&
    await page.waitForFunction((id) => here.kind === "album" && here.id === id, slow.album, { timeout: 3000 }).then(() => true, () => false) && (await mapPlays()) === had);
  await page.click("#back");
  await home().locator("canvas:not(.under)").waitFor({ timeout: 5000 });
  // A second press that turns out to be no click does not keep the song waiting until its button comes up. It
  // turns the map (and turns it back, and rests before it lets go, so that the map is where it was):
  await rests();
  const swung = await home().evaluate(async (m) => {
    const on = { x: m.frame.px[m.state.tag], y: m.frame.py[m.state.tag] }, aside = { x: on.x + 12, y: on.y }, wait = (time) => new Promise((done) => setTimeout(done, time));
    const count = () => window.FAKE_ASKED.filter(([name]) => name === "queue_play").length, before = count();
    window.FAKE_PRESS("pointerdown", on);
    window.FAKE_PRESS("pointerup", on);
    await wait(100);
    window.FAKE_PRESS("pointerdown", on);
    window.FAKE_PRESS("pointermove", aside);
    await wait(400);
    const meanwhile = count() - before, dragged = m.frame.dragging;
    window.FAKE_PRESS("pointermove", on);
    await wait(120);
    window.FAKE_PRESS("pointerup", on);
    return { meanwhile, dragged };
  });
  is("a second press that turns the map lets the song play while its button is still down", swung.dragged && swung.meanwhile === 1 && await page.evaluate(() => here.kind === "orbits"));
  // or a second finger comes down beside it, on a touch screen: two fingers zoom, and the tapped song plays.
  await page.waitForTimeout(400);
  await rests();
  const fingers = await home().evaluate(async (m) => {
    const on = { x: m.frame.px[m.state.tag], y: m.frame.py[m.state.tag] }, wait = (time) => new Promise((done) => setTimeout(done, time));
    const count = () => window.FAKE_ASKED.filter(([name]) => name === "queue_play").length, before = count();
    const finger = (kind, id, aside = 0) => window.FAKE_PRESS(kind, { x: on.x + aside, y: on.y }, { pointerId: id, pointerType: "touch", isPrimary: id === 21 });
    // (a made-up finger cannot be given the map to keep)
    m.canvas.setPointerCapture = () => {};
    finger("pointerdown", 21);
    finger("pointerup", 21);
    await wait(100);
    finger("pointerdown", 21);
    finger("pointerdown", 22, 60);
    await wait(450);
    const played = count() - before;
    finger("pointerup", 22, 60);
    finger("pointerup", 21);
    delete m.canvas.setPointerCapture;
    return played;
  });
  is("a tap and then two fingers: the tapped song plays all the same", fingers === 1);
  await page.waitForTimeout(300);
  // The glass: the pointer rests on a crowd, and the songs under it are set apart. Gives a song that the glass
  // has moved from its home and that stands clear there (`apart`), and a place under the glass that it has
  // emptied (`bare`): no song is drawn within 11 dots of it, and one has its home there.
  const glass = async () => {
    for (let go = 0; go < 8; go += 1) {
      await page.mouse.move(700, 870);
      await rests();
      const crowd = await home().evaluate((m, go) => {
        const f = m.frame, [left, top, right, bottom] = f.look.box, name = m.callout.getBoundingClientRect(), count = m.querySelector(".orbit-count").getBoundingClientRect();
        const clear = (x, y, of, by) => x < of.left - by || x > of.right + by || y < of.top - by || y > of.bottom + by;
        const found = [];
        for (let i = 0; i < f.N && found.length <= go; i += 1) {
          const x = f.px[i], y = f.py[i];
          if (i === m.state.tag || f.pa[i] < .5 || x < left + 90 || x > right - 90 || y < top + 90 || y > bottom - 90 || !clear(x, y, name, 90) || !clear(x, y, count, 90)) continue;
          if (found.some((one) => Math.hypot(one.x - x, one.y - y) < 140)) continue;
          let near = 0;
          for (let j = 0; j < f.N; j += 1) if (j !== i && f.pa[j] && Math.abs(f.px[j] - x) < 5 && Math.abs(f.py[j] - y) < 5) near += 1;
          if (near >= 3) found.push({ x, y });
        }
        return found[go] || null;
      }, go);
      if (!crowd) return null;
      await page.mouse.move(crowd.x - 40, crowd.y - 30);
      await page.mouse.move(crowd.x, crowd.y, { steps: 3 });
      // (the hand rests half a second before the glass is laid, counted in pictures: that takes longer where they come slowly)
      const laid = await page.waitForFunction(() => { const look = document.querySelector("atlas-orbits").frame.look; return look.set && look.k === 1; }, null, { timeout: 15000 }).then(() => true, () => false);
      if (!laid) continue;
      await page.waitForTimeout(200);
      const found = await home().evaluate((m) => {
        const f = m.frame, look = f.look, [cx, cy] = look.C, drawn = [];
        for (let i = 0; i < f.N; i += 1) if (f.pa[i] >= .08 && Math.abs(f.px[i] - cx) < 90 && Math.abs(f.py[i] - cy) < 90) drawn.push(i);
        const nearest = (x, y, but) => Math.min(...drawn.filter((i) => i !== but).map((i) => Math.hypot(f.px[i] - x, f.py[i] - y)));
        let apart = null, bare = null;
        for (let n = 0; n < look.nIn && !apart; n += 1) {
          const i = look.inSong[n], x = f.px[i], y = f.py[i];
          if (look.inLens[i] && i !== look.mid && i !== m.state.tag && f.pa[i] >= .5 && Math.hypot(x - f.hx[i], y - f.hy[i]) > 6 && Math.max(Math.abs(x - cx), Math.abs(y - cy)) < 50 &&
            nearest(x, y, i) > 6 && document.elementFromPoint(x, y) === m.canvas) apart = { i, x, y, id: f.model.songs[i].key };
        }
        for (let y = cy - 44; y <= cy + 44 && !bare; y += 2) for (let x = cx - 44; x <= cx + 44 && !bare; x += 2) {
          if (nearest(x, y, -1) > 11 && drawn.some((i) => i !== m.state.tag && Math.hypot(f.hx[i] - x, f.hy[i] - y) < 5) && document.elementFromPoint(x, y) === m.canvas) bare = { x, y };
        }
        return apart && bare && { apart, bare };
      });
      if (found) return found;
    }
    return null;
  };
  const tagged = () => home().evaluate((m) => m.frame.model.songs[m.state.tag].key);
  // A press of the length of a hand's, on a song the glass shows apart from its home.
  const pressOn = async (at, how) => {
    await page.mouse.move(at.x, at.y, { steps: 4 });
    const named = at.i === undefined || await page.waitForFunction((i) => document.querySelector("atlas-orbits").frame.hover === i, at.i, { timeout: 2000 }).then(() => true, () => false);
    await page.waitForTimeout(250);
    if (how.shift) await page.keyboard.down("Shift");
    await page.mouse.down({ button: how.button || "left" });
    await page.waitForTimeout(130);
    const lies = await home().evaluate((m) => m.frame.look.set);
    await page.mouse.up({ button: how.button || "left" });
    if (how.shift) await page.keyboard.up("Shift");
    await page.waitForTimeout(500);
    return named && lies;
  };
  for (const [what, how] of [["A right-click", { button: "right" }], ["A Shift-click", { shift: true }]]) {
    const under = await glass(), before = await mapPlays();
    const pressed = under && await pressOn(under.apart, how);
    is(`${what} on a song the glass has set apart selects the song that is named there, and plays nothing`, Boolean(pressed) && (await tagged()) === under.apart.id && (await mapPlays()) === before);
  }
  const emptied = await glass(), aimedAt = [await tagged(), await mapPlays()];
  const stayed = emptied && await pressOn(emptied.bare, {});
  is("a click on a place the glass has emptied means no song, and the glass stays", Boolean(stayed) && (await tagged()) === aimedAt[0] && (await mapPlays()) === aimedAt[1] && await home().evaluate((m) => m.frame.look.set));
  // The map is left with a song pointed at, and the pointer is somewhere else when it is back (a key did it, or
  // the mouse's back button): the pointing hand has not stayed.
  const pointing = Boolean(emptied) && await (async () => {
    await page.mouse.move(emptied.apart.x, emptied.apart.y, { steps: 3 });
    return page.waitForFunction(() => { const m = document.querySelector("atlas-orbits"); return m.frame.hover >= 0 && m.canvas.style.cursor === "pointer"; }, null, { timeout: 2500 }).then(() => true, () => false);
  })();
  await page.evaluate(() => byId("go-library").click());
  await page.locator("#view .card").first().waitFor({ timeout: 5000 });
  await page.mouse.move(20, 400);
  await page.evaluate(() => byId("go-orbits").click());
  await home().locator("canvas:not(.under)").waitFor({ timeout: 5000 });
  await page.waitForTimeout(400);
  is("left with a song pointed at, the map does not keep the pointing hand", pointing && await home().evaluate((m) => m.frame.hover < 0 && m.canvas.style.cursor === ""));
  await page.mouse.move(700, 870);
  // After the first click the map turns to the song, so the second one lands where the dot no longer is.
  await page.evaluate(() => {
    window.FAKE_HIDES = 0;
    const hide = window.mapOnly;
    window.mapOnly = (on) => { window.FAKE_HIDES += 1; hide(on); };
  });
  const twice = await aim(true);
  await page.mouse.click(twice.x, twice.y);
  const turnedBy = await home().evaluate((m, on) => {
    for (let pictures = 0; pictures < 10; pictures += 1) m.frame.advance(.05);
    m.paint();
    return Math.hypot(m.frame.px[on.i] - on.x, m.frame.py[on.i] - on.y);
  }, twice);
  await page.mouse.click(twice.x, twice.y, { clickCount: 2 });
  is("a second click that comes when the map has begun to turn opens the album, and hides nothing", turnedBy > 12 && await page.waitForFunction((id) => here.kind === "album" && here.id === id, twice.album, { timeout: 3000 }).then(() => true, () => false) &&
    await page.evaluate(() => window.FAKE_HIDES === 0));
  await page.click("#back");
  await home().locator("canvas:not(.under)").waitFor({ timeout: 5000 });
  // A web view gives a page sixteen WebGL contexts, and takes the oldest away for one more. `FAKE_OLDEST`
  // stands for the one that draws the colours behind Now playing.
  await page.evaluate(() => { window.FAKE_OLDEST = document.createElement("canvas").getContext("webgl2"); window.FAKE_MAP = document.querySelector("atlas-orbits"); });
  for (let visit = 0; visit < 20; visit += 1) {
    await page.click("#go-library");
    await page.locator("#view .card").first().waitFor({ timeout: 5000 });
    if (visit === 19) is("off the page the map holds no layer", await page.evaluate(() => !window.FAKE_MAP.isConnected && window.FAKE_MAP.querySelectorAll("canvas").length === 1 && window.FAKE_MAP.canvas.width === 1));
    await page.click("#go-orbits");
    await home().locator("canvas:not(.under)").waitFor({ timeout: 5000 });
  }
  is("opened and left twenty times, the map still draws with WebGL, and no other picture lost its own", await home().evaluate((m) => {
    const layers = [...m.querySelectorAll("canvas.under")].map((one) => one.getContext("webgl2"));
    return m === window.FAKE_MAP && layers.length === 2 && layers.every((gl) => gl && !gl.isContextLost()) && !m.frame.env.nogl && !window.FAKE_OLDEST.isContextLost();
  }));
  await home().evaluate((m) => m.querySelector("canvas.under").getContext("webgl2").getExtension("WEBGL_lose_context").loseContext());
  await page.waitForFunction(() => document.querySelector("atlas-orbits").frame.env.nogl, null, { timeout: 5000 }).catch(() => {});
  await rests();
  is("when the graphics chip takes a context away, the map goes on with plain layers", await home().evaluate((m) => [...m.querySelectorAll("canvas.under")].map((one) => Boolean(one.getContext("2d"))).join() === "true,true") &&
    (await tint(across * .58 + 120, down * .5 + 60, 50, 50)) > (await tint(4, 100, 50, 50)) + 12);
  await page.close();

  // What was put right on Dec 25 after the first answer to "It's very laggy on zoom ins", on a page of its own:
  // the guard is left with less grain here, and the clock stays in the hand to the end.
  page = await open({ width: 900, height: 600 });
  await home().locator("canvas:not(.under)").waitFor({ timeout: 5000 });
  await rests();
  // While the camera moves the grain is drawn thinner. A hand that has dragged the map and holds it still, with
  // the button down, is a camera at rest: the grain fills in under it, and then the map rests. (The right
  // button pushes the map aside wherever it is pressed: it never takes up a song.)
  await page.mouse.move(380, 330);
  await page.mouse.down({ button: "right" });
  await page.mouse.move(470, 350, { steps: 6 });
  const heldStill = { rests: await rests(), ...await home().evaluate((m) => ({ drags: m.frame.dragging, grains: m.frame.look.grains })) };
  await page.mouse.up({ button: "right" });
  await rests();
  is("a hand that holds the map still with the button down has all the grain under it, and the map rests", heldStill.rests && heldStill.drags &&
    heldStill.grains > 0 && heldStill.grains >= await home().evaluate((m) => m.frame.look.grains));
  // (the pages anew: the guard has counted nothing yet, whatever this NAS made of the pictures so far)
  await page.reload();
  await home().locator("canvas:not(.under)").waitFor({ timeout: 5000 });
  await rests();
  await handy();
  await page.evaluate(() => { window.FAKE_NOW = window.FAKE_HAND(); });
  // The guard takes grain away when pictures come slowly. Music keeps the map drawing here, and the pictures
  // are turned by hand. On a screen that shows 30 pictures a second, three late pictures are not a slow
  // computer: nothing is taken. With pictures 50 ms apart the guard takes one step, and that step is in the
  // picture at once (between zoom 1 and 3 it was three seconds late); and it takes the next step only when
  // the first is drawn and has not been enough (it took two where one would do).
  const guarded = await home().evaluate((m) => {
    const f = m.frame, hand = window.FAKE_NOW;
    const pictures = (count, apart) => { for (let k = 0; k < count; k += 1) hand.picture(apart); return f.look.grains; };
    m.state.motion = f.env.playing = true;
    m.paint();
    // (seven seconds of pictures first: the guard counts nothing for four seconds from when the map is put on
    // the page, nor in the first two seconds of pictures after that)
    pictures(420, 1000 / 60);
    const before = pictures(30, 1000 / 30);
    pictures(3, 150);
    const steady = pictures(40, 1000 / 30);
    f.go({ ...OrbitMap.homeCamera("rings"), zoom: 1.5 }); f.arrive(); m.paint();
    const close = pictures(40, 1000 / 60);
    const soon = pictures(34, 50);
    f.go(OrbitMap.homeCamera("rings")); f.arrive(); m.paint();
    const home = pictures(40, 1000 / 60);
    const once = pictures(38, 50);
    m.state.motion = f.env.playing = false;
    m.paint();
    hand.run(1000 / 60);
    return { before, steady, close, soon, home, once };
  });
  is("on a screen that shows 30 pictures a second, three late pictures take no grain away", guarded.before === 200000 && guarded.steady === 200000 || console.log(JSON.stringify(guarded)));
  is("a step of the guard is in the picture at once: from close by the copies are gone a second and a half after the pictures became slow", guarded.close > 200000 && guarded.soon === 200000 || console.log(JSON.stringify(guarded)));
  is("and it does not take a second step before the first is drawn: a quarter of the grain goes, not more", guarded.home === 200000 && guarded.once === 150000 || console.log(JSON.stringify(guarded)));
  // The end of a glide. A camera that is sent home from close by zooms, pans and turns at once. Its last step,
  // when it is put where it was going, is not seen: no song's place in the window moves by more than two
  // fifths of a page dot in it. (With each part of the camera measured alone it was half a dot and more.)
  const landed = await home().evaluate((m) => {
    const f = m.frame, hand = window.FAKE_NOW;
    f.go({ ...OrbitMap.homeCamera("rings"), zoom: 5.9, panX: .8, panY: -.3, rotation: 1.1 }); f.arrive(); m.paint();
    m.canvas.dispatchEvent(new KeyboardEvent("keydown", { key: "0", bubbles: true, cancelable: true }));
    const x = Float32Array.from(f.hx), y = Float32Array.from(f.hy);
    let last = -1, pictures = 0;
    for (; m.next && pictures < 900; pictures += 1) {
      const glided = f.gliding;
      hand.picture(1000 / 60);
      let most = 0;
      for (let i = 0; i < f.N; i += 1) if (f.hx[i] >= 0 && f.hx[i] <= f.W && f.hy[i] >= 0 && f.hy[i] <= f.H) most = Math.max(most, Math.hypot(f.hx[i] - x[i], f.hy[i] - y[i]));
      x.set(f.hx); y.set(f.hy);
      if (glided && !f.gliding) last = most;
    }
    return { last, pictures, home: f.zoom === 1 && !f.gliding, rests: !m.next && !f.active };
  });
  is("the last step of a camera that is sent home from close by moves no song by more than two fifths of a page dot", landed.home && landed.rests && landed.last >= 0 && landed.last < .4);
  // The line in What happened, further. A wheel that pushes against the end of the zoom moves the camera
  // nowhere: that is a move, not a turn. A minute in which the browser stood still without a word (the
  // computer slept) is not a picture that took a minute. And the two seconds after the map has come onto
  // the page count as loading, whether an opening played or not: here the map is taken off the page and
  // put back, as Back does it.
  const said = await home().evaluate(async (m) => {
    const hand = window.FAKE_NOW, { lines, later, wheel, run, picture } = hand, f = m.frame, had = lines().length;
    const to = (camera) => { f.go({ ...OrbitMap.homeCamera("rings"), ...camera }); f.arrive(); m.paint(); };
    const move = (by, apart, gap = 0) => {
      wheel(by);
      for (let k = 0; k < 5 && m.next; k += 1) picture(apart);
      if (gap) picture(gap);
      const pictures = run(apart);
      later();
      return { pictures, zoom: f.zoom.toFixed(1), rests: !m.next && !f.active, said: lines().slice(had) };
    };
    hand.at += 11000;
    to({ zoom: 12 });
    const pushed = move(-300, 25);
    hand.at += 11000;
    to({});
    const slept = move(-400, 40, 60000);
    hand.at += 11000;
    to({});
    const place = m.parentNode, next = m.nextSibling;
    m.remove();
    place.insertBefore(m, next);
    await new Promise((done) => hand.timer(done, 300));
    const fresh = move(-400, 40);
    hand.at += 11000;
    to({});
    const then = move(-400, 40);
    to({});
    return { pushed, slept, fresh, then };
  });
  const LINES = said.then.said.map((line) => line.match(LINE) || []);
  is("a wheel that pushes against the end of the zoom is called a move, not a turn", said.pushed.rests && said.pushed.zoom === "12.0" && said.pushed.said.length === 1 && LINES[0][1] === "a move at zoom 12.0");
  is("a minute in which the browser stood still is not written as a picture that took a minute", said.slept.rests && said.slept.said.length === 2 && LINES[1][4] === "0.04");
  is("a slow move in the two seconds after the map has come onto the page writes no line, and one after that does", said.fresh.rests && said.fresh.said.length === 2 &&
    said.then.rests && said.then.said.length === 3 && LINES[2][1].startsWith("a zoom in from 1.0 to "));
  await page.close();

  // The opening: once for each start of the app. For the page checks the pretend Rust side says that it has been
  // shown, except at this address.
  page = await open({ width: 1440, height: 900 }, "#map-opening");
  const opens = (most = 8000) => page.waitForFunction(() => { const m = document.querySelector("atlas-orbits"); return m && m.opens && m.frame.intro < 1; }, null, { timeout: most }).then(() => true, () => false);
  // (the header comes to its full strength softly: a third of a second)
  const opened0 = () => page.waitForTimeout(500).then(() => page.evaluate(() => {
    const m = document.querySelector("atlas-orbits");
    return !m.opens && m.frame.intro === 1 && !document.body.classList.contains("map-opens") && [byId("top"), byId("bar"), m].every((one) => !one.getAttribute("style")) &&
      [byId("top"), byId("bar"), m.querySelector(".orbit-count")].every((one) => getComputedStyle(one).opacity === "1");
  }));
  is("the first time the map is on show the opening plays, and the header and the bar wait for its end", (await opens()) &&
    await page.evaluate(() => sessionStorage.getItem("map-opened") === "1" && [byId("top"), byId("bar")].every((one) => Number(getComputedStyle(one).opacity) < .1)));
  await page.waitForFunction(() => document.querySelector("atlas-orbits").frame.intro > .3, null, { timeout: 15000 }).catch(() => {});
  await shot(page, "orbits-opening");
  is("it ends by itself, and nothing of it is left on the page", (await page.waitForFunction(() => document.querySelector("atlas-orbits").frame.intro === 1, null, { timeout: 30000 }).then(() => true, () => false)) && (await opened0()) && await rests());
  await page.click("#go-library");
  await page.locator("#view .card").first().waitFor({ timeout: 5000 });
  await page.click("#go-orbits");
  await home().locator("canvas:not(.under)").waitFor({ timeout: 5000 });
  is("the next visit to the tab has no opening", await opened0());
  await page.reload();
  await home().locator("canvas:not(.under)").waitFor({ timeout: 8000 });
  is("nor have pages that are loaded anew while the app runs", await opened0());
  // The pages before the update that brings the opening knew none, and left no word that it had been shown.
  // A reload for an update keeps where the person was (updates.js): by that it is known from a start of the app.
  await page.evaluate(() => { keepPlace(); sessionStorage.removeItem("map-opened"); });
  await page.reload();
  await home().locator("canvas:not(.under)").waitFor({ timeout: 8000 });
  is("nor has the update that brings the opening itself, in the session in which it comes", (await opened0()) && await page.evaluate(() => Boolean(cameFrom) && sessionStorage.getItem("map-opened") === "1"));
  // The app is started again: the store of the session is empty. A press runs the opening out, and does nothing else.
  // `FAKE_USHERED`: how strong the header was made at each picture of the opening, and how far the opening was.
  // `FAKE_ENDED`: how strong the header and the bar are in the first picture after it.
  // `FAKE_TAILS`: how far the opening was when tails were first filled on the map's own canvas (a path of more
  // than one part). `FAKE_BARE`: whether that canvas had nothing on it in the picture before the clock started.
  await page.addInitScript(() => {
    window.FAKE_USHERED = [];
    new MutationObserver((changes) => {
      for (const one of changes) if (one.target.id === "top") window.FAKE_USHERED.push([Number(one.target.style.opacity), document.querySelector("atlas-orbits")?.frame.intro ?? -1]);
    }).observe(document, { subtree: true, attributes: true, attributeFilter: ["style"] });
    const pen = CanvasRenderingContext2D.prototype, parts = new WeakMap(), { beginPath, moveTo, fill } = pen;
    pen.beginPath = function () { parts.set(this, 0); return beginPath.call(this); };
    pen.moveTo = function (...where) { parts.set(this, (parts.get(this) || 0) + 1); return moveTo.apply(this, where); };
    pen.fill = function (...how) {
      const m = document.querySelector("atlas-orbits");
      if (window.FAKE_TAILS === undefined && m?.canvas === this.canvas && parts.get(this) > 1) window.FAKE_TAILS = m.frame.intro;
      return fill.apply(this, how);
    };
    const look = () => {
      const m = document.querySelector("atlas-orbits");
      if (m?.opens && m.frame.intro === 0 && window.FAKE_BARE === undefined) {
        const dots = m.canvas.getContext("2d").getImageData(0, 0, m.canvas.width, m.canvas.height).data;
        window.FAKE_BARE = !dots.some((part, at) => at % 4 === 3 && part);
      }
      if (m?.frame && window.FAKE_USHERED.length && !m.opens) window.FAKE_ENDED = ["top", "bar"].map((id) => getComputedStyle(document.getElementById(id)).opacity);
      else requestAnimationFrame(look);
    };
    requestAnimationFrame(look);
  });
  await page.evaluate(() => sessionStorage.removeItem("map-opened"));
  await page.reload();
  // (pressed once its first pictures have been drawn: a page that has only just been read draws none for a moment)
  const again = (await opens()) && await page.waitForFunction(() => document.querySelector("atlas-orbits").frame.intro > .03, null, { timeout: 15000 }).then(() => true, () => false);
  const pressedAt = await home().evaluate((m) => ({ far: m.frame.intro, tag: m.state.tag })), began = Date.now();
  await page.mouse.click(720, 450);
  const ranOut = await page.waitForFunction(() => document.querySelector("atlas-orbits").frame.intro === 1, null, { timeout: 15000 }).then(() => Date.now() - began, () => 1e9);
  is("at the next start it plays again, and a press runs it out", again && pressedAt.far < .6 && ranOut < (1 - pressedAt.far) * 3400 / 2 && (await opened0()) &&
    await home().evaluate((m, tag) => m.state.tag === tag && !window.FAKE_ASKED.some(([name]) => name === "queue_play"), pressedAt.tag));
  // The first time a browser draws the header and the bar costs it more than any picture after. That falls
  // before the opening's clock starts: they are on the page then, one part in 250 strong, and not at all from
  // the first picture that moves until they come in.
  const ushered = await page.evaluate(() => ({ all: window.FAKE_USHERED, ended: window.FAKE_ENDED, tails: window.FAKE_TAILS, bare: window.FAKE_BARE }));
  is("the header and the bar are drawn once, too faint to see, before anything of the opening moves", ushered.all.length > 2 && ushered.all[0][1] === 0 && ushered.all[0][0] > 0 && ushered.all[0][0] < .01 &&
    ushered.all.every(([strong, far]) => far === 0 || far >= .8 || strong === 0));
  // So does the first filling of tails, which costs a browser more than any after: a few are filled and wiped
  // off in the picture that stands before the clock starts, and that picture has nothing on the map's canvas.
  is("the first tails are filled before anything of the opening moves, and nothing of them is seen", ushered.tails === 0 && ushered.bare === true);
  is("run out, the header and the bar are there at once, and together", Boolean(ushered.ended) && ushered.ended.every((strong) => strong === "1"));
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.evaluate(() => sessionStorage.removeItem("map-opened"));
  await page.reload();
  await home().locator("canvas:not(.under)").waitFor({ timeout: 8000 });
  is("with less motion asked for there is no opening, now or later", (await opened0()) && await page.evaluate(() => sessionStorage.getItem("map-opened") === "1"));
  const calm = await aim();
  await page.mouse.move(calm.x, calm.y);
  await page.mouse.down();
  await page.waitForTimeout(450);
  const pulled = await home().evaluate((m) => m.frame.hand.held);
  await page.mouse.up();
  is("and a press lifts no song: it is a click", pulled === -1 && await home().evaluate((m, id) => m.frame.model.songs[m.state.tag].key === id, calm.id));
  await page.close();

  // A web view with no WebGL at all: the ground is drawn on plain layers.
  page = await open({ width: 1440, height: 900 }, "#map-no-webgl");
  await home().locator("canvas:not(.under)").waitFor({ timeout: 5000 });
  await rests();
  is("with no WebGL the map still has its ground, and rests", await home().evaluate((m) => [...m.querySelectorAll("canvas.under")].map((one) => Boolean(one.getContext("2d"))).join() === "true,true") &&
    (await tint(across * .58 + 120, down * .5 + 60, 50, 50)) > (await tint(4, 100, 50, 50)) + 12 && await rests(1000));
  await shot(page, "orbits-plain");
  await page.close();

  page = await open(WIDE, "#offline-map");
  await page.locator("atlas-orbits canvas:not(.under)").waitFor({ timeout: 5000 });
  is("a saved map opens offline with the queue paused and no online lookups", await shown(page, "no-line") &&
    await page.evaluate(() => !window.FAKE_ASKED.some(([n]) => ["song_keys", "player_press", "explore"].includes(n))));
  await page.close();

  page = await open(WIDE, "#large-map");
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.getByRole("button", {name: "Years", exact: true}).click();
  is("12,000 songs fit and reduced motion switches instantly", await page.locator("atlas-orbits").evaluate(m =>
    m.frame.px.length === 12000 && m.frame.order === 1 && m.frame.still && !m.frame.active));
  is("reduced motion zooms at once, with no bounce", await page.locator("atlas-orbits").evaluate(m => {
    const before = m.frame.cam.RS;
    m.canvas.dispatchEvent(new WheelEvent("wheel", { deltaY: -150, clientX: 600, clientY: 400, cancelable: true }));
    return Math.abs(m.frame.cam.RS / before - Math.exp(.24)) < .001 && !m.frame.active;
  }));
  await page.close();

  page = await open(WIDE, "#no-songs");
  is("an empty library has no example points", await page.locator("atlas-orbits").count() === 0 &&
    (await page.locator("#library-said").textContent()).includes("No playable songs"));
  // With no map there is no frame: what stands in the map's place stands at the top left under the header, not
  // in the corner of a frame that is not there.
  is("and what stands in the map's place stands at the top left under the header", await page.evaluate(() => {
    const box = byId("library-said").getBoundingClientRect(), top = byId("top").getBoundingClientRect();
    return getComputedStyle(byId("library-said")).position !== "fixed" && box.left < 100 && box.top >= top.bottom && box.top < top.bottom + 60;
  }));
  await page.click("#go-library");
  await page.waitForFunction(() => here.kind === "library" && shown, null, { timeout: 5000 }).catch(() => {});
  await page.click("#go-orbits");
  await page.waitForFunction(() => here.kind === "orbits" && shown, null, { timeout: 5000 }).catch(() => {});
  await now300(page);
  is("and says the same at the next visit", await page.locator("atlas-orbits").count() === 0 && await page.evaluate(() => byId("library-said").textContent === "No playable songs in this library yet." && !byId("library-said").classList.contains("is-wrong")));
  await page.close();

  page = await open({ width: 900, height: 600 });
  await page.click("#go-explore");
  is("transport, scale and knob fit at minimum size", await page.evaluate(() => {
    const bar = document.getElementById("bar");
    return bar.scrollWidth <= bar.clientWidth && ["volume", "love", "repeat", "seek", "toggle-queue"]
      .every(id => document.getElementById(id).offsetWidth > 0);
  }));
  await page.click("#toggle-queue");
  await page.waitForTimeout(600);
  is("queue collapses without clearing it", !(await shown(page, "side")) && (await page.locator("#queue-box .queue-row").count()) === 4);
  await page.click("#toggle-queue");
  is("queue reopens at the current song", await shown(page, "side") && (await page.locator("#queue-now .queue-title").innerText()) === "Undertow");
  await page.close();
  }

  if (part("queue")) {
  page = await open(WIDE);
  await page.click("#go-explore");
  await page.click("#toggle-queue");
  await page.click("#open-now");
  await page.locator("#words .is-now").waitFor({ timeout: 5000 });
  const LOSSY = { format: "MP3 44.1 kHz", mode: "Not bit-perfect", tone: "", more: "MP3 44.1 kHz → Scarlett Solo 44.1 kHz. Not bit-perfect: MP3 is a lossy codec." };
  await page.evaluate((signal) => window.FAKE_PLAYER({ by: "engine", at: 90, length: 217, signal }), LOSSY);
  await page.waitForFunction(() => wave.seconds === null && performance.now() - wave.since > 400, null, { timeout: 5000 });
  // How tall what is drawn is, and how bright, at a place between 0 and 1 of the song.
  const drawn = (place) => page.evaluate((place) => {
    const canvas = byId("wave"), pen = canvas.getContext("2d");
    const x = Math.floor((place * canvas.clientWidth) / 3) * 3;
    const dots = pen.getImageData(Math.floor((x * canvas.width) / canvas.clientWidth), 0, 1, canvas.height).data;
    const rows = Array.from({ length: canvas.height }, (unused, y) => dots[y * 4 + 3]);
    return { tall: rows.filter((seen) => seen > 100).length / canvas.height, bright: dots[Math.floor(canvas.height / 2) * 4] };
  }, place);
  const places = await Promise.all([0.1, 0.35, 0.615, 0.8].map(drawn));
  is("the player draws the waveform the engine measured", places[0].tall < 0.25 && places[1].tall > 0.65 && places[2].tall < 0.1 && places[3].tall > 0.65);
  is("what was heard is brighter than what is to come", places[1].bright > 220 && places[3].bright < 170);
  await shot(page, "waveform");
  await page.evaluate(() => window.FAKE_PLAYER({ length: 188 }, { at: 4 }));
  await now300(page);
  is("a song that has not arrived has a plain line and is asked about again", (await drawn(0.8)).tall < 0.1 &&
    await page.waitForFunction(() => window.FAKE_ASKED.filter(([n, data]) => n === "waveform" && data.id === "s-4").length >= 2, null, { timeout: 5000 }).then(() => true));
  const grown = (share) => page.evaluate((share) => { window.FAKE_WAVE = share; }, share)
    .then(() => page.waitForFunction((share) => (share === 1 ? wave.seconds === null : wave.seconds === 188 * share) && performance.now() - wave.since > 400, share, { timeout: 8000 }));
  await grown(0.4);
  const partly = await Promise.all([0.1, 0.35, 0.45, 0.8].map(drawn));
  is("what has arrived of a song is drawn, and the rest is still a line", partly[0].tall < 0.3 && partly[1].tall > 0.65 && partly[2].tall < 0.1 && partly[3].tall < 0.1);
  await shot(page, "waveform-arriving");
  await grown(0.7);
  is("more of it is drawn as more arrives", (await drawn(0.45)).tall > 0.65 && (await drawn(0.8)).tall < 0.1);
  await grown(1);
  const all4 = await Promise.all([0.1, 0.35, 0.45, 0.8].map(drawn));
  is("all of it is drawn in the end, and what was there stays where it was", all4[3].tall > 0.65 && Math.abs(all4[0].tall - partly[0].tall) < 0.1 && Math.abs(all4[1].tall - partly[1].tall) < 0.1);
  await page.evaluate(() => window.FAKE_PLAYER({}, { at: 3 }));
  await page.waitForTimeout(900);
  is("a song that can't be measured keeps the plain line and is asked about once", (await drawn(0.8)).tall < 0.1 &&
    await page.evaluate(() => window.FAKE_ASKED.filter(([n, data]) => n === "waveform" && data.id === "s-3").length === 1));
  await page.evaluate((signal) => window.FAKE_PLAYER({ length: 217, signal }, { at: 1 }), LOSSY);
  await page.click("#signal-path summary");
  is("a lossy signal names the codec and explains the verdict", (await page.locator("#mode").textContent()) === "Not bit-perfect" &&
    (await page.locator("#engine-readout").innerText()).includes("MP3 is a lossy codec"));
  await shot(page, "signal-path");
  await page.keyboard.press("Escape");
  is("Escape closes details and keeps Now playing", !(await shown(page, "engine-readout")) && await shown(page, "now"));
  await page.click("#now-album");
  await page.locator("#view .track").first().waitFor({ timeout: 5000 });
  is("the large cover opens the album without changing songs", !(await shown(page, "now")) &&
    (await page.locator("#title").innerText()) === "Undertow" && !(await shown(page, "side")));
  await page.close();

  // The queue: the song that plays on a card, and what comes after it.
  {
    page = await open(WIDE);
    await whole(page, "albums");
    await page.locator("#view .card").first().waitFor({ timeout: 5000 });
    const names = () => page.evaluate(() => [...document.querySelectorAll("#queue .queue-row:not(.is-gone)")].map((row) => `${row.firstElementChild.textContent} ${row.querySelector(".queue-title").textContent.split(" ")[0]}`).join());
    const asks = (name) => page.evaluate((wanted) => window.FAKE_ASKED.filter(([one]) => one === wanted).map(([, about]) => about), name);
    const row = (nth) => page.locator("#queue .queue-row:not(.is-gone)").nth(nth);
    const foot = () => page.locator("#queue-foot").innerText().then((text) => text.replace(/\s+/g, " "));
    is("the queue has the song that plays on a card, and under it the ones to come, from where they were played",
      (await page.locator("#queue-now .queue-title").innerText()) === "Undertow" && (await names()) === "3 Half,4 Carousel,5 A" && /^from\s+Paper Lanterns\s+2 of 5$/i.test(await page.locator("#queue .queue-part").innerText()) && (await page.locator("#queue-count").innerText()) === "5");
    is("its foot says how long is left and until when", /^\d+ min left until \d+:\d\d [AP]M$/.test(await foot()));
    is("the panel ends above the player bar, and its foot is on show", await page.evaluate(() => { const box = byId("queue-box").getBoundingClientRect(), last = byId("queue-foot").getBoundingClientRect(); return box.bottom <= byId("bar").getBoundingClientRect().top && last.bottom <= box.bottom + 1 && box.height > 500; }));
    await shot(page, "queue");
    await page.click("#queue-before");
    is("the songs before it come with a key, and go with it", (await names()) === "1 Opening,3 Half,4 Carousel,5 A" && (await page.locator("#queue .is-before-now").count()) === 1);
    await page.click("#queue-before");
    is("and the list is as it was", (await names()) === "3 Half,4 Carousel,5 A");
    await page.waitForTimeout(450);

    // A song is pulled to another place. The rows are the same ones after it, so no cover is asked for again.
    await page.evaluate(() => document.querySelectorAll("#queue .queue-row").forEach((one, at) => (one.mark = at)));
    const from = await row(0).boundingBox();
    await page.mouse.move(from.x + 120, from.y + 20);
    await page.mouse.down();
    await page.mouse.move(from.x + 120, from.y + 50, { steps: 4 });
    await page.mouse.move(from.x + 120, from.y + 20 + from.height * 1.8, { steps: 6 });
    await page.waitForTimeout(250);
    is("pulled down, a song goes with the pointer and the others make room", (await page.locator("#queue .is-held").count()) === 1 && await page.evaluate(() => [...document.querySelectorAll("#queue .queue-row")].map((one) => Math.sign(new DOMMatrixReadOnly(one.style.transform).m42)).join()) === "1,-1,-1");
    await shot(page, "queue-pulled");
    await page.mouse.up();
    await page.waitForTimeout(400);
    is("let go, it stays there, and nothing is played by it", (await names()) === "3 Carousel,4 A,5 Half" && JSON.stringify(await asks("queue_move")) === '[{"at":2,"to":4}]' && !(await asks("queue_jump")).length && !(await page.locator("#queue .is-held").count()) &&
      await page.evaluate(() => [...document.querySelectorAll("#queue .queue-row")].map((one) => `${one.mark}${one.style.transform}`).join()) === "1,2,0");
    const last = await row(2).boundingBox();
    await page.mouse.move(last.x + 120, last.y + 20);
    await page.mouse.down();
    await page.mouse.move(last.x + 120, last.y - 60, { steps: 6 });
    await page.keyboard.press("Escape");
    await page.mouse.up();
    await page.waitForTimeout(400);
    is("Esc puts it back", (await names()) === "3 Carousel,4 A,5 Half" && (await asks("queue_move")).length === 1);
    await row(2).locator(".queue-grip").focus();
    await page.keyboard.press("ArrowUp");
    await page.waitForTimeout(400);
    is("the arrows move it too, and the keyboard stays with it", (await names()) === "3 Carousel,4 Half,5 A" && await page.evaluate(() => document.activeElement.closest(".queue-row").dataset.at === "3" && document.activeElement.className.includes("queue-grip")));

    await row(1).hover();
    await row(1).getByRole("button", { name: /^More ·/ }).click();
    const says = () => page.locator(".edit-menu").innerText().then((text) => text.split("\n").filter(Boolean).join());
    is("a song's menu", (await says()) === "Play next,Add to playlist,Go to the album,Go to the artist,Song radio,Take out of the queue");
    await shot(page, "queue-menu");
    await page.getByRole("menuitem", { name: "Play next" }).click();
    await page.waitForTimeout(400);
    is("Play next puts it first", (await names()) === "3 Half,4 Carousel,5 A");
    await row(1).click({ button: "right" });
    is("the other button opens the same menu", (await says()).startsWith("Play next"));
    await page.keyboard.press("Escape");
    for (const [on, what] of [["#title", "its name"], ["#bar-artist", "the line under it"], ["#open-now", "its cover"]]) {
      await page.click(on, { button: "right" });
      is(`on the player bar it is the song's menu too: ${what}`, (await says()) === "Add to playlist,Go to the album,Go to the artist,Song radio,Take out of the queue");
      if (on === "#title") {
        await page.waitForTimeout(250);
        await shot(page, "queue-menu-bar");
        is("it stands above the bar, whole", await page.evaluate(() => { const menu = document.querySelector(".edit-menu").getBoundingClientRect(); return menu.left >= 8 && menu.top >= 8 && menu.bottom <= byId("bar").getBoundingClientRect().top; }));
      }
      await page.keyboard.press("Escape");
    }
    await page.click("#love", { button: "right" });
    is("but not on the heart", await page.evaluate(() => document.querySelector(".edit-menu").hidden));
    // Whether the browser would bring its own, with Back, Reload and Print.
    const browsers = (on) => page.evaluate((on) => document.querySelector(on).dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true })), on);
    is("the browser's own menu comes nowhere but in a field to type in", !(await browsers("#love")) && !(await browsers("#view")) && !(await browsers("#volume")) && (await browsers("#search")));
    is("and there cut, copy and paste are left alone", await page.evaluate(() => [..."xcva"].every((key) => byId("search").dispatchEvent(new KeyboardEvent("keydown", { key, ctrlKey: true, bubbles: true, cancelable: true })))));
    await row(2).hover();
    await row(2).getByRole("button", { name: /out of the queue$/ }).click();
    await page.waitForTimeout(400);
    is("the cross takes a song out, and the foot counts anew", (await names()) === "3 Half,4 Carousel" && (await page.locator("#queue-count").innerText()) === "4" && (await page.locator("#queue .is-gone").count()) === 0);

    // Clearing asks nothing, as there is a way back.
    await page.click("#queue-clear");
    await page.waitForTimeout(400);
    is("the bin clears what comes after the song, which stays", (await names()) === "" && (await page.locator("#queue-now .queue-title").innerText()) === "Undertow" && (await page.locator("#queue-cleared").innerText()).startsWith("2 songs cleared.") && await page.locator("#queue-clear").isDisabled());
    await shot(page, "queue-cleared");
    await page.click("#queue-undo");
    await page.waitForTimeout(400);
    is("Undo brings them back", (await names()) === "3 Half,4 Carousel" && !(await shown(page, "queue-cleared")));

    // The sleep timer.
    await page.click("#queue-sleep");
    is("the moon has the sleep timer", (await says()) === "After this song,In 15 minutes,In 30 minutes,In 45 minutes,In an hour");
    await page.getByRole("menuitem", { name: "In 30 minutes" }).click();
    await page.waitForTimeout(200);
    is("the foot says when the music stops", /^Stops in 30 min about \d+:\d\d [AP]M$/.test(await foot()) && await page.locator("#queue-sleep.is-on").isVisible());
    await page.click("#queue-sleep");
    await page.getByRole("menuitem", { name: "Switch it off" }).click();
    await page.click("#queue-sleep");
    await page.getByRole("menuitem", { name: "After this song" }).click();
    await page.waitForTimeout(200);
    is("or after this song", /^Stops after this song/.test(await foot()) && JSON.stringify((await asks("queue_sleep")).map(({ minutes }) => minutes)) === "[30,null,0]");
    await page.evaluate(() => window.FAKE_PLAYER({ goes: false, by: null }, { at: 2, sleep: null }));
    await page.waitForTimeout(300);
    is("when it is up the next song waits, on the bar and on the card", (await page.locator("#title").innerText()) === "Half Light" && /\/cover\/c-2\/400$/.test(await page.locator("#cover").getAttribute("src")) && (await page.locator("#queue-now .queue-title").innerText()) === "Half Light" && (await names()) === "4 Carousel" && (await page.locator("#play").getAttribute("aria-label")) === "Play");

    // Songs from here and there, and very many of them.
    const lineUp = (count, at, marks, more) => page.evaluate(async ([count, at, marks, more]) => {
      window.FAKE_QUEUE(count, at, (n) => (marks[n] ? { [marks[n]]: true } : {}), more);
      took(await tauri.core.invoke("queue"));
    }, [count, at, marks, more || {}]);
    await lineUp(8, 1, { 2: "added", 3: "added", 6: "auto", 7: "auto" });
    const heads = () => page.evaluate(() => [...document.querySelectorAll("#queue .queue-part")].map((head) => head.innerText.replace(/\s+/g, " ").toLowerCase()).join("|"));
    is("what was added by hand, where the rest is from, and autoplay each have a heading", (await heads()) === "added by you 2|from paper lanterns 2 of 4|autoplay songs that fit the last ones 2");
    await page.waitForTimeout(500);
    await shot(page, "queue-parts");
    await lineUp(12, 0, { 2: "added", 4: "added", 6: "added", 8: "added" }, { shuffle: true });
    is("songs that are all mixed up have one", (await heads()) === "next, all mixed 11");
    await lineUp(3000, 0, {});
    is("of a very long queue the first hundred are drawn", (await page.locator("#queue .queue-row:not(.is-gone)").count()) === 100 && (await page.locator("#queue .queue-rest").innerText()) === "and 2899 more songs");
    await page.evaluate(() => (byId("queue").scrollTop = byId("queue").scrollHeight));
    await page.waitForFunction(() => document.querySelectorAll("#queue .queue-row").length === 200, null, { timeout: 5000 });
    const stood = await page.evaluate(() => { byId("queue").scrollTop = 1500; const box = byId("queue").getBoundingClientRect().top; const one = [...document.querySelectorAll("#queue .queue-row")].find((row) => row.getBoundingClientRect().top >= box); return [one.dataset.song, one.getBoundingClientRect().top]; });
    await page.evaluate(() => window.FAKE_PLAYER({}, { at: 1 }));
    await page.waitForTimeout(400);
    is("more come when the end is near, and the next song leaves what is being looked at where it is", await page.evaluate(([id, top]) => Math.abs(document.querySelector(`#queue [data-song="${id}"]`).getBoundingClientRect().top - top) < 2, stood));
    await lineUp(3, 2, {});
    is("at the end of it the panel says what comes", /^Autoplay lines up songs/.test(await page.locator("#queue").innerText()) && !(await page.locator("#queue .queue-row:not(.is-gone)").count()));
    await page.click("#autoplay");
    is("and follows autoplay's key", await page.waitForFunction(() => byId("queue").innerText === "Nothing comes after this song.", null, { timeout: 5000 }).then(() => true, () => false));
    await page.click("#autoplay");
    await lineUp(5, 1, {});
    await page.locator("#queue .queue-part .link").click();
    await page.locator("#view .album-head").waitFor({ timeout: 5000 });
    is("the name of where they are from goes there", await page.evaluate(() => here.kind === "album" && here.id === "al-1"));
    await page.evaluate(() => go({ kind: "albums", order: "name" }));
    await page.locator("#queue button.queue-part-cover").click();
    await page.locator("#view .album-head").waitFor({ timeout: 5000 });
    is("and so does its cover", await page.evaluate(() => here.kind === "album" && here.id === "al-1"));
    await page.locator("#view").getByRole("button", { name: "Play", exact: true }).click();
    is("songs played from an album say so", await page.evaluate(() => { const { from } = window.FAKE_ASKED.filter(([one]) => one === "queue_play").pop()[1]; return from.kind === "album" && from.id === "al-1" && from.name && from.cover; }));
    await row(0).locator(".queue-song").click();
    is("a press on a song plays it", JSON.stringify(await asks("queue_jump")) === '[{"at":2}]' && (await page.locator("#title").innerText()) === "Half Light");
    await page.close();
  }
  }

  if (part("library")) {
  page = await open(WIDE);
  await page.click("#go-explore");
  is("Explore opens with the daily mix first", (await page.locator("#view h2").first().innerText()).toUpperCase() === "DAILY MIX" && (await page.locator("#go-explore.is-on").isVisible()));
  const box = async (at) => (await page.locator("#view .one-row").first().locator(".card").nth(at).boundingBox());
  is("albums stand in one row, as many as fit", (await box(3)).y === (await box(0)).y && await page.locator("#view .one-row").first().evaluate((row) => {
    const edge = row.getBoundingClientRect(), seen = [...row.children].map((one) => one.getBoundingClientRect()).filter((one) => one.top < edge.bottom - 1);
    return edge.height < 290 && seen.every((one) => one.top === edge.top) && edge.right - seen.at(-1).right < seen[0].width + 16;
  }));
  await shot(page, "explore");
  // The queue of the last run is there when the app opens, its current song on the bar and waiting.
  is("a queue brought back shows its current song and cover on the bar, and nothing plays", (await page.locator("#title").innerText()) === "Undertow" && /\/cover\/c-1\/400$/.test(await page.locator("#cover").getAttribute("src")) && !(await page.locator("#cover.is-missing").count()) && (await page.locator("#play").getAttribute("aria-label")) === "Play" && (await page.locator("#queue-now .queue-title").innerText()) === "Undertow");
  is("the record says where the queue came from", /5 songs brought back from the last run, at "Undertow"/.test(await page.locator("#log").textContent()));
  // Autoplay, its key in the queue's head, and the fit behind the key beside it.
  await page.click("#queue-fit");
  await page.waitForTimeout(350);
  const autoSet = () => page.evaluate(() => (window.FAKE_ASKED.filter(([name]) => name === "autoplay_set").pop() || [])[1]);
  const autoSaid = () => page.locator("#autoplay-said").innerText();
  is("autoplay starts on, with its slider at 70", (await page.locator("#autoplay.is-on").isVisible()) && (await page.locator("#autoplay-fit").inputValue()) === "70" && /fit the last ones \(close,/.test(await autoSaid()));
  await page.evaluate(() => window.FAKE_MORE_SONGS());
  is("songs that autoplay lined up stand under a heading of their own", (await page.locator("#queue .queue-row").count()) === 5 && (await page.locator("#queue .queue-row.is-auto").count()) === 2 && /^autoplay\s+Songs that fit the last ones\s+2$/i.test(await page.locator("#queue .queue-part.is-auto").innerText()) && (await page.locator("#queue-count").innerText()) === "7");
  await shot(page, "autoplay");
  const slide = (value, events) => page.locator("#autoplay-fit").evaluate((fit, [to, names]) => ((fit.value = to), names.forEach((name) => fit.dispatchEvent(new Event(name, { bubbles: true })))), [value, events]);
  await slide("30", ["input"]);
  is("while the slider moves only its number follows", (await page.locator("#autoplay-fit-said").innerText()) === "30" && (await autoSet()) === undefined);
  await slide("30", ["change"]);
  is("let go, the slider tells the Rust side", JSON.stringify(await autoSet()) === '{"on":true,"strength":30}' && /\(loose,/.test(await autoSaid()));
  await slide("0", ["input", "change"]);
  is("at 0 it says any song comes", /^Any songs from the library/.test(await autoSaid()));
  await page.click("#autoplay");
  is("the switch turns autoplay off and says so", JSON.stringify(await autoSet()) === '{"on":false,"strength":0}' && !(await page.locator("#autoplay.is-on").count()) && !(await page.locator("#autoplay-fit").isDisabled()) && /Autoplay is off/.test(await autoSaid()) && /Shuffle is by chance alone/.test(await autoSaid()));
  await slide("60", ["input", "change"]);
  is("the fit is shuffle's too: the slider works with autoplay off, and says what shuffle does", JSON.stringify(await autoSet()) === '{"on":false,"strength":60}' && /Shuffle keeps songs that fit together/.test(await autoSaid()));
  await page.click("#autoplay");
  is("and on again", (await page.locator("#autoplay.is-on").count()) === 1 && JSON.stringify(await autoSet()) === '{"on":true,"strength":60}');
  // Songs that mix into each other: the key beside autoplay's, and what comes of it under the song that plays.
  {
    const line = () => page.evaluate(() => (byId("queue-mixes").hidden ? "" : byId("queue-mixes").innerText.trim().replace(/\s+/g, " ")));
    const told = (mix, signal = { format: "FLAC 16/44.1", mode: "Bit-perfect", tone: "exact", more: "" }) => page.evaluate(([mix, signal]) => window.FAKE_PLAYER({ by: "engine", goes: true, at: 200, mix, signal }), [mix, signal]);
    is("songs do not mix until that is switched on", (await page.locator("#queue-mix").getAttribute("aria-pressed")) === "false" && (await line()) === "");
    await page.click("#queue-mix");
    is("the key switches it on, and the queue says what comes of it", (await page.locator("#queue-mix.is-on[aria-pressed=true]").count()) === 1 && (await line()) === "Goes into the next near its end" && / Both look for songs that mix first\.$/.test(await autoSaid()));
    await told({ words: "Mixes in on the beat", tempo: "124 → 126 BPM", on: false });
    is("once the engine knows how, the line says so, with the tempos", (await line()) === "Mixes in on the beat 124 → 126 BPM" && (await page.locator("#mode").textContent()) === "Bit-perfect");
    await shot(page, "mix");
    await told({ words: "Mixing", tempo: "124 → 126 BPM", on: true }, { format: "FLAC 16/44.1", mode: "Mixing", tone: "lab", more: "" });
    is("while it mixes the player says so, in the colour of what changes the sound", (await line()) === "Mixing 124 → 126 BPM" && (await page.locator("#mode").textContent()) === "Mixing" &&
      await page.evaluate(() => getComputedStyle(byId("mode")).color === "rgb(168, 184, 110)" && getComputedStyle(byId("queue-mixes-said")).color === "rgb(168, 184, 110)"));
    await shot(page, "mixing");
    await told({ words: "Comes in as this rings out", tempo: "", on: false });
    is("every line of it stands on one line", await page.evaluate(() => {
      const box = byId("queue-mixes"), says = byId("queue-mixes-said"), was = says.textContent, tall = box.offsetHeight;
      const all = ["Next on the album: no mix", "Goes into the next near its end", "Comes in as this rings out", "The web player does not mix songs", "Another sample rate next: no mix"].every((words) => ((says.textContent = words), box.offsetHeight === tall));
      says.textContent = was;
      return all && tall < 24;
    }));
    is("nothing of it hangs over the column", await page.evaluate(() => byId("queue-box").scrollWidth <= byId("queue-box").clientWidth && byId("queue-clear").getBoundingClientRect().right <= byId("queue-box").getBoundingClientRect().right - 10));
    await page.click("#queue-mix");
    is("and off again", (await page.locator("#queue-mix.is-on").count()) === 0 && (await line()) === "" && JSON.stringify(await page.evaluate(() => window.FAKE_ASKED.filter(([name]) => name === "queue_mix").map(([, data]) => data.on))) === "[true,false]");
    await page.evaluate(() => window.FAKE_PLAYER({ by: null, goes: false, at: 0, mix: null, signal: { format: "FLAC 24/44.1", mode: "Source", tone: "", more: "" } }));
  }
  // Now playing, with the lyrics: the cover on the bar opens it.
  const nowLines = () => page.locator("#words .word-line");
  await page.click("#open-now");
  await now300(page);
  is("the cover on the bar opens Now playing in the library's place", (await shown(page, "now")) && !(await shown(page, "library")) && (await page.locator("#now-title").innerText()).toUpperCase() === "UNDERTOW");
  is("the lyrics come as lines, the first one marked at the song's start", (await nowLines().count()) === 6 && (await page.locator("#words .is-now").innerText()) === "Paper boats on the tide");
  await page.evaluate(() => showSung(25000));
  is("the line being sung is marked as the song moves on, and the ones before it as sung", (await page.locator("#words .is-now").innerText()) === "The harbour lights are low" && (await page.locator("#words .is-sung").count()) === 2);
  await shot(page, "now-playing");
  is("the light of the sleeve fills the whole window, with no edge in it", await page.evaluate(() => {
    const light = byId("cover-light"), box = light.getBoundingClientRect(), clear = (id) => getComputedStyle(byId(id)).backgroundColor === "rgba(0, 0, 0, 0)";
    return getComputedStyle(light).visibility === "visible" && box.left <= -150 && box.top <= -150 && box.right >= innerWidth + 150 && box.bottom >= innerHeight + 150 &&
      clear("top") && clear("bar") && clear("now");
  }));
  await page.evaluate(() => (window.jumpTo = (seconds) => (window.JUMPED = seconds)));
  await nowLines().nth(4).click();
  is("a press on a line jumps the song to it", (await page.evaluate(() => window.JUMPED)) === 40 && (await page.locator("#words .is-now").innerText()) === "Carry me over");
  await page.locator("#words").dispatchEvent("wheel", { deltaY: 40 });
  is("scrolling the words by hand shows Follow", await shown(page, "now-follow"));
  await page.click("#now-follow");
  is("and Follow hides again", !(await shown(page, "now-follow")));
  // Words that are timed one by one.
  await page.evaluate(() => { nowSong({ id: "s-61", title: "Paper Boats", artist: "The Quiet Hours" }); });
  await now300(page);
  const sungTo = (ms) => page.evaluate((ms) => { showSung(ms); return [...document.querySelectorAll("#words .is-now .word-piece")].map((one) => `${one.textContent}${Number(one.style.getPropertyValue("--sung")).toFixed(1)}`).join(" "); }, ms);
  const dots = (ms) => sungTo(ms).then(() => page.evaluate(() => [...document.querySelectorAll("#words > .word-break.is-now i")].map((dot) => Number(dot.style.opacity)).join(" ")));
  is("before anybody sings three dots light up, one after the other", (await sungTo(0)) === "" && (await dots(0)) === "0.28 0.28 0.28" && (await dots(3500)) === "1 0.64 0.28" && (await dots(6400)).startsWith("1 1 0."));
  await page.evaluate(() => document.getAnimations().forEach((one) => one.effect.getComputedTiming().iterations !== Infinity && one.finish()));
  await shot(page, "now-dots");
  is("they stay where they are, and are gone when somebody sings", await page.evaluate(() => {
    const box = document.querySelector("#words > .word-break span"), high = box.parentElement.offsetHeight, size = () => new DOMMatrix(getComputedStyle(box).transform).a;
    const sizes = [100, 700, 1400, 6500, 6700, 6999].map((ms) => (showSung(ms - 60), showSung(ms), size()));
    return Math.abs(sizes[0] - sizes[2]) > 0.05 && sizes[5] < 0.05 && Math.max(...sizes) < 1.4 && box.parentElement.offsetHeight === high;
  }));
  is("a word fills while it is sung, piece by piece", (await sungTo(7600)) === "Pa1.0 per0.5 boats0.0 on0.0 the0.0 tide0.0");
  is("its pieces are one word, and the line reads as it is written", await page.evaluate(() => { const line = document.querySelector("#words .is-now"); return line.innerText === "Paper boats on the tide" && line.querySelectorAll(".word").length === 5 && line.getAttribute("aria-label") === "Paper boats on the tide"; }));
  is("the voice behind the lead is lit in its own time", (await sungTo(11500)) === "Hold1.0 on,1.0 hold1.0 on0.1 hold1.0 on0.7 to0.0 me0.0" && (await page.locator("#words .is-now .word-back").innerText()) === "hold on to me" && (await page.locator("#words .is-now .is-held.is-sounding").count()) === 1);
  // The list has to be told of one line's place before the next: a busy WebKit puts it back otherwise.
  await now300(page);
  is("the next line comes forward a moment before it is sung", (await sungTo(13700)).startsWith("Hold") && (await sungTo(13800)).startsWith("The0.0"));
  await page.evaluate(() => document.getAnimations().forEach((one) => one.effect.getComputedTiming().iterations !== Infinity && one.finish()));
  await shot(page, "now-words");
  is("the further a line is, the softer", await page.evaluate(() => {
    document.getAnimations().forEach((one) => one.effect.getComputedTiming().iterations !== Infinity && one.finish());
    // In the new look the words of a line are never blurred, only fainter.
    const clear = document.documentElement.classList.contains("is-refresh"), nodes = sungRows.slice(sungHead).map(({ node }) => node), rows = nodes.map((node) => getComputedStyle(node));
    return rows[0].opacity === "1" && rows[0].filter === "none" && rows.slice(1, 6).every((one, at) => Number(one.opacity) < Number(rows[at].opacity) && (one.filter === "none") === (clear && nodes[at + 1].matches("button")));
  }));
  is("the line being sung stands a third of the way down", await page.evaluate(() => { document.getAnimations().forEach((one) => one.effect.getComputedTiming().iterations !== Infinity && one.finish()); const box = byId("words").getBoundingClientRect(), row = sungRows[sungHead].node.getBoundingClientRect(); return Math.abs(row.top - box.top - box.height * 0.3) < 3; }));
  await sungTo(20500);
  is("the second singer stands at the other side", await page.evaluate(() => getComputedStyle(document.querySelector("#words .is-now")).textAlign === "right"));
  is("a writing with no spaces can still be broken into lines", (await sungTo(49000)).startsWith("夜1.0 の1.0 海0.5") && (await page.locator("#words .is-now > .word").count()) === 9);
  is("jumping back takes the light off again", (await sungTo(48080)).startsWith("夜0.2 の0.0 海0.0"));
  await page.locator("#words").dispatchEvent("wheel", { deltaY: 40 });
  is("scrolled by hand, every line is clear to read, and the song does not pull the list away", await page.evaluate(() => {
    const box = byId("words"), was = box.scrollTop;
    showSung(60000);
    document.getAnimations().forEach((one) => one.effect.getComputedTiming().iterations !== Infinity && one.finish());
    return box.scrollTop === was && sungRows.every(({ node }) => getComputedStyle(node).filter === "none" && (node.className.includes("word-break") || getComputedStyle(node).opacity === "1"));
  }));
  await page.click("#now-follow");
  is("Follow goes to the line being sung", await page.evaluate(() => !byId("words").classList.contains("is-read") && Math.abs(sungRows[sungHead].node.offsetTop - byId("words").scrollTop - byId("words").clientHeight * 0.3) < 2));
  // While the sound goes, a clock of the page's own runs between two answers of the engine.
  const run = await page.evaluate(async () => {
    const seen = [], began = performance.now(), was = [showSung, { ...playing }];
    showSung = (ms) => seen.push([performance.now() - began, ms - LIGHT_EARLY]);
    Object.assign(playing, { sound: "s-61", moves: true, settles: false, at: 10 });
    const beat = setInterval(() => { playing.at = 10 + (performance.now() - began) / 1000; drawTime(); }, 250);
    drawTime();
    await new Promise((done) => setTimeout(done, 1500));
    clearInterval(beat);
    playing.moves = false;
    await new Promise((done) => setTimeout(done, 100));
    const count = seen.length;
    await new Promise((done) => setTimeout(done, 200));
    const still = seen.length === count;
    [showSung, playing] = was;
    return { count, still, back: seen.some((one, at) => at && one[1] < seen[at - 1][1]), off: Math.max(...seen.map(([at, ms]) => Math.abs(ms - 10000 - at))) };
  });
  is(`the light goes evenly with the sound, never back, and rests while it is paused (${run.count} frames, ${Math.round(run.off)} ms off${run.back ? ", went back" : ""}${run.still ? "" : ", did not rest"})`, run.count > 15 && run.still && !run.back && run.off < 120);
  // Each frame costs, and a fast screen would have more than twice as many (Joey's PC, Dec 26). On a pretend one, a second long:
  // none is left out up to 100 a second, and of more every second or third one.
  const paces = await page.evaluate(() => [60, 75, 90, 100, 120, 144, 165, 240].map((hz) => {
    const was = [window.requestAnimationFrame, performance.now, [...due]], waiting = [];
    let now = 1000, drawn = 0;
    const draws = () => (drawn += 1, inStep(draws, 0));
    clearTimeout(beat.timer);
    due.clear();
    Object.assign(beat, { frame: 0, last: 0 });
    performance.now = () => now;
    window.requestAnimationFrame = (then) => waiting.push(then);
    inStep(draws, 0);
    for (let nth = 0; nth < hz; nth += 1) {
      now += 1000 / hz;
      for (const then of waiting.splice(0)) then(now);
    }
    delete performance.now;
    window.requestAnimationFrame = was[0];
    due.clear();
    Object.assign(beat, { frame: 0, last: 0 });
    for (const [does] of was[2]) inStep(does, 0);
    return drawn;
  }));
  is(`a fast screen has it drawn no more than 90 times a second, and no other one less often than it can (${paces})`, paces.slice(0, 4).join() === "60,75,90,100" && paces.slice(4).every((one) => one >= 60 && one <= 90));
  is("a word that rises goes on by itself when the music stops", await page.evaluate(async () => {
    const word = document.querySelector("#words .word"), move = word.animate([{ transform: "none" }, { transform: "none" }], 60);
    move.pause();
    rising.add({ move, from: performance.now() });
    letRise();
    return !rising.size && move.playState === "running";
  }));
  // The lines do not flicker (Joey, Dec 22). An answer of the engine's that comes late takes no line back.
  const late = await page.evaluate(async () => {
    const heads = [], began = performance.now(), was = [showSung, { ...playing }], real = showSung;
    lightJumps();
    showSung = (ms) => { real(ms); heads.push(sungHead); };
    Object.assign(playing, { sound: "s-61", moves: true, settles: false, at: 13 });
    let nth = 0;
    const beat = setInterval(() => { nth += 1; playing.at = 13 + (performance.now() - began) / 1000 - (nth % 2 ? 0 : 0.6); drawTime(); }, 250);
    drawTime();
    // A busy WebKit draws nothing for a while: the next line gets up to five seconds. The one after it is not until 20.
    for (let n = 0; n < 50 && (n < 19 || heads.at(-1) === heads[0]); n += 1) await new Promise((done) => setTimeout(done, 100));
    clearInterval(beat);
    [showSung, playing] = was;
    return { from: heads[0], to: heads.at(-1), back: heads.some((one, at) => at && one < heads[at - 1]) };
  });
  is(`a late answer of the engine's takes no line back (${JSON.stringify(late)})`, late.to === late.from + 1 && !late.back);
  const behind = await page.evaluate(() => {
    const was = [performance.now, { ...playing }];
    let now = 1000;
    performance.now = () => now;
    lightJumps();
    Object.assign(playing, { sound: "s-61", moves: true, settles: false });
    // Drawn four times a second, as words that wait for their next line, and every second answer is 0.6 s late.
    for (let nth = 0; nth < 20; nth += 1) {
      now = 1000 + nth * 250;
      playing.at = 13 + nth * 0.25 - (nth % 2 ? 0.6 : 0);
      sungAt();
    }
    const off = 13 + 19 * 0.25 - sungAt();
    delete performance.now;
    playing = was[1];
    lightJumps();
    return off;
  });
  is(`nor do late answers hold the light back more and more (${behind.toFixed(2)} s after five)`, Math.abs(behind) < 0.15);
  // Words that wait for their next line look at each answer when it comes. A quarter of a second later it would be old, and
  // the line late.
  const soon = await page.evaluate(async () => {
    const was = [sungStands, showSung, { ...playing }], wait = (ms) => new Promise((done) => setTimeout(done, ms)), seen = [];
    // Counted in frames of the web view: on a busy NAS one of them can take longer than a tenth of a second.
    let frames = 0, counts = requestAnimationFrame(function count() { frames += 1; counts = requestAnimationFrame(count); });
    sungStands = () => 60000;
    showSung = (ms) => seen.push([frames, ms - LIGHT_EARLY]);
    lightJumps();
    Object.assign(playing, { sound: "s-61", moves: true, settles: false, at: 13 });
    drawTime();
    for (let nth = 0; !seen.length && nth < 60; nth += 1) await wait(50);
    // A jump that was made somewhere else.
    const first = seen.length, asked = frames;
    playing.at = 40;
    drawTime();
    for (let nth = 0; seen.length === first && nth < 60; nth += 1) await wait(50);
    cancelAnimationFrame(counts);
    [sungStands, showSung, playing] = was;
    lightJumps();
    return { first, frames: seen.length > first ? seen[first][0] - asked : null, at: seen.length > first ? Math.round(seen[first][1]) : null };
  });
  is(`an answer of the engine's is looked at when it comes (${JSON.stringify(soon)})`, soon.first === 1 && soon.frames !== null && soon.frames <= 2 && soon.at >= 40000 && soon.at < 40100);
  // The sound is another song's than the one on show: the words stay as they are.
  is("the last song's words do not jump to their start while the next song comes", await page.evaluate(async () => {
    const was = { ...playing }, box = byId("words"), stood = sungHead;
    Object.assign(playing, { sound: "s-62", moves: false, at: 0 });
    drawTime();
    stepSung();
    await new Promise((done) => setTimeout(done, 80));
    const stands = sungHead;
    playing = was;
    // Not to the pixel: a busy WebKit puts a list back by itself after a line has moved it (seen in 5 of 16 runs, without
    // a word being lit anew). The start is at 0.
    return stood > 1 && stands === stood && box.scrollTop > 100;
  }));
  is("a song that is pressed has its words at their start, not where the last song was", await page.evaluate(async () => {
    const { songs, serials, at } = queue, heads = [], real = showSung;
    wordsOf.set("s-63", wordsOf.get("s-61"));
    Object.assign(playing, { sound: "s-61", moves: true, at: 20 });
    showSung = (ms) => { real(ms); heads.push(sungHead); };
    window.FAKE_PLAYER({ by: "engine", opening: true, moves: false }, { songs: [{ id: "s-63", title: "Paper Boats", artist: "The Quiet Hours" }], serials: [963], at: 0 });
    await new Promise((done) => setTimeout(done, 80));
    showSung = real;
    window.FAKE_PLAYER({ by: null, goes: false }, { songs, serials, at });
    nowSong({ id: "s-61", title: "Paper Boats", artist: "The Quiet Hours" });
    return heads.length > 0 && heads.every((one) => one === 0);
  }));
  // The pointer rests on the words while the lines go by under it.
  await page.mouse.move(700, 400);
  await page.mouse.move(702, 402);
  is("a line that is pointed at is clear", await page.evaluate(() => byId("words").classList.contains("is-pointed")));
  await sungTo(7600);
  await sungTo(13800);
  await page.waitForTimeout(900);
  is("a pointer that rests lights up no line in passing", await page.evaluate(() => byId("words").matches(":hover") && !byId("words").classList.contains("is-pointed") && sungRows.every(({ node }) => node.classList.contains("is-now") || getComputedStyle(node).opacity !== "1")));
  await page.locator("#words").dispatchEvent("wheel", { deltaY: 2 });
  is("a finger that only rests on the mouse does not stop them", !(await shown(page, "now-follow")));
  await sungTo(11500);
  is("the glow of a word that is held has no box around it", await page.evaluate(() => { const word = document.querySelector("#words .is-now .is-held.is-sounding"); return getComputedStyle(word).textShadow !== "none" && getComputedStyle(word.querySelector(".word-piece"), "::after").textShadow === "none"; }));
  // Two of its lines are in another script, and have how they sound under them.
  const until = (what) => page.waitForFunction(what, null, { timeout: 5000 }).then(() => true, () => false);
  const soundSeen = () => page.evaluate(() => { const one = document.querySelector("#words .is-now .word-sound"); return Boolean(one) && one.checkVisibility({ opacityProperty: true }); });
  const headAt = () => page.evaluate(() => { const box = byId("words"); return Math.round(document.querySelector("#words .is-now").getBoundingClientRect().top - box.getBoundingClientRect().top - box.clientHeight * 0.3); });
  is("how a line in another script sounds lights up with it", (await sungTo(50200)) === "夜1.0 の1.0 海1.0 を1.0 渡1.0 る0.5 紙0.0 の0.0 舟0.0 yoru1.0 no1.0 umi1.0 o1.0 wataru0.8 kami0.0 no0.0 fune0.0");
  is("it stands under it, smaller, and is not read out twice", await page.evaluate(() => {
    const line = document.querySelector("#words .is-now"), [word, sound] = [line.querySelector(".word"), line.querySelector(".word-sound")];
    return sound.getBoundingClientRect().top >= word.getBoundingClientRect().bottom - 2 && parseFloat(getComputedStyle(sound).fontSize) < parseFloat(getComputedStyle(word).fontSize) * 0.7 && line.getAttribute("aria-label") === "夜の海を渡る紙の舟" && document.querySelectorAll("#words .word-sound").length === 2;
  }));
  await page.waitForTimeout(900);
  await shot(page, "now-sounds");
  is("a key takes it away, for the next time too, and the line stays where it is", Math.abs(await headAt()) <= 1 && await (async () => {
    await page.click("#now-sound");
    return until(() => byId("words").classList.contains("no-sounds") && localStorage.getItem("now-sound") === "off" && byId("now-sound").getAttribute("aria-pressed") === "false");
  })() && !(await soundSeen()) && Math.abs(await headAt()) <= 1);
  await page.waitForTimeout(500);
  await shot(page, "now-sounds-off");
  await page.click("#now-sound");
  is("and brings it back", await until(() => localStorage.getItem("now-sound") === "on" && byId("now-sound").getAttribute("aria-pressed") === "true" && !document.querySelector("#words").getAnimations({ subtree: true }).some((one) => one.effect.getComputedTiming().iterations !== Infinity)) && (await soundSeen()) && Math.abs(await headAt()) <= 1);
  await page.evaluate(() => {
    wordsOf.set("s-70", { timing: "plain", lang: "", says: "These lyrics have no times, so they do not follow the song.", sound: true, lines: [{ at: null, end: null, text: "夜の海", sound: "yoru no umi" }, { at: null, end: null, text: "Paper boats" }] });
    nowSong({ id: "s-70", title: "A Song", artist: "Ines Duarte" });
  });
  await now300(page);
  is("words with no times have it too", await page.evaluate(() => { const [first, second] = document.querySelectorAll("#words p.word-line"); return first.innerText.replace(/\s*\n\s*/, "|") === "夜の海|yoru no umi" && !second.querySelector(".word-sound") && !byId("now-sound").hidden; }));
  await page.evaluate(() => nowSong({ id: "s-3", title: "Carousel", artist: "The Quiet Hours" }));
  await now300(page);
  is("a song in our letters has no key for it", !(await shown(page, "now-sound")));
  // One in another language can have what it means under its lines, too.
  await page.evaluate(() => {
    const line = (n, text, sound, english) => ({ from: n * 4000, at: n * 4000, end: n * 4000 + 3800, text, sound, english });
    wordsOf.set("s-71", { timing: "lines", lang: "", says: "", sound: true, english: true, english_by: "machine", lines: [line(0, "夜の海を渡る紙の舟", "yoru no umi o wataru kami no fune", "A paper boat that crosses the sea at night"), line(1, "Paper boats"), line(2, "君はもういない", "kimi wa mou inai", "You are not here any more")] });
    nowSong({ id: "s-71", title: "A Song", artist: "Ines Duarte" });
  });
  await now300(page);
  is("what a line means stands under how it sounds, and nothing says who made it", await page.evaluate(() => {
    const [first, second] = document.querySelectorAll("#words .word-line"), under = first.querySelector(".word-english");
    return under.textContent === "A paper boat that crosses the sea at night" && under.getBoundingClientRect().top >= first.querySelector(".word-sound").getBoundingClientRect().bottom - 1 && !second.querySelector(".word-english") && first.getAttribute("aria-label") === "夜の海を渡る紙の舟";
  }) && !/machine/i.test(await page.evaluate(() => byId("now-words").outerHTML)));
  await page.waitForTimeout(700);
  await shot(page, "now-english");
  await page.click("#now-english");
  is("its own key takes it away, and leaves how it sounds", await until(() => byId("words").classList.contains("no-english") && !byId("words").classList.contains("no-sounds") && localStorage.getItem("now-english") === "off" && getComputedStyle(document.querySelector("#words .word-english")).display === "none"));
  await page.click("#now-english");
  is("and brings it back", await until(() => localStorage.getItem("now-english") === "on" && getComputedStyle(document.querySelector("#words .word-english")).display !== "none"));
  await page.evaluate(() => nowSong({ id: "s-3", title: "Carousel", artist: "The Quiet Hours" }));
  await now300(page);
  is("and a song in English has no key for it", !(await shown(page, "now-english")));
  // It can still be in the making when the song begins, and comes while it plays.
  await page.evaluate(() => {
    const lines = (english) => [{ from: 0, at: 0, end: 3800, text: "夜の海", sound: "yoru no umi", ...(english && { english: "The sea at night" }) }, { from: 4000, at: 4000, end: 7800, text: "Paper boats" }];
    wordsOf.set("s-72", { timing: "lines", lang: "", says: "", sound: true, english_waits: true, lines: lines(false) });
    nowSong({ id: "s-72", title: "A Song", artist: "Ines Duarte" });
    window.ROW = document.querySelector("#words .word-line");
    const { core } = window.__TAURI__, real = core.invoke;
    core.invoke = async (name, ...given) => (name === "lyrics" ? { timing: "lines", lang: "", says: "", sound: true, english: true, english_by: "machine", lines: lines(true) } : real(name, ...given));
    return askUnder().finally(() => { core.invoke = real; });
  });
  is("English that is made while the song plays comes under its line, and the line stays where it is", await until(() => {
    const under = ROW.querySelector(".word-english");
    return ROW.isConnected && under && under.previousElementSibling.className === "word-sound" && under.textContent === "The sea at night" && UNDER.english.on && !byId("now-english").hidden && !byId("words").classList.contains("no-english");
  }));
  await page.evaluate(() => { nowSong({ id: "s-3", title: "Carousel", artist: "The Quiet Hours" }); });
  await now300(page);
  is("lyrics with no times are plain lines and say so", (await page.locator("#words p.word-line").count()) === 6 && /no times/.test(await page.locator("#now-said").innerText()));
  await page.evaluate(() => nowSong({ id: "s-4", title: "A Song", artist: "Ines Duarte" }));
  await now300(page);
  is("a song with no lyrics says so", (await nowLines().count()) === 0 && /no lyrics for this song/.test(await page.locator("#now-said").innerText()));
  await page.keyboard.press("Escape");
  is("Esc goes back to the library", (await shown(page, "library")) && !(await shown(page, "now")));
  is("and the light goes with it", await page.evaluate(() => getComputedStyle(byId("cover-light")).visibility === "hidden" && getComputedStyle(byId("top")).backgroundColor !== "rgba(0, 0, 0, 0)"));
  await page.click("#open-now");
  await page.click("#go-settings");
  is("the settings take its place", (await shown(page, "settings")) && !(await shown(page, "now")));
  await page.click("#open-now");
  is("and it takes the settings' place", (await shown(page, "now")) && !(await shown(page, "settings")));
  await page.click("#open-now");
  is("the cover closes it again", (await shown(page, "library")) && !(await shown(page, "now")));
  const queued = () => page.evaluate(() => window.FAKE_ASKED.filter(([name]) => name === "queue_play").pop());
  await page.getByRole("button", { name: "Play · Daily mix" }).click();
  is("Play plays the whole mix", (await queued())[1].songs.length === 30);
  is("there is no key for its songs: its name and its cover open it", !(await page.getByText("See the songs").count()) && (await page.locator("#view .album-head > .dial-key").count()) === 1);
  await page.locator("#view .album-head .open-name").click();
  await page.waitForTimeout(300);
  is("the mix has a page of its own", (await page.locator("#view .track").count()) === 30);
  await shot(page, "mix");
  const firstSong = () => page.locator("#view .track .track-title").first().innerText();
  const was = await firstSong();
  await page.getByRole("button", { name: "Get a new one" }).click();
  await page.waitForTimeout(300);
  is("another mix is another mix", (await firstSong()) !== was);
  await page.click("#back");
  await page.waitForTimeout(300);
  is("and Explore has the new one too", (await page.evaluate(() => here.marks[0])).endsWith(" m1"));
  await page.locator("#view .album-head > .dial-key").click();
  await page.waitForTimeout(300);
  is("a press on its cover opens it as well", await page.evaluate(() => here.kind === "mix"));
  await page.click("#back");
  await page.waitForTimeout(300);
  await whole(page, "albums");
  await page.waitForTimeout(300);
  is("the albums are on show", (await page.locator("#view .card").count()) === 60);
  is("no Keys box, name, address or sign-out", !/sign out|ts\.net|play or pause/i.test(await page.locator("body").innerText()));
  await shot(page, "albums");
  await page.locator("#library").evaluate((box) => (box.scrollTop = 700));
  await page.click("#go-settings");
  is("the settings take the library's place", (await shown(page, "settings")) && !(await shown(page, "library")));
  is("the settings hold the devices", (await page.locator("#sound-out option").allTextContents()).length === 3 && (await page.locator("#set-sound-out").innerText()).includes("Scarlett"));
  is("the Mac has no switch for exclusive mode", (await page.locator("#set-sound-alone").count()) === 0);
  await shot(page, "settings");
  await page.keyboard.press("Escape");
  is("Esc goes back to the library where it was", (await shown(page, "library")) && (await page.locator("#library").evaluate((box) => box.scrollTop)) === 700);
  await page.evaluate(() => window.FAKE_EMIT("open-settings"));
  is("the menu bar opens the settings", await shown(page, "settings"));
  await page.evaluate(() => window.FAKE_EMIT("open-settings"));
  is("the menu bar pressed again leaves them open", await shown(page, "settings"));
  await page.click("#back");
  is("Back closes the settings", await shown(page, "library"));
  await page.keyboard.press("Control+,");
  is("Ctrl and a comma opens the settings", await shown(page, "settings"));
  await page.fill("#search", "tall");
  await page.click("#search-go");
  await page.waitForTimeout(300);
  is("a search from the settings shows what was found", (await shown(page, "library")) && (await page.locator("#view .track").count()) === 8);
  await shot(page, "search");
  await page.locator("#view .card").first().click();
  await page.waitForTimeout(300);
  is("album transport offers Play, the heart, Play Next and Play Last in order", await page.locator(".release-actions button").evaluateAll(keys =>
    keys.map(key => key.getAttribute("aria-label")).join("/") === "Play/Loved. Press to take it back/Play Next/Play Last/Add to playlist/Album settings"));
  await shot(page, "album");
  // One song's own keys: they show when the row is pointed at or reached with the keyboard.
  const third = page.locator("#view .track").nth(2);
  const shows = (key) => key.evaluate((mini) => getComputedStyle(mini).opacity === "1");
  const added = () => page.evaluate(() => window.FAKE_ASKED.filter(([name]) => name === "queue_add").pop()[1]);
  const playCount = () => page.evaluate(() => window.FAKE_ASKED.filter(([name]) => name === "queue_play").length);
  await page.mouse.move(0, 0);
  is("a song's keys stay out of sight until it is pointed at", !(await shows(third.getByRole("button", { name: /^Next ·/ }))));
  const beforeHover = await third.locator(".track-time").boundingBox();
  await third.hover();
  is("album actions leave duration in place", (await third.locator(".track-time").boundingBox()).x === beforeHover.x);
  is("pointed at, a song shows Next, Queue and List", (await shows(third.getByRole("button", { name: /^Next ·/ }))) && (await shows(third.getByRole("button", { name: /^Add to queue ·/ }))) && (await shows(third.getByRole("button", { name: /^Add to playlist ·/ }))));
  await shot(page, "album-song-keys");
  const plays = await playCount();
  await third.getByRole("button", { name: /^Next ·/ }).click();
  let one = await added();
  is("Next lines up that one song right after the current one", one.next === true && one.songs.length === 1 && one.songs[0].title === (await third.locator(".track-title").innerText()) && /1 song added to the queue, to play next/.test(await page.locator("#library-said").innerText()));
  await third.getByRole("button", { name: /^Add to queue ·/ }).click();
  one = await added();
  is("Queue puts that one song at the end", one.next === false && one.songs.length === 1 && /1 song added to the queue\.$/.test(await page.locator("#library-said").innerText()));
  is("and neither starts it playing", (await playCount()) === plays);
  // Asked for again, only the light under the tabs tells of it.
  const placed = () => page.locator("#view .track").first().evaluate((row) => row.getBoundingClientRect().top);
  await page.evaluate(() => said("library-said", "", false));
  const stood = await placed(), light = page.evaluate(() => { const done = asking(); return new Promise((yes) => setTimeout(() => { yes(getComputedStyle(byId("asking")).opacity); done(); }, 700)); });
  const again = await page.evaluate(() => { refresh(); return byId("library-said").innerText; });
  is("asked for again, the page says nothing and stays where it is", again === "" && (await placed()) === stood);
  is("and a light runs along the line under the tabs", (await light) === "1");
  await page.waitForTimeout(300);
  is("  until the answer is there", await page.evaluate(() => getComputedStyle(byId("asking")).opacity) === "0");
  await third.hover();
  await third.getByRole("button", { name: /^Song radio ·/ }).click();
  await page.waitForFunction(() => queue.from && queue.from.kind === "radio");
  is("Song radio plays that song and lines up songs like it", await page.evaluate(() => { const [, told] = window.FAKE_ASKED.filter(([name]) => name === "song_radio").pop(), row = document.querySelectorAll("#view .track")[2]; return told.id === row.dataset.song && told.from.name === `${row.querySelector(".track-title").innerText} radio` && queue.songs.length === 26 && queue.at === 0; }));
  await shot(page, "song-radio");
  await page.evaluate(() => { window.FAKE_NO_RADIO = "Navidrome did not answer."; return songRadio({ id: "s-1", title: "One" }); });
  is("  and when it cannot, the queue stays and says why", await page.evaluate(() => { window.FAKE_NO_RADIO = null; return queue.songs.length === 26 && /did not answer/.test(byId("queue-said").innerText); }));
  await page.mouse.move(0, 0);
  await third.locator(".track-title").focus();
  is("the keys show from the keyboard too", await shows(third.getByRole("button", { name: /^Next ·/ })));
  await whole(page, "songs");
  await page.waitForTimeout(300);
  is("Songs shows the first hundred and how many there are", (await page.locator("#view .track").count()) === 100 && /4,287/.test(await page.locator("#where").innerText()));
  is("the key of the part on show is marked", await page.locator("#go-library.is-on").isVisible());
  const fact = (name) => page.locator(`#view .track >> nth=1 >> .is-song-${name} >> nth=0`).isVisible();
  is("at first the bitrate shows and the genres do not", (await fact("rate")) && !(await fact("genres")));
  await page.click("#shows");
  is("the menu has what this page can show and nothing else", (await page.locator("#shows-menu .menu-part").count()) === 1 && /^songs show/i.test(await page.locator("#shows-menu").innerText()) && (await page.locator("#shows-menu").getByRole("switch").count()) === 7);
  is("a switch that is on is filled, and one that is off is an outline with its name in grey", await page.evaluate(() => {
    const look = (at) => { const row = document.querySelectorAll("#shows-menu .switch-row")[at], box = row.querySelector(".switch"); return [box.checked, getComputedStyle(box).backgroundColor, getComputedStyle(row.firstChild).color, box.offsetWidth]; };
    const [off, on] = [look(0), look(2)];
    return !off[0] && on[0] && off[1] === "rgba(0, 0, 0, 0)" && on[1] !== off[1] && on[2] !== off[2] && on[3] === 38;
  }));
  for (const words of ["Genres", "BPM and key", "Plays", "Download size", "Year"]) {
    await page.locator("#shows-menu .menu-part").first().getByText(words, { exact: true }).click();
  }
  is("switched on, genres, tempo, plays and size show", (await fact("genres")) && (await fact("tempo")) && (await fact("plays")) && (await fact("size")));
  is("the key from Atlas is there", (await page.locator("#view .track .is-key").first().innerText()) === "F#m 11A");
  await shot(page, "songs-menu");
  await page.keyboard.press("Escape");
  is("Esc closes the menu", !(await shown(page, "shows-menu")));
  // (pressed where it is: once it is scrolled to, the next hundred come by themselves and it goes, see lists-steps.js)
  await page.locator("#view > .ma-btn").evaluate((key) => key.click());
  is("More adds the next hundred", await page.waitForFunction(() => document.querySelectorAll("#view .track").length === 200, null, { timeout: 5000 }).then(() => true, () => false));
  await page.locator("#view .track >> nth=150").click();
  const played = await page.evaluate(() => window.FAKE_ASKED.filter(([name]) => name === "queue_play").pop()[1]);
  is("a press lines up the songs on show and starts there", played.songs.length === 200 && played.at === 150);
  await page.locator("#library").evaluate((box) => (box.scrollTop = 0));
  await shot(page, "songs");
  await whole(page, "albums");
  await page.waitForTimeout(300);
  await page.click("#shows");
  is("on Albums it has what albums show", /^albums show/i.test(await page.locator("#shows-menu").innerText()) && (await page.locator("#shows-menu").getByRole("switch").count()) === 4);
  await shot(page, "albums-menu");
  for (const words of ["Genres", "Plays", "How many songs"]) {
    await page.locator("#shows-menu .menu-part").getByText(words, { exact: true }).click();
  }
  await page.keyboard.press("Escape");
  await shot(page, "albums-facts");
  await whole(page, "artists");
  await page.waitForTimeout(300);
  is("on Artists it has the photos", /^artists show\s+photos$/i.test((await page.locator("#shows").click(), await page.locator("#shows-menu").innerText()).trim()));
  await page.keyboard.press("Escape");
  await page.click("#go-history");
  await page.waitForTimeout(300);
  is("a page with nothing to choose has no Show", !(await shown(page, "shows")));
  await page.reload();
  await page.waitForTimeout(500);
  await whole(page, "albums");
  await page.waitForTimeout(300);
  is("what lists show is kept for the next time", await page.locator("#view .card .is-album-genres").first().isVisible());
  await page.close();

  // What there is to read about an album: three lines, all of it on a press, and the parts of an article closed.
  page = await open(WIDE);
  await page.evaluate(() => {
    const long = "It was written over a long winter in a house by the sea, and the band has said that the weather can be heard in it. ".repeat(4);
    window.FAKE_STORY = () => ({ facts: { since: "2009", group: true, from: "Oxford, England" }, parts: [
      { by: "Apple Music", text: [{ p: ["Their third, ", { i: "Night Bus" }, ", <b>is loud</b>. " + long] }, { p: ["Second paragraph."] }, { li: ["One point."] }, { li: ["Another."] }] },
      { by: "Wikipedia", page: "Night Bus (album)", url: "https://en.wikipedia.org/wiki/Night_Bus", text: [{ p: [long] }, { h2: "Background" }, { p: ["In the background. " + long] }, { h3: "Lyrics" }, { p: [long] }, { h2: "Reception" }, { p: ["Well received."] }] }] });
    return go({ kind: "album", id: "al-0" });
  });
  await now300(page);
  const storyIs = () => page.evaluate(() => {
    const box = document.querySelector(".story"), first = box.querySelector("p");
    return { lines: Math.round(first.offsetHeight / parseFloat(getComputedStyle(first).lineHeight)), high: box.offsetHeight, key: box.querySelector(".story-more").textContent,
      songs: document.querySelector(".album-songs").getBoundingClientRect().top, seen: [...box.querySelectorAll("p, li, summary")].filter((one) => one.checkVisibility()).length };
  });
  const closed = await storyIs();
  is("an album's page starts with three lines about it, and the songs stay in sight", closed.lines === 3 && closed.seen === 1 && closed.key === "Read more" && closed.songs < 620);
  is("a story is shown as words, never as HTML", await page.evaluate(() => !document.querySelector(".story b") && document.querySelector(".story p").textContent.includes("<b>is loud</b>") && document.querySelector(".story i").textContent === "Night Bus"));
  await shot(page, "album-story");
  await page.click(".story-more");
  await page.waitForTimeout(400);
  const opened1 = await storyIs();
  is("Read more shows all of it, says where it is from, and keeps the article's parts closed", opened1.high > closed.high * 2 && opened1.key === "Read less" && await page.evaluate(() => {
    const by = [...document.querySelectorAll(".story-by")].map((one) => one.textContent), parts = [...document.querySelectorAll(".story-part")];
    return by[0] === "From Apple Music" && by[1].includes("Night Bus (album)") && by[1].includes("CC BY-SA") && parts.length === 2 && parts.every((one) => !one.open) && document.querySelectorAll(".story ul li").length === 2;
  }));
  await page.locator(".story-part summary").first().click();
  is("a part of the article opens on a press", await page.evaluate(() => document.querySelector(".story-part").open && document.querySelector(".story-part h4").checkVisibility()));
  await shot(page, "album-story-open");
  await page.locator(".story-more").scrollIntoViewIfNeeded();
  await page.click(".story-more");
  await page.waitForTimeout(400);
  is("Read less goes back to three lines, with their start in sight", (await storyIs()).lines === 3 && await page.evaluate(() => document.querySelector(".story").getBoundingClientRect().top >= 0));
  await page.evaluate(() => go({ kind: "artist", id: "ar-2" }));
  await page.locator(".sleeve-light.is-lit").waitFor({ timeout: 5000 });
  is("an artist has a story too, and since when and from where", await page.evaluate(() => document.querySelector(".artist-page .story p").textContent.startsWith("Their third") && document.querySelector(".artist-facts").textContent === "Formed 2009  //  Oxford, England"));
  await page.evaluate(() => { window.FAKE_STORY = () => new Promise((done) => setTimeout(() => done({ parts: [{ by: "Apple Music", text: [{ p: ["Late words."] }] }] }), 900)); return go({ kind: "album", id: "al-1" }); });
  const early = await page.evaluate(() => shown && document.querySelectorAll(".album-songs .track").length > 5 && !document.querySelector(".story"));
  await page.waitForTimeout(1100);
  is("a page doesn't wait for a slow story, which comes when it is there", early && await page.evaluate(() => document.querySelector(".story p").textContent === "Late words." && !document.querySelector(".story-more")));
  await page.evaluate(() => { window.FAKE_STORY = () => { throw "Atlas can't be reached."; }; return go({ kind: "album", id: "al-2" }); });
  is("a story that can't be had leaves the page as it was, with a line in What happened", await page.evaluate(() => !document.querySelector(".story") && document.querySelectorAll(".album-songs .track").length > 5 && byId("log").textContent.includes("Atlas can't be reached.")));
  await page.close();
  }

  // The lyrics in the queue's place, by a key on the player bar.
  if (part("side")) {
  page = await open(WIDE);
  {
    const until = (what, of) => page.waitForFunction(what, of, { timeout: 5000 }).then(() => true, () => false);
    const lit = () => page.evaluate(() => [byId("toggle-words").getAttribute("aria-pressed"), byId("toggle-queue").getAttribute("aria-expanded")].join());
    await page.click("#go-explore");
    await now300(page);
    is("the queue is at the right, and its key says so", (await lit()) === "false,true" && (await shown(page, "queue-box")) && !(await shown(page, "words-box")));
    await page.click("#toggle-words");
    is("the Lyrics key puts the lyrics in its place", await until(() => document.querySelectorAll("#words-box .word-line").length === 6 && !byId("queue-box").checkVisibility()) && (await lit()) === "true,false" && (await shown(page, "library")));
    await page.evaluate(() => { showSung(25000); document.getAnimations().forEach((one) => one.effect.getComputedTiming().iterations !== Infinity && one.finish()); });
    is("they follow the song there, a third of the way down", await page.evaluate(() => {
      const box = byId("words").getBoundingClientRect(), row = document.querySelector("#words .is-now").getBoundingClientRect(), side = byId("words-box").getBoundingClientRect();
      return document.querySelector("#words .is-now").innerText === "The harbour lights are low" && Math.abs(row.top - box.top - box.height * 0.3) < 3 && box.height > 400 && box.bottom <= side.bottom && row.right <= side.right;
    }));
    await now300(page);
    await shot(page, "words-side");
    await whole(page, "albums");
    await now300(page);
    is("and stay on another tab", (await shown(page, "words-box")) && (await page.locator("#words .is-now").innerText()) === "The harbour lights are low");
    await page.evaluate(() => nowSong({ id: "s-61", title: "Paper Boats", artist: "The Quiet Hours" }));
    is("the next song's come by themselves", await until(() => document.querySelectorAll("#words-box .is-by-word").length > 3));
    await page.evaluate(() => nowSong(current()));
    await until(() => document.querySelectorAll("#words-box .word-line").length === 6);
    await page.click("#open-now");
    await page.waitForTimeout(500);
    is("in Now playing they are in the middle, once, and the queue makes room", await page.evaluate(() => byId("now-words").parentElement === byId("now") && !byId("side").checkVisibility({ visibilityProperty: true }) && byId("now").getBoundingClientRect().right > innerWidth - 80) && (await lit()) === "true,false");
    await shot(page, "words-now");
    await page.click("#toggle-words");
    await page.waitForTimeout(500);
    is("there the same key brings the queue back beside them", (await shown(page, "queue-box")) && (await shown(page, "words")) && (await lit()) === "false,true");
    await page.click("#toggle-words");
    await page.waitForTimeout(500);
    await page.click("#open-now");
    await now300(page);
    is("closed, Now playing leaves them at the right", (await shown(page, "words-box")) && await page.evaluate(() => byId("now-words").parentElement === byId("words-box") && document.querySelectorAll("#words .word-line").length === 6) && (await lit()) === "true,false");
    await page.click("#toggle-queue");
    is("the Queue key puts the queue back", (await shown(page, "queue-box")) && !(await shown(page, "words-box")) && (await lit()) === "false,true");
    await page.click("#toggle-queue");
    await page.waitForTimeout(500);
    await page.click("#toggle-words");
    await page.waitForTimeout(500);
    is("with nothing at the right the lyrics open there", (await shown(page, "words-box")) && (await lit()) === "true,false");
    await page.click("#toggle-words");
    await page.waitForTimeout(500);
    is("and the key takes them away again, as it was", (await lit()) === "false,false" && !(await page.evaluate(() => byId("side").checkVisibility({ visibilityProperty: true }))));
    await page.click("#go-orbits");
    await page.waitForTimeout(400);
    await page.click("#toggle-words");
    await page.waitForTimeout(600);
    is("they open beside the map too", (await shown(page, "words-box")) && await page.evaluate(() => document.querySelectorAll("#words-box .word-line").length === 6 && document.querySelector("atlas-orbits").getBoundingClientRect().right <= byId("side").getBoundingClientRect().left + 1));
    await shot(page, "words-map");
    await page.setViewportSize({ width: 900, height: 600 });
    await page.click("#go-explore");
    await page.waitForTimeout(400);
    is("the bar has room for its keys in a small window", await page.evaluate(() => byId("bar").scrollWidth <= byId("bar").clientWidth && byId("toggle-queue").getBoundingClientRect().right <= innerWidth && byId("wave").clientWidth > (document.documentElement.classList.contains("is-refresh") ? 60 : 100)));
    await shot(page, "words-small");
  }
  await page.close();

  // Who made the song that plays, everything of one of them, and how artists are connected.
  page = await open(WIDE);
  {
    const until = (what, of) => page.waitForFunction(what, of, { timeout: 5000 }).then(() => true, () => false);
    const lit = () => page.evaluate(() => [...["toggle-words", "toggle-people"].map((id) => byId(id).getAttribute("aria-pressed")), byId("toggle-queue").getAttribute("aria-expanded")].join());
    const asked = (what) => page.evaluate((name) => window.FAKE_ASKED.filter(([one]) => one === name).length, what);
    await page.click("#go-explore");
    await now300(page);
    is("nobody is asked for before somebody looks", (await lit()) === "false,false,true" && (await asked("who_made")) === 0 && !(await shown(page, "people-box")));
    await page.click("#toggle-people");
    is("the Credits key puts who made the song in the queue's place, by what they did", await until(() => document.querySelectorAll("#people .person-row").length === 5) && (await lit()) === "false,true,false" && !(await shown(page, "queue-box")) && await page.evaluate(() => {
      const rows = [...document.querySelectorAll("#people .person-row")], box = byId("people-box").getBoundingClientRect();
      return byId("people-song").textContent === "Undertow · Tall Houses" && byId("people-count").textContent === "5" && [...document.querySelectorAll("#people h3")].map((one) => one.textContent).join() === "Performed by,Produced by,Recorded and mixed by" &&
        rows[0].innerText.split("\n").filter(Boolean).join("|") === "Kit Moran|126 songs|Lead vocals, guitar, writer" && rows.every((row) => row.getBoundingClientRect().right <= box.right) && box.height > 400;
    }));
    is("with their photo, or a sign, and no number for who is on this one alone", await until(() => document.querySelector("#people .person-row .face.is-seen img")) && await page.evaluate(() => {
      const rows = [...document.querySelectorAll("#people .person-row")];
      return !rows[1].querySelector("img") && rows[1].querySelector(".face svg").checkVisibility() && rows[2].querySelector(".person-top .ma-data").textContent === "";
    }));
    await page.waitForTimeout(500);
    await shot(page, "credits-side");
    await whole(page, "albums");
    await now300(page);
    is("another tab leaves them, and asks no more", (await shown(page, "people-box")) && (await asked("who_made")) === 1);
    await page.evaluate(() => { queue = { ...queue, at: 2 }; nowSong(current()); });
    is("the next song's people come by themselves", await until(() => byId("people-song").textContent.startsWith("Half Light") && document.querySelectorAll("#people .person-row")[2].textContent.includes("Guest 2")));
    await page.evaluate(() => { window.FAKE_PEOPLE = () => ({ people: 0, parts: [] }); queue = { ...queue, at: 3 }; nowSong(current()); });
    is("a song nobody is named for says so", await until(() => byId("people-said").textContent.startsWith("Nobody is named for this song yet")) && await page.evaluate(() => !document.querySelector("#people .person-row") && byId("people-count").textContent === ""));
    await page.evaluate(() => { window.FAKE_PEOPLE = () => { throw "Atlas can't be reached."; }; queue = { ...queue, at: 4 }; nowSong(current()); });
    is("and so does one that can't be asked for", await until(() => byId("people-said").textContent.includes("Atlas can't be reached.") && byId("log").textContent.includes("credits: could not be asked for")));
    await page.evaluate(() => { window.FAKE_PEOPLE = null; queue = { ...queue, at: 1 }; nowSong(current()); });
    // From the lyrics to the credits and back to the queue.
    await page.click("#toggle-words");
    is("the lyrics take their place", (await shown(page, "words-box")) && !(await shown(page, "people-box")) && (await lit()) === "true,false,false");
    await page.click("#toggle-people");
    is("and they the lyrics'", (await shown(page, "people-box")) && !(await shown(page, "words-box")) && (await lit()) === "false,true,false");
    await page.click("#toggle-people");
    is("the same key puts the queue back", (await shown(page, "queue-box")) && (await lit()) === "false,false,true");
    await page.click("#toggle-people");
    await page.click("#open-now");
    await page.waitForTimeout(700);
    is("in Now playing they stand beside the lyrics", (await shown(page, "people-box")) && (await shown(page, "words")) && (await lit()) === "false,true,false" && await page.evaluate(() => byId("now-words").getBoundingClientRect().right <= byId("side").getBoundingClientRect().left && document.querySelectorAll("#people .person-row").length === 5));
    await shot(page, "credits-now");
    await page.click("#toggle-words");
    await page.waitForTimeout(500);
    is("there the Lyrics key leaves the lyrics alone", (await lit()) === "true,false,false" && !(await page.evaluate(() => byId("side").checkVisibility({ visibilityProperty: true }))));
    // On Now playing the credits are in the menu with the three dots, and not on the bar.
    is("the dots stand in front of the brush, and the whole screen is last", await page.evaluate(() => [...document.querySelectorAll("#now-words > .line > .ma-icon")].map((key) => key.id).join() === "now-sound,now-english,now-more,now-look,now-room"));
    const menu = () => page.locator(".edit-menu .edit-row").allInnerTexts().then((rows) => rows.join(" | "));
    await page.click("#now-more");
    is("the three dots there lead to the artist, the album, a playlist and the credits", (await menu()) === "Go to the artist | Go to the album | Add to playlist | Song credits" && !(await page.locator("#toggle-people").isVisible()));
    await shot(page, "now-more");
    await page.locator(".edit-row", { hasText: "Add to playlist" }).click();
    is("Add to playlist opens the list of them with their covers, over Now playing", await until(() => document.querySelector(".ask-list.has-covers .cover") && nowIsOpen()));
    await page.keyboard.press("Escape");
    is("Esc closes the list and leaves Now playing", await until(() => !byId("ask").open && nowIsOpen()));
    await page.click("#now-more");
    await page.locator(".edit-row", { hasText: "Song credits" }).click();
    await page.waitForTimeout(500);
    is("Song credits puts them beside the lyrics", (await shown(page, "people-box")) && (await shown(page, "words")));
    await page.setViewportSize({ width: 900, height: 600 });
    await page.waitForTimeout(400);
    is("every key over the lyrics fits in the smallest window, with all of them there", await page.evaluate(() => {
      const all = ["now-follow", "now-sound", "now-english"].map(byId), were = all.map((one) => one.hidden), words = byId("now-words").getBoundingClientRect();
      for (const one of all) one.hidden = false;
      const fits = [...document.querySelectorAll("#now-words > .line > *")].every((one) => one.getBoundingClientRect().right <= words.right + 1);
      all.forEach((one, at) => (one.hidden = were[at]));
      return fits;
    }));
    await page.setViewportSize(WIDE);
    await page.waitForTimeout(300);
    await page.click("#now-more");
    is("and the menu can close them again", (await menu()).endsWith("Close Song credits"));
    await page.locator(".edit-row", { hasText: "Close Song credits" }).click();
    await page.waitForTimeout(500);
    is("which it does", !(await shown(page, "people-box")));
    await page.click("#now-more");
    await page.locator(".edit-row", { hasText: "Go to the album" }).click();
    is("Go to the album does that, and the credits have their key again", await until(() => !nowIsOpen() && here.kind === "album" && here.id === current().album_id && byId("toggle-people").checkVisibility() && byId("now-more").checkVisibility() === false));
    await page.click("#open-now");
    await page.click("#now-more");
    await page.locator(".edit-row", { hasText: "Go to the artist" }).click();
    is("and Go to the artist that", await until(() => !nowIsOpen() && here.kind === "artist" && here.id === current().artist_id));
    await page.click("#open-now");
    await page.click("#now-more");
    await page.locator(".edit-row", { hasText: "Song credits" }).click();
    await page.waitForTimeout(500);

    // Everything of one person.
    await page.locator("#people .person-row").first().click();
    is("a press on a name opens a page with everything of theirs", await until(() => !nowIsOpen() && document.querySelectorAll(".person-album").length === 2 && document.querySelector(".sleeve-light.is-lit")) && await page.evaluate(() => {
      const rows = [...document.querySelectorAll(".person-songs .track")];
      return document.querySelector(".person-hero .artist-name").textContent === "Kit Moran" && document.querySelector(".person-did").textContent === "Lead vocals, guitar, writer" && document.querySelector(".person-hero .ma-data").textContent === "8 songs  //  2 releases" &&
        rows.length === 8 && rows[1].querySelector(".track-artist").textContent === "Drums" && document.querySelector(".person-album .link").textContent === "Glass Harbour" && byId("go-library").classList.contains("is-on");
    }));
    await page.waitForTimeout(900);
    is("what they did fits beside each song", await page.evaluate(() => [...document.querySelectorAll(".person-songs .track")].every((row) => {
      const [title, did, time] = [".track-name", ".track-artist", ".track-time"].map((one) => row.querySelector(one).getBoundingClientRect());
      return did.width > 120 && title.right <= did.left + 1 && did.right <= time.left && time.right <= row.getBoundingClientRect().right && did.bottom <= row.getBoundingClientRect().bottom + 1;
    })));
    await shot(page, "person");
    await page.locator(".person-songs").nth(1).locator(".track").nth(1).click();
    await now300(page);
    is("a press on a song plays all of theirs from there", await page.evaluate(() => {
      const [, { songs, at, from }] = window.FAKE_ASKED.filter(([name]) => name === "queue_play").at(-1);
      return songs.length === 8 && at === 6 && from.kind === "person" && from.name === "Kit Moran" && fromPlace(from).kind === "person";
    }));
    await page.evaluate(() => (scroller().scrollTop = 99999));
    await now300(page);
    is("who they made songs with is at the end", await page.evaluate(() => [...document.querySelectorAll(".person-grid .person-row")].map((one) => one.querySelector(".small").textContent).join() === "9 songs together,5 songs together,1 song together"));
    await shot(page, "person-end");
    await page.locator(".person-grid .person-row").first().click();
    await until(() => document.querySelector(".person-hero .artist-name").textContent === "Jo Brandt");
    is("somebody without a photo has their name alone, and no way to an artist's page is offered", await page.evaluate(() => !document.querySelector(".person-hero .face") && !document.querySelector(".person-hero .ma-btn")));
    await page.click("#back");
    is("Back leads to the one before", await until(() => document.querySelector(".person-hero .artist-name").textContent === "Kit Moran"));
    await page.setViewportSize({ width: 900, height: 600 });
    await page.waitForTimeout(400);
    is("in the smallest window nothing hangs out, and the bar has room for its four keys", await page.evaluate(() => {
      const edge = view.getBoundingClientRect().right + 1, bar = byId("bar");
      return view.scrollWidth <= view.clientWidth && [...document.querySelectorAll(".person-page :is(.track, .artist-name, .person-album-head)")].every((one) => one.getBoundingClientRect().right <= edge) &&
        bar.scrollWidth <= bar.clientWidth && byId("toggle-queue").getBoundingClientRect().right <= innerWidth && byId("wave").clientWidth > (document.documentElement.classList.contains("is-refresh") ? 60 : 100);
    }));
    await page.evaluate(() => (scroller().scrollTop = 0));
    await shot(page, "person-small");
    await page.setViewportSize(WIDE);
    await page.evaluate(() => (scroller().scrollTop = 0));
    await page.locator(".person-hero .ma-btn").click();

    // An artist's page: who they are connected with, and through whom.
    is("an artist's page ends with who they are connected with", await until(() => document.querySelectorAll(".connected-one").length === 2) && await page.evaluate(() => {
      const [one, two] = document.querySelectorAll(".connected-one"), said = (card) => [...card.querySelectorAll(".connected-by")].map((by) => [...by.children].map((part) => part.textContent).join(": ")).join("|");
      return document.querySelector(".artist-page").lastElementChild.classList.contains("connected") && one.querySelector(".artist-card-name").textContent === "Mira Vale" && one.textContent.endsWith("and 2 more") &&
        said(one) === "Kit Moran: 14 songs here, 25 there|Jo Brandt: 1 song here, 3 there" && said(two) === "Sam Oduya: On 1 of their songs|Ana Lenz-Hartmann: On 1 song here";
    }));
    await page.evaluate(() => (scroller().scrollTop = 99999));
    is("with the photos of the Artists tab", await until(() => document.querySelector(".connected .photo-of.is-lit img")));
    await page.waitForTimeout(700);
    await shot(page, "connected");
    await page.locator(".connected-by").first().click();
    is("a press on who connects them opens theirs", await until(() => here.kind === "person" && document.querySelector(".person-hero")));
    await page.evaluate(() => { window.FAKE_CONNECTED = () => { throw "Atlas can't be reached."; }; return go({ kind: "artist", id: "ar-2" }); });
    await now300(page);
    is("without Atlas the artist's page is as it was", await page.evaluate(() => !document.querySelector(".connected") && document.querySelectorAll(".artist-page .card").length === 8 && byId("log").textContent.includes("Who an artist is connected with")));
    await page.evaluate(() => { window.FAKE_NO_PERSON = true; return go({ kind: "person", id: "p-9" }); });
    is("somebody who is gone says so", await page.evaluate(() => byId("library-said").textContent.includes("any more")));
    // Another version of the pages finds the credits where they were.
    is("the credits are kept when the pages change", await page.evaluate(() => { keepPlace(); return JSON.parse(sessionStorage.getItem(PLACE)).looks.includes("side-people"); }));
  }
  await page.close();
  }

  // How two artists are connected.
  if (part("chain")) {
  page = await open(WIDE);
  {
    const until = (what, of) => page.waitForFunction(what, of, { timeout: 5000 }).then(() => true, () => false);
    const names = (where) => page.evaluate((where) => [...document.querySelectorAll(where)].map((one) => one.textContent).join(), where);
    const chains = () => page.evaluate(() => window.FAKE_ASKED.filter(([name]) => name === "chain").map(([, data]) => data));
    await page.click("#go-explore");
    is("Explore has the two of the day, and not who is between them", await until(() => { const band = document.querySelector(".chain-band"); return band && !band.hidden; }) &&
      (await names(".chain-tease-name")) === "Tall Houses,The Quiet Hours" && (await page.locator(".chain-tease i").count()) === 3 && await chains().then((all) => all.length === 1 && all[0].whole === false && /^\d{4}-\d\d-\d\d$/.test(all[0].luck)));
    await page.locator(".chain-tease").scrollIntoViewIfNeeded();
    await now300(page);
    await shot(page, "chain-explore");
    await page.evaluate(() => (window.FAKE_CHAIN_SLOW = true));
    await page.locator(".chain-tease").click();
    is("a press leads to them, and it says what it is at", await until(() => document.querySelector(".chain-told .small")?.textContent.startsWith("Going through")) && await page.evaluate(() => here.kind === "chain" && byId("go-explore").classList.contains("is-on")));
    await until(() => document.querySelectorAll(".chain-step .track").length === 4);
    await page.evaluate(() => (window.FAKE_CHAIN_SLOW = false));
    is("everyone from the one to the other stands under each other", (await names(".chain-who .artist-card-name")) === "Tall Houses,Kit Moran,Oskar Lind,Jo Brandt,The Quiet Hours" && (await page.locator(".chain-told .small").count()) === 0);
    is("with a song at every step, whose it is and what they did", (await names(".chain-step .track-artist")) === "Kit Moran · Lead vocals, electric guitar, writer,Kit Moran · Guest,Jo Brandt · Drums,Jo Brandt · Mixing" && (await names(".chain-way .ma-label")) === "3 people between");
    is("their faces are on the line between the two", await until(() => document.querySelectorAll(".chain-line > .artist-card").length === 3 && document.querySelector(".chain-line .face.is-seen") && document.querySelector(".chain-end .photo-of.is-lit")) && await page.evaluate(() => {
      const [one, other] = document.querySelectorAll(".chain-end .photo"), line = document.querySelector(".chain-line").getBoundingClientRect(), a = one.getBoundingClientRect(), b = other.getBoundingClientRect();
      return Math.abs(a.width - a.height) < 1 && a.right <= line.left + 1 && line.right <= b.left + 1 && Math.abs((line.top + line.bottom) / 2 - (a.top + a.bottom) / 2) < 8;
    }));
    await page.waitForTimeout(900);
    await shot(page, "chain");
    await page.evaluate(() => (scroller().scrollTop = 99999));
    await now300(page);
    await shot(page, "chain-steps");
    is("what they did stands under each song's name, and fits", await page.evaluate(() => [...document.querySelectorAll(".chain-step .track")].every((row) => {
      const [title, did, time] = [".track-title", ".track-artist", ".track-time"].map((one) => row.querySelector(one).getBoundingClientRect()), box = row.getBoundingClientRect();
      return did.width > 60 && title.bottom <= did.top + 1 && Math.abs(title.left - did.left) < 1 && did.right <= time.left && time.right <= box.right && did.bottom <= box.bottom + 1;
    })));
    await page.locator(".chain-step .track").nth(2).click();
    await now300(page);
    is("a press on a song plays the chain from there", await page.evaluate(() => {
      const [, { songs, at, from }] = window.FAKE_ASKED.filter(([name]) => name === "queue_play").at(-1), place = fromPlace(from);
      return songs.length === 4 && at === 2 && from.name === "Tall Houses to The Quiet Hours" && place.kind === "chain" && place.id === "ar-1 ar-3";
    }));
    const sign = (name) => page.locator(`.chain-keys [data-sign="${name}"]`);
    await sign("again").click();
    is("another way is another chain between the same two", await until(() => document.querySelectorAll(".chain-step .track").length === 3) && await chains().then((all) => all.at(-1).from === "ar-1" && all.at(-1).seen.length === 1 && all.at(-1).seen[0].join() === "p-0,p-4,p-1"));
    is("one that goes over who only mixed says so", (await names(".chain-told .small")).includes("recorded, mixed or mastered"));
    await sign("again").click();
    is("after the last one the first comes back", await until(() => document.querySelectorAll(".chain-step .track").length === 4) && await page.evaluate(() => here.seen.length === 0));

    // Another artist at one end.
    await page.evaluate(() => (scroller().scrollTop = 0));
    await page.locator(".chain-end.is-to .chain-pick").click();
    is("a press on one of the two opens the artists, ready to type", await until(() => document.querySelectorAll(".chain-name").length === 39 && document.activeElement === document.querySelector(".chain-menu .field")) && await page.evaluate(() => window.FAKE_ASKED.filter(([name]) => name === "chain_ends").at(-1)[1].other === "ar-1"));
    is("whom nothing links stands apart and can't be pressed", await page.evaluate(() => {
      const all = [...document.querySelectorAll(".chain-name")];
      return all.filter((one) => one.disabled).length === 16 && all.findIndex((one) => one.disabled) === 23 && [...document.querySelectorAll(".chain-list .ma-label")].some((one) => one.textContent === "Nobody links these with Tall Houses yet") &&
        all[0].textContent === "Mira ValeDirectly" && all[1].textContent === "Oskar Lind2 between" && document.querySelector(".chain-name.is-on .chain-name-words").textContent === "The Quiet Hours";
    }));
    await now300(page);
    is("the list stands over the picture, its key in sight, and the page stays where it was", await until(() => {
      const [list, end, key, room] = [".chain-menu", ".chain-end.is-to", ".chain-end.is-to .chain-change", "#library"].map((one) => document.querySelector(one).getBoundingClientRect());
      return Math.abs(list.top - end.top) < 2 && Math.abs(list.right - end.right) < 2 && list.bottom <= key.top && list.top >= room.top && scroller().scrollTop === 0 && scroller().scrollLeft === 0 && document.querySelector(".chain-list").clientHeight > 200;
    }));
    await shot(page, "chain-pick");
    await page.keyboard.type("beyonce");
    is("what is typed finds a name without its accents", (await names(".chain-name:not([hidden]) .chain-name-words")) === "Beyoncé");
    await page.fill(".chain-menu .field", "zzz");
    is("and says when there is none", await page.locator(".chain-list .small").isVisible() && !(await page.locator(".chain-list .ma-label").isVisible()));
    await page.keyboard.press("Escape");
    is("Esc closes it", await page.evaluate(() => !document.querySelector(".chain-menu") && document.activeElement.classList.contains("chain-pick")));
    await page.locator(".chain-end.is-to .chain-pick").click();
    await until(() => document.querySelectorAll(".chain-name").length === 39);
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("Enter");
    is("the arrows and Enter pick one", await until(() => !document.querySelector(".chain-menu") && document.querySelector(".chain-end.is-to .artist-card-name").textContent === "Oskar Lind") && await page.evaluate(() => here.id === "ar-1 ar-2"));
    await page.evaluate(() => (scroller().scrollTop = 180));
    await page.locator(".chain-end.is-from .chain-change").click();
    await until(() => document.querySelectorAll(".chain-name").length === 39);
    is("where the page was a little further down, what is typed is in sight", await until(() => { const field = document.querySelector(".chain-menu .field").getBoundingClientRect(); return field.top >= scroller().getBoundingClientRect().top && scroller().scrollLeft === 0; }));
    await page.mouse.click(640, 690);
    is("a press beside it closes it", await page.evaluate(() => !document.querySelector(".chain-menu")));
    await sign("shuffle").click();
    await now300(page);
    is("two others are drawn with a press", await chains().then((all) => all.at(-1).from === null && all.at(-1).to === null && all.at(-1).luck.startsWith("0.")));

    // Nothing links them, and no answer.
    await page.evaluate(() => go({ kind: "chain", id: "ar-1 ar-4" }));
    is("two nobody links yet say so, and can be changed", await until(() => document.querySelector(".chain-told .small")?.textContent.startsWith("Nobody links Tall Houses and Ines Duarte yet")) && await page.evaluate(() => !document.querySelector(".chain-step, .chain-line > *") && document.querySelectorAll(".chain-pick").length === 2 && !document.querySelector('.chain-keys [data-sign="play"]')));
    await page.waitForTimeout(600);
    await shot(page, "chain-none");
    await page.evaluate(() => { window.FAKE_CHAIN = () => { throw "Atlas can't be reached."; }; return go({ kind: "chain", id: "" }); });
    is("no answer is said", await until(() => document.querySelector(".chain-told .is-wrong")?.textContent === "Atlas can't be reached."));
    await page.evaluate(() => { window.FAKE_CHAIN = null; return refresh(); });
    is("and asked for again when the page is", await until(() => document.querySelectorAll(".chain-step .track").length === 4));

    // From an artist's page.
    await page.evaluate(() => go({ kind: "artist", id: "ar-2" }));
    await until(() => document.querySelector(".connected .ma-btn"));
    await page.locator(".connected .ma-btn").click();
    is("an artist's page leads to it, with the list open for the other one", await until(() => here.kind === "chain" && document.querySelector(".chain-end.is-to .chain-menu")) && await chains().then((all) => all.at(-1).from === "ar-2" && all.at(-1).to === null));
    await page.keyboard.press("Escape");
    // Names that are long, or written in other signs, and five people between.
    await page.evaluate(() => {
      const plain = { from: { id: "ar-1", name: "The World Is a Beautiful Place & I Am No Longer Afraid to Die" }, to: { id: "ar-3", name: "草東沒有派對" }, between: 5 };
      const ways = ["m-1", "p-0", "p-1", "p-2", "p-3", "p-4", "m-3"].map((id, n) => ({ id, name: [plain.from.name, "Kit Moran", "Jo Brandt", "A Producer With A Very Long Name Indeed Of Somewhere", "Ana Lenz-Hartmann", "Wren", plain.to.name][n], photo: null, songs: 3, artist: n === 0 ? "ar-1" : n === 6 ? "ar-3" : null }));
      const song = queue.songs[4];
      window.FAKE_CHAIN = ({ whole }) => (whole ? { ...plain, people: ways, through: ways.slice(1, -1).map((one) => one.id), more: true, links: ways.slice(1).map((one, n) => ({ song: n === 3 ? null : { ...song, id: `lo-${n}` }, who: n ? 0 : 1, did: "Lead vocals, electric guitar, keyboards, string arranger, writer, producer, engineer", desk: false })) } : { ...plain, people: [], links: [], through: [], more: false });
      return go({ kind: "chain", id: "" });
    });
    is("a song that can't be had leaves its step in words", await until(() => document.querySelectorAll(".chain-step").length === 6) && (await names(".chain-step > .small")).endsWith("The song can't be fetched right now."));
    const fits = () => page.evaluate(() => {
      const edge = view.getBoundingClientRect().right + 1;
      return view.scrollWidth <= view.clientWidth && [...document.querySelectorAll(":is(.chain-page, .chain-band) :is(.track, .artist-card, .chain-way, .chain-change, .chain-tease-name, .chain-dots)")].every((one) => one.getBoundingClientRect().right <= edge);
    });
    is("long names and five people between fit", await fits());
    await page.waitForTimeout(700);
    await shot(page, "chain-long");
    await page.setViewportSize({ width: 900, height: 600 });
    await page.waitForTimeout(400);
    is("in the smallest window too", await fits());
    await shot(page, "chain-long-small");
    await page.evaluate(() => go({ kind: "explore" }));
    await until(() => document.querySelector(".chain-band:not([hidden])"));
    await page.locator(".chain-tease").scrollIntoViewIfNeeded();
    await now300(page);
    is("and on Explore", await fits());
    await shot(page, "chain-explore-long");
    await page.evaluate(() => { window.FAKE_CHAIN = null; return go({ kind: "chain", id: "ar-1 ar-3" }); });
    await until(() => document.querySelectorAll(".chain-step .track").length === 4);
    await page.waitForTimeout(400);
    is("in the smallest window nothing hangs out", await page.evaluate(() => {
      const edge = view.getBoundingClientRect().right + 1;
      return view.scrollWidth <= view.clientWidth && [...document.querySelectorAll(".chain-page :is(.track, .artist-card, .chain-way)")].every((one) => one.getBoundingClientRect().right <= edge);
    }));
    await shot(page, "chain-small");
    await page.setViewportSize(WIDE);
  }
  await page.close();
  }

  // The Artists tab: everyone with a photo, by letter.
  if (part("artists")) {
  page = await open(WIDE);
  {
    const until = (what, of) => page.waitForFunction(what, of, { timeout: 5000 }).then(() => true, () => false);
    await whole(page, "artists");
    is("everyone has a card with their name and how much there is of them", await until(() => document.querySelectorAll(".artist-card").length === 27) && await page.evaluate(() => {
      const card = document.querySelector(".artist-card");
      return card.querySelector(".artist-card-name").textContent === "A Mira Vale" && card.querySelector(".ma-data").textContent === "1 release" && card.getAttribute("title") === null;
    }));
    is("photos and covers come in, and a sign for who has neither", await until(() => [0, 1].every((at) => { const one = document.querySelectorAll(".artist-card")[at].querySelector(".photo-of.is-lit img"); return one && one.src.includes("/look/") && one.src.endsWith(".jpg"); })
      && document.querySelectorAll(".artist-card")[2].querySelector(".photo-of.is-cover.is-lit .photo-behind") && document.querySelectorAll(".artist-card")[3].querySelector(".photo.is-none")));
    is("only those near what is on show have asked for theirs", await page.evaluate(() => { const near = document.querySelectorAll(".artist-card.is-near").length; return near >= 12 && near < 27; }));
    is("the first of a letter carries it, and there is a row of them", await page.evaluate(() => [...document.querySelectorAll(".photo-letter")].map((one) => one.textContent).join() === "A,B,C" && [...document.querySelectorAll(".letter")].map((one) => one.textContent).join() === "A,B,C"));
    await page.waitForTimeout(600);
    await shot(page, "artists");
    await page.locator(".letter").nth(2).click();
    is("a letter goes to its first artist, and the row stays in sight", await until(() => {
      const row = document.querySelector(".letters").getBoundingClientRect(), box = byId("library").getBoundingClientRect();
      const first = document.querySelector('.artist-card[data-letter="C"]').getBoundingClientRect();
      return Math.abs(row.top - box.top) < 2 && first.top >= row.bottom - 1 && first.top < row.bottom + 40;
    }));
    await page.waitForTimeout(500);
    await shot(page, "artists-letter");
    // A picture that is picked by hand is there once it is picked, on the page that is kept for Back too.
    await page.locator(".artist-card").nth(18).click();
    await now300(page);
    await page.evaluate(() => { window.FAKE_PHOTOS = { "ar-0": { cover: "al-9" } }; photosChanged(); });
    await page.click("#back");
    is("a new pick is on the card when you come back", await until(() => { const one = [...document.querySelectorAll('.artist-card[data-artist="ar-0"]')].at(-1).querySelector(".photo-of.is-lit img:last-child"); return one && one.src.includes("/cover/al-9/"); }));
    is("and who has which photo was asked for twice", await page.evaluate(() => window.ASKED_PHOTOS === 2));
    // The plain list.
    await page.click("#shows");
    await page.locator("#shows-menu").getByText("Photos", { exact: true }).click();
    is("without photos it is the list of names", await until(() => !document.querySelector(".artist-card") && document.querySelectorAll("#view .name").length === 27 && document.querySelectorAll("#view .ma-label").length === 3));
    await page.keyboard.press("Escape");
    await shot(page, "artists-names");
    await page.reload();
    await page.waitForTimeout(500);
    await whole(page, "artists");
    is("which is kept, and asks for no photos", await until(() => document.querySelectorAll("#view .name").length === 27) && await page.evaluate(() => !window.ASKED_PHOTOS));
    await page.click("#shows");
    await page.locator("#shows-menu").getByText("Photos", { exact: true }).click();
    is("and they come back", await until(() => document.querySelectorAll(".artist-card").length === 27));
    // Nothing to be had: the names are there all the same.
    await page.evaluate(() => { window.FAKE_PHOTOS = "none"; photosKnown.all = null; here.marks = []; return refresh(); });
    is("without the photos the names are there, and What happened says why", await until(() => document.querySelectorAll(".artist-card").length === 27 && byId("log").textContent.includes("artists: the photos could not be asked for")));
    await page.setViewportSize({ width: 900, height: 700 });
    await page.waitForTimeout(400);
    is("in a small window nothing hangs out", await page.evaluate(() => view.scrollWidth <= view.clientWidth && [...document.querySelectorAll(".artist-card")].every((one) => one.getBoundingClientRect().right <= view.getBoundingClientRect().right + 1)));
    await shot(page, "artists-small");
  }
  await page.close();

  // An artist's page: the colours of the sleeves over the whole window, the name, and the releases.
  page = await open(WIDE);
  await whole(page, "artists");
  await now300(page);
  await page.locator("#view .artist-card").first().click();
  await page.locator(".sleeve-light.is-lit").waitFor({ timeout: 5000 });
  await page.waitForTimeout(900);
  is("an artist's page has the name large, and the releases by kind with their years", await page.evaluate(() => {
    const name = document.querySelector(".artist-name"), kinds = [...document.querySelectorAll(".artist-kind h3")].map((one) => one.textContent);
    return name.textContent === "Tall Houses" && parseFloat(getComputedStyle(name).fontSize) > 120 && kinds[0] === "Albums" && kinds.length > 1 &&
      document.querySelector(".artist-page .card .small").textContent === "2006" && /8 releases .* 80 songs/.test(document.querySelector(".artist-hero .ma-data").textContent);
  }));
  is("its light covers the window behind everything, in colours from the sleeves", await page.evaluate(() => {
    const light = document.querySelector(".sleeve-light"), box = light.getBoundingClientRect();
    return box.width === innerWidth && box.height === innerHeight && light.querySelectorAll("canvas").length === 5 &&
      getComputedStyle(byId("top")).backgroundColor === "rgba(0, 0, 0, 0)" && document.elementFromPoint(innerWidth - 3, innerHeight / 2) !== light &&
      document.querySelector(".artist-page").style.getPropertyValue("--tint").startsWith("rgb(");
  }));
  await shot(page, "artist");
  const picked = (sleeve) => page.evaluate(async (sleeve) => {
    window.FAKE_SLEEVE = sleeve;
    const { found } = await coverColours([`only-${sleeve.join()}`]);
    return found.map(({ hue }) => Math.round(hue * 360));
  }, sleeve);
  const red = await picked(["#ffffff", "#d8231f"]);
  is("a white sleeve with red on it is a red one", red.length === 1 && red[0] > 15 && red[0] < 45);
  const two = await picked(["#1f4fd8", "#ffd400"]);
  is("a blue and yellow sleeve gives both", two.length === 2 && two.some((hue) => hue > 245 && hue < 280) && two.some((hue) => hue > 75 && hue < 110));
  is("a sleeve in black and white has no colour, and its page is lit all the same", (await picked(["#101010", "#e8e8e8"])).length === 0);
  }
  // Words can be read on the light of any sleeve: the brightest dot behind each kind of small words, with the
  // words themselves taken away, against the colour the words are in.
  const readable = async (sleeve, words, bare = "") => {
    const spots = await page.evaluate((words) => words.map(([one, least]) => {
      const thing = document.querySelector(one), box = thing.getBoundingClientRect();
      return { one, least, colour: getComputedStyle(thing).color, x: Math.round(box.x), y: Math.round(box.y), w: Math.max(1, Math.round(box.width)), h: Math.max(1, Math.round(box.height)) };
    }), words);
    await page.addStyleTag({ content: "#page > :not(.rest), .bar, .side > * > *, .where, .artist-page, .release, .story-place, .tracks { opacity: 0 !important; transition: none !important; }" + bare }).then((tag) => tag.evaluate((one) => (one.id = "bare")));
    const picture = (await page.screenshot()).toString("base64");
    await page.evaluate(() => byId("bare").remove());
    return page.evaluate(async ({ picture, spots, sleeve }) => {
      const bitmap = await createImageBitmap(new Blob([Uint8Array.from(atob(picture), (one) => one.charCodeAt(0))]));
      const canvas = Object.assign(document.createElement("canvas"), { width: bitmap.width, height: bitmap.height }), pen = canvas.getContext("2d");
      pen.drawImage(bitmap, 0, 0);
      const bright = (...dots) => dots.map((part) => (part / 255 <= 0.03928 ? part / 3294.6 : ((part / 255 + 0.055) / 1.055) ** 2.4)).reduce((sum, part, at) => sum + part * [0.2126, 0.7152, 0.0722][at], 0);
      const by = bitmap.width / innerWidth;
      return spots.map(({ one, least, colour, x, y, w, h }) => {
        const dots = pen.getImageData(x * by, y * by, w * by, h * by).data;
        let most = 0;
        for (let at = 0; at < dots.length; at += 16) most = Math.max(most, bright(dots[at], dots[at + 1], dots[at + 2]));
        return { sleeve: sleeve.join(" "), one, least, clear: Math.round(((bright(...colour.match(/\d+/g).slice(0, 3).map(Number)) + 0.05) / (most + 0.05)) * 10) / 10 };
      });
    }, { picture, spots, sleeve });
  };
  if (part("artists")) {
  const seen = [];
  const white = (kind) => ({ still: { f: "white.webp", w: 1600, h: 900, kind }, logo: { f: "logo.webp", w: 600, h: 200 } });
  for (const [sleeve, dressed] of [[["#ffffff", "#ffe600"]], [["#ffe600", "#00e5ff"]], [["#00ff66", "#ffffff"]], [["#ffffff", "#f2f2f2"]], [["#ff5ad0", "#ff9000"]], [["#ffe600", "#ffffff"], white("wide")], [["#ffffff", "#ffd400"], white("photo")]]) {
    await page.evaluate(async ([sleeve, dressed]) => {
      window.FAKE_SLEEVE = sleeve;
      window.FAKE_LOOK = dressed;
      coloursKept.clear();
      await go({ kind: "albums", order: "name" }, false);
      await go({ kind: "artist", id: `ar-${sleeve.join()}` }, false);
    }, [sleeve, dressed]);
    await page.locator(".sleeve-light.is-lit").waitFor({ timeout: 5000 });
    if (dressed) await page.locator(".artist-stage.is-lit").waitFor({ timeout: 5000 });
    await page.waitForTimeout(900);
    seen.push(...await readable(sleeve, [["#go-library", 4.5], ["#where", 4.5], [".artist-name", 3], [".artist-hero .ma-data", 4.5], [".artist-page .card .small", 4.5], [".queue-song .small", 4.5], [".bar-by", 4.5]]));
  }
  const dim = seen.filter(({ clear, least }) => clear < least);
  if (dim.length) console.log(`     too dim: ${dim.map(({ sleeve, one, clear }) => `${one} on ${sleeve} ${clear}`).join("; ")}`);
  is("small words can be read on the light of any sleeve", seen.length === 49 && !dim.length);
  // An album's page stands in the light of its own cover, and is read as well.
  const onAlbum = [];
  await page.evaluate(() => {
    window.FAKE_LOOK = null;
    window.FAKE_STORY = () => ({ parts: [{ by: "Apple Music", text: [{ p: ["A loud album. ".repeat(30)] }] }] });
  });
  const sleeves = [["#ffffff", "#ffe600"], ["#ffe600", "#00e5ff"], ["#00ff66", "#ffffff"], ["#ffffff", "#f2f2f2"], ["#ff5ad0", "#ff9000"], ["#e9dfe6", "#e4d8e2"]];
  for (const [at, sleeve] of sleeves.entries()) {
    await page.evaluate(async ([sleeve, at]) => {
      window.FAKE_SLEEVE = sleeve;
      coloursKept.clear();
      await go({ kind: "albums", order: "name" }, false);
      await go({ kind: "album", id: `al-${at + 1}` }, false);
    }, [sleeve, at]);
    await page.locator(".sleeve-light.is-lit").waitFor({ timeout: 5000 });
    await page.waitForTimeout(900);
    onAlbum.push(...await readable(sleeve, [["#go-library", 4.5], ["#where", 4.5], [".release .display-m", 3], [".release .link", 4.5], [".release .ma-data", 4.5], [".story p", 4.5], [".track .track-title", 4.5], [".track .ma-data", 4.5], [".queue-song .small", 4.5], [".bar-by", 4.5]]));
    if (!at) await shot(page, "album-light");
  }
  const dimmer = onAlbum.filter(({ clear, least }) => clear < least);
  if (dimmer.length) console.log(`     too dim: ${dimmer.map(({ sleeve, one, clear }) => `${one} on ${sleeve} ${clear}`).join("; ")}`);
  is("and so can those on an album's page", onAlbum.length === 60 && !dimmer.length);
  const cast = (sleeve) => page.evaluate(async (sleeve) => {
    window.FAKE_SLEEVE = sleeve;
    const { found, cast } = await coverColours([`cast-${sleeve.join()}`]);
    return { found: found.length, hue: cast && Math.round(cast.hue * 360) };
  }, sleeve);
  const [purple, grey] = [await cast(["#5c4f5a", "#8d7f8b"]), await cast(["#101010", "#e8e8e8"])];
  is("a cover in purple greys is a purple one, and one in plain greys has no colour", purple.found === 0 && purple.hue > 300 && purple.hue < 345 && grey.found === 0 && grey.hue === null);
  is("an album read again keeps its light, and the light goes with the album", await page.evaluate(async () => {
    window.FAKE_SLEEVE = null;
    const light = document.querySelector(".sleeve-light");
    const again = await places.album(here, null);
    const kept = again.nodes[0] === light && again.nodes[1].style.getPropertyValue("--tint") === light.dataset.tint;
    await go({ kind: "albums", order: "name" }, false);
    return kept && !document.querySelector(".sleeve-light") && getComputedStyle(byId("top")).backgroundColor !== "rgba(0, 0, 0, 0)";
  }));
  await page.evaluate(() => { window.FAKE_STORY = null; });
  await page.evaluate(() => { window.FAKE_SLEEVE = null; window.FAKE_LOOK = null; });
  await page.evaluate(() => go({ kind: "artist", id: "ar-1" }, false));
  is("an artist with no video, photo or logo keeps the name in letters", await page.evaluate(() => !document.querySelector(".artist-stage") && document.querySelector(".artist-name").innerText.trim() !== ""));
  // The video, with the photo under it until it plays, and the logo in place of the name.
  const film = () => page.evaluate(() => {
    const video = document.querySelector(".artist-stage video");
    return video && { plays: !video.paused, lit: video.classList.contains("is-lit"), quiet: video.muted, round: video.loop, at: video.currentTime };
  });
  const until = (what) => page.waitForFunction(what, null, { timeout: 5000 }).then(() => true, () => false);
  await page.evaluate(() => {
    window.FAKE_LOOK = { video: { f: "film.mp4", w: 192, h: 108, s: 1 }, still: { f: "white.webp", w: 1600, h: 900, kind: "wide" }, logo: { f: "logo.webp", w: 600, h: 200 } };
    return go({ kind: "artist", id: "ar-2" });
  });
  is("an artist's video plays over the photo, with no sound", await until(() => document.querySelector(".artist-stage video.is-lit")) && await film().then((it) => it.plays && it.quiet && it.round) && await page.locator(".artist-stage img").count() === 1);
  is("the logo stands for the name, which is still said", await page.evaluate(() => {
    const mark = document.querySelector(".artist-name img"), box = mark.getBoundingClientRect();
    return mark.alt === "Tall Houses" && document.querySelector(".artist-name").innerText.trim() === "" && Math.abs(box.width / box.height - 3) < 0.05 && box.width > 200;
  }));
  await shot(page, "artist-video");
  await page.evaluate(() => { scroller().scrollTop = scroller().scrollHeight; });
  const gone = await page.evaluate(() => document.querySelector(".artist-page").scrollHeight > 1500);
  is("scrolled out of sight, the video stands still", !gone || await until(() => document.querySelector(".artist-stage video").paused));
  await page.evaluate(() => { scroller().scrollTop = 0; });
  is("and goes on when it is seen again", await until(() => !document.querySelector(".artist-stage video").paused));
  await page.locator(".artist-kind .ma-btn", { hasText: "Oldest first" }).click();
  await now300(page);
  is("another order leaves the video playing", await film().then((it) => it && it.plays && it.lit) && await page.locator(".artist-stage").count() === 1 && await page.locator(".artist-name img").count() === 1);
  await page.locator(".artist-page .card").first().click();
  await page.locator(".artist-page").waitFor({ state: "detached" });
  await page.click("#back");
  is("Back brings it back, playing", await until(() => document.querySelector(".artist-stage video") && !document.querySelector(".artist-stage video").paused));
  await page.click("#go-playlists");
  is("no video is left behind on another page", await until(() => !document.querySelector(".artist-stage video")));
  await page.evaluate(() => {
    window.FAKE_LOOK = { video: { f: "broken.mp4", w: 192, h: 108, s: 1 }, still: { f: "white.webp", w: 1600, h: 900, kind: "wide" }, logo: { f: "gone.webp", w: 600, h: 200 } };
    return go({ kind: "artist", id: "ar-3" });
  });
  is("a video that can't be played leaves the photo, and a logo that isn't there the name", await until(() => document.querySelector(".artist-stage.is-lit img") && !document.querySelector(".artist-stage video") && byId("log").textContent.includes("video can't be played")) && await page.evaluate(() => document.querySelector(".artist-name").innerText.trim() !== ""));
  await page.evaluate(() => { window.FAKE_LOOK = null; return go({ kind: "artist", id: "ar-1", order: "newest" }, false); });
  await page.evaluate(() => { window.FAKE_ASKED.length = 0; });
  await page.getByRole("button", { name: "Play · Tall Houses", exact: true }).click();
  await now300(page);
  is("Play plays all the artist's songs, in the order on show", await page.evaluate(() => {
    const plays = window.FAKE_ASKED.filter(([name]) => name === "queue_play"), albums = window.FAKE_ASKED.filter(([name]) => name === "album");
    return plays.length === 1 && plays[0][1].at === 0 && plays[0][1].songs.length === 80 && albums.length === 8 && albums[0][1].id === "al-4" && plays[0][1].songs.every((song) => song.cover && song.album);
  }));
  await page.getByRole("button", { name: "Shuffle · Tall Houses", exact: true }).click();
  await now300(page);
  is("Shuffle plays them and turns shuffle on", await page.evaluate(() => {
    const names = window.FAKE_ASKED.map(([name]) => name);
    return names.filter((name) => name === "queue_play").length === 2 && window.FAKE_ASKED[names.lastIndexOf("player_shuffle")][1].on === true;
  }));
  await page.getByRole("button", { name: "Play Last · Tall Houses", exact: true }).click();
  await now300(page);
  is("Play Last adds them to the queue", await page.evaluate(() => window.FAKE_ASKED.some(([name, data]) => name === "queue_add" && data.next === false && data.songs.length === 80)));
  await page.getByRole("button", { name: "Oldest first" }).click();
  await now300(page);
  is("another order takes this one's place", (await page.locator(".artist-page .card .small").first().innerText()) === "1994" && (await page.locator(".sleeve-light").count()) === 1);
  await page.locator(".artist-page .card").first().click();
  await now300(page);
  is("an album has a light of its own, not the artist's", await page.evaluate(() => here.kind === "album" && document.querySelectorAll(".sleeve-light").length === 1 && document.querySelector(".sleeve-light").dataset.of === here.id));
  await page.click("#back");
  is("Back brings the artist's page back lit", (await page.locator(".sleeve-light.is-lit > .lights.is-lit:not(.is-before) > canvas").count()) === 5);
  is("a long name fits, in the smallest window too", await (async () => {
    await page.setViewportSize({ width: 900, height: 600 });
    return page.evaluate(() => ["MASS OF THE FERMENTING DREGS", "Supercalifragilistic", "草東沒有派對", "Молчат Дома", "U2"].every((name) => {
      const head = artistName(name);
      document.querySelector(".artist-name").replaceWith(head);
      return head.scrollWidth <= head.clientWidth + 1 && [...head.children].every((line) => line.getClientRects().length === 1 && line.scrollHeight < 1.6 * parseFloat(getComputedStyle(line).fontSize));
    }));
  })());
  await page.setViewportSize(WIDE);
  await page.evaluate(async () => {
    window.FAKE_NO_COVERS = true;
    coloursKept.clear();
    await go({ kind: "albums", order: "name" }, false);
    await go({ kind: "artist", id: "ar-9" }, false);
  });
  await now300(page);
  is("with no cover to be had the page is there, on the plain ground", await page.evaluate(() => !document.querySelector(".sleeve-light.is-lit") && document.querySelectorAll(".artist-page .card").length === 8));
  await page.close();
  }

  // Playlists.
  if (part("playlists")) {
  page = await open(WIDE);
  }
  const now = () => page.waitForTimeout(250);
  const titles = () => page.locator("#view .track .track-title").allInnerTexts();
  const lastAsked = (name) => page.evaluate((wanted) => window.FAKE_ASKED.filter(([one]) => one === wanted).pop()[1], name);
  if (part("playlists")) {
  await page.click("#go-playlists");
  await now();
  is("the playlists are on show", (await page.locator("#view > .grid .card").count()) === 7 && (await page.locator("#go-playlists.is-on").isVisible()));
  await shot(page, "playlists");
  await page.locator("#view").getByText("Late night").click();
  await now();
  const before = await titles();
  await shot(page, "playlist");
  const keysOf = (row) => row.evaluate((row) => [...row.querySelectorAll(".mini:not(.track-heart)")].map((key) => key.dataset.sign || key.textContent).join());
  is("a song in it has the radio, and the X at its end in place of the key that adds it", (await keysOf(page.locator("#view .track").first())) === "playNext,playLast,radio,x");
  const grip = async (n) => (await page.locator("#view .grip").nth(n).boundingBox());
  const pull = async (from, to, after) => {
    const [a, b] = [await grip(from), await grip(to)];
    await page.mouse.move(a.x + 10, a.y + 8);
    await page.mouse.down();
    await page.mouse.move(a.x + 10, (a.y + b.y) / 2, { steps: 4 });
    await page.mouse.move(b.x + 10, b.y + (after ? b.height : 0), { steps: 4 });
  };
  await pull(0, 3, true);
  await shot(page, "playlist-pull");
  is("a song has its small cover in the hand too", await page.evaluate((name) => document.querySelector(".in-hand").innerText.trim() === name && document.querySelector(".in-hand-cover").getBoundingClientRect().width === 56, before[0]));
  await page.mouse.up();
  await now();
  const moved = await titles();
  is("a song pulled down goes where the line was", moved[3] === before[0] && moved[0] === before[1] && moved[4] === before[4]);
  is("pulling a song does not play it", (await page.evaluate(() => window.FAKE_ASKED.filter(([one]) => one === "queue_play").length)) === 0);
  await pull(3, 0, false);
  await page.mouse.up();
  await now();
  is("and pulled up it is back", (await titles()).join() === before.join());
  await page.keyboard.press("Control+z");
  await now();
  is("Ctrl+Z takes that back", (await titles()).join() === moved.join());
  await page.keyboard.press("Control+z");
  await now();
  is("and the move before it", (await titles()).join() === before.join());
  await pull(0, 3, true);
  await page.keyboard.press("Escape");
  await page.mouse.up();
  await now();
  is("Escape voids a pull, and the playlist stays on show", (await titles()).join() === before.join() && await page.evaluate(() => !document.querySelector(".in-hand, .is-held, .is-before, .is-after") && here.kind === "playlist"));
  await page.locator("#view .grip").nth(1).focus();
  await page.keyboard.press("ArrowDown");
  await now();
  is("the arrows move a song by one and stay with it", (await titles())[2] === before[1] && (await page.evaluate(() => document.activeElement.textContent)) === "3");
  await page.locator("#view .track").nth(2).hover();
  await page.locator("#view .track").nth(2).getByText("x", { exact: true }).click();
  await now();
  is("x takes a song out", (await titles()).length === 7 && !(await titles()).includes(before[1]));
  // The keys are signs: play, what comes next, the pin, the pencil and the bin.
  const signs = (of = page) => of.locator("#view .release-actions button").evaluateAll((all) => all.map((key) => key.getAttribute("aria-label")).join());
  is("a playlist's keys are signs with their names", (await signs()) === "Play · Late night,Play Next,Play Last,Pin · Late night,Edit · Late night,Delete · Late night" && (await page.locator("#view .release-actions").innerText()).trim() === "");
  is("the bin is red", (await page.getByRole("button", { name: "Delete · Late night" }).evaluate((key) => getComputedStyle(key).color)) === "rgb(255, 74, 46)");
  const pencil = page.locator("#view .release-actions").getByRole("button", { name: /^Edit · / });
  const offered = () => page.locator(".edit-menu .edit-row").allInnerTexts().then((all) => all.map((one) => one.trim()).join());
  await pencil.click();
  is("the pencil has the four things that can be changed", (await offered()) === "Rename,New cover,Remove cover,Move to folder");
  await page.waitForTimeout(250);
  await shot(page, "playlist-edit");
  await page.keyboard.press("ArrowUp");
  is("the arrows go round in it", (await page.evaluate(() => document.activeElement.innerText.trim())) === "Move to folder");
  await page.keyboard.press("Space");
  is("Space presses a row, and leaves the music alone", await page.locator("#ask").getByText("Move Late night to").isVisible() && (await page.evaluate(() => window.FAKE_ASKED.filter(([one]) => /^(player_press|queue_play)$/.test(one)).length)) === 0);
  await page.keyboard.press("Escape");
  await now();
  await pencil.click();
  await page.keyboard.press("Escape");
  is("Esc closes it and goes back to the pencil", (await page.locator(".edit-menu").isHidden()) && (await page.evaluate(() => document.activeElement.getAttribute("aria-label"))) === "Edit · Late night" && (await page.locator("#view .grip").count()) === 7);
  await pencil.click();
  await page.mouse.click(700, 600);
  is("so does a press anywhere else, and that press does nothing more than it would", await page.locator(".edit-menu").isHidden());
  const onCover = page.locator("#view .edit-over");
  is("the cover shows nothing until it is pointed at", (await onCover.evaluate((key) => getComputedStyle(key).opacity)) === "0");
  await page.locator("#view .edit-cover").hover();
  await page.waitForTimeout(300);
  is("then it says Edit", (await onCover.evaluate((key) => getComputedStyle(key).opacity)) === "1" && (await onCover.innerText()).trim().toLowerCase() === "edit");
  await shot(page, "playlist-cover-edit");
  await onCover.click();
  is("and has the same menu, inside the window", (await offered()) === "Rename,New cover,Remove cover,Move to folder" && await page.locator(".edit-menu").evaluate((menu) => { const box = menu.getBoundingClientRect(); return box.left >= 0 && box.top >= 0 && box.bottom <= innerHeight; }));
  await page.locator(".edit-menu").getByText("Rename", { exact: true }).click();
  await page.keyboard.type("Later night");
  await page.keyboard.press("Enter");
  await now();
  is("a playlist is renamed", (await page.locator("#view h2").innerText()).toLowerCase() === "later night");
  // The picture is made by the page itself, from a file.
  const [chooser] = await Promise.all([page.waitForEvent("filechooser"), pencil.click().then(() => page.locator(".edit-menu").getByText("New cover").click())]);
  await chooser.setFiles({ name: "c.png", mimeType: "image/png", buffer: Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==", "base64") });
  await page.locator('#view .album-head img[src$="T1"]').waitFor({ timeout: 10000 });
  const sent = await lastAsked("playlist_cover");
  is("a cover goes out as a JPEG", sent.picture.slice(0, 3).join() === "255,216,255");
  is("and the new cover has another address", (await page.locator("#view .album-head img").getAttribute("src")).endsWith("T1"));
  await page.getByRole("button", { name: "Delete · Later night" }).click();
  is("deleting warns first, in red, and says what goes and what stays", await page.getByText("The songs stay").isVisible() && await page.getByText("with its 7 songs").isVisible() && (await page.locator(".ask-warning").evaluate((one) => getComputedStyle(one).color)) === "rgb(255, 74, 46)" && (await page.evaluate(() => document.activeElement.textContent)) === "Cancel");
  await shot(page, "playlist-delete");
  await page.keyboard.press("Escape");
  is("Esc leaves it alone", !(await shown(page, "ask")) && (await page.locator("#view h2").count()) === 1);
  await page.click("#back");
  await now();
  is("Back shows the playlists with the new name", await page.locator("#view").getByText("Later night").isVisible());
  await page.locator("#view").getByText("Running").click();
  await now();
  await page.getByRole("button", { name: "Delete · Running" }).click();
  await page.getByText("Delete it").click();
  await now();
  is("a deleted playlist is gone from the list", (await page.locator("#view > .grid .card").count()) === 6);
  await page.locator("#view").getByText("Smart one").click();
  await now();
  is("a smart playlist has no handles", (await page.locator("#view .grip").count()) === 0 && (await page.locator("#view .track").count()) === 14);
  await whole(page, "albums");
  await now();
  await page.locator("#view > .grid .card").first().click();
  await now();
  await page.locator(".release-actions").getByRole("button", { name: "Add to playlist", exact: true }).click();
  await now();
  is("the box lists the playlists that can be changed", (await page.locator("#ask .name").count()) === 5);
  const inBox = () => page.locator("#ask .name-text").allInnerTexts().then((all) => all.join());
  is("the one last added to is on top, and equal ones stay as they came", (await inBox()) === "Focus,Sunday,Electronic 2019,Later night,A Rather Long Playlist Name For A Card");
  is("each has its cover, a square of 40 pixels in a line with its name", await page.evaluate(() => [...document.querySelectorAll("#ask .name")].every((row) => {
    const cover = row.querySelector(".cover").getBoundingClientRect(), words = row.querySelector(".name-text").getBoundingClientRect(), many = row.querySelector(".ma-data").getBoundingClientRect(), all = row.getBoundingClientRect();
    return cover.width === 40 && cover.height === 40 && words.left >= cover.right + 8 && words.right <= many.left && many.right <= all.right && Math.abs(cover.top + 20 - words.top - words.height / 2) < 1;
  })));
  await shot(page, "add-to-playlist");
  await page.evaluate(() => (window.FAKE_ROW = [...document.querySelectorAll("#ask .name")][1].querySelector("img")));
  await page.keyboard.type("sund");
  is("typing keeps the covers that are there", (await inBox()) === "Sunday" && await page.evaluate(() => document.querySelector("#ask .name img") === window.FAKE_ROW));
  await page.keyboard.press("Enter");
  await now();
  is("songs go in once", /added to Sunday\..*in it already/.test(await page.locator("#library-said").innerText()));
  await page.locator(".release-actions").getByRole("button", { name: "Add to playlist", exact: true }).click();
  await now();
  is("the playlist just added to is on top now", (await inBox()).startsWith("Sunday,Focus,"));
  is("AudioMuse's come after all the others", (await page.evaluate(() => lastAddedTo([{ id: "a", turn: "9", audiomuse: true }, { id: "b", turn: "1" }, { id: "c", turn: "2" }, { id: "d", turn: "8", audiomuse: true }]).map((one) => one.id).join())) === "c,b,a,d");
  is("the box stays in the window, its keys too", await page.evaluate(() => { const box = byId("ask").getBoundingClientRect(), make = document.querySelector(".ask-make").getBoundingClientRect(); return box.top >= 0 && box.bottom <= innerHeight && make.bottom <= box.bottom; }));
  await page.keyboard.type("Brand new");
  await page.locator(".ask-make").click();
  await now();
  is("or into a new one", (await lastAsked("playlist_make")).songs.length === 10);
  await page.close();

  // Pinned playlists.
  page = await open(WIDE);
  await page.click("#go-playlists");
  await now();
  const heads = () => page.locator("#view > .artist-kind").allInnerTexts().then((all) => all.map((one) => one.replace(/\s+/g, " ").toLowerCase()).join());
  is("with nothing pinned the playlists are one list", (await heads()) === "" && (await page.locator("#view .pin").count()) === 0);
  const pinnable = (words) => page.locator("#view .list-spot").filter({ hasText: words });
  is("the pin on a card stays out of sight until it is pointed at", (await pinnable("Sunday").locator(".mini[data-sign=pin]").evaluate((key) => getComputedStyle(key).opacity)) === "0");
  for (const name of ["Sunday", "Late night"]) {
    await pinnable(name).hover();
    await pinnable(name).getByRole("button", { name: `Pin · ${name}` }).click();
    await now();
  }
  is("pinned playlists stand above the others, in the order they were pinned in", (await page.locator("#view .pin-name").allInnerTexts()).join().toLowerCase() === "sunday,late night" && (await heads()) === "pinned 2,all playlists 5" && (await page.locator("#view > .grid .card").count()) === 5);
  await page.waitForTimeout(700);
  // A card has the pencil too.
  await pinnable("Focus").hover();
  await pinnable("Focus").getByRole("button", { name: "Edit · Focus" }).click();
  is("a card in the list has the same pencil", (await page.locator(".edit-menu .edit-row").count()) === 4);
  await page.waitForTimeout(250);
  await shot(page, "playlists-pinned");
  await page.locator(".edit-menu").getByText("Rename", { exact: true }).click();
  await page.keyboard.type("Deep focus");
  await page.keyboard.press("Enter");
  await now();
  is("and is changed where it stands", (await pinnable("Deep focus").count()) === 1 && (await page.locator("#view .pin").count()) === 2);
  await page.locator("#view .pin").first().getByRole("button", { name: "Play · Sunday" }).click();
  await now();
  is("a pinned one plays from its card", (await lastAsked("queue_play")).songs.length === 10);
  await page.locator("#view .pin-open").nth(1).click();
  await now();
  is("and opens", (await page.locator("#view h2").innerText()).toLowerCase() === "late night");
  await page.getByRole("button", { name: "Unpin · Late night" }).click();
  await now();
  is("it can be unpinned on its own page", await page.getByRole("button", { name: "Pin · Late night", exact: true }).isVisible());
  await page.click("#back");
  await now();
  is("and is back among the others", (await heads()) === "pinned 1,all playlists 6");
  await page.close();

  // Talk a vibe: a few words, and the songs that go with them.
  page = await open(WIDE);
  {
    const until = (what, of) => page.waitForFunction(what, of, { timeout: 5000 }).then(() => true, () => false);
    const all = (where) => page.locator(where).allInnerTexts().then((all) => all.map((one) => one.replace(/\s+/g, " ").trim()).join("|"));
    const rows = (count) => until((count) => document.querySelectorAll("#view .vibe-body .track").length === count && !document.querySelector("#view .is-asking"), count);
    const asks = () => page.evaluate(() => window.FAKE_ASKED.filter(([what]) => what === "vibe").length);
    await page.click("#go-explore");
    await now();
    const field = page.getByRole("textbox", { name: /^What you are in the mood for/ });
    is("Explore has a line to say a vibe on, at the left under the daily mix", await page.evaluate(() => {
      const band = document.querySelector("#view .vibe-band").getBoundingClientRect(), mix = document.querySelector("#view .album-head").getBoundingClientRect();
      return band.top >= mix.bottom && Math.abs(band.left - mix.left) < 1 && band.right <= mix.right;
    }));
    await field.click();
    is("Atlas gets ready while it is typed", await until(() => window.FAKE_ASKED.some(([what]) => what === "vibe_ready")));
    const low = await page.evaluate(() => document.querySelector(".vibe-band .vibe-grow").getBoundingClientRect().height);
    await field.fill("British vibes, like Lovejoy and Panchiko. Sad, slow, for a very long walk home through the rain after the last train has gone");
    is("the line grows with what is typed, and no more than that", await page.evaluate((low) => {
      const grow = document.querySelector(".vibe-band .vibe-grow"), words = grow.querySelector("textarea"), high = words.clientHeight;
      words.style.height = "0px";
      const wants = words.scrollHeight;
      words.style.height = "";
      return high > low * 1.8 && Math.abs(high - wants) < 3;
    }, low));
    await page.locator(".vibe-band").scrollIntoViewIfNeeded();
    await shot(page, "vibe-explore");
    await field.fill("British vibes, like Panchiko.  Sad, slow");
    await page.evaluate(() => (window.FAKE_VIBE_TAKES = 700));
    await page.keyboard.press("Enter");
    await now();
    is("Enter goes to its page, where the words stand while Atlas is at it", await page.evaluate(() => here.kind === "vibe" && document.querySelector(".vibe .vibe-words").value === "British vibes, like Panchiko. Sad, slow" && /Going through your songs/.test(document.querySelector(".vibe").textContent)));
    await shot(page, "vibe-asking");
    is("the songs come", (await rows(25)) && (await lastAsked("vibe")).words === "British vibes, like Panchiko. Sad, slow" && /25 songs/.test(await page.locator(".vibe .ma-data").innerText()));
    await page.evaluate(() => (window.FAKE_VIBE_TAKES = 120));
    is("and what was understood stands under the words", (await all(".vibe-part")) === "British vibes|Like Panchiko|Sad|Slow");
    is("nothing hangs out of the page", await page.evaluate(() => view.scrollWidth <= view.clientWidth && document.querySelector(".vibe-words").scrollHeight <= document.querySelector(".vibe-words").clientHeight + 1));
    is("the colours of its covers lie behind it", await until(() => document.querySelector("#view .sleeve-light.is-lit")));
    await page.waitForTimeout(1000);
    await page.mouse.move(700, 640);
    await now();
    await shot(page, "vibe");
    await page.locator(".vibe-body .track").first().hover();
    is("pointing at a song lights the parts it goes with", (await all(".vibe-part.is-fit")) === "British vibes|Sad");
    await page.locator(".vibe-body .track-title").nth(2).click();
    await now();
    is("a press on a song plays all of them from there", await lastAsked("queue_play").then((it) => it.songs.length === 25 && it.at === 2 && it.from.kind === "vibe" && it.from.name === "British vibes, like Panchiko. Sad, slow"));
    await page.getByRole("button", { name: "Slow", exact: true }).click();
    is("a part is left out with a press", (await until(() => document.querySelectorAll(".vibe-part.is-out").length === 1)) && (await rows(25)) && (await lastAsked("vibe")).off.join() === ":mood:slow");
    is("and has the focus still", await page.evaluate(() => document.activeElement.textContent === "Slow"));
    await shot(page, "vibe-out");
    await page.getByRole("button", { name: "Slow", exact: true }).click();
    is("and counted again with another", (await until(() => !document.querySelector(".vibe-part.is-out"))) && (await lastAsked("vibe")).off.length === 0);
    await rows(25);
    await page.getByRole("button", { name: "More like it" }).click();
    is("more of them go under the ones there are", (await rows(50)) && (await lastAsked("vibe")).seen.length === 25 && await page.evaluate(() => new Set([...document.querySelectorAll(".vibe-body .track")].map((one) => one.dataset.song)).size === 50));
    await page.getByRole("button", { name: "More like it" }).click();
    is("until there are no more", (await rows(60)) && !(await page.getByRole("button", { name: "More like it" }).isVisible()) && (await page.getByRole("button", { name: "Get other songs" }).count()) === 0);
    await page.locator(".vibe .vibe-words").fill("Loud guitars");
    await page.keyboard.press("Enter");
    is("other words make another list", (await rows(25)) && (await all(".vibe-part")) === "Loud guitars" && (await lastAsked("vibe")).seen.length === 0);
    const first = await page.locator(".vibe-body .track").first().getAttribute("data-song");
    await page.getByRole("button", { name: "Get other songs" }).click();
    is("other songs take the place of these", (await until((first) => document.querySelector(".vibe-body .track").dataset.song !== first, first)) && (await rows(25)) && (await lastAsked("vibe")).seen.length === 25);
    // Going away and coming back leaves it as it was.
    const asked = await asks();
    await page.click("#go-library");
    await now();
    await page.click("#back");
    await now();
    is("Back finds it as it was", (await page.locator(".vibe-body .track").count()) === 25 && (await asks()) === asked);
    await page.locator("#view").getByRole("button", { name: "Keep as playlist" }).click();
    await now();
    is("the words are offered as its name", (await page.locator("#ask-inside .field").inputValue()) === "Loud guitars");
    await page.getByRole("button", { name: "Keep it" }).click();
    await now();
    is("it is kept as a playlist and opened", (await lastAsked("playlist_make")).songs.length === 25 && await page.evaluate(() => here.kind === "playlist"));
    // From Playlists, with nothing said yet.
    await page.click("#go-playlists");
    await now();
    await page.getByRole("button", { name: "Talk a vibe" }).click();
    await page.waitForTimeout(300);
    is("Playlists leads to it as well, ready to type", await page.evaluate(() => here.kind === "vibe" && document.activeElement === document.querySelector(".vibe .vibe-words")));
    await shot(page, "vibe-empty");
    await page.keyboard.press("Enter");
    await now();
    is("nothing is asked for without words", (await asks()) === asked);
    await page.getByRole("button", { name: "Driving at night" }).click();
    is("one of the examples is asked for with a press", (await rows(25)) && (await lastAsked("vibe")).words === "Driving at night" && !(await page.locator(".vibe-tries").isVisible()));
    // What goes wrong is said there, and the words stay.
    await page.evaluate(() => (window.FAKE_VIBE = () => { throw "Atlas says: Atlas hasn't put the songs together yet."; }));
    await page.locator(".vibe .vibe-words").fill("Sad, like The Smiths");
    await page.keyboard.press("Enter");
    is("why not is said under the words, which stay", (await until(() => /hasn't put the songs together/.test(document.querySelector(".vibe-told").textContent))) && (await page.locator(".vibe .vibe-words").inputValue()) === "Sad, like The Smiths");
    await page.evaluate(() => { window.FAKE_VIBE = null; return refresh(); });
    is("it is asked for again with the page", (await rows(25)) && /isn't in your library/.test(await page.locator(".vibe-told").innerText()));
    await page.evaluate(() => (window.FAKE_VIBE = () => ({ parts: [{ id: "a", label: "Not slow", off: false }], said: ["No song goes with all of that. Take something out."], songs: [], left: 0 })));
    await page.locator(".vibe .vibe-words").fill("not slow");
    await page.keyboard.press("Enter");
    is("with no song there is a sentence, and nothing to press but the parts", (await until(() => !document.querySelector(".vibe-body .track") && /No song goes/.test(document.querySelector(".vibe-told").textContent))) && (await page.locator(".vibe-keys button").count()) === 0 && !(await page.locator(".vibe-foot").isVisible()));
    await shot(page, "vibe-none");
    await page.close();
    page = await open({ width: 760, height: 800 });
    await page.evaluate(() => go({ kind: "vibe", words: "British, like Lovejoy and Panchiko. Sad, slow" }));
    await page.waitForTimeout(1600);
    is("in a narrow window all of it is there", await page.evaluate(() => view.scrollWidth <= view.clientWidth && document.querySelectorAll(".vibe-body .track").length === 25));
    await shot(page, "vibe-narrow");
    await page.close();
  }
  // A playlist for every month.
  page = await open(WIDE);
  {
    const until = (what, of) => page.waitForFunction(what, of, { timeout: 5000 }).then(() => true, () => false);
    const names = (where) => page.locator(where).allInnerTexts().then((all) => all.map((one) => one.replace(/\s+/g, " ").trim().toLowerCase()).join());
    const headings = () => names("#view > .artist-kind");
    const month = new Date().toLocaleString("en", { month: "long" });
    await page.click("#go-playlists");
    await now();
    is("without a playlist for this month the band says so and makes none", (await names("#view .month-name")) === month.toLowerCase() && /no playlist yet/i.test(await page.locator(".month-top").innerText()) && !(await page.evaluate(() => window.FAKE_ASKED.some(([what]) => what === "month_make"))));
    is("what was played most since the first of the month is offered", await until(() => document.querySelectorAll(".month-more .month-song").length === 12 && /31 plays/.test(document.querySelector(".month-more").textContent)) && await page.evaluate(() => {
      const [month, since] = window.ASKED_PLAYED[0], day = new Date(since * 1000);
      return window.ASKED_PLAYED.length === 1 && month === monthNow() && day.getDate() === 1 && day.getHours() === 0 && day.getMonth() === new Date().getMonth();
    }));
    await page.waitForTimeout(700);
    await shot(page, "months-none");
    await page.locator(".month-more .month-song").nth(1).getByRole("button", { name: /^Add to/ }).click();
    is("the plus of a song makes the playlist with that song in it", await until(() => document.querySelectorAll(".month-in .month-song").length === 1) && JSON.stringify((await lastAsked("month_make")).songs) === '["s-5"]');
    is("the song is not offered again, and what was played is asked for once", await until(() => document.querySelectorAll(".month-more .month-song").length === 12 && ![...document.querySelectorAll(".month-more .month-song")].some((one) => one.dataset.song === "s-5")) && await page.evaluate(() => window.ASKED_PLAYED.length === 1));
    is("the month's playlist is not among the others too", (await headings()) === "all playlists 7" && (await page.locator("#view > .grid .card").count()) === 7);
    await page.locator(".month-more .month-song").nth(0).getByRole("button", { name: /^Add to DECEMBER/ }).click();
    is("the next one goes into it", await until(() => document.querySelectorAll(".month-in .month-song").length === 2) && (await lastAsked("playlist_add")).songs[0] === "s-2");
    // With other months.
    await page.evaluate(() => {
      const back = (count) => { const day = new Date(); const then = new Date(day.getFullYear(), day.getMonth() - count, 1); return `${then.getFullYear()}-${String(then.getMonth() + 1).padStart(2, "0")}`; };
      const made = Object.keys(window.FAKE_MONTHS)[0];
      window.FAKE_MONTHS = { "pl-0": back(0), "pl-2": back(2), "pl-1": back(1), "pl-4": back(14) };
      return tauri.core.invoke("playlist_delete", { id: made }).then(() => refresh());
    });
    await page.waitForTimeout(900);
    is("the other months stand under it, the newest first", (await names(".month-old-name")) === "running,sunday,electronic 2019" && (await headings()) === "all playlists 3" && (await page.locator("#view > .grid .card").count()) === 3);
    is("a month has its cover at the left and its name at the right", await page.evaluate(() => [...document.querySelectorAll(".month-old")].every((one) => one.querySelector(".cover").getBoundingClientRect().right < one.querySelector(".month-old-name").getBoundingClientRect().left)));
    is("the band is low, and nothing hangs out of it", await page.evaluate(() => {
      const band = document.querySelector(".month"), box = band.getBoundingClientRect();
      const inside = [...band.querySelectorAll(".month-cover, .month-in, .month-top, .month-strip, .month-more")].every((one) => { const its = one.getBoundingClientRect(); return its.top >= box.top && its.bottom <= box.bottom + 0.5 && its.right <= box.right + 0.5; });
      const at = (what) => band.querySelector(what).getBoundingClientRect(), cover = at(".month-cover .cover");
      return box.height < 290 && inside && view.scrollWidth <= view.clientWidth && cover.right <= at(".month-in").left + 0.5 && Math.abs(cover.width - cover.height) < 1 && at(".month-top").bottom <= at(".month-strip").top;
    }));
    await shot(page, "months");
    await page.locator(".month-in .month-play").nth(2).click();
    await now();
    is("a song in it plays, with the playlist lined up", (await lastAsked("queue_play")).songs.length === 8 && (await lastAsked("queue_play")).at === 2);
    await page.locator(".month-more .month-play").nth(1).click();
    await now();
    is("what was played most plays too, and says where it is from", (await lastAsked("queue_play")).from.kind === "month");
    await page.locator(".month-old .month-open").nth(0).click();
    await now();
    is("another month opens, with nothing offered at its end", (await page.locator("#view h2").innerText()).toLowerCase() === "running" && (await page.locator(".month-end").count()) === 0);
    await page.click("#back");
    await now();
    await page.locator("button.month-name").click();
    is("this month's own page ends with what was played most", await until(() => document.querySelectorAll(".month-end .track").length > 12) && (await names(".month-end .artist-kind h3")) === "played most this month" && (await page.locator(".month-end .track .mini[data-sign=more]").first().evaluate((key) => getComputedStyle(key).opacity)) === "1");
    await shot(page, "months-own");
    const before = await page.evaluate(() => [document.querySelectorAll(".tracks:not(.month-end *) .track").length, document.querySelectorAll(".month-end .track").length]);
    is("a song offered there has the radio too, and the plus at its end", (await page.locator(".month-end .track").nth(3).evaluate((row) => [...row.querySelectorAll(".mini:not(.track-heart)")].map((key) => key.dataset.sign).join())) === "playNext,playLast,radio,more");
    await page.locator(".month-end .track").nth(3).hover();
    await page.locator(".month-end .track").nth(3).getByRole("button", { name: /^Add to Late night/ }).click();
    is("where a plus adds it", await until(([songs, more]) => document.querySelectorAll(".tracks:not(.month-end *) .track").length === songs + 1 && document.querySelectorAll(".month-end .track").length === more - 1, before));
    // Switched off, they are playlists among the others.
    await page.click("#back");
    await now();
    await page.click("#shows");
    await page.locator("#shows-menu").getByText("Your months", { exact: true }).click();
    is("switched off under Show, the months are among the other playlists", await until(() => !document.querySelector(".month, .month-old") && document.querySelectorAll("#view > .grid .card").length === 7) && (await headings()) === "");
    await page.locator("#shows-menu").getByText("Your months", { exact: true }).click();
    is("and they come back", await until(() => document.querySelector(".month") && document.querySelectorAll(".month-old").length === 3));
    await page.keyboard.press("Escape");
    // Without Atlas.
    await page.evaluate(() => { window.FAKE_NO_PLAYED = true; monthPlayed.songs = null; here.marks = []; return refresh(); });
    is("without Atlas the rest of it stands", await until(() => /can.t say just now/.test(document.querySelector(".month-more").textContent)) && (await page.locator(".month-in .month-song").count()) === 9);
    await page.setViewportSize({ width: 900, height: 700 });
    await page.evaluate(() => { window.FAKE_NO_PLAYED = false; here.marks = []; return refresh(); });
    await until(() => document.querySelectorAll(".month-more .month-song").length === 12);
    await page.waitForTimeout(700);
    is("in a small window nothing hangs out of it either", await page.evaluate(() => view.scrollWidth <= view.clientWidth && document.querySelector(".month-top").scrollWidth <= document.querySelector(".month-top").clientWidth));
    await shot(page, "months-small");
  }
  await page.close();
  }

  // Favorites.
  if (part("favorites")) {
  page = await open(WIDE);
  await page.click("#go-favorites");
  await page.locator(".fav-band .box-light.is-lit").waitFor({ timeout: 5000 });
  await page.waitForTimeout(700);
  is("Favorites has the songs in a band, and albums and artists side by side under it", await page.evaluate(() => {
    const [band, albums, artists] = [".fav-band", ".fav-columns > :nth-child(1)", ".fav-columns > :nth-child(2)"].map((one) => document.querySelector(one).getBoundingClientRect());
    return /24 songs .* 4 h 56 min/.test(document.querySelector(".fav-band .ma-data").textContent) && document.querySelectorAll(".fav-song").length === 24 && document.querySelectorAll(".fav-columns .card").length === 7 &&
      document.querySelectorAll(".fav-artist").length === 3 && band.bottom <= albums.top && Math.abs(albums.top - artists.top) < 1 && albums.right <= artists.left && band.width > albums.width + artists.width;
  }));
  await shot(page, "favorites");
  is("the songs are scrolled sideways, and the page is not", await page.evaluate(() => {
    const strip = document.querySelector(".fav-strip"), library = byId("library");
    strip.scrollLeft = 5000;
    return strip.scrollLeft > 500 && library.scrollWidth <= library.clientWidth;
  }));
  await page.locator(".fav-song").nth(3).click();
  await now();
  is("a press on one plays from there on", (await lastAsked("queue_play")).at === 3 && (await lastAsked("queue_play")).songs.length === 24);
  await page.getByRole("button", { name: "Play Last · Favorites" }).click();
  await now();
  is("all of them go to the end of the queue", (await lastAsked("queue_add")).songs.length === 24 && !(await lastAsked("queue_add")).next);
  const askedFor = (name) => page.evaluate((wanted) => window.FAKE_ASKED.filter(([one]) => one === wanted).length, name);
  const askedBefore = await askedFor("favorites");
  await page.click("#love");
  await now();
  is("the heart on the player bar has the page asked for again", (await askedFor("favorites")) === askedBefore + 1);
  // The hearts of an album and of an artist.
  await page.locator(".fav-columns .card").nth(1).click();
  await now();
  is("an album has a heart on its page", (await page.locator(".release-actions .love-key").getAttribute("aria-label")) === "Love this album");
  await page.locator(".release-actions .love-key").click();
  await now();
  is("a press on it tells Navidrome", JSON.stringify(await lastAsked("love_mark")) === '{"kind":"album","id":"al-1","on":true}' && /^Loved/.test(await page.locator(".release-actions .love-key").getAttribute("aria-label")));
  const askedThen = await askedFor("favorites");
  await page.click("#back");
  await now();
  is("and Favorites is asked for again when it is back", (await askedFor("favorites")) === askedThen + 1);
  await page.locator(".fav-artist").nth(2).click();
  await page.locator(".artist-keys .love-key").click();
  await now();
  is("an artist has one too", JSON.stringify(await lastAsked("love_mark")) === '{"kind":"artist","id":"ar-2","on":true}');
  // Words on the light of any sleeve, and on a white photo.
  const onFavorites = [];
  for (const [sleeve, look] of [[["#ffffff", "#ffe600"]], [["#ffe600", "#00e5ff"]], [["#00ff66", "#ffffff"]], [["#ffffff", "#f2f2f2"]], [["#ffffff", "#ffd400"], { still: { f: "white.webp", w: 1600, h: 900, kind: "wide" } }]]) {
    await page.evaluate(async ([sleeve, look]) => {
      Object.assign(window, { FAKE_SLEEVE: sleeve, FAKE_LOOK: look || null });
      coloursKept.clear();
      await go({ kind: "albums", order: "name" }, false);
      await go({ kind: "favorites" }, false);
    }, [sleeve, look]);
    await page.locator(".fav-band .box-light.is-lit").waitFor({ timeout: 5000 });
    await page.locator(look ? ".fav-still.is-lit" : ".fav-artist .box-light.is-lit").first().waitFor({ timeout: 5000 });
    await page.waitForTimeout(800);
    onFavorites.push(...await readable(sleeve, [[".fav-name", 3], [".fav-band .ma-data", 4.5], [".fav-band .shelf-all", 4.5], [".fav-song .card-title", 4.5], [".fav-song .small", 4.5], [".fav-artist-name", 3], [".fav-artist .ma-data", 4.5]],
      ".fav-top, .fav-strip, .fav-artist-words > * { opacity: 0 !important; }"));
  }
  const dimFavorites = onFavorites.filter(({ clear, least }) => clear < least);
  if (dimFavorites.length) console.log(`     too dim: ${dimFavorites.map(({ sleeve, one, clear }) => `${one} on ${sleeve} ${clear}`).join("; ")}`);
  is("small words can be read in the boxes of Favorites", onFavorites.length === 35 && !dimFavorites.length);
  await shot(page, "favorites-photo");
  await page.evaluate(() => {
    Object.assign(window, { FAKE_SLEEVE: null, FAKE_LOOK: null, FAKE_LOVED: { songs: [], seconds: 0, albums: [], artists: [] } });
    return go({ kind: "albums", order: "name" }, false).then(() => go({ kind: "favorites" }, false));
  });
  is("with nothing loved the page says where the hearts are", /The heart on the player bar/.test(await page.locator("#library-said").innerText()));
  await page.evaluate(() => (window.FAKE_LOVED = null));

  // Covers that move.
  {
    const until = (what, of) => page.waitForFunction(what, of, { timeout: 5000 }).then(() => true, () => false);
    const moves = (box) => until((box) => document.querySelectorAll(".moving").length === 1 && document.querySelector(`${box} > .moving`) && getComputedStyle(document.querySelector(".moving")).opacity === "1", box);
    const still = () => until(() => !document.querySelector(".moving") && !moving.box && !moving.timer);
    await page.evaluate(() => { window.FAKE_MOVING = ["al-1", "al-3"]; window.ASKED_MOVING = []; window.WAS_GOING = isGoing; window.GOING = false; isGoing = () => window.GOING; });
    await page.evaluate(() => go({ kind: "album", id: "al-1" }));
    is("an album's cover moves on its page, over the still one", await moves(".release-cover") && await page.evaluate(() => {
      const [one, other] = [...document.querySelectorAll(".release-cover > *")].map((img) => JSON.stringify(img.getBoundingClientRect()));
      return one === other && document.querySelector(".release-cover .cover").complete;
    }));
    is("the cover there is the picture as it is in the library, in the small one's place", await until(() => document.querySelectorAll(".release-cover .cover").length === 1 && /\/cover\/[^/]+\/whole$/.test(document.querySelector(".release-cover .cover").src)));
    const box = await page.locator(".release-cover").boundingBox(), seen = async () => (await page.screenshot({ clip: box })).toString("base64");
    const first = await seen();
    await page.waitForTimeout(430);
    is("and it does move", first !== (await seen()));
    await shot(page, "moving-album");
    await page.evaluate(() => go({ kind: "album", id: "al-2" }));
    is("an album whose cover stands still has only that one", await until(() => moving.of === "al-2") && await until(() => !document.querySelector(".moving")) && await page.locator(".release-cover .cover").count() === 1);
    await page.evaluate(() => back());
    is("Back has it move again", await moves(".release-cover"));
    await page.evaluate(() => openSettings());
    is("behind the settings nothing moves", await still());
    await page.evaluate(() => closeSettings());
    // Now playing, over the album's page.
    await page.evaluate(() => { openNow(); nowSong({ ...queue.songs[1], id: "s-41", cover: "c-41", album_id: "al-3" }); });
    is("Now playing stands still while the music is paused, and so does the page under it", await still());
    await page.evaluate(() => { window.GOING = true; drawBar(); });
    is("it moves while the music plays, and only there", await moves("#now-album"));
    is("its corners are slightly round, moving and still, and it is the only cover with such corners", await page.evaluate(() => {
      const round = (one) => getComputedStyle(one).borderRadius;
      return [...document.querySelectorAll("#now-album, #now-album > *")].every((one) => round(one) === "6px") && [...document.querySelectorAll(".cover")].every((one) => one.closest("#now-album") || round(one) !== "6px");
    }));
    await shot(page, "moving-now");
    const asked = await page.evaluate(() => window.ASKED_MOVING.length);
    await page.evaluate(() => { window.MARKED = document.querySelector(".moving"); nowSong({ ...queue.songs[1], id: "s-42", cover: "c-42", album_id: "al-3" }); drawBar(); });
    await page.waitForTimeout(1300);
    is("the next song of the album lets it move on", await page.evaluate((asked) => window.MARKED.isConnected && document.querySelector(".moving") === window.MARKED && window.ASKED_MOVING.length === asked && byId("now-cover").src.endsWith("/cover/c-42/whole"), asked));
    await page.evaluate(() => { window.GOING = false; drawBar(); });
    is("paused, it stops where it is and stays", await page.evaluate(async () => {
      const it = window.MARKED, at = it.currentTime;
      await new Promise((go) => setTimeout(go, 900));
      return it.paused && it.isConnected && it.currentTime === at && getComputedStyle(it).opacity === "1";
    }));
    await page.evaluate(() => { window.GOING = true; drawBar(); });
    is("and goes on from there with the music", await until(() => !window.MARKED.paused && window.MARKED.isConnected));
    await page.evaluate(() => { window.GOING = false; nowSong({ ...queue.songs[1], id: "s-43", album_id: "al-2" }); drawBar(); });
    is("another album's song has it fade, not vanish", await until(() => { const it = document.querySelector(".moving"), clear = it && Number(getComputedStyle(it).opacity); return it && clear > 0.05 && clear < 0.95; }) && await still());
    is("and nothing is left of it on the graphics chip", await page.evaluate(() => !window.MARKED.getAttribute("src") && window.MARKED.readyState === 0));
    await page.evaluate(() => { window.GOING = true; for (let at = 0; at < 6; at += 1) nowSong({ ...queue.songs[1], id: `s-5${at}`, album_id: `al-${at + 4}` }); drawBar(); });
    await page.waitForTimeout(800);
    is("songs that are skipped through ask for nothing", await page.evaluate((asked) => window.ASKED_MOVING.slice(asked).join() === "al-9", asked));
    await page.emulateMedia({ reducedMotion: "reduce" });
    await page.evaluate(() => nowSong({ ...queue.songs[1], id: "s-61", album_id: "al-3" }));
    await page.waitForTimeout(600);
    is("with less motion asked for, nothing moves", await page.evaluate(() => { drawBar(); return !document.querySelector(".moving") && window.ASKED_MOVING.at(-1) === "al-9"; }));
    is("and the record says why", await until(() => noted.filter((line) => line.includes("this computer asks for less motion")).length === 1));
    await page.emulateMedia({ reducedMotion: null });

    // One that takes long to come: the small one moves until then.
    await page.evaluate(() => { Object.assign(window, { FAKE_SMALLS: ["al-1"], FAKE_MOVING_WAIT: 6500 }); nowSong({ ...queue.songs[1], id: "s-62", album_id: "al-1" }); drawBar(); });
    is("a large one that takes long has the small one move in its place", await moves("#now-album") && await page.evaluate(() => { window.MARKED = document.querySelector(".moving"); return window.MARKED.src.includes("/moving/small/al-1.") && !window.MARKED.paused; }));
    is("and the record says how far it is", await until(() => noted.some((line) => line.includes("moving cover: after 5 s 12 of 71 MB are here."))));
    is("the large one takes over where the small one has come to", await until(() => {
      const [small, large] = document.querySelectorAll("#now-album > .moving");
      if (!large) return false;
      const off = Math.abs(large.currentTime - small.currentTime), long = large.duration;
      // (a busy NAS is late by more than a picture or two)
      return small === window.MARKED && large.src.endsWith("/moving/al-1.1-1.mp4") && !large.paused && Math.min(off, long - off) < 0.4;
    }));
    is("and is the only one then", await moves("#now-album") && await page.evaluate(() => !window.MARKED.isConnected && !window.MARKED.getAttribute("src") && !document.querySelector(".moving").src.includes("small") && noted.some((line) => /moving cover: all of it is here after \d+ s\./.test(line))));

    // One that does not come.
    await page.evaluate(() => {
      Object.assign(window, { FAKE_MOVING: ["al-1", "al-3"], FAKE_SMALLS: ["al-3"], FAKE_MOVING_WAIT: 0, FAKE_MOVING_BREAKS: 2 });
      moving.again = 1200;
      nowSong({ ...queue.songs[1], id: "s-63", album_id: "al-3" });
      drawBar();
    });
    is("a large one that could not be fetched has the small one stand in", await until(() => { const it = document.querySelector(".moving"); return it && it.src.includes("/moving/small/al-3.") && !it.paused && noted.filter((line) => line.includes("moving cover: Atlas's answer could not be read.")).length === 1; }));
    is("and is asked for again until it comes", await until(() => { const all = document.querySelectorAll(".moving"); return all.length === 1 && all[0].src.endsWith("/moving/al-3.1-1.mp4") && !moving.comes && moving.picture === all[0]; }));

    // One that is here and does not move: its time stands still.
    await page.evaluate(() => {
      const real = Object.getOwnPropertyDescriptor(HTMLMediaElement.prototype, "currentTime");
      Object.defineProperty(HTMLMediaElement.prototype, "currentTime", { configurable: true, set: real.set, get() { return this.src.includes("/moving/al-9.") ? 0.5 : real.get.call(this); } });
      window.REAL_TIME = real;
      window.FAKE_MOVING.push("al-9");
      window.FAKE_SMALLS.push("al-9");
      window.FAKE_MOVING_WAIT = 700;
      nowSong({ ...queue.songs[1], id: "s-65", album_id: "al-9" });
      drawBar();
    });
    is("a large one that stands still makes way for the small one again", await page.waitForFunction(() => { const all = document.querySelectorAll(".moving"); return all.length === 1 && all[0].src.includes("/moving/small/al-9.") && !all[0].paused && moving.picture === all[0] && noted.some((line) => line.includes("The small one goes on.")); }, null, { timeout: 12000 }).then(() => true, () => false));
    await page.evaluate(() => { Object.defineProperty(HTMLMediaElement.prototype, "currentTime", window.REAL_TIME); window.FAKE_MOVING_WAIT = 0; });

    // One that was damaged on this computer.
    await page.evaluate(() => { window.FAKE_MOVING.push("al-6", "al-7"); window.FAKE_SMALLS.push("al-6", "al-7"); nowSong({ ...queue.songs[1], id: "s-67", album_id: "al-6" }); drawBar(); });
    is("a large one that can't be played is fetched anew, and moves", await until(() => { const all = document.querySelectorAll(".moving"); return all.length === 1 && all[0].src.endsWith("/moving/al-6.1-1.mp4?anew") && !all[0].paused && window.ASKED_ANEW.at(-1) === "al-6.1-1.mp4" && noted.some((line) => line.endsWith("moving cover: al-6.1-1.mp4 is fetched anew.")); }));
    await page.evaluate(() => { nowSong({ ...queue.songs[1], id: "s-68", album_id: "al-7" }); drawBar(); });
    is("when the new copy is no better, the small one moves in its place", await until(() => { const all = document.querySelectorAll(".moving"); return all.length === 1 && all[0].src.includes("/moving/small/al-7.") && !all[0].paused && !moving.comes && window.ASKED_ANEW.at(-1) === "al-7.1-1.mp4"; }));

    // One the system does not let go.
    await page.evaluate(() => {
      window.REAL_PLAY = HTMLMediaElement.prototype.play;
      HTMLMediaElement.prototype.play = () => Promise.reject(new DOMException("The request is not allowed.", "NotAllowedError"));
      window.FAKE_MOVING.push("al-8");
      nowSong({ ...queue.songs[1], id: "s-64", album_id: "al-8" });
      drawBar();
    });
    is("one that the system refuses stands still, and the record says why", await until(() => { const it = document.querySelector(".moving"); return it && it.src.includes("al-8") && it.paused && noted.filter((line) => line.includes("moving cover: the system refused to play it. NotAllowedError: The request is not allowed.")).length === 1; }));
    await page.evaluate(() => { clearTimeout(refused.timer); HTMLMediaElement.prototype.play = window.REAL_PLAY; });
    is("it is asked again with the next key", (await page.keyboard.press("Shift"), await until(() => !document.querySelector(".moving").paused && !refused.timer)));
    await page.evaluate(() => { isGoing = window.WAS_GOING; window.FAKE_MOVING = window.FAKE_SMALLS = null; nowSong(current()); closeNow(); drawBar(); });
    is("and all of it is put away", await until(() => !document.querySelector(".moving")));
  }

  // The small ones: every other cover of such an album, while it can be seen.
  {
    const until = (what, of) => page.waitForFunction(what, of, { timeout: 5000 }).then(() => true, () => false);
    const playing = () => page.evaluate(() => [...document.querySelectorAll("video.cover")].filter((one) => !one.paused).map((one) => one.still.dataset.of).sort().join());
    await page.evaluate(() => { window.FAKE_SMALLS = ["al-2", "al-3", "al-50"]; window.ASKED_SMALLS = []; smalls.albums = null; return go({ kind: "albums", order: "newest" }).then(tendSoon); });
    is("in the grid the covers in sight that move do, small, in the still one's place", await until(() => document.querySelectorAll("#view video.cover").length === 2) && await page.evaluate(() => [...document.querySelectorAll("#view video.cover")].every((one) => {
      const [mine, other] = [one, [...document.querySelectorAll("#view .card:not(:has(video)) img.cover")][0]].map((it) => it.getBoundingClientRect());
      return !one.paused && one.src.includes("/moving/small/") && Math.abs(mine.width - other.width) < 0.6 && Math.abs(mine.height - other.height) < 0.6 && getComputedStyle(one.still).display === "none";
    })));
    is("the one further down is not asked for yet", !(await page.evaluate(() => window.ASKED_SMALLS.includes("al-50"))));
    await shot(page, "moving-small");
    await page.locator("#view .card").nth(50).scrollIntoViewIfNeeded();
    is("scrolled to, it moves, and those out of sight are still pictures again", await until(() => [...document.querySelectorAll("#view video.cover")].map((one) => one.still.dataset.of).join() === "al-50" && !document.querySelector("#view .card img.is-moving:not(:has(+ video))")));
    await page.evaluate(() => go({ kind: "albums", order: "name" }));
    await until(() => document.querySelectorAll("#view video.cover").length === 2);
    await page.locator("#view video.cover").first().locator("xpath=..").click({ position: { x: 60, y: 60 } });
    is("a press on a moving cover opens the album", await until(() => here.kind === "album"));
    await page.evaluate(() => { showCover({ ...queue.songs[1], id: "s-71", cover: "c-71", album_id: "al-3" }, true); });
    is("the cover on the player bar moves too", await until(() => { const it = document.querySelector("#open-now > video.cover"); return it && !it.paused; }));
    await page.emulateMedia({ reducedMotion: "reduce" });
    await page.evaluate(() => tendSoon());
    is("with less motion asked for, none of them do", await until(() => !document.querySelector("video.cover") && !document.querySelector(".cover.is-moving")) && (await playing()) === "");
    await page.emulateMedia({ reducedMotion: null });
    await page.evaluate(() => { window.FAKE_SMALLS = null; smalls.albums = new Set(); showCover(current()); tendSoon(); });
  }

  // A cover is as large with the queue open as with it shut, and glides to its new place.
  {
    const sizes = () => page.evaluate(() => [...new Set([...document.querySelectorAll("#view .grid > *")].slice(0, 12).map((one) => Math.round(one.getBoundingClientRect().width * 8) / 8))]);
    const rows = () => page.evaluate(() => getComputedStyle(document.querySelector("#view .grid")).gridTemplateColumns.split(" ").length);
    for (const place of [{ kind: "albums", order: "name" }, { kind: "artist", id: "ar-1" }]) {
      await page.evaluate((place) => go(place), place);
      await page.waitForTimeout(500);
      const before = await sizes(), many = await rows(), during = [];
      await page.click("#toggle-queue");
      for (let at = 0; at < 5; at += 1) {
        during.push(...(await sizes()));
        await page.waitForTimeout(60);
      }
      await page.waitForTimeout(500);
      const after = await sizes();
      is(`covers keep their size when the queue goes, ${place.kind}`, before.length === 1 && [...during, ...after].every((one) => one === before[0]) && (await rows()) > many);
      const edge = await page.evaluate(() => { const box = byId("library").getBoundingClientRect(), all = [...document.querySelectorAll("#view .grid > *")].map((one) => one.getBoundingClientRect().right); return box.right - Math.max(...all); });
      // The pretend artist has fewer than a row of them.
      if (place.kind === "albums") is("with it shut they fill the row", edge >= -1 && edge < 20);
      await page.click("#toggle-queue");
      await page.waitForTimeout(700);
      is(`and when it comes back, ${place.kind}`, (await sizes()).join() === before.join() && (await rows()) === many && await page.evaluate(() => !gridsHeld.length && !document.querySelector("#view .grid").getAttribute("style")));
    }
  }

  // A loved song's heart stands by what its file is, and the names on the bar are underlined alike.
  {
    await page.evaluate(() => go({ kind: "songs", order: "title" }));
    await page.waitForTimeout(400);
    const until = (what, of) => page.waitForFunction(what, of, { timeout: 5000 }).then(() => true, () => false);
    is("every song has its cover, as large as the others and in one line with them", await page.evaluate(() => {
      const rows = [...document.querySelectorAll("#view .track")], boxes = rows.map((row) => row.querySelector(":scope > .cover").getBoundingClientRect());
      return rows.length === 100 && boxes.every((box) => box.width === 40 && box.height === 40 && box.left === boxes[0].left) && new Set(rows.map((row) => row.offsetHeight)).size === 1;
    }));
    await page.mouse.move(0, 0);
    const looks = () => page.evaluate(() => ["#view .track.is-loved", "#view .track:not(.is-loved)"].map((one) => {
      const row = document.querySelector(one), heart = row.querySelector(".track-heart"), box = heart.getBoundingClientRect(), about = getComputedStyle(heart);
      return { shows: about.opacity === "1", sign: heart.dataset.sign, bare: about.borderTopColor === "rgba(0, 0, 0, 0)", left: box.right <= row.querySelector(".track-rate").getBoundingClientRect().left && box.left > row.querySelector(".track-name").getBoundingClientRect().right };
    }));
    const [loved, other] = await looks();
    is("a loved song's heart stands left of the sample rate, and the others have none", loved.shows && loved.bare && loved.sign === "loved" && loved.left && !other.shows && other.sign === "love" && other.left);
    await shot(page, "hearts");
    // Pressed, in a list that is on show and one that is kept for Back.
    const plays = await page.evaluate(() => window.FAKE_ASKED.filter(([name]) => name === "queue_play").length), row = page.locator("#view .track").nth(6), heart = row.locator(".track-heart");
    const told = () => page.evaluate(() => JSON.stringify(window.FAKE_ASKED.filter(([name]) => name === "love_song").map(([, what]) => what)));
    await row.hover();
    is("the row under the pointer has a heart to press, beside its other keys", await heart.evaluate((key) => getComputedStyle(key).opacity === "1" && /^Love · /.test(key.title)));
    await shot(page, "heart-key");
    await heart.click();
    is("pressed, the song is loved, and it does not play", await until(() => document.querySelectorAll("#view .track")[6].classList.contains("is-loved")) && (await told()) === '[{"id":"s-6","on":true}]' &&
      /^Loved\. Press to take it back/.test(await heart.getAttribute("title")) && (await page.evaluate(() => window.FAKE_ASKED.filter(([name]) => name === "queue_play").length)) === plays);
    await page.evaluate(() => (window.FAKE_LOVE_FAILS = true));
    await heart.click();
    is("when Navidrome can't be told, it says so and the heart stays", await until(() => /can't be reached/.test(byId("library-said").textContent)) && await row.evaluate((one) => one.classList.contains("is-loved") && !one.querySelector(".track-heart").disabled));
    await page.evaluate(() => (window.FAKE_LOVE_FAILS = false));
    await page.evaluate(() => go({ kind: "search", words: "a" }));
    await until(() => document.querySelector("#view .track.has-cover"));
    is("the songs a search finds have covers and hearts too", await page.evaluate(() => [...document.querySelectorAll("#view .track")].every((one) => one.querySelector(":scope > .cover") && one.querySelector(".track-heart"))));
    const same = page.locator('#view .track[data-song="s-6"] .track-heart');
    // What the pretend search says of a song does not change with a press, so it is loved there first.
    for (const on of [true, false]) {
      await same.click();
      await until((on) => document.querySelector('#view .track[data-song="s-6"]').classList.contains("is-loved") === on, on);
    }
    await page.click("#back");
    is("taken back elsewhere, it is taken back on the page that was kept", await until(() => { const row = document.querySelectorAll("#view .track")[6]; return row && row.dataset.song === "s-6" && !row.classList.contains("is-loved"); }));
    const hidden = await page.evaluate(() => {
      const row = document.querySelector("#view .track"), apart = () => row.querySelector(".mini:not(.track-heart)").getBoundingClientRect().left - row.querySelector(".track-heart").getBoundingClientRect().right;
      const before = apart();
      byId("library").classList.remove("shows-song-rate");
      const after = apart();
      byId("library").classList.add("shows-song-rate");
      return before - after;
    });
    is("without the sample rate there is no gap where it was", hidden > 80);
    const lines = [];
    for (const id of await page.evaluate(() => [...document.querySelectorAll(".bar .bar-link")].filter((one) => !one.disabled && one.offsetParent).map((one) => one.id))) {
      await page.hover(`#${id}`);
      lines.push(await page.evaluate((id) => { const one = byId(id), about = getComputedStyle(one); return about.textDecorationLine === "underline" && one.clientHeight - parseFloat(about.lineHeight) >= 3; }, id));
    }
    is("song, artist and album on the bar are all underlined under the pointer, with room for the line", lines.length === 3 && lines.every(Boolean));
  }
  }

  await require("./mini-steps.js")({ part, open, whole, is, shot });
  await require("./smart-steps.js")({ part, open, whole, is, shot });
  await require("./absent-steps.js")({ part, open, whole, is, shot });
  await require("./imports-steps.js")({ part, open, whole, is, shot });
  await require("./library-steps.js")({ part, open, whole, is, shot });
  await require("./lists-steps.js")({ part, open, is, shot });
  await require("./loved-steps.js")({ part, open, is, shot });
  await require("./wishes-steps.js")({ part, open, whole, is, shot });
  await require("./repair-steps.js")({ part, open, is, shot });
  await require("./lines-steps.js")({ part, open, whole, is, shot });
  await require("./formats-steps.js")({ part, open, whole, is, shot });

  // Across the room: the picture for the whole screen.
  if (part("room")) {
    let page = await open(WIDE);
    const until = (what, of, timeout = 7000) => page.waitForFunction(what, of, { timeout }).then(() => true, () => false);
    const here = () => until(() => roomIsOpen() && byId("room-veil").hidden && byId("room-stage").classList.contains("is-lit") && Number(getComputedStyle(byId("room-stage")).opacity) > 0.99);
    const gone = () => until(() => !roomIsOpen() && !roomOn.running && byId("room-veil").hidden && getComputedStyle(byId("page")).visibility === "visible");
    // The queue goes to a song by its number. Music plays the whole time.
    const plays = (n, more = {}) => page.evaluate(([n, more]) => {
      window.FAKE_QUEUE(3, 0, (at) => (at ? {} : { id: `s-${n}`, title: `Song ${n}`, ...more }));
      return tauri.core.invoke("queue").then(took);
    }, [n, more]);
    await page.evaluate(() => (window.isGoing = () => true));
    await whole(page, "albums");
    await page.locator("#view .card").nth(12).waitFor({ timeout: 5000 });
    await plays(61);
    await page.mouse.move(300, 300);
    await page.evaluate(() => (scroller().scrollTop = 340));
    await page.waitForTimeout(300);
    const before = await page.evaluate(() => scroller().scrollTop);

    await page.evaluate(() => askRoom());
    is("the rule is told how things stand, and nothing comes while it says no", await page.evaluate(() => {
      const { music, still, shown, by_hand, busy, sleeps } = window.ROOM_TOLD;
      return music && still >= 250 && still < 60000 && !shown && !by_hand && !busy && !sleeps && !roomIsOpen() && byId("room-veil").hidden;
    }));
    await page.evaluate(() => {
      window.FAKE_ROOM = "come";
      return askRoom();
    });
    await page.waitForTimeout(900);
    is("it comes softly: the page goes dark first", await page.evaluate(() => { const dark = Number(getComputedStyle(byId("room-veil")).opacity); return !roomIsOpen() && dark > 0.05 && dark < 0.95; }));
    is("then the picture has the whole screen", await here() && await page.evaluate(() => {
      const box = byId("room").getBoundingClientRect();
      return window.ROOM_WHOLE.join() === "false,true" && box.width === innerWidth && box.height === innerHeight && getComputedStyle(byId("page")).visibility === "hidden" && getComputedStyle(byId("bar")).visibility === "hidden";
    }));
    is("with the cover, the title and the song's words in it", await page.evaluate(() => byId("room").classList.contains("has-words") && document.querySelectorAll("#room-cover .cover").length === 1 && byId("room-text").textContent.startsWith("Song 61") && byId("words").closest("#room-words") && document.querySelectorAll("#words").length === 1));
    const words = () => page.evaluate(() => {
      showSung(15000);
      settleSung();
      const line = document.querySelector("#words .is-now"), box = line.getBoundingClientRect();
      return { high: parseFloat(getComputedStyle(line).fontSize) / innerHeight, top: box.top / innerHeight, left: box.left, right: box.right, wide: innerWidth };
    });
    await words();
    await page.waitForTimeout(900);
    let line = await words();
    is("the line being sung is large, and high on the screen", line.high > 0.055 && line.top > 0.2 && line.top < 0.45 && line.left >= 0 && line.right <= line.wide);
    await shot(page, "room");
    const cut = [];
    for (const [width, height] of [[3840, 2160], [2560, 1440], [1512, 982], [1280, 720], [900, 600]]) {
      await page.setViewportSize({ width, height });
      await page.waitForTimeout(500);
      line = await words();
      const out = await page.evaluate(() => {
        const cover = byId("room-cover").getBoundingClientRect(), song = byId("room-text").getBoundingClientRect(), sung = byId("room-words").getBoundingClientRect();
        return cover.top < 0 || song.bottom > innerHeight || cover.left < 0 || cover.right > innerWidth || !(sung.right <= cover.left || cover.right <= sung.left);
      });
      if (out || line.high < 0.05 || line.right > line.wide) cut.push(`${width}x${height} ${JSON.stringify(line)}`);
    }
    await page.setViewportSize(WIDE);
    if (cut.length) console.log(`     does not fit: ${cut.join("; ")}`);
    is("it fits a television, a laptop and a small window", !cut.length);
    is("all of it drifts", await page.evaluate(async () => {
      const [drift] = byId("room-stage").getAnimations().filter((one) => one.animationName === "room-drift"), at = () => byId("room-cover").getBoundingClientRect();
      drift.currentTime = 0;
      const one = at();
      drift.currentTime = 230000 / 3;
      const two = at();
      return Math.abs(one.left - two.left) > 20 && Math.abs(one.left - two.left) < 80;
    }));

    // Who is here, and who is not.
    await page.evaluate(() => (window.FAKE_ROOM = "stay"));
    await page.mouse.move(303, 302);
    await page.waitForTimeout(200);
    is("a mouse that only shook leaves it", await page.evaluate(() => roomOn.wanted && roomIsOpen()));
    await page.evaluate(() => (window.PRESSED = [], pressPlay = () => window.PRESSED.push("play"), setVolume = () => window.PRESSED.push("volume")));
    await page.keyboard.press("Space");
    await page.keyboard.press("Control+ArrowUp");
    is("the player's keys steer it, and the picture stays", await page.evaluate(() => window.PRESSED.join() === "play,volume" && roomOn.wanted));
    // The bar stands for the Mac (connect.js), while the picture shows what plays here.
    await page.evaluate(() => {
      const song = { id: "s-31", title: "Lanterns", artist: "Tall Houses", album: "Low Rooms", albumId: "al-31", cover: "al-31", length: 200 };
      window.WERE = [pressNext, pressPrevious, pressLove, jumpTo];
      window.PRESSED.length = 0;
      pressNext = () => window.PRESSED.push("next"), pressPrevious = () => window.PRESSED.push("previous"), pressLove = () => window.PRESSED.push("love"), jumpTo = (to) => window.PRESSED.push(Math.round(to - playingAt()));
      FAKE_EMIT("connect", (window.FAKE_FAR_LIST = { me: "pc", name: "This PC", on: true, devices: [{ device: "pc", here: true, name: "This PC", kind: "windows" }, { device: "mac", here: true, name: "MacBook Pro", kind: "mac", takes: ["play", "pause", "next", "previous", "seek"], playing: true, at: 40, song, queue: { stamp: "a", index: 2, of: 12 } }] }));
    });
    await until(() => far.list);
    await page.evaluate(() => farControl("mac"));
    for (const key of ["Space", "Control+ArrowRight", "Control+ArrowLeft", "Control+ArrowUp", "Control+l", "Shift+ArrowRight", "Shift+ArrowLeft"]) await page.keyboard.press(key);
    is("they steer what the picture shows, also while the bar controls another device", await page.evaluate(() => window.PRESSED.join() === "play,next,previous,volume,love,5,-5" && roomOn.wanted && !window.FAKE_ASKED.some(([name]) => name === "connect_send")));
    await page.evaluate(() => {
      farBack();
      [pressNext, pressPrevious, pressLove, jumpTo] = window.WERE;
      FAKE_EMIT("connect", (window.FAKE_FAR_LIST = { me: "pc", name: "This PC", on: true, devices: [] }));
    });
    const side = await page.evaluate(() => byId("room").classList.contains("is-turned"));
    await plays(62);
    is("the next song has it the other way round", await until((side) => roomOn.scene.includes("s-62") && byId("room").classList.contains("is-turned") !== side, side) && await here() && (await page.locator("#room-text").textContent()).startsWith("Song 62"));
    await plays(4);
    is("a song with no words has its title beside a larger cover", await until(() => roomOn.scene.includes("s-4")) && await here() && await page.evaluate(() => {
      const cover = byId("room-cover").getBoundingClientRect(), text = byId("room-text").getBoundingClientRect();
      return !byId("room").classList.contains("has-words") && getComputedStyle(byId("words")).visibility === "hidden" && cover.height > innerHeight * 0.6 && (text.left >= cover.right || text.right <= cover.left);
    }));
    await shot(page, "room-no-words");
    await plays(3);
    is("words without times are not shown", await until(() => roomOn.scene.includes("s-3")) && await here() && await page.evaluate(() => !byId("room").classList.contains("has-words")));
    await page.evaluate(() => { roomOn.stood = -1e9; return askRoom(); });
    is("a song that goes on and on has it turned round", await until(() => performance.now() - roomOn.stood < 5000) && await here());
    await page.evaluate(() => (roomOn.stood = -1e9));
    await plays(60);
    await page.evaluate(() => askRoom());
    is("and the one after it is not lost to that", await until(() => roomOn.scene.includes("s-60")) && await here() && (await page.locator("#room-text").textContent()).startsWith("Song 60"));
    await plays(59);
    const swapped = await page.evaluate(async () => {
      const began = performance.now();
      dressRoom(nowFor);
      while (byId("room-text").textContent.startsWith("Song 60") && performance.now() - began < 5000) await roomPause(10);
      return performance.now() - began;
    });
    is("a scene is gone from sight before the next one is put in, also when it is asked for twice", swapped > 450 && swapped < 5000 && await here());

    is("the record says how smoothly it went", await until(() => noted.filter((line) => /across the room: \d+ pictures a second, the longest took \d+ ms\. \d+ x \d+ at 1/.test(line)).length === 1, null, 15000));
    await page.mouse.move(340, 330);
    is("a move of the mouse brings the page back where it was", await gone() && await page.evaluate(() => roomIsNear()) && await page.evaluate((before) => here.kind === "albums" && scroller().scrollTop === before && window.ROOM_WHOLE.join() === "false,true,false" && byId("words").closest("#words-box") !== null && byId("room-film").childElementCount === 0, before));
    await page.evaluate(() => (window.FAKE_ROOM = "stay", window.ROOM_WHOLE = []));

    // Called by hand.
    await page.keyboard.down("f");
    for (let held = 0; held < 4; held += 1) await page.keyboard.down("f");
    await page.keyboard.up("f");
    await page.waitForTimeout(150);
    await page.mouse.move(420, 400);
    is("F calls it, and the hand that is still on the mouse does not end it", await here() && await page.evaluate(() => roomOn.byHand && document.activeElement === document.body));
    await page.keyboard.press("/");
    is("any other key ends it, and does nothing else", await gone() && await page.evaluate(() => document.activeElement !== byId("search")));
    await page.keyboard.press("f");
    await page.waitForTimeout(200);
    await page.keyboard.press("Escape");
    is("a change of mind on the way is heard", await gone() && await page.evaluate(() => window.ROOM_WHOLE.join() === "true,false"));
    await page.evaluate(() => (window.FAKE_ROOM = "come", wantRoom(true)));
    await here();
    await page.evaluate(() => { window.FAKE_ROOM = "go"; return askRoom(); });
    is("it goes when the rule says so", await gone());
    await page.evaluate(() => (window.FAKE_ROOM = "stay"));
    is("it stays away from a question", await page.evaluate(() => {
      byId("ask").showModal();
      wantRoom(true, true);
      const away = !roomOn.wanted;
      byId("ask").close();
      return away;
    }));

    // Over Now playing: its words, its colours and its moving cover go there and come back.
    await page.evaluate(() => (window.FAKE_MOVING = ["al-1"], window.FAKE_SMALLS = ["al-1"], smalls.albums = new Set(["al-1"])));
    await plays(63, { album_id: "al-1" });
    await page.click("#open-now");
    await page.locator("#now-album > .moving").waitFor({ timeout: 5000 });
    is("Now playing has a key for it", await page.locator("#now-room").isVisible());
    const asked = await page.evaluate(() => { window.MARKED = document.querySelector(".moving"); return window.ASKED_MOVING.length; });
    await page.click("#now-room");
    is("the cover that moves does so in the picture, and nothing plays behind it", await here() && await until(() => {
      const all = [...document.querySelectorAll("video")].filter((one) => !one.paused);
      return all.length === 1 && all[0].closest("#room-cover") && flow.canvas.parentElement === byId("room");
    }));
    is("it is the same video, and is not read anew", await page.evaluate((asked) => document.querySelector("#room-cover > .moving") === window.MARKED && window.ASKED_MOVING.length === asked, asked));
    await page.waitForTimeout(2700);
    await page.mouse.move(700, 500);
    is("and all of it is back on Now playing after", await gone() && await until(() => nowIsOpen() && document.querySelector("#now-album > .moving") && flow.canvas.parentElement === byId("now") && flow.canvas.classList.contains("is-lit") && byId("now-words").parentElement === byId("now") && byId("now-title").textContent.trim() === "Song 63"));
    await page.click("#open-now");

    // What is drawn while something lies over the map: nothing of the map.
    {
      const drawn = (over) => page.evaluate(async (over) => {
        const kinds = [WebGL2RenderingContext, WebGLRenderingContext, CanvasRenderingContext2D].map((kind) => kind.prototype);
        const all = new Map(), put = [];
        for (const kind of kinds) {
          for (const what of ["drawArrays", "drawElements", "drawArraysInstanced", "drawElementsInstanced", "clear", "clearRect", "fillRect", "drawImage", "fill", "stroke", "putImageData"]) {
            const real = kind[what];
            if (typeof real !== "function") continue;
            put.push(() => (kind[what] = real));
            kind[what] = function (...given) {
              all.set(this.canvas, (all.get(this.canvas) || 0) + 1);
              return real.apply(this, given);
            };
          }
        }
        await roomPause(1500);
        for (const back of put) back();
        return { map: [...all.keys()].filter((canvas) => canvas.isConnected && canvas !== flow.canvas && canvas.closest("atlas-orbits")).length, flow: all.has(flow.canvas), others: [...all.keys()].filter((canvas) => canvas !== flow.canvas).map((canvas) => canvas.id || canvas.className || "one off the page"), over };
      }, over);
      const quiet = ({ map, flow, others }) => map === 0 && flow && !others.length;
      await page.evaluate(() => go({ kind: "orbits" }));
      await until(() => document.querySelector("atlas-orbits")?.visible);
      const open = await drawn("nothing");
      await page.keyboard.press("f");
      await here();
      const under = await drawn("the picture");
      await page.keyboard.press("Escape");
      await gone();
      await page.click("#open-now");
      await page.waitForTimeout(700);
      const now = await drawn("Now playing");
      await page.click("#open-now");
      console.log(`     drawn: ${JSON.stringify([open, under, now])}`);
      is("nothing of the map is drawn under the picture for the whole screen, or under Now playing", open.map > 0 && quiet(under) && quiet(now));
    }

    // The artist's video.
    await page.evaluate(() => (window.FAKE_LOOK = { video: { f: "film.mp4", w: 192, h: 108, s: 1 }, logo: { f: "logo.webp", w: 600, h: 200 } }));
    await plays(64, { album_id: "al-1", artist_id: "ar-9", artist: "Somebody" });
    await page.keyboard.press("f");
    is("where there is a moving cover and a video, each has its turn", await here() && await until(() => roomOn.kind === "artist" && document.querySelector("#room-film.is-lit .room-reel.is-lit video.is-lit") && !document.querySelector("#room-film video").paused) && await page.evaluate(() => byId("room-cover").hidden && !document.querySelector("#room .moving") && document.querySelector("#room-text .room-logo img")));
    is("the colours under it rest", await until(() => !flow.frame));
    await plays(68);
    await page.waitForTimeout(120);
    await plays(64, { album_id: "al-1", artist_id: "ar-9", artist: "Somebody" });
    is("a song that was skipped and comes straight back has all of its scene", await until(() => roomOn.scene.includes("s-64")) && await here() && await until(() => roomOn.kind === "artist" ? document.querySelector("#room-film.is-lit .room-reel.is-lit video.is-lit") : !byId("room-cover").hidden && !byId("room").classList.contains("is-film")));
    if (await page.evaluate(() => roomOn.kind !== "artist")) {
      await plays(69, { album_id: "al-1", artist_id: "ar-9", artist: "Somebody" });
      await until(() => roomOn.kind === "artist" && document.querySelector("#room-film.is-lit video.is-lit"));
      await here();
    }
    await words();
    await page.waitForTimeout(900);
    await shot(page, "room-artist");
    await plays(65, { album_id: "al-1", artist_id: "ar-9", artist: "Somebody" });
    is("then it is the cover's again", await until(() => roomOn.scene.includes("s-65") && roomOn.kind === "cover") && await here() && await until(() => document.querySelector("#room-cover > .moving") && !document.querySelector("#room-film video") && flow.frame));
    await page.evaluate(() => (window.FAKE_LOOK = { video: { f: "nothing.mp4", w: 192, h: 108, s: 1 } }));
    await plays(66, { album_id: "al-2", artist_id: "ar-8", artist: "Nobody" });
    is("a video that will not come leaves it to the cover", await until(() => roomOn.scene.includes("s-66") && roomOn.kind === "artist") && await until(() => roomOn.scene.includes("s-66") && roomOn.kind === "cover", null, 15000) && await here() && await page.evaluate(() => !byId("room-cover").hidden && !document.querySelector("#room-film video")));

    // The song's own music video, for who chose that. The song's clock runs here, and can be put somewhere else.
    await page.evaluate(() => {
      window.FAKE_SONG_AT = (at) => (window.FAKE_CLOCK = performance.now() - at * 1000);
      window.playingAt = () => (performance.now() - window.FAKE_CLOCK) / 1000;
      Object.assign(window, { FAKE_VIDEOS: [7, 8], FAKE_BESIDE: 3 });
      window.FAKE_SONG_AT(2);
      return Promise.all([whoHasVideos(), setRoom({ shows: "videos" })]);
    });
    const beside = (off) => until((off) => {
      const film = document.querySelector("#room-film.is-lit .room-reel.is-lit video.is-lit");
      return film && !film.paused && film.muted && film.src.includes("/video/") && Math.abs(film.currentTime - playingAt() - off) < 0.5;
    }, off);
    await plays(7);
    is("a song's music video plays without its sound, and where the song is", await until(() => roomOn.scene.includes("s-7") && roomOn.kind === "video") && await beside(3) && await here());
    await shot(page, "room-video");
    await page.evaluate(() => window.FAKE_SONG_AT(0.5));
    is("a jump in the song is one in the video too", await beside(3));
    await page.evaluate(() => (window.isGoing = () => false));
    is("a song that is held holds it", await until(() => document.querySelector("#room-film video").paused));
    await page.evaluate(() => (window.isGoing = () => true));
    await page.evaluate(() => window.FAKE_SONG_AT(9));
    is("a video that is over leaves the rest of the song to the cover", await until(() => roomOn.scene.includes("s-7") && roomOn.kind === "cover" && !document.querySelector("#room-film video")) && await here() && await page.evaluate(() => !byId("room-cover").hidden && window.ASKED_SHOWN.at(-1) === false));
    await page.evaluate(() => delete window.FAKE_BESIDE);
    await plays(8);
    is("one that was not found in its song plays from its beginning", await until(() => { const film = document.querySelector("#room-film.is-lit video.is-lit"); return film && film.src.includes("8888") && film.loop && !film.paused && film.currentTime < 6; }));
    await plays(65, { album_id: "al-1", artist_id: "ar-9", artist: "Somebody" });
    is("a song that has none gets what it always had", await until(() => roomOn.scene.includes("s-65") && roomOn.kind !== "video") && await here());
    await page.evaluate(() => setRoom({ shows: "both" }));

    await page.keyboard.press("Escape");
    await gone();
    await page.emulateMedia({ reducedMotion: "reduce" });
    await page.evaluate(() => (window.FAKE_LOOK = { video: { f: "film.mp4", w: 192, h: 108, s: 1 } }));
    await plays(67, { album_id: "al-3", artist_id: "ar-7" });
    await page.keyboard.press("f");
    is("with less motion asked for, it is the cover, and nothing drifts", await here() && await page.evaluate(() => roomOn.kind === "cover" && !byId("room-stage").getAnimations().length && !document.querySelector("#room video")));
    await page.keyboard.press("Escape");
    await gone();
    await page.emulateMedia({ reducedMotion: "no-preference" });

    // Over an artist's page, which has a video and large letters of its own.
    const title = () => page.evaluate(() => parseFloat(getComputedStyle(document.querySelector("#room-text .room-title")).fontSize));
    await page.evaluate(() => (window.FAKE_LOOK = null));
    await plays(71, { artist_id: "ar-6" });
    await page.keyboard.press("f");
    await here();
    const large = await title();
    await page.keyboard.press("Escape");
    await gone();
    await page.evaluate(() => {
      window.FAKE_LOOK = { video: { f: "film.mp4", w: 192, h: 108, s: 1 }, still: { f: "white.webp", w: 1600, h: 900, kind: "wide" } };
      return go({ kind: "artist", id: "ar-2" });
    });
    const own = () => until(() => document.querySelector(".artist-stage video") && !document.querySelector(".artist-stage video").paused);
    await own();
    await page.evaluate(() => (window.FAKE_LOOK = null));
    await page.keyboard.press("f");
    is("over an artist's page the title is as large as anywhere", await here() && (await title()) === large);
    is("and the page's own video rests until it is back", await page.evaluate(() => {
      document.dispatchEvent(new Event("visibilitychange"));
      return [...document.querySelectorAll(".artist-stage video")].every((one) => one.paused);
    }));
    await page.keyboard.press("Escape");
    is("then it goes on", await gone() && await own());

    // The settings.
    await page.click("#go-settings");
    const chosen = () => page.evaluate(() => ["room-minutes", "room-shows"].map((id) => byId(id).selectedOptions[0].textContent).join());
    is("Settings has when it comes and what it shows", (await page.locator("#room-comes").isChecked()) && (await chosen()) === "3 minutes,Covers and artists");
    await page.selectOption("#room-minutes", "10");
    await page.selectOption("#room-shows", "covers");
    await page.click("#room-comes");
    is("each is kept, and with the switch off no minutes are to choose", await until(() => {
      const { on, minutes, shows } = roomOn.set;
      return !on && minutes === 10 && shows === "covers" && byId("room-minutes").disabled;
    }) && (await chosen()) === "10 minutes,Covers");
    await page.locator("#room-now").scrollIntoViewIfNeeded();
    await shot(page, "room-settings");
    await page.click("#room-now");
    is("and it can be seen from there", await here());
    await page.keyboard.press("Escape");
    is("which comes back to the settings", await gone() && await shown(page, "settings"));
    await page.close();
  }

  // History.
  if (part("history")) {
    let page = await open(WIDE);
    const until = (what, of) => page.waitForFunction(what, of, { timeout: 5000 }).then(() => true, () => false);
    const asked = (name) => page.evaluate((name) => window.FAKE_ASKED.filter(([one]) => one === name).map(([, args]) => args), name);
    const typed = async () => (await asked("history")).at(-1).typed;
    const reads = (words) => until((words) => document.querySelector(".past-name") && document.querySelector(".past-name").textContent === words, words);
    const field = page.locator(".past-ask .field");
    await page.click("#go-history");
    is("History opens on all time, with its numbers and its year", (await reads("All time")) && await page.evaluate(() => document.querySelector(".past-in > .ma-data").textContent === "Since August 2018" &&
      [...document.querySelectorAll(".past-numbers div")].map((one) => one.textContent).join() === "listens1,801,of music61 h,days66,artists432,songs830" &&
      document.querySelectorAll(".past-square").length === 365 && document.querySelectorAll(".past-square:disabled").length === 8 && document.querySelector(".past-year-name").textContent === "2026"));
    is("the keys are all time, the short stretches and every year before", await page.evaluate(() => [...document.querySelectorAll(".past-span")].map((one) => one.textContent).join() === "All time,This year,This month,Last 7 days,2025,2024,2023" && document.querySelector(".past-span.is-on").textContent === "All time"));
    is("the zones of the clock go with what is asked", (await asked("history"))[0].zone.length >= 1 && (await asked("history"))[0].zone.every((one) => one.length === 2 && Number.isInteger(one[0]) && Math.abs(one[1]) <= 14 * 60) && (await asked("history"))[0].now > 1700000000);
    is("what was played most stands in its parts", await page.evaluate(() => [...document.querySelectorAll(".past-part h3")].map((one) => one.textContent).join() === "Artists,Albums,Songs,New to you" && document.querySelectorAll(".past-chart").length === 3 && document.querySelector(".past .artist-card .ma-data").textContent === "300 listens"));
    await page.locator(".past-band .box-light.is-lit").waitFor({ timeout: 5000 });
    await page.waitForTimeout(900);
    await shot(page, "history");

    // The year.
    await page.locator(".past-square").nth(65).hover();
    is("a day that is pointed at says its date and how much", await page.evaluate(() => document.querySelector(".past-told").textContent === "Saturday, Mar 7  //  5 listens"));
    await page.evaluate(() => (document.querySelector(".past-part").kept = true));
    await page.locator(".past-year-head .ma-icon").first().click();
    is("the arrow goes to the year before, and leaves what is under it", await until(() => document.querySelector(".past-year-name").textContent === "2025") && (await typed()) === "" && await page.evaluate(() => document.querySelector(".past-part").kept === true && !document.querySelector(".past-square:disabled")));
    await page.locator(".past-year-head .ma-icon").nth(1).click();
    await until(() => document.querySelector(".past-year-name").textContent === "2026");
    is("there is no year after this one", await page.locator(".past-year-head .ma-icon").nth(1).isDisabled());
    await page.locator(".past-square").nth(60).click();
    is("a day that is pressed is what is asked for, session by session", (await reads("mar 2 2026")) && (await field.inputValue()) === "mar 2 2026" && await page.evaluate(() => document.querySelector(".past-view.is-on").textContent.startsWith("Day by day") && document.querySelectorAll(".past-square:not(.is-apart)").length === 1 && document.querySelector(".past-read").hidden));
    await page.locator(".past-square").nth(60).click();
    is("and pressed again it is all time", (await reads("All time")) && (await field.inputValue()) === "" && await page.evaluate(() => document.querySelector(".past-view.is-on").textContent === "Most played"));
    await page.locator(".past-square").nth(70).hover();
    await page.mouse.down();
    await page.locator(".past-square").nth(72).hover();
    await page.locator(".past-square").nth(64).hover();
    is("days are drawn over, either way", await page.evaluate(() => document.querySelectorAll(".past-square.is-drawn").length === 7 && document.querySelector(".past-told").textContent.startsWith("Mar 6 – Mar 12  //  ")));
    await shot(page, "history-drawn");
    await page.mouse.up();
    is("and are what is asked for", (await reads("mar 6 2026 to mar 12 2026")) && await page.evaluate(() => document.querySelectorAll(".past-square:not(.is-apart)").length === 7));
    await page.getByRole("button", { name: "Last 7 days", exact: true }).click();
    is("another stretch goes in its place", (await reads("Last 7 days")) && (await typed()) === "last 7 days" && await page.evaluate(() => document.querySelector(".past-span.is-on").textContent === "Last 7 days" && document.querySelector(".past-numbers div").textContent.endsWith("1,204 in the same time before")));
    // By keyboard, a key that is pressed keeps it: the next one is a Tab away.
    const holds = () => page.evaluate(() => document.activeElement.getAttribute("aria-label") || document.activeElement.textContent);
    for (const name of ["2025", "This year", "All time"]) {
      await page.getByRole("button", { name, exact: true }).focus();
      await page.keyboard.press("Enter");
      is(`"${name}" pressed by keyboard keeps it`, (await until((name) => document.querySelector(".past-span.is-on")?.textContent === name, name)) && (await holds()) === name);
    }
    await page.locator(".past-year-head .ma-icon").first().focus();
    for (const year of [2025, 2024]) {
      await page.keyboard.press("Enter");
      await until((year) => document.querySelector(".past-year-name").textContent === String(year), year);
    }
    is("so does the arrow to the year before", (await holds()) === "The year before · 2023");
    await page.keyboard.press("Enter");
    is("at the first year, where it goes no further, the year has it", (await until(() => document.querySelector(".past-year-name").textContent === "2023")) && (await holds()) === "2023");
    await page.keyboard.press("Enter");
    is("the year itself", (await reads("2023")) && (await holds()) === "2023" && await page.evaluate(() => document.activeElement.matches(".past-year-name")));
    await page.locator(".past-view").nth(1).focus();
    await page.keyboard.press("Enter");
    is("and how it is shown", await page.evaluate(() => document.activeElement === document.querySelector(".past-view.is-on") && document.activeElement.textContent.startsWith("Day by day")));
    await page.locator(".past-view").first().click();
    await page.getByRole("button", { name: "All time", exact: true }).click();
    await until(() => document.querySelector(".past-name").textContent === "All time" && document.querySelector(".past-year-name").textContent === "2026");
    await page.locator(".past-month").nth(4).click();
    is("a month is asked for by its name", (await until(() => document.querySelector(".past-ask .field").value === "may 2026")) && (await typed()) === "may 2026");

    // What is typed.
    await field.fill("mira last summer at night");
    is("names, a date and a time are read out of what is typed", (await reads("mira, Last summer, At night")) && await page.evaluate(() => document.querySelector(".past-in > .ma-data").textContent === "Jun – Aug 2026  //  9 PM – 5 AM" && [...document.querySelectorAll(".past-chip")].map((one) => one.textContent).join("|") === "Last summer · Jun – Aug 2026|At night · 9 PM – 5 AM"));
    is("the field keeps the keyboard while it is typed in", await page.evaluate(() => document.activeElement === document.querySelector(".past-ask .field")));
    await page.waitForTimeout(700);
    await shot(page, "history-typed");
    await page.getByRole("button", { name: "2024", exact: true }).click();
    is("a key changes the date and leaves the rest", (await until(() => document.querySelector(".past-ask .field").value === "mira at night 2024")) && (await typed()) === "mira at night 2024");
    await field.fill("last summer");
    await until(() => document.querySelectorAll(".past-chip").length === 1);
    await page.locator(".past-chip").click();
    is("a chip that is pressed makes them words to look for", (await until(() => document.querySelector(".past-ask .field").value === "\"last summer\"")) && (await until(() => window.FAKE_ASKED.filter(([name]) => name === "history").at(-1)[1].typed === "\"last summer\"")));
    await page.evaluate(() => { window.FAKE_SLOW_HISTORY = ({ typed }) => (typed === "zz" ? 700 : 20); });
    await field.fill("zz");
    await page.waitForTimeout(220);
    await field.fill("mira");
    await page.waitForTimeout(900);
    is("an answer that comes late does not take the place of a newer one", await page.evaluate(() => document.querySelector(".past-name").textContent === "mira"));
    await page.evaluate(() => { delete window.FAKE_SLOW_HISTORY; });
    await field.fill("zzz");
    is("when there is nothing like it, that is said", (await reads("zzz")) && await page.evaluate(() => document.querySelector(".past-body").textContent === "You listened to nothing like that. Try fewer words, or a longer time." && document.querySelector(".past-views").hidden));
    await shot(page, "history-nothing");
    await page.locator(".past-ask .ma-icon").click();
    is("the cross goes back to all time", (await reads("All time")) && (await field.inputValue()) === "" && !(await page.locator(".past-ask .ma-icon").isVisible()));

    // What was played most.
    await page.locator(".past-part .past-more").first().click();
    is("More shows the rest of a part", await page.evaluate(() => document.querySelectorAll(".past-part")[0].querySelectorAll(".artist-card").length === 30));
    is("what is not in the library stands there, and can only be wanted", await page.evaluate(() => {
      const row = document.querySelector(".past-songs .is-outside"), card = document.querySelector(".past .artist-card.is-outside");
      return row.title === "Not in your library" && row.querySelectorAll("button").length === 1 && row.querySelector("button").matches(".want-key") && card.tagName === "DIV" && document.querySelector(".past .grid .card.is-outside").tagName === "DIV";
    }));
    await page.evaluate(() => (byId("library").scrollTop = document.querySelector(".past-songs").offsetTop - 120));
    await now300(page);
    is("the counts of the songs stand in one line", await page.evaluate(() => {
      const rows = [...document.querySelectorAll(".past-songs .past-row")].slice(0, 10), box = (one, part) => one.querySelector(part).getBoundingClientRect();
      return rows.every((one) => Math.abs(box(one, ".past-much").right - box(rows[0], ".past-much").right) < 1 && Math.abs(box(one, ".cover").left - box(rows[0], ".cover").left) < 1 && box(one, ".cover").width === 40);
    }));
    await page.locator(".past-songs .past-row").nth(3).hover();
    await shot(page, "history-songs");
    await page.locator(".past-songs .track-title").nth(3).click();
    is("a song that is pressed plays, with the others that are here", await until(() => window.FAKE_ASKED.some(([name]) => name === "queue_play")) && await page.evaluate(() => {
      const [, { songs, at, from }] = window.FAKE_ASKED.find(([name]) => name === "queue_play");
      return songs.length === 34 && songs[at].id === "s-3" && from.kind === "history" && from.id === "" && from.name === "Most played, all time";
    }));
    const played = (await asked("queue_play")).length;
    await page.locator(".past-songs .past-row").nth(4).hover();
    await page.locator(".past-songs .past-row").nth(4).locator(".mini").nth(1).click();
    await now300(page);
    is("and one of its keys adds it to the queue", (await asked("queue_play")).length === played && (await asked("queue_add")).length === 1);
    await page.locator(".past-charts").scrollIntoViewIfNeeded();
    await page.locator(".past-column").nth(21).hover();
    is("a column says what it stands for", await page.evaluate(() => /^9 PM – 10 PM  \/\/  \d+  \/\/  \d+%$/.test(document.querySelector(".past-chart .ma-data").textContent)));
    await shot(page, "history-charts");
    await page.locator(".past-column").nth(21).click();
    is("and is asked for when it is pressed", (await reads("9pm on the clock")) && (await field.inputValue()) === "9pm");

    // What was chosen last stays, for a day too.
    const viewed = () => page.evaluate(() => document.querySelector(".past-view.is-on").textContent.replace(/[\d,]+ sessions?$/, ""));
    await page.locator(".past-ask .ma-icon").click();
    await reads("All time");
    await page.locator(".past-view").nth(0).click();
    await page.locator(".past-square").nth(60).click();
    is("Most played stays when a day is pressed", (await reads("mar 2 2026")) && (await viewed()) === "Most played");
    await page.locator(".past-view").nth(1).click();
    await page.locator(".past-month").nth(2).click();
    is("and Day by day when a month is", (await until(() => document.querySelector(".past-ask .field").value === "mar 2026" && document.querySelector(".past-name").textContent !== "mar 2 2026")) && (await viewed()) === "Day by day" && await page.evaluate(() => localStorage.getItem("past-view") === "days"));
    await page.locator(".past-ask .ma-icon").click();
    await reads("All time");
    await page.locator(".past-span", { hasText: "This year" }).click();
    is("and a year", (await until(() => document.querySelector(".past-ask .field").value === "this year" && /^This year/.test(document.querySelector(".past-name").textContent))) && (await viewed()) === "Day by day");
    await page.locator(".past-view").nth(0).click();
    await field.fill("9pm");
    await reads("9pm on the clock");

    // Day by day.
    await page.locator(".past-view").nth(1).click();
    is("day by day has every session under its day", await until(() => document.querySelectorAll(".past-session").length === 12) && await page.evaluate(() => document.querySelectorAll(".past-day").length === 6 && document.querySelector(".past-day").textContent === "Wednesday, Dec 23" && document.querySelector(".past-time").textContent === "10:10 PM – 10:58 PM"));
    is("a long one is folded, a short one is not", await page.evaluate(() => {
      const [one, other] = document.querySelectorAll(".past-session");
      return one.querySelectorAll(".past-row").length === 8 && one.querySelector(".past-more").textContent === "All 14 songs" && other.querySelectorAll(".past-row").length === 4 && !other.querySelector(".past-more");
    }));
    await page.evaluate(() => (byId("library").scrollTop = document.querySelector(".past-day").offsetTop - 120));
    await now300(page);
    await shot(page, "history-days");
    // The rows that are there stay the ones they are: drawn anew, their covers and their bookmark would go out for a moment.
    await until(() => document.querySelector(".past-session .want-key.is-on"));
    is("and unfolds, with the rows that are there left alone", await page.evaluate(() => {
      const one = document.querySelector(".past-session"), were = [...one.querySelectorAll(".past-row")];
      one.querySelector(".past-more").click();
      const rows = [...one.querySelectorAll(".past-row")];
      return rows.length === 14 && were.length === 8 && were.every((row, nth) => rows[nth] === row) && Boolean(one.querySelector(".want-key.is-on"));
    }));
    // One that is not in the library has a bookmark, lit when it is on the wishlist already. The same song stands in the next session too.
    const marks = () => page.evaluate(() => [0, 1].map((nth) => [...document.querySelectorAll(".past-session")[nth].querySelectorAll(".want-key")].map((key) => Number(key.classList.contains("is-on"))).join("")).join());
    is("a song that is not here has a bookmark, and the one that is wanted is lit", await until(() => document.querySelector(".past-session .want-key.is-on")) && (await marks()) === "0100,0" && await page.evaluate(() => [...document.querySelectorAll(".past-session")].every((one) => one.querySelectorAll(".want-key").length === one.querySelectorAll(".is-outside").length)));
    const [all, more] = (await asked("wanted_songs")).slice(-2).map((one) => one.songs);
    is("one question is asked for all that were drawn, and after unfolding one for the new rows", all.length >= 4 && more.length === 2 && [...all, ...more].every((one) => one.artist && one.title), [all.length, more.length]);
    await page.locator(".past-session").first().locator(".want-key").first().click();
    is("a press puts it on the wishlist, and every row of that song says so", await until(() => document.querySelectorAll(".past-session")[1].querySelector(".want-key.is-on")) && (await marks()) === "1100,1" && await page.evaluate(() => {
      const { kind, title, artist, album, source } = window.FAKE_ASKED.filter(([name]) => name === "want_add").at(-1)[1].what;
      return kind === "song" && Boolean(title && artist && album) && source === "stats";
    }));
    await page.mouse.move(5, 5);
    await now300(page);
    await shot(page, "history-wanted");
    await page.locator(".past-session").nth(1).locator(".want-key").click();
    is("and another takes it off again", await until(() => !document.querySelectorAll(".past-session")[1].querySelector(".want-key.is-on")) && (await marks()) === "0100,0");
    await page.evaluate(() => { window.FAKE_NO_WANT = "Atlas can't be reached right now."; });
    await page.locator(".past-session").nth(1).locator(".want-key").click();
    is("why it can't be wanted is said, and nothing changes", await until(() => byId("library-said").textContent === "Atlas can't be reached right now.") && (await marks()) === "0100,0");
    await page.evaluate(() => { window.FAKE_NO_WANT = ""; });
    await page.locator(".past-session").first().locator(".past-row").nth(6).locator(".track-title").click();
    is("a song in a session plays the session from there", await until((played) => window.FAKE_ASKED.filter(([name]) => name === "queue_play").length > played, played) && await page.evaluate(() => {
      const { songs, at, from } = window.FAKE_ASKED.filter(([name]) => name === "queue_play").at(-1)[1], what = window.FAKE_ASKED.filter(([name]) => name === "history_songs").at(-1)[1];
      return what.ids === null && what.at === 1798080000 && songs.length === 9 && songs[at].nth === 6 && from.id === "dec 23 2026" && from.name === "Dec 23, 2026, 10:10 PM";
    }));
    await page.evaluate(() => { window.FAKE_NO_MORE = "Atlas can't be reached right now."; byId("library").scrollTop = 1e6; });
    is("more that can't be had says why", await until(() => document.querySelector(".past-end")?.textContent === "Atlas can't be reached right now. Try again"));
    const missed = (await asked("history_more")).length;
    await page.evaluate(() => void here.again());
    is("and is asked for again with the page", await until((missed) => window.FAKE_ASKED.filter(([name]) => name === "history_more").length > missed && document.querySelector(".past-end .ma-btn"), missed));
    await page.evaluate(() => { window.FAKE_NO_MORE = ""; });
    await page.locator(".past-end .ma-btn").click();
    is("more of them come as the end comes near", await until(() => document.querySelectorAll(".past-session").length === 20) && (await asked("history_more"))[0].before === 1798080000 - 11 * 43200 && !(await page.locator(".past-end").count()));
    await page.evaluate(() => (byId("library").scrollTop = 0));
    await field.fill("mira");
    is("with names, a session shows what was found in it", (await reads("mira")) && await page.evaluate(() => {
      const one = document.querySelector(".past-session");
      return one.querySelector(".ma-data").textContent === "3 of 14 songs" && one.querySelectorAll(".past-row").length === 3 && one.querySelector(".past-more").textContent === "All 14 songs";
    }));
    await page.locator(".past-session .past-more").first().click();
    is("and the others around it, paler", await page.evaluate(() => document.querySelector(".past-session").querySelectorAll(".past-row.is-around").length === 11));

    // Away and back, and what is new.
    await page.click("#go-library");
    await until(() => document.querySelector("#view .grid"));
    await page.click("#back");
    is("Back has what was asked for", (await reads("mira")) && (await field.inputValue()) === "mira" && await page.evaluate(() => document.querySelector(".past-view.is-on").textContent.startsWith("Day by day")));
    const before = (await asked("history")).length;
    await page.evaluate(() => { window.FAKE_NEW_LISTENS = true; lookedAt = -Infinity; return lookForListens(); });
    is("new listens come in by themselves", (await asked("history")).length === before + 1 && await until(() => document.querySelector(".past-name").textContent === "mira"));
    await page.evaluate(() => { window.FAKE_HEARD = { mark: "none", all: 0, listens: 0 }; });
    await page.click("#go-history");
    is("before there is anything, it says where it will come from", await until(() => document.querySelector(".past-body") && document.querySelector(".past-body").textContent === "There is nothing yet. Atlas gets what you listen to from ListenBrainz."));
    await page.evaluate(() => { delete window.FAKE_HEARD; });
    await page.setViewportSize({ width: 900, height: 600 });
    await page.click("#go-history");
    await reads("All time");
    const out = [];
    for (const [width, view] of [[900, 0], [900, 1], [1920, 0], [1920, 1]]) {
      await page.setViewportSize({ width, height: width === 900 ? 600 : 1080 });
      await page.locator(".past-view").nth(view).click();
      await page.waitForTimeout(350);
      if (await page.evaluate(() => { const box = document.querySelector(".past").getBoundingClientRect(); return [...document.querySelectorAll(".past *:not(.box-light, .box-light *, .past-numbers *, .photo-behind)")].some((one) => one.getBoundingClientRect().right > box.right + 1.5) || byId("library").scrollWidth > byId("library").clientWidth + 1; })) out.push(`${width}/${view}`);
      if (width === 900) await shot(page, `history-small-${view}`);
    }
    if (out.length) console.log(`     hangs out: ${out.join("; ")}`);
    is("nothing hangs out of the page, small or large", !out.length);
    await page.close();

    page = await open(WIDE, "#offline");
    await page.click("#go-history");
    is("History is there without a connection, and does not ask Atlas", (await page.locator(".past-name").textContent({ timeout: 5000 })) === "All time" && !(await page.evaluate(() => window.FAKE_ASKED.some(([name]) => name === "history_look"))));
    await page.locator(".past-songs .track-title").nth(0).click();
    is("a song that is not on this computer says that it needs one", await page.evaluate(() => byId("library-said").textContent === "This song needs a connection." && !window.FAKE_ASKED.some(([name]) => name === "queue_play")));
    await page.close();
  }

  // History over time: what is typed with Enter after it, songs that go by while it is on show, and a new day.
  if (part("history-goes-on")) {
    let page = await open(WIDE);
    const until = (what, of, timeout = 5000) => page.waitForFunction(what, of, { timeout }).then(() => true, () => false);
    const asked = (name) => page.evaluate((name) => window.FAKE_ASKED.filter(([one]) => one === name).map(([, args]) => args), name);
    const reads = (words) => until((words) => document.querySelector(".past-name") && document.querySelector(".past-name").textContent === words, words);
    const field = page.locator(".past-ask .field");

    // Enter right after the last letter.
    await page.click("#go-history");
    await reads("All time");
    await field.click();
    const asks = (await asked("history")).length;
    await page.keyboard.type("mira", { delay: 15 });
    await page.keyboard.press("Enter");
    is("Enter right after the last letter asks for what was typed", await reads("mira"));
    await page.waitForTimeout(400);
    is("and once", (await asked("history")).length === asks + 1 && (await asked("history")).at(-1).typed === "mira");
    await page.keyboard.type(" last summer", { delay: 90 });
    await page.keyboard.press("Enter");
    is("also for who types slowly", (await reads("mira, Last summer")) && await page.evaluate(() => document.querySelectorAll(".past-chip").length === 1));
    await field.fill("");
    await reads("All time");

    // A song goes by: what was heard since is there from the next look on.
    const goesBy = (n, heard) => page.evaluate(({ n, heard }) => {
      window.FAKE_BROUGHT = { FAKE_NEW_LISTENS: true, FAKE_HEARD: heard };
      lookedAt = -Infinity;
      window.FAKE_PLAYER({}, { songs: queue.songs, serials: queue.songs.map((unused, at) => 900 + n * 20 + at), at: (queue.at + 1) % queue.songs.length });
    }, { n, heard });
    const told = await page.evaluate(() => window.__TAURI__.core.invoke("history", { typed: "", now: 0, zone: [], year: null }));
    const session = (n, more) => ({ ...told.sittings.some[n], ...more }), [first, ...others] = told.sittings.some;
    const grown = { ...first, listens: 15, found: 15, songs: [...first.songs, { ...first.songs[0], time: "11:02 PM" }] };
    const newer = (nth) => session(1, { at: first.at + nth * 43200, day: "Thursday, Dec 24", date: "dec 24 2026", time: `${nth}:05 AM – ${nth}:40 AM` });
    const list = () => page.evaluate(() => [...document.querySelectorAll(".past-session")].map((one) => { let day = one; while (!day.matches(".past-day")) day = day.previousElementSibling; return `${day.textContent} ${one.querySelector(".past-time").textContent}`; }));

    // What was played most.
    await page.locator(".past-part .past-more").first().click();
    // (the photos come a moment after the cards)
    await page.waitForTimeout(900);
    await page.evaluate(() => { for (const one of document.querySelectorAll(".past :is(.artist-card, .card, .past-row, .cover)")) one.kept = true; byId("library").scrollTop = 500; });
    const counted = (await asked("history")).length;
    await goesBy(1, { mark: "g1", listens: 1802, top: { ...told.top, artists: told.top.artists.map((one, n) => ({ ...one, times: n ? one.times : 301 })), songs: [told.top.songs[1], told.top.songs[0], ...told.top.songs.slice(2)] } });
    is("a song that goes by is in the numbers, though nobody pressed anything", await until(() => document.querySelector(".past-numbers dd").textContent === "1,802" && document.querySelector(".past .artist-card .ma-data").textContent === "301 listens") && (await asked("history")).length === counted + 1);
    const stays = await page.evaluate(() => [[...document.querySelectorAll(".past :is(.artist-card, .card, .past-row, .cover)")].filter((one) => !one.kept).map((one) => one.outerHTML.slice(0, 200)), document.querySelector(".past-body").getAnimations().length, document.querySelectorAll(".past-part")[0].querySelectorAll(".artist-card").length, byId("library").scrollTop]);
    is("the cards and covers stay the ones they are, nothing fades, and what was unfolded stays so", JSON.stringify(stays) === "[[],0,30,500]", stays);
    is("and a song that was heard more goes up", await page.evaluate((wanted) => [...document.querySelectorAll(".past-songs .past-row")].slice(0, 3).map((row) => `${row.querySelector(".past-mark").textContent} ${row.querySelector(".track-title").textContent}`).join() === wanted, [1, 0, 2].map((n, at) => `${at + 1} ${told.top.songs[n].title}`).join()));

    // Every session. A new one is on top, and the one before has a song more.
    await page.locator(".past-view").nth(1).click();
    await until(() => document.querySelectorAll(".past-session").length === 12);
    await page.evaluate(() => {
      byId("library").scrollTop = 0;
      document.querySelector(".past-session .past-more").click();
      for (const one of document.querySelectorAll(".past-session, .past-session .past-row")) one.kept = true;
    });
    await page.waitForTimeout(400);
    await goesBy(2, { mark: "g2", sittings: { count: 21, some: [newer(1), grown, ...others.slice(0, 10)] } });
    is("a new session comes on top of the others", await until(() => document.querySelector(".past-day").textContent === "Thursday, Dec 24") && (await list()).length === 13);
    is("the others are left as they are, and the last one gets its song", await page.evaluate(() => {
      const all = [...document.querySelectorAll(".past-session")], rows = [...all[1].querySelectorAll(".past-row")];
      return !all[0].kept && all.slice(1).every((one) => one.kept) && rows.length === 15 && rows.every((row, nth) => Boolean(row.kept) === nth < 14) && !document.querySelector(".past-body").getAnimations().length;
    }));
    await page.evaluate(() => (byId("library").scrollTop = 1e6));
    await until(() => document.querySelectorAll(".past-session").length >= 21);
    const all = await list();
    is("what comes as one goes down goes on from there: each session once", all.length === 21 && new Set(all).size === 21 && !(await page.locator(".past-end").count()), all.length);

    // Somebody is further down when the next one comes.
    await page.evaluate(() => document.querySelectorAll(".past-session")[14].scrollIntoView({ block: "start" }));
    await page.waitForTimeout(300);
    const high = () => page.evaluate(() => Math.round(document.querySelectorAll(".past-session")[document.querySelectorAll(".past-session").length - 7].getBoundingClientRect().top));
    const was = await high();
    await goesBy(3, { mark: "g3", sittings: { count: 22, some: [newer(2), newer(1), grown, ...others.slice(0, 9)] } });
    is("further down, all of what was there stays", await until(() => document.querySelectorAll(".past-session").length === 22) && new Set(await list()).size === 22);
    await page.waitForTimeout(200);
    is("and does not move", Math.abs((await high()) - was) <= 1, [was, await high()]);
    const looks = (await asked("history_look")).length;
    await page.evaluate(() => { lookedAt = -Infinity; document.dispatchEvent(new Event("visibilitychange")); });
    is("who comes back to the window has what was heard meanwhile", await until((looks) => window.FAKE_ASKED.filter(([name]) => name === "history_look").length === looks + 1, looks));

    // It is behind Back when more was heard.
    await page.click("#go-library");
    await until(() => shown && here.kind === "library");
    await page.evaluate(() => { Object.assign(window.FAKE_HEARD, { mark: "g4", listens: 1900 }); window.FAKE_BROUGHT = {}; lookedAt = -Infinity; return lookForListens(); });
    await page.click("#back");
    // (in the new look the page slides in, and is not there yet at the first look)
    is("Back has what was heard meanwhile", await until(() => document.querySelector(".past-numbers dd")?.textContent === "1,900") && await page.evaluate(() => document.querySelectorAll(".past-session").length === 22));
    await page.close();

    // The day turns, and the computer is taken to another zone.
    page = await open(WIDE, "", true, { before: `{
      const Real = Date, begun = Real.now();
      window.SHIFT = new Real("2026-12-31T23:58:00").getTime() - begun;
      window.Date = class extends Real {
        constructor(...given) { given.length ? super(...given) : super(Real.now() + window.SHIFT); }
        static now() { return Real.now() + window.SHIFT; }
      };
    }` });
    await page.click("#go-history");
    await reads("All time");
    const field2 = page.locator(".past-ask .field");
    await field2.fill("last 7 days");
    await reads("Last 7 days");
    await page.waitForTimeout(300);
    const days = (await asked("history")).length;
    await page.evaluate(() => { window.FAKE_HEARD = { mark: "new day", listens: 77 }; window.SHIFT += 3 * 60000; });
    is("a page that is left open over midnight becomes the new day's by itself", await until(() => document.querySelector(".past-numbers dd").textContent === "77", null, 8000) && (await asked("history")).length === days + 1);
    is("with what was typed, and the keyboard still there", await page.evaluate(() => { const field = document.querySelector(".past-ask .field"); return field.value === "last 7 days" && document.activeElement === field && document.querySelector(".past-name").textContent === "Last 7 days"; }));
    await page.waitForTimeout(5500);
    is("and is left alone from there on", (await asked("history")).length === days + 1);
    await page.evaluate(() => {
      const own = Intl.DateTimeFormat.prototype.resolvedOptions;
      Intl.DateTimeFormat.prototype.resolvedOptions = function () { return { ...own.call(this), timeZone: "Asia/Tokyo" }; };
      Date.prototype.getTimezoneOffset = () => -540;
    });
    await field2.fill("");
    await until(() => document.querySelector(".past-name").textContent === "All time");
    is("in another zone its clock counts from there on", JSON.stringify((await asked("history")).at(-1).zone.at(-1)[1]) === "540", (await asked("history")).at(-1).zone);

    // A calendar that is left behind. What listens on the window is counted from here on.
    await page.evaluate(() => {
      window.LISTENS = [];
      const { addEventListener: add, removeEventListener: remove } = window;
      window.addEventListener = function (kind, does, how) { if (kind.startsWith("pointer")) window.LISTENS.push({ kind, does, signal: how?.signal }); return add.call(this, kind, does, how); };
      window.removeEventListener = function (kind, does, how) { window.LISTENS = window.LISTENS.filter((one) => one.kind !== kind || one.does !== does); return remove.call(this, kind, does, how); };
    });
    await field2.fill("mira");
    await until(() => document.querySelector(".past-name").textContent === "mira");
    await page.click("#go-library");
    await until(() => shown && here.kind === "library");
    await page.click("#go-history");
    await until(() => shown && here.kind === "history" && document.querySelector(".past-name").textContent === "All time");
    await page.locator(".past-square").nth(70).hover();
    await page.mouse.down();
    await page.locator(".past-square").nth(72).hover();
    await page.mouse.up();
    is("days are drawn over, and no calendar goes on listening", await until(() => document.querySelector(".past-ask .field").value === "mar 12 2026 to mar 14 2026") && await page.evaluate(() => window.LISTENS.filter((one) => !one.signal?.aborted).length === 0), await page.evaluate(() => window.LISTENS.length));
    await page.close();
  }

  // The Inbox: what waits, what is on its way, what came in; a search on Soulseek; and a folder that needs a look.
  if (part("inbox")) {
    const page = await open(WIDE);
    const until = (what, of, timeout = 5000) => page.waitForFunction(what, of, { timeout }).then(() => true, () => false);
    const asked = (what) => page.evaluate((name) => window.FAKE_ASKED.filter(([one]) => one === name).map(([, given]) => given), what);
    const key = (of, words) => page.locator(`${of} button`, { hasText: words });
    is("the Inbox tab has the number of albums that wait, and so does the app's icon", await until(() => document.querySelector("#go-inbox .tab-count")) && await page.evaluate(() => {
      const tab = byId("go-inbox");
      return tab.querySelector(".tab-count").textContent === "5" && tab.getAttribute("aria-label") === "Inbox. 5 albums wait";
    }) && (await asked("badge")).at(-1).count === 5);
    await page.click("#go-inbox");
    const tab = (name) => page.locator(`.box-head [data-tab="${name}"]`);
    const onShow = () => page.evaluate(() => [...document.querySelectorAll(".tray > .tray-panel")].filter((one) => one.checkVisibility()).length === 1 && document.querySelector(".box-head .past-view.is-on").dataset.tab);
    is("the Inbox opens with what waits, and has five names in one row, with how much there is of each", await until(() => document.querySelectorAll(".tray-card").length === 5 && document.querySelector('.box-head [data-tab="fixes"] .ma-data').textContent && document.querySelector('.box-head [data-tab="arrived"] .ma-data').textContent) && (await onShow()) === "waiting" && await page.evaluate(() => {
      const names = [...document.querySelectorAll(".box-head .past-view")];
      return names.map((one) => one.innerText.replace(/\s+/g, " ").trim().toLowerCase()).join() === "waiting 5,fixes 5,wanted 9,releases 34,arrived 16" && new Set(names.map((one) => one.getBoundingClientRect().top)).size === 1 && byId("go-inbox").classList.contains("is-on") && byId("where-line").hidden;
    }));
    is("a line says how those that wait stand, and one key imports all that are ready", await page.evaluate(() => document.querySelector(".is-waiting .box-slim .ma-data").textContent === "2 ready  //  1 you have already  //  2 need a look  //  3 on their way" && document.querySelector(".is-waiting .box-slim .ma-btn").textContent === "Import the 2 that are ready"));
    const steps = await page.evaluate(() => trail.length);
    await page.click("#go-inbox");
    is("its own tab pressed again leaves it as it is", await page.evaluate((many) => trail.length === many && document.querySelectorAll(".tray-card").length === 5, steps));
    is("each album says how it stands, in the light of its cover", await until(() => document.querySelectorAll(".tray-card .box-light.is-lit").length >= 3) && await page.evaluate(() => {
      const cards = [...document.querySelectorAll(".tray-card")], keys = (card) => [...card.querySelectorAll(".tray-keys button")].filter((one) => !one.hidden).map((one) => one.textContent || one.title).join();
      return cards.map((card) => card.querySelector(".tray-state").textContent).join("|") === "Ready · 98%|Ready · 96%|You have this already · 99%|2 songs missing · 84%|Nobody knows this release" &&
        keys(cards[0]) === "Import,Look at it,Throw it out" && keys(cards[2]) === "Look at it,Throw it out" && cards[4].querySelector(".wish-bare").textContent === "VA_unsorted_rips-2009" && cards[4].querySelector(".tray-artist").hidden;
    }));
    is("the field for Soulseek is on the right, at the top", await page.evaluate(() => {
      const box = document.querySelector(".box-head .past-ask").getBoundingClientRect(), all = document.querySelector(".tray").getBoundingClientRect(), last = document.querySelector('.box-head [data-tab="arrived"]').getBoundingClientRect();
      return Math.abs(box.right - all.right) < 2 && box.width <= 280 && box.left > last.right && box.top < last.bottom && box.bottom > last.top;
    }));
    const inside = () => page.evaluate(() => [...document.querySelectorAll(".tray-card, .tray-load, .tray-came")].filter((card) => card.checkVisibility()).every((card) => {
      const box = card.getBoundingClientRect();
      return card.scrollWidth <= card.clientWidth + 1 && [...card.querySelectorAll("button, p")].filter((one) => one.offsetParent).every((one) => one.getBoundingClientRect().right <= box.right + 1);
    }));
    is("nothing hangs out of its card", await inside());
    await until(() => [...document.querySelectorAll(".tray-card img")].every((one) => one.complete && one.classList.contains("is-in") !== false));
    await page.waitForTimeout(900);
    await shot(page, "inbox");

    await page.locator(".is-waiting .box-slim .link").click();
    is("the words about what is on its way lead to it", (await onShow()) === "wanted" && await until(() => document.querySelectorAll(".tray-load").length === 5));
    is("each download says how far it is, with the keys that make sense", await page.evaluate(() => {
      const rows = [...document.querySelectorAll(".tray-load")], keys = (row) => [...row.querySelectorAll(".tray-keys button")].filter((one) => !one.hidden).map((one) => one.title.split(" ")[0]).join();
      return rows.map(keys).join("|") === "Stop|Stop|Stop|Ask,Take|Take" && rows[1].querySelector(".tray-state").textContent === "7 of 11 here · 2 min left · 2.4 MB/s" && getComputedStyle(rows[1]).getPropertyValue("--far") === "0.64";
    }));
    is("one from the wishlist has its cover, its own name and who it is by", await page.evaluate(() => {
      const [one, other] = document.querySelectorAll(".tray-load");
      return one.querySelector(".tray-load-title").textContent === "Kilo" && one.querySelector(".tray-load-words .small").textContent === "Ines Duarte" && one.querySelector("img").src.endsWith("/sleeve/rg-9/500") && other.querySelector(".tray-load-title").textContent === "Mira Vale - Low Orbit" && other.querySelector(".wish-bare");
    }) && await inside());

    // It changes in place.
    await page.evaluate(() => {
      window.firstLoad = document.querySelectorAll(".tray-load")[1];
      window.firstLoad.querySelector(".tray-load-title").click();
      window.FAKE_TRAY = { moving: [{ user: "somebody5", dir: "music\\Low Orbit", title: "Low Orbit", artist: null, sleeve: null, want: null, state: "active", words: "9 of 11 here · 1 min left · 2.4 MB/s", percent: 82, facts: "FLAC", files: [{ name: "01.flac", size: "34 MB", state: "done", words: "Here", percent: 100 }] }] };
    });
    is("a download goes on in the same row, which stays open", await until(() => document.querySelectorAll(".tray-load").length === 1 && document.querySelector(".tray-load .tray-state").textContent.startsWith("9 of 11")) &&
      await page.evaluate(() => document.querySelector(".tray-load") === window.firstLoad && window.firstLoad.classList.contains("is-open") && window.firstLoad.querySelectorAll(".tray-file").length === 1));
    await page.evaluate(() => { delete window.FAKE_TRAY; });
    await until(() => document.querySelectorAll(".tray-load").length === 5);
    await page.locator(".tray-load").nth(2).getByTitle("Stop it").click();
    is("stopping one says so, and asks for that one only", await until(() => document.querySelectorAll(".tray-load")[2].dataset.state === "failed") && JSON.stringify(await asked("soulseek_change")) === JSON.stringify([{ act: "stop", user: "somebody6", dir: "music\\Soft Static" }]));
    await key(".tray-moving", "Clear finished").click();
    is("the finished ones can be taken off the list", await until(() => document.querySelectorAll(".tray-load").length === 4 && [...document.querySelectorAll(".tray-moving .line button")].every((one) => one.hidden)));

    // Importing.
    await tab("waiting").click();
    await page.locator(".tray-card").first().locator("button", { hasText: /^Import$/ }).click();
    is("a ready one is imported with a press, and says that it is", await until(() => document.querySelector(".tray-card").classList.contains("is-doing") && document.querySelector(".tray-card .tray-state").textContent === "Importing") &&
      JSON.stringify(await asked("inbox_tell")) === JSON.stringify([{ what: { act: "ready", keys: ["k1"] } }]) && await page.evaluate(() => document.querySelector("#go-inbox .tab-count").textContent === "4"));
    await page.evaluate(() => (window.FAKE_NO_TELL = "Nothing was ready to import on its own."));
    await page.locator(".tray-card").nth(1).locator("button", { hasText: /^Import$/ }).click();
    is("what Doctor would not do is said on that album", await until(() => document.querySelectorAll(".tray-card")[1].querySelector(".small.is-wrong")?.textContent === "Nothing was ready to import on its own."));
    await page.evaluate(() => { delete window.FAKE_NO_TELL; });
    await page.locator(".tray-card").nth(4).getByTitle("Throw it out").click();
    is("throwing out asks first", await until(() => byId("ask").open && byId("ask").textContent.includes("stays there for 14 days")) && (await asked("inbox_tell")).length === 2);
    await key("#ask", "Throw it out").click();
    is("and then it is gone from the Inbox", await until(() => document.querySelectorAll(".tray-card").length === 4) && (await asked("inbox_tell")).at(-1).what.act === "out");
    await tab("arrived").click();
    await page.locator(".tray-came").nth(1).hover();
    is("what came in opens its album, once Navidrome has it", await page.evaluate(() => {
      const [first, second] = document.querySelectorAll(".tray-came");
      return Boolean(first.querySelector(".wish-open")) && !second.querySelector(".wish-open") && second.querySelector(".wish-bare").textContent === "Paper Lanterns";
    }));
    await page.locator(".tray-came").nth(1).getByTitle("Undo this import").click();
    await key("#ask", "Undo it").click();
    is("and an import can be undone", await until(() => document.querySelectorAll(".tray-came")[1].querySelector(".ma-data").textContent === "Putting it back in the Inbox"));
    await page.evaluate(() => (window.FAKE_TRAY = { came: [{ id: "h-9", title: "Kilo", artist: "Ines Duarte", album: null, words: "", day: "Yesterday", undo: true, doing: "", failed: "Couldn't undo it: that album is not in the library any more." }] }));
    is("an import that could not be undone says why", await until(() => [...document.querySelectorAll(".tray-came .is-wrong")].some((one) => !one.hidden && one.textContent.startsWith("Couldn't undo it"))));
    await page.evaluate(() => { delete window.FAKE_TRAY; });
    await until(() => document.querySelectorAll(".tray-came").length === 7);
    await key(".tray-outs", "Show").click();
    await page.locator(".tray-outs").scrollIntoViewIfNeeded();
    await shot(page, "inbox-lower");
    await key(".tray-outs", "Put it back").click();
    is("what is in the trash can be put back", await until(() => document.querySelector(".tray-outs").hidden));
    await tab("waiting").click();
    await page.evaluate(() => (window.FAKE_TRAY = { inbox_why: "Library Doctor says: It is starting." }));
    is("when Doctor is away, what waits is not said to be gone", await until(() => document.querySelector(".is-waiting > .is-wrong").textContent.startsWith("Library Doctor says"), null, 8000) && await page.evaluate(() => document.querySelectorAll(".tray-card").length === 4 && document.querySelector("#go-inbox .tab-count").textContent === "3" && document.querySelector(".is-waiting .tray-nothing").hidden));
    await page.evaluate(() => { delete window.FAKE_TRAY; });
    await page.evaluate(() => (window.FAKE_NO_TRAY = "Library Doctor can't be reached: the connection was closed."));
    is("when nobody answers it is said, and what was there stays", await until(() => document.querySelector(".is-waiting > .is-wrong").textContent.startsWith("Library Doctor can't be reached"), null, 8000) && await page.evaluate(() => document.querySelectorAll(".tray-card").length === 4));
    await page.evaluate(() => { delete window.FAKE_NO_TRAY; });
    is("and it is quiet again once they do", await until(() => document.querySelector(".is-waiting > .is-wrong").hidden, null, 8000));

    // A search.
    await page.fill(".box-head .field", "tall houses  paper lanterns");
    await page.keyboard.press("Enter");
    is("a search says which copies are lossless, the best ones first, and folds the others", await until(() => document.querySelectorAll(".seek-row").length === 20) && await page.evaluate(() => {
      const rows = [...document.querySelectorAll(".seek-row")];
      return rows[0].querySelector(".seek-kind").innerText.replace(/\s+/g, " ") === "24/96 FLAC" && rows.every((row) => !row.classList.contains("is-lossy")) && document.querySelector(".seek-lossless .ma-data").textContent === "23" && document.querySelector(".seek-lossy .artist-kind .ma-data").textContent === "6" &&
        document.querySelector(".seek-lossy-box").hidden && byId("go-inbox").classList.contains("is-on") && document.querySelector(".tray-name").textContent === "tall houses  paper lanterns";
    }) && (await asked("soulseek_search")).length === 1);
    await page.waitForTimeout(500);
    await shot(page, "soulseek");
    is("one that is on its way already can't be asked for twice", await page.evaluate(() => {
      const row = document.querySelectorAll(".seek-row")[2];
      return row.querySelector(".seek-get").hidden && row.querySelector(".tray-state").textContent === "On its way";
    }));
    await key(".seek-lossless", "More · 3").click();
    await key(".seek-lossy", "Show").click();
    is("there is more, and the ones with a loss", await page.evaluate(() => document.querySelectorAll(".seek-lossless .seek-row").length === 23 && document.querySelectorAll(".seek-lossy .seek-row.is-lossy").length === 6 && document.querySelector(".seek-lossless > .ma-btn").hidden));
    await key(".seek-sorts", "Size").click();
    is("they can be sorted", await page.evaluate(() => document.querySelector(".seek-row .seek-who .ma-data").textContent === "peer0") && await key(".seek-sorts", "Quality").click().then(() => page.evaluate(() => document.querySelector(".seek-row .seek-who .ma-data").textContent === "peer22")));
    await key(".seek-sorts", "Best first").click();
    await page.locator(".seek-row").first().locator(".tray-load-title").click();
    is("a copy opens to its songs, with a key for all of the folder", await page.evaluate(() => document.querySelectorAll(".seek-row")[0].querySelectorAll(".tray-file").length === 11));
    await key(".seek-row", "See all of the folder").click();
    is("which is asked for only then", await until(() => document.querySelectorAll(".seek-row")[0].querySelectorAll(".tray-file").length === 14) && (await asked("soulseek_folder")).length === 1 && await page.evaluate(() => document.querySelector(".seek-row .seek-get").title === "Get all 14 files of the folder"));
    await page.locator(".seek-get").first().click();
    is("getting it says that it was asked for", await until(() => document.querySelector(".seek-row .tray-state").textContent === "Asked for" && document.querySelector(".seek-get").hidden) && JSON.stringify((await asked("soulseek_take")).at(-1)) === JSON.stringify({ user: "peer0", dir: "share\\Tall Houses\\0", search: "sr-9", whole: true }));
    await page.locator(".seek-row").nth(1).locator(".seek-get").click();
    is("and what went wrong is said on that copy", await until(() => document.querySelectorAll(".seek-row")[1].querySelector(".small.is-wrong")?.textContent === "peer1 didn't send the folder.") && await page.evaluate(() => !document.querySelectorAll(".seek-row")[1].querySelector(".seek-get").hidden) && (await asked("soulseek_take")).at(-1).whole === false);
    await shot(page, "soulseek-open");

    // While it is still looking.
    await page.mouse.move(640, 20);
    await page.evaluate(() => {
      window.FAKE_FOUND = { running: true, line: "2 people answered so far", lossless: [], lossy: [] };
      return go({ kind: "soulseek", id: "sr-7", words: "mira vale" });
    });
    is("before the first answer it says that it is asking around", await until(() => document.querySelector(".tray-nothing").textContent.startsWith("Asking around") && document.querySelector(".tray-about .ma-data").textContent === "2 people answered so far  //  still searching"));
    const row = (n, title) => ({ user: `u${n}`, dir: `d${n}`, title, parent: "", quality: "FLAC 16/44.1", facts: "10 songs", line: "Free now", free: true, state: null, songs: 10, files: 10, order: { quality: n, size: n, speed: n }, list: [] });
    await page.evaluate((one) => (window.FAKE_FOUND = { running: true, line: "3 people answered so far", lossless: [one], lossy: [] }), row(1, "First"));
    await until(() => document.querySelectorAll(".seek-row").length === 1);
    await page.hover(".seek-row");
    await page.evaluate((all) => (window.FAKE_FOUND = { running: false, line: "9 people answered", lossless: all, lossy: [] }), [row(2, "Second"), row(1, "First")]);
    is("a row stays under the pointer while others come in", await until(() => document.querySelector(".tray-about .ma-data").textContent === "9 people answered", null, 8000) && await page.evaluate(() => document.querySelectorAll(".seek-row").length === 1 && [...document.querySelectorAll(".seek-sorts button")].some((one) => !one.hidden && one.textContent === "Show 1 more")));
    await page.mouse.move(640, 20);
    is("and they take their places once it has left", await until(() => [...document.querySelectorAll(".seek-row .tray-load-title")].map((one) => one.textContent).join() === "Second,First"));
    await page.evaluate(() => (window.FAKE_FOUND = { running: false, line: "0 people answered", lossless: [], lossy: [] }));
    await page.evaluate(() => (window.FAKE_NO_SEEK = "slskd isn't signed in to Soulseek right now, so it can't do that. Try again in a minute."));
    await page.fill(".tray-head .field", "something");
    await page.keyboard.press("Enter");
    is("a search that can't be made is said", await until(() => byId("library-said").textContent.startsWith("slskd isn't signed in")));
    await page.evaluate(() => { delete window.FAKE_NO_SEEK; delete window.FAKE_FOUND; });

    // A folder that needs a look.
    await page.click("#go-inbox");
    await until(() => document.querySelectorAll(".tray-card").length);
    await page.locator(".tray-card").nth(3).locator("button", { hasText: "Look at it" }).click();
    is("a folder shows which release it may be, track by track", await until(() => document.querySelectorAll(".tray-option").length === 4) && await page.evaluate(() => {
      const rows = [...document.querySelectorAll(".tray-track")], options = [...document.querySelectorAll(".tray-option")];
      return options[0].classList.contains("is-on") && options[0].innerText.includes("82%") && options[3].innerText.includes("As it is") && rows.length === 7 && rows[3].classList.contains("is-missing") && rows[3].innerText.includes("Missing") && rows[1].innerText.includes("11 s off") && rows[2].innerText.includes("A second copy of 1") && rows[6].innerText.includes("Not on this release");
    }));
    is("and what is here already, with what is best done about it", await page.evaluate(() => {
      const part = document.querySelector(".tray-copies");
      return part.innerText.includes("2011 · 10 songs · MP3 320") && part.querySelector(".is-on").textContent === "Replace it" && document.querySelector(".tray-review-head .ma-btn").textContent === "Import and replace";
    }));
    await until(() => document.querySelector(".tray-review-head .box-light.is-lit"));
    await page.waitForTimeout(600);
    await shot(page, "inbox-review");
    await page.evaluate(() => (byId("library").scrollTop = document.querySelector(".tray-copies").offsetTop - 120));
    await page.waitForTimeout(300);
    await shot(page, "inbox-review-tracks");
    await page.locator(".tray-option").nth(1).click();
    is("another release brings its own copies and tracks, and songs can't be added to one of two", await page.evaluate(() => document.querySelectorAll(".tray-have").length === 2 && document.querySelector(".tray-copies .is-on").textContent === "Keep both" && !document.querySelector(".tray-ways").textContent.includes("Add what is missing") && document.querySelectorAll(".tray-track").length === 6));
    await key(".tray-ways", "Replace all 2").click();
    is("replacing one that has more songs is said in red", await page.evaluate(() => document.querySelector(".tray-copies .is-wrong").textContent.startsWith("What you have has more songs")));
    // The copy that is here can be opened, from the top of the page and from its own part.
    is("each copy that is here is named at the top, and opens where Navidrome has it", await page.evaluate(() => {
      const lines = [...document.querySelectorAll(".tray-mine")];
      return lines.length === 2 && lines[0].textContent === "In your library: Glass Harbour · 2011 · 10 songs · MP3 320" && lines[0].querySelector(".link").textContent === "Glass Harbour" && !lines[1].querySelector("button") && document.querySelectorAll(".tray-have .link").length === 1;
    }));
    await page.evaluate(() => (byId("library").scrollTop = 0));
    await shot(page, "inbox-review-two");
    for (const from of [".tray-mine .link", ".tray-have .link"]) {
      await page.locator(from).first().click();
      is(`its name opens the album (${from})`, await until(() => here.kind === "album" && here.id === "al-4" && shown && document.querySelectorAll(".track").length > 0));
      await page.click("#back");
      is(`and Back comes back to the folder, with what was picked (${from})`, await until(() => here.kind === "review" && shown) && await page.evaluate(() => [...document.querySelectorAll(".tray-option")].findIndex((one) => one.classList.contains("is-on")) === 1 && document.querySelectorAll(".tray-have").length === 2));
    }
    const before = (await asked("inbox_tell")).length;
    await key(".tray-review-head", "Import and replace").click();
    is("more than one album is never replaced without their names and a yes", await until(() => byId("ask").open && byId("ask").textContent.includes("Glass Harbour (Live)")) && (await asked("inbox_tell")).length === before);
    await key("#ask", "Replace them all").click();
    await until(() => !byId("ask").open);
    is("then it is imported as it was picked", JSON.stringify((await asked("inbox_tell")).at(-1)) === JSON.stringify({ what: { key: "k4", act: "import", picks: { 0: "rel-2" }, dup: "replace", replace: ["460", "461"] } }));
    await page.locator(".tray-option").nth(2).click();
    await key(".tray-review-head", "Import").click();
    is("one that is not here yet is just imported", await until(() => window.FAKE_ASKED.filter(([name]) => name === "inbox_tell").at(-1)[1].what.dup === "skip") && JSON.stringify((await asked("inbox_tell")).at(-1).what.replace) === "[]");
    // The album has the song already, under a title in signs, and a song Doctor is not sure of (Joey, Dec 30: Blank Banshee 0).
    const withIt = (have, dup, more) => page.evaluate(async ([have, dup, more]) => {
      window.FAKE_REVIEW = {};
      const one = (await window.__TAURI__.core.invoke("inbox_review", { key: "k4" })).page.albums[0], option = one.options[0];
      const album = { ...one, songs: 1, options: [{ ...option, have: [{ ...option.have[0], facts: "2012 · 15 songs · FLAC 24/48", more: true, ...have }], dup }, one.options[3]] };
      window.FAKE_REVIEW = { albums: [album], ...more };
    }, [have, dup, more]);
    await withIt({ has: "It has this song already: 8 · D ☰ ☰ P $ P Λ C E · 2:17", whole: true }, "here", {});
    await until(() => document.querySelector(".tray-has"), null, 20000);
    await page.locator(".tray-option").first().click();
    is("a song the album has already is named, and nothing is offered to add", await page.evaluate(() => {
      const part = document.querySelector(".tray-copies"), keys = [...document.querySelectorAll(".tray-review-head .tray-keys button")];
      return part.querySelector(".tray-has").textContent === "It has this song already: 8 · D ☰ ☰ P $ P Λ C E · 2:17" && [...part.querySelectorAll(".tray-ways button")].map((one) => one.textContent).join() === "Replace it,Keep both" && !part.querySelector(".is-on")
        && part.textContent.includes("Nothing in this folder is new. It can go to the trash.") && keys.length === 1 && keys[0].textContent === "Throw it out" && !document.querySelector(".tray-ask");
    }));
    await shot(page, "inbox-review-here");
    await key(".tray-review-head", "Throw it out").click();
    is("the folder goes only after a yes", await until(() => byId("ask").open) && (await asked("inbox_tell")).at(-1).what.act === "import");
    await key("#ask", "Cancel").click();
    await key(".tray-ways", "Keep both").click();
    is("it can still come in beside the other", await page.evaluate(() => [...document.querySelectorAll(".tray-review-head .tray-keys button")].map((one) => one.textContent || one.getAttribute("aria-label")).join() === "Import beside it,Throw the folder out"));
    await withIt({}, "merge", { ask: [{ id: "CD/01.flac", says: "“Song 1” (3:41) is as long as track 3, “S0NG $” (3:41)." }] });
    is("what Doctor is not sure of is asked at the top of the page", await until(() => document.querySelector(".tray-ask"), null, 20000) && await page.evaluate(() => {
      const part = document.querySelector(".tray-ask");
      return part.previousElementSibling.matches(".tray-review-head") && part.querySelector("h3").textContent === "Is it the same song?" && part.textContent.includes("“Song 1” (3:41) is as long as track 3") && part.querySelectorAll("button").length === 1;
    }));
    await shot(page, "inbox-review-ask");
    await key(".tray-ask", "Yes, the same song").click();
    is("and a yes brings it in as that song", await until(() => window.FAKE_ASKED.filter(([name]) => name === "inbox_tell").at(-1)[1].what.same) && JSON.stringify((await asked("inbox_tell")).at(-1).what) === JSON.stringify({ key: "k4", act: "import", picks: { 0: "rel-1" }, dup: "merge", replace: [], same: ["CD/01.flac"] }));
    await page.fill(".tray-which .field", "The Quiet Hours - Glass");
    await page.evaluate(() => (window.FAKE_REVIEW = { waits: true, doing: "Being looked up" }));
    is("what is being typed stays while the page changes under it", await until(() => document.querySelector(".tray-review-head .tray-state").textContent === "Being looked up", null, 20000) && await page.evaluate(() => document.activeElement === document.querySelector(".tray-which .field") && document.activeElement.value === "The Quiet Hours - Glass" && document.querySelector(".tray-review-head .ma-btn").disabled));
    await page.keyboard.press("Enter");
    is("a folder can be looked up by other names", await until(() => window.FAKE_ASKED.some(([name, given]) => name === "inbox_tell" && given.what.act === "look" && given.what.words === "The Quiet Hours - Glass")));
    await page.evaluate(() => (window.FAKE_REVIEW = { together: 4 }));
    is("a folder that was put together from several downloads says so, and can be taken apart", await until(() => document.querySelector(".tray-together"), null) && await page.evaluate(() => document.querySelector(".tray-together").textContent === "Put together from 4 downloads of this album. Take apart"));
    await page.locator(".tray-together .link").click();
    is("which is Doctor's to do", await until(() => window.FAKE_ASKED.some(([name, given]) => name === "inbox_tell" && given.what.act === "apart" && given.what.key === "k4")));
    // One file after another (Joey, Dec 29: "I can only delete one item and it blocks me out").
    const binOf = (name) => page.locator(`.tray-file-out[aria-label="Throw this file out · ${name}"]`), bins = (many) => until((many) => document.querySelectorAll(".tray-file-out").length === many, many);
    const throwsOut = async (name) => {
      await binOf(name).click();
      await key("#ask", "Throw it out").click();
      await until(() => !byId("ask").open);
    };
    await page.evaluate(() => { window.FAKE_REVIEW = {}; window.FAKE_HOLD = new Promise((done) => (window.FAKE_LETS = done)); });
    await until(() => !document.querySelector(".tray-together"));
    await bins(6);
    await throwsOut("99 Bonus.flac");
    is("while a file is on its way to the trash the others can still go, and nothing is imported", await bins(5) && await page.evaluate(() => document.querySelector(".tray-review-head .ma-btn").disabled));
    await throwsOut("01 Song 1 (1).flac");
    is("two go at once", await bins(4));
    await page.evaluate(() => { window.FAKE_LETS(); delete window.FAKE_HOLD; });
    is("both say that they are in the trash", await until(() => [...document.querySelectorAll(".tray-track-file")].filter((one) => one.textContent === "In the trash").length === 2));
    is("and while Doctor looks the folder up again, the next one can go", await until(() => document.querySelector(".tray-review-head .tray-state").textContent === "Being looked up", null, 20000) && await bins(4) && await page.evaluate(() => document.querySelector(".tray-review-head .ma-btn").disabled && !document.querySelector(".tray-review-head .is-danger").disabled));
    await throwsOut("06 Song 6.flac");
    is("each is told to Doctor once", await bins(3) && (await asked("inbox_tell")).filter(({ what }) => what.act === "out-file").map(({ what }) => what.file).join() === "CD/99.flac,CD/03.flac,CD/06.flac");
    await shot(page, "inbox-review-thrown");
    await page.evaluate(() => (window.FAKE_REVIEW = { waits: true, busy: true, doing: "Importing" }));
    is("while Doctor has the folder in hand none can go, nor the folder", await bins(0) && await page.evaluate(() => document.querySelector(".tray-review-head .is-danger").disabled));
    await page.evaluate(() => (window.FAKE_REVIEW = null));
    is("once it is imported the page goes back to the Inbox", await until(() => here.kind === "inbox" && document.querySelectorAll(".tray-card").length > 0, null, 8000));
    await page.evaluate(() => { delete window.FAKE_REVIEW; return go({ kind: "review", id: "k-gone" }); });

    // From elsewhere in the app.
    await page.click("#go-inbox");
    await tab("wanted").click();
    await until(() => document.querySelectorAll(".want-row").length);
    await page.locator(".want-row .find-key").first().click();
    is("something on the wishlist can be looked for on Soulseek", await until(() => here.kind === "soulseek" && document.querySelectorAll(".seek-row").length > 0) && JSON.stringify((await asked("soulseek_search")).at(-1)) === JSON.stringify({ what: { artist: "Mira Vale", title: "Low Orbit" } }));
    await page.fill("#search", "paper");
    await until(() => here.kind === "search" && shown);
    await key("#view", "Search Soulseek for it").click();
    is("and so can what was searched for in the library", await until(() => here.kind === "soulseek") && (await asked("soulseek_search")).at(-1).what.words === "paper");
    await page.evaluate(() => {
      const coming = (name, doing, words) => ({ key: `coming/${name}`, title: name, artist: null, folder: name, sleeve: null, state: "coming", words, facts: "1 song · 55 MB · just now", percent: null, doing, failed: "" });
      window.FAKE_TRAY = { waiting: [coming("Dogpark - September", "Doctor checks it soon", ""), coming("Odd", "", "Doctor could not check it")], moving: [], searches: [], came: [], out: [], busy: true };
    });
    await page.click("#go-inbox");
    await tab("waiting").click();
    is("a download stands there before Doctor has checked it, and says so", await until(() => document.querySelectorAll(".tray-card").length === 2 && document.querySelector(".tray-card .tray-state").textContent === "Doctor checks it soon" && document.querySelector(".is-waiting .tray-nothing").hidden && document.querySelector(".is-waiting .box-slim .ma-data > span").textContent === "1 being checked" && !document.querySelector("#go-inbox .tab-count")));
    is("nothing can be done with it yet", await page.evaluate(() => [...document.querySelectorAll(".tray-card")].every((card) => card.querySelector(".tray-title").disabled && card.querySelector(".tray-cover").disabled && [...card.querySelectorAll(".tray-keys > *")].every((key) => key.hidden))));
    await shot(page, "inbox-coming");
    await page.evaluate(() => (window.FAKE_TRAY = { waiting: [], moving: [], searches: [], came: [], out: [], busy: false }));
    is("an empty Inbox says how it is filled, and the number is gone", await until(() => document.querySelector(".is-waiting .tray-nothing").textContent.startsWith("Nothing waits. What you get on Soulseek") && !document.querySelector(".tray-card")) && await page.evaluate(() => !document.querySelector("#go-inbox .tab-count") && !byId("go-inbox").hasAttribute("aria-label") && document.querySelector(".is-waiting .box-slim").hidden && [...document.querySelectorAll(".is-waiting .tray-part")].every((part) => part.hidden)) && (await asked("badge")).at(-1).count === 0);
    await shot(page, "inbox-empty");
    await page.evaluate(() => { delete window.FAKE_TRAY; });
    await page.setViewportSize({ width: 900, height: 600 });
    await until(() => document.querySelectorAll(".tray-card").length, null, 20000);
    is("in a small window nothing of it is wider than the page", await page.evaluate(() => document.querySelector(".tray").scrollWidth <= document.querySelector(".tray").clientWidth + 1));
    await shot(page, "inbox-small");
    await page.evaluate(() => go({ kind: "soulseek", id: "sr-9", words: "tall houses paper lanterns" }));
    await until(() => document.querySelectorAll(".seek-row").length > 0);
    is("nor of a search", await page.evaluate(() => [...document.querySelectorAll(".seek-head")].every((row) => row.scrollWidth <= row.clientWidth + 1)));
    await shot(page, "soulseek-small");
    await page.close();

    // The Mac's scroll bar lies over what scrolls, so nothing to press may be where it is (Joey, Dec 24: "the scroll
    // overlaps the stop/delete button"). WebKit here takes no room for one either.
    {
      const page = await open(WIDE);
      const BAR = 15;
      // The keys that are too near the right edge of what they scroll in.
      const under = () => page.evaluate((bar) => {
        const wrong = [];
        for (const one of document.querySelectorAll("button, input, select, a[href]")) {
          const box = one.getBoundingClientRect();
          if (!box.width || !one.checkVisibility({ opacityProperty: false, visibilityProperty: true })) continue;
          let room = one.parentElement;
          while (room && !["auto", "scroll"].includes(getComputedStyle(room).overflowY)) room = room.parentElement;
          // A shelf that is moved sideways has no bar at its right, and beside the queue it is the queue that scrolls.
          if (!room || room.scrollWidth > room.clientWidth + 1 || room.classList.contains("side")) continue;
          const edge = room.getBoundingClientRect().right;
          if (box.right > edge - bar) wrong.push(`${one.title || one.textContent.trim() || one.id || one.className} ${Math.round(box.right - edge)}`);
        }
        return [...new Set(wrong)].slice(0, 6).join(", ");
      }, BAR);
      const places = ["library", "albums", "songs", "artists", "playlists", "favorites", "history"];
      for (const [width, height] of [[1280, 800], [900, 640]]) {
        await page.setViewportSize({ width, height });
        const wrong = [];
        for (const place of places) {
          await page.evaluate((kind) => go({ kind }), place);
          await page.waitForFunction((kind) => here.kind === kind && shown, place, { timeout: 6000 }).catch(() => wrong.push(`${place} did not open`));
          await page.waitForTimeout(250);
          const which = await under();
          if (which) wrong.push(`${place}: ${which}`);
        }
        await page.evaluate(() => go({ kind: "inbox" }));
        for (const [name, what] of [["waiting", ".tray-card"], ["fixes", ".fix-card"], ["wanted", ".want-row"], ["releases", ".wish-card"], ["arrived", ".wish-came"]]) {
          await page.locator(`.box-head [data-tab="${name}"]`).click();
          await page.waitForFunction((what) => document.querySelectorAll(what).length > 3, what, { timeout: 6000 }).catch(() => wrong.push(`${name} did not open`));
          const which = await under();
          if (which) wrong.push(`${name}: ${which}`);
        }
        await page.click("#go-settings");
        for (const name of ["Settings", "Log", "Roadmap"]) {
          await page.locator("#settings-tabs button", { hasText: name }).click();
          await page.waitForTimeout(250);
          const which = await under();
          if (which) wrong.push(`${name}: ${which}`);
        }
        await page.click("#go-settings");
        is(`no key lies under the scroll bar in a window ${width} wide`, !wrong.length);
        if (wrong.length) console.log(wrong.join("\n"));
        is("and the page is not wider than its room for that", await page.evaluate(() => byId("page").scrollWidth <= byId("page").clientWidth && document.documentElement.scrollWidth <= innerWidth));
      }
      await page.close();
    }

    // Its second tab: what Doctor found wrong with the music that is here already, and what can be done about it.
    {
      const page = await open(WIDE);
      const until = (what, of, timeout = 5000) => page.waitForFunction(what, of, { timeout }).then(() => true, () => false);
      const asked = (what) => page.evaluate((name) => window.FAKE_ASKED.filter(([one]) => one === name).map(([, given]) => given), what);
      const told = async () => (await asked("fixes_tell")).map((one) => one.what);
      const card = (title) => page.locator(".fix-card", { has: page.locator(".tray-title", { hasText: title }) });
      const key = (of, words) => of.locator("button", { hasText: words });
      const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
      await page.click("#go-inbox");
      is("the Inbox has a tab for what needs a fix, with how many albums do, and asks for no more than the number", await until(() => document.querySelector('.wish-tabs [data-tab="fixes"] .ma-data')?.textContent === "5") && await page.evaluate(() => document.querySelector(".fixes").hidden) && !(await asked("fixes")).length);
      is("that number is not on the tab at the top, which is for what waits to come in", await page.evaluate(() => document.querySelector("#go-inbox .tab-count").textContent === "5" && byId("go-inbox").getAttribute("aria-label") === "Inbox. 5 albums wait"));
      const waits = await page.evaluate(() => document.querySelector(".is-waiting .box-slim .ma-data").textContent);
      await page.locator('.wish-tabs [data-tab="fixes"]').click();
      is("it has a card for each album, and those with a clean copy on the way come last", await until(() => document.querySelectorAll(".fix-card").length === 5) && await page.evaluate(() => {
        const cards = [...document.querySelectorAll(".fix-card")];
        return cards.map((one) => one.querySelector(".tray-title").textContent).join() === "Paper Lanterns,Slow Signal,Glass Harbour,A Very Long Album Title That Does Not Fit On One Line,Low Orbit" && cards.at(-1).classList.contains("is-wanted") &&
          document.querySelector(".is-waiting").hidden && document.querySelector(".fixes .box-slim .ma-data").textContent === "4,776 songs played through  //  Last look 8 hours ago  //  The next one is at 04:30";
      }));
      is("each says what is wrong with it", await page.evaluate(() => [...document.querySelectorAll(".fix-card")].map((one) => [...one.querySelectorAll(".fix-wrong .tray-state")].map((words) => words.textContent).join("+")).join("|") ===
        "2 songs skip or cut out+1 of 11 songs is missing|1 song ends too early|26 of 32 songs are missing|You reported it+It has no cover|7 of 15 songs are missing"));
      is("a song has a line with the place where it ends, and one of which nothing plays has none", await page.evaluate(() => {
        const [first, second] = document.querySelectorAll(".fix-card"), bars = first.querySelectorAll(".fix-song .fix-bar"), end = second.querySelector(".fix-bar");
        return bars.length === 1 && !bars[0].classList.contains("is-end") && bars[0].style.getPropertyValue("--spot") === "0.52" && end.classList.contains("is-end") && end.style.getPropertyValue("--spot") === "0.956" && first.querySelectorAll(".fix-song .ma-icon").length === 1;
      }));
      is("the songs an album has are squares, or a line where nobody knows which they are", await page.evaluate(() => {
        const cards = [...document.querySelectorAll(".fix-card")], squares = cards[2].querySelectorAll(".fix-squares i");
        return squares.length === 32 && cards[2].querySelectorAll(".fix-squares .is-here").length === 6 && !cards[4].querySelector(".fix-squares") && cards[4].querySelector(".fix-bar.is-have").style.getPropertyValue("--spot") === "0.53";
      }));
      await until(() => document.querySelectorAll(".fix-card > .box-light.is-lit").length === 4);
      await page.waitForTimeout(700);
      await shot(page, "fixes");
      await key(card("Low Orbit"), "and 3 more").click();
      is("the names of what is missing can all be read", await page.evaluate(() => [...document.querySelectorAll(".fix-names")].at(-1).textContent === "Opening, Undertow, Carousel, Kon Queso, Rapp Snitch Knishes, Vomitspit, Kookies"));

      // Hearing it.
      const songs = await page.evaluate(() => {
        window.FAKE_ADDS = true;
        return queue.songs.length;
      });
      await card("Slow Signal").getByTitle("Hear where it ends · Half Light").click();
      is("a song is heard from a little before the place, and what was lined up stays", await until(() => window.FAKE_ASKED.some(([name, given]) => name === "queue_hear" && given.song.id === "s-ill" && given.seconds === 179)) &&
        await page.evaluate((songs) => queue.songs.length === songs + 1 && current().id === "s-ill" && isGoing() && playingAt() === 179 && !window.FAKE_ASKED.some(([name]) => name === "queue_play"), songs) && same(await asked("fixes_song"), [{ song: { album: "al-2", disc: 1, track: 3, title: "Half Light" } }]));
      await card("Slow Signal").getByTitle("Hear where it ends · Half Light").click();
      is("a second press goes back there, and lines up nothing more", await until(() => window.FAKE_ASKED.filter(([name]) => name === "fixes_song").length === 2) && await page.evaluate((songs) => queue.songs.length === songs + 1, songs));
      await card("Paper Lanterns").getByTitle("Hear where it skips · Undertow").click();
      is("a song that Navidrome does not have says so on its album", await until(() => document.querySelector(".fix-card .fix-said .is-wrong")?.textContent === "Navidrome does not have this song."));

      // It's fine, and Undo.
      await card("Paper Lanterns").locator(".fix-wrong").nth(1).getByText("Fine", { exact: true }).click();
      is("one thing on an album can be fine", await until(() => document.querySelectorAll(".fix-card")[0].querySelectorAll(".fix-wrong").length === 1) && same(await told(), [{ act: "fine-one", key: "inc:1" }]));
      await key(card("Paper Lanterns"), "It's fine").click();
      is("an album that is fine stays where it was, faded, with Undo", await until(() => document.querySelector(".fix-card").classList.contains("is-gone")) && await page.evaluate(() => {
        const one = document.querySelector(".fix-card"), undo = one.querySelector(".fix-said button");
        return document.querySelectorAll(".fix-card").length === 5 && one.querySelector(".fix-body").inert && !undo.hidden && undo.offsetParent && document.querySelector('.wish-tabs [data-tab="fixes"] .ma-data').textContent === "4";
      }));
      await page.waitForTimeout(400);
      await shot(page, "fixes-fine");
      await card("Paper Lanterns").locator(".fix-said button", { hasText: "Undo" }).click();
      is("Undo brings it back to the same place", await until(() => !document.querySelector(".fix-card").classList.contains("is-gone") && document.querySelector(".fix-card .tray-title").textContent === "Paper Lanterns" && document.querySelector('.wish-tabs [data-tab="fixes"] .ma-data').textContent === "5") && (await told()).at(-1).act === "unfine");

      // A clean copy.
      await key(card("Slow Signal"), "Get a clean copy").click();
      is("an album a clean copy is wanted of says so where it is, and can be taken off again", await until(() => document.querySelectorAll(".fix-card")[1].classList.contains("is-wanted") && document.querySelectorAll(".fix-card")[1].textContent.includes("Take it off the wishlist")) &&
        await page.evaluate(() => !document.querySelectorAll(".fix-card")[1].classList.contains("is-gone") && document.querySelectorAll(".fix-card")[1].querySelector(".tray-title").textContent === "Slow Signal"));

      // What asks first.
      const before = (await told()).length;
      await key(page.locator(".fix-copy").nth(0), "Keep it, with 2 more songs").click();
      is("keeping one of two copies asks first, and says what goes", await until(() => byId("ask").open && byId("ask").textContent.includes("The other copy goes to the trash")) && (await told()).length === before);
      await page.keyboard.press("Escape");
      is("and does nothing when it is left", await until(() => !byId("ask").open) && (await told()).length === before);
      await page.locator(".fix-twins").scrollIntoViewIfNeeded();
      await page.waitForTimeout(300);
      await shot(page, "fixes-twice");
      await key(page.locator(".fix-copy").nth(0), "Keep it, with 2 more songs").click();
      await key(page.locator("#ask"), "Do it").click();
      is("what became of it stays to be read", await until(() => document.querySelector(".fix-copies")?.classList.contains("is-gone") && document.querySelector(".fix-copies .fix-said").textContent.startsWith("Kept Tall Houses")) && same((await told()).at(-1), { act: "keep", key: "album:7-8", id: 8, merge: true }));
      await page.locator(".fix-row").first().getByTitle("Throw this one out").nth(1).click();
      is("a file is thrown out only after a yes", await until(() => byId("ask").open && byId("ask").textContent.includes("The MP3 of Nanou2 goes to the trash")) && (await told()).at(-1).act === "keep");
      await key(page.locator("#ask"), "Throw it out").click();
      is("and then that one is", await until(() => document.querySelector(".fix-row.is-gone")) && same((await told()).at(-1), { act: "out", id: 42, others: [41] }));
      await page.evaluate(() => (byId("library").scrollTop = 99999));
      await key(page.locator(".fix-outs"), "Show").click();
      await page.waitForTimeout(300);
      await shot(page, "fixes-lower");
      await key(page.locator(".fix-outs"), "Put it back").click();
      is("what was taken out can be put back", await until(() => window.FAKE_ASKED.some(([name, given]) => name === "inbox_tell" && given.what.act === "restore" && given.what.id === "l:1")));

      // Looking now, and Doctor away.
      await page.evaluate(() => (byId("library").scrollTop = 0));
      await key(page.locator(".tray"), "Look now").click();
      is("Doctor can be asked to look now, and says how far it is", await until(() => document.querySelector(".fixes .box-slim .ma-data").textContent === "Playing through file 3 of 10" && document.querySelector(".fix-check").disabled));
      await page.evaluate(() => { window.FAKE_FIXES = {}; window.FAKE_NO_TELL = "Library Doctor can't be reached: the connection was closed."; });
      await until(() => !document.querySelector(".fix-check").disabled, null, 8000);
      await key(card("Glass Harbour"), "Get the whole album").click();
      is("what Doctor could not do is said on that album, which stays", await until(() => document.querySelectorAll(".fix-card")[2].querySelector(".fix-said .is-wrong")?.textContent.startsWith("Library Doctor can't be reached") && !document.querySelectorAll(".fix-card")[2].classList.contains("is-gone")));
      await page.evaluate(() => { delete window.FAKE_NO_TELL; });

      // The tabs keep to themselves.
      await page.locator('.wish-tabs [data-tab="waiting"]').click();
      is("the other tab is as it was", await until((words) => document.querySelector(".fixes").hidden && document.querySelectorAll(".tray-card").length === 5 && document.querySelector(".is-waiting .box-slim .ma-data").textContent === words, waits));
      await page.locator('.wish-tabs [data-tab="fixes"]').click();
      await card("Slow Signal").locator("button.tray-title").click();
      is("a title opens its album", await until(() => here.kind === "album" && here.id === "al-2"));
      await page.evaluate(() => back());
      is("and Back comes back to this tab", await until(() => here.kind === "inbox" && document.querySelector(".fixes") && !document.querySelector(".fixes").hidden && document.querySelectorAll(".fix-card").length >= 5));
      await page.evaluate(() => (window.FAKE_FIXES = { albums: [], copies: [], parts: [], out: [] }));
      await page.evaluate(() => go({ kind: "albums" }));
      await until(() => here.kind === "albums");
      await page.click("#go-inbox");
      await page.locator('.wish-tabs [data-tab="fixes"]').click();
      is("with nothing wrong it says so, without a number", await until(() => document.querySelector(".fixes .tray-nothing").textContent.startsWith("Nothing needs a fix.") && document.querySelector('.wish-tabs [data-tab="fixes"] .ma-data').textContent === "") && await page.evaluate(() => [...document.querySelectorAll(".fixes .tray-part")].every((part) => part.hidden)));
      await page.evaluate(() => { delete window.FAKE_FIXES; });
      await page.setViewportSize({ width: 760, height: 620 });
      await until(() => document.querySelectorAll(".fix-card").length, null, 20000);
      is("in a small window nothing of it is wider than its card", await page.evaluate(() => document.querySelector(".tray").scrollWidth <= document.querySelector(".tray").clientWidth + 1 && [...document.querySelectorAll(".fix-card, .fix-copies, .fix-row")].every((card) => card.scrollWidth <= card.clientWidth + 1 && [...card.querySelectorAll("button, p, i")].filter((one) => one.offsetParent).every((one) => one.getBoundingClientRect().right <= card.getBoundingClientRect().right + 1))));
      await page.waitForTimeout(600);
      await shot(page, "fixes-small");
      await page.close();
    }
    // Two folders out and a third one in, one right after the other, while Doctor is still at the first (Joey, Dec 29).
    const three = await open(WIDE);
    await three.click("#go-inbox");
    await three.locator(".tray-card").nth(2).waitFor({ timeout: 8000 });
    await three.evaluate(() => { window.FAKE_HOLD = new Promise((done) => (window.FAKE_LETS = done)); });
    const toTell = () => three.evaluate(() => window.FAKE_ASKED.filter(([name]) => name === "inbox_tell").map(([, { what }]) => what.act).join());
    for (const n of [1, 2]) {
      await three.locator(".tray-card").nth(n).locator(".is-danger").click();
      await three.locator("#ask button", { hasText: "Throw it out" }).click();
      await three.waitForFunction(() => !byId("ask").open);
    }
    await three.locator(".tray-card").nth(0).locator("button", { hasText: "Import" }).click();
    is("two folders go out and a third comes in while Doctor is still at the first", (await toTell()) === "out,out,ready");
    await three.evaluate(() => { window.FAKE_LETS(); delete window.FAKE_HOLD; });
    await three.close();
  }

  // Music videos.
  if (part("videos")) {
    const page = await open(WIDE);
    const until = (what, of) => page.waitForFunction(what, of, { timeout: 6000 }).then(() => true, () => false);
    await page.evaluate(() => pressPlay());
    is("a song without a video has no key for one", await page.evaluate(() => byId("watch-key").hidden && byId("now-watch").hidden));
    const heart = async () => (await page.locator("#love").boundingBox()).x;
    const at = await heart();
    await page.evaluate(() => { window.FAKE_VIDEOS = [1, 2, 4]; whoHasVideos(); });
    is("a song with one has a key on the player bar, and nothing else there moves", await until(() => !byId("watch-key").hidden) && Math.abs((await heart()) - at) < 1 && await page.evaluate(() => byId("bar").scrollWidth <= byId("bar").clientWidth));
    await page.evaluate(() => openNow());
    await page.locator("#now-title.is-foreign, #now.is-dressed").first().waitFor({ timeout: 5000 }).catch(() => {});
    await page.waitForTimeout(1500);
    is("and one on its cover on Now playing, inside it", await page.evaluate(() => {
      const [key, cover] = ["now-watch", "now-album"].map((id) => byId(id).getBoundingClientRect());
      return key.left > cover.left && key.right < cover.right && key.bottom < cover.bottom && key.top > cover.top + cover.height / 2 && document.elementFromPoint(key.left + 20, key.top + 20).closest("#now-watch");
    }));
    await shot(page, "video-key");
    await page.evaluate(() => {
      const lefts = (window.LEFTS = []), look = () => {
        const shape = getComputedStyle(watchBox).clipPath.match(/[\d.]+px/g);
        if (!watchBox.hidden) lefts.push(shape ? parseFloat(shape[1] ?? shape[0]) : 0);
        if (lefts.at(-1) !== 0) requestAnimationFrame(look);
      };
      look();
    });
    await page.click("#now-watch");
    is("it grows out of the cover", await until(() => window.LEFTS.length > 1 && window.LEFTS.at(-1) === 0) && await page.evaluate(() => window.LEFTS[0] > 300 && window.LEFTS.every((one, at) => !at || one <= window.LEFTS[at - 1])));
    is("the video plays, and the song stands still", await until(() => !watchFilm.paused && watchFilm.currentTime > 0.3 && watchFilm.classList.contains("is-lit")) && await page.evaluate(() => !isGoing() && !watchFilm.muted));
    is("the media keys are the video's then, and the page under it can't be reached", await until(() => window.ASKED_SHOWN.join() === "true" && window.FILM_GOES === true && byId("page").inert && byId("bar").inert && document.body.classList.contains("is-watching")));
    await page.waitForTimeout(600);
    await shot(page, "video");
    is("it says what it is, and how long", await page.evaluate(() => byId("watch-title").textContent === "Undertow" && byId("watch-all").textContent === "0:12" && byId("watch-next").hidden));
    is("nothing of it stands out of the window", await page.evaluate(() => [...watchBox.querySelectorAll("button, input, h2")].filter((one) => one.offsetParent).every((one) => { const its = one.getBoundingClientRect(); return its.left >= 0 && its.right <= innerWidth && its.top >= 0 && its.bottom <= innerHeight; })));
    is("left alone, the keys go", await until(() => watchBox.classList.contains("is-resting") && getComputedStyle(document.querySelector(".watch-foot")).opacity === "0"));
    await shot(page, "video-alone");
    await page.mouse.move(500, 300);
    await page.mouse.move(520, 310);
    is("and come back with the mouse", await until(() => !watchBox.classList.contains("is-resting")));
    await page.keyboard.press("Space");
    is("Space holds the video, not the song", await until(() => watchFilm.paused && window.FILM_GOES === false && byId("watch-play").dataset.sign === "play") && await page.evaluate(() => !isGoing() && window.FAKE_ASKED.filter(([name, given]) => name === "player_press" && given.what !== "volume").map(([, { what }]) => what).join() === "play,stand"));
    await page.waitForTimeout(2900);
    is("held, its keys stay", await page.evaluate(() => !watchBox.classList.contains("is-resting")));
    await page.evaluate(() => systemPress({ press: "toggle" }));
    is("the keyboard's own play key goes on with it", await until(() => !watchFilm.paused && window.FILM_GOES === true));
    await page.keyboard.press("ArrowRight");
    is("the arrows move in it", await until(() => watchFilm.currentTime >= 5));
    await page.keyboard.press("ArrowDown");
    is("and make it quieter, as loud as the music would be", await page.evaluate(() => byId("volume").value === "95" && Math.abs(watchFilm.volume - 0.95 ** 3) < 0.001 && byId("watch-volume").value === "95"));
    await page.evaluate(() => setVolume(100));
    // Held, so that it does not come to its end while this is looked at.
    await page.evaluate(() => { watchFilm.pause(); jumpWatch(6); });
    await page.keyboard.press("f");
    is("F gives it the whole screen", await until(() => watch.whole && byId("room-veil").hidden && !watch.turning && byId("watch-whole").dataset.sign === "shrink") && (await page.evaluate(() => !roomIsOpen())));
    await page.keyboard.press("Escape");
    is("Escape leaves the whole screen first", await until(() => !watch.whole && !watch.turning && byId("room-veil").hidden) && await page.evaluate(() => watchIsOpen()));
    await page.keyboard.press("Escape");
    is("and then closes it, and the song goes on", await until(() => watchBox.hidden && !watchIsOpen() && isGoing()) && await page.evaluate(() => window.ASKED_SHOWN.join() === "true,false" && window.FILM_GOES === false && !byId("page").inert && !watchFilm.getAttribute("src") && document.activeElement === byId("now-watch") && nowIsOpen()));
    // Where the song is in its video is known.
    await page.evaluate(() => { window.FAKE_BESIDE = 3; return jumpTo(4); });
    await page.click("#now-watch");
    is("a video starts where its song is", await until(() => watchFilm.readyState > 1 && watchFilm.currentTime >= 7 && watchFilm.currentTime < 10));
    await page.evaluate(() => { watchFilm.pause(); jumpWatch(10); });
    await until(() => !watchFilm.seeking && Math.abs(watchFilm.currentTime - 10) < 0.1);
    await page.evaluate(() => {
      closeWatch();
      window.MUSIC_CAME = new Promise((done) => { const look = () => (isGoing() ? done(watchIsOpen()) : setTimeout(look, 5)); look(); });
    });
    is("closed, the music is there while the video is still on its way out", await page.evaluate(() => window.MUSIC_CAME));
    is("and the song goes on where the video was", await until(() => watchBox.hidden && !watchIsOpen() && isGoing()) && await page.evaluate(() => playingAt() >= 6.9 && playingAt() < 9));
    await page.evaluate(() => delete window.FAKE_BESIDE);
    await page.click("#now-watch");
    is("opened again, it goes on where it was left", await until(() => watchFilm.readyState > 1 && watchFilm.currentTime >= 6));

    // The wrong one. The keys have to be there to be pressed.
    const stir = async () => { await page.mouse.move(400 + Math.random() * 200, 300); await until(() => !watchBox.classList.contains("is-resting") && getComputedStyle(document.querySelector(".watch-foot")).opacity === "1"); };
    await stir();
    await page.click("#watch-wrong");
    is("a video that is not the song's goes, and that can be taken back", await until(() => !byId("watch-says").hidden && watchFilm.paused) && await page.evaluate(() => window.ASKED_WRONG.length === 1 && window.ASKED_WRONG[0][0] === "s-1" && window.ASKED_WRONG[0][2] === true));
    await page.waitForTimeout(500);
    await shot(page, "video-wrong");
    await page.locator("#watch-says-keys button", { hasText: "Undo" }).click();
    is("Undo plays it again", await until(() => byId("watch-says").hidden && !watchFilm.paused && window.ASKED_WRONG.length === 2 && window.ASKED_WRONG[1][2] === false));
    await page.evaluate(() => (window.FAKE_OTHER_VIDEO = true));
    await page.click("#watch-wrong");
    is("where there is another one, that comes", await until(() => !byId("watch-says").hidden && watchFilm.src.includes("/video/9999")));
    await page.locator("#watch-says-keys button", { hasText: "Keep it" }).click();

    // Its end is the song's end.
    await until(() => watchFilm.readyState > 1 && !watchFilm.paused);
    const ended = await page.evaluate(() => window.FAKE_ASKED ? window.FAKE_ASKED.filter(([name]) => name === "queue_ended").length : 0);
    await page.evaluate(() => (watchFilm.currentTime = watchFilm.duration - 0.3));
    is("seen to its end it closes, and the queue goes on with the next song", await until((ended) => watchBox.hidden && window.FAKE_ASKED.filter(([name]) => name === "queue_ended").length === ended + 1, ended));

    // An artist's, in a row.
    await page.evaluate(() => { closeNow(); setPlaying(false); window.FAKE_OTHER_VIDEO = false; go({ kind: "artist", id: "ar-1" }); });
    // Its end in the moment the screen goes dark.
    await page.evaluate(() => setPlaying(false));
    await page.click("#watch-key");
    await until(() => watchFilm.currentTime > 0.1 && document.body.classList.contains("is-watching"));
    await page.evaluate(() => { wholeWatch(); closeWatch(true); });
    is("the dark does not stay when it ends on the way to the whole screen", await until(() => watchBox.hidden && !watch.turning && byId("room-veil").hidden && !watch.whole));
    is("an artist's videos stand in a row on their page, after the albums and over the rest", await until(() => document.querySelectorAll(".clip").length === 3) && await page.evaluate(() => {
      const [videos, albums, rest] = [document.querySelector(".clips-place"), ...document.querySelectorAll(".artist-page > .grid")].map((one) => one.getBoundingClientRect());
      return videos.top >= albums.bottom && videos.bottom <= rest.top;
    }));
    is("and a key under the name plays them all", await page.evaluate(() => document.querySelector(".artist-keys").lastElementChild.title === "Watch the 3 videos · Tall Houses"));
    await page.evaluate(() => document.querySelector(".clips-place").scrollIntoView({ block: "center" }));
    is("one without a still has its song's cover", await until(() => { const all = [...document.querySelectorAll(".clip-still")]; all.forEach((one) => (one.loading = "eager")); return all[2].src.includes("/cover/c-4/") && all.every((one) => one.complete && one.naturalWidth); }));
    await page.waitForTimeout(700);
    await shot(page, "artist-videos");
    await page.locator(".artist-keys button").last().click();
    is("the row can be gone through", await until(() => watchFilm.currentTime > 0.1) && await page.evaluate(() => !byId("watch-next").hidden && !byId("watch-next").disabled && byId("watch-previous").disabled));
    await page.waitForTimeout(700);
    await shot(page, "video-row");
    is("nothing slides it aside", await page.evaluate(() => { watchBox.scrollLeft = 90; watchBox.scrollTop = 90; return watchBox.scrollLeft === 0 && watchBox.scrollTop === 0; }));
    await stir();
    await page.click("#watch-next");
    is("to the next one", await until(() => byId("watch-title").textContent === "Half Light" && watchFilm.src.includes("/video/2222") && !watchFilm.paused && watchFilm.classList.contains("is-lit")));
    await page.evaluate(() => (watchFilm.currentTime = watchFilm.duration - 0.3));
    is("and at its end by itself", await until(() => watchFilm.src.includes("/video/4444") && watchFilm.currentTime > 0.1 && byId("watch-next").disabled));
    await page.evaluate(() => (watchFilm.currentTime = watchFilm.duration - 0.3));
    is("after the last it closes into that one's picture, and music that did not play stays quiet", await until(() => watchBox.hidden) && await page.evaluate(() => !isGoing()));

    // One that can't be had.
    await page.evaluate(() => { window.FAKE_TROUBLE = "Atlas doesn't have this video any more."; openWatch(queue.songs[1], { from: cover }); });
    is("one that does not come says why", await until(() => !byId("watch-says").hidden && byId("watch-says-what").textContent === "Atlas doesn't have this video any more."));
    await page.waitForTimeout(400);
    await shot(page, "video-trouble");
    await page.evaluate(() => (window.FAKE_TROUBLE = ""));
    await page.locator("#watch-says-keys button", { hasText: "Close" }).click();
    is("and can be closed", await until(() => watchBox.hidden));
    // The queue went on to a song without one.
    await page.evaluate(() => window.FAKE_PLAYER({ goes: false }, { at: 1 }));
    await page.evaluate(() => { window.FAKE_VIDEOS = [1]; whoHasVideos(); });
    await until(() => !byId("watch-key").hidden);
    await page.evaluate(() => { window.FAKE_VIDEOS = []; whoHasVideos(); });
    is("a video that is gone takes its key with it", await until(() => byId("watch-key").hidden));
    // The smallest window, with less motion asked for.
    await page.evaluate(() => { window.FAKE_VIDEOS = [1]; whoHasVideos(); });
    await page.setViewportSize({ width: 800, height: 600 });
    await page.emulateMedia({ reducedMotion: "reduce" });
    await until(() => !byId("watch-key").hidden);
    await page.click("#watch-key");
    is("it fits the smallest window", await until(() => watchFilm.currentTime > 0.1) && await page.evaluate(() => [...watchBox.querySelectorAll("button, input, h2")].filter((one) => one.offsetParent).every((one) => { const its = one.getBoundingClientRect(); return its.left >= 0 && its.right <= innerWidth && its.top >= 0 && its.bottom <= innerHeight; })));
    await page.waitForTimeout(900);
    await shot(page, "video-small");
    await page.close();
  }

  // The Roadmap.
  if (part("favorites")) {
  await page.click("#go-settings");
  await page.locator("#settings-tabs button", { hasText: "Roadmap" }).click();
  is("the Roadmap is a tab in the Settings", await page.evaluate(() => byId("settings-all").hidden && !byId("settings-roadmap").hidden && byId("go-settings").classList.contains("is-on") && !document.querySelector(".road-head h2")));
  await page.locator(".road-view .box-light.is-lit").first().waitFor({ timeout: 5000 });
  await page.waitForTimeout(2600);
  is("the Roadmap has what is made now, what is next and what comes later", await page.evaluate(() => {
    const kids = [...byId("settings-roadmap").children], tops = kids.filter((one) => one.matches("h2")), names = (from, to) => kids.slice(kids.indexOf(from), to ? kids.indexOf(to) : undefined).flatMap((one) => [...one.querySelectorAll("h3")].map((name) => name.textContent));
    const [now, next, later] = tops;
    return tops.map((one) => one.textContent).join() === "Now,Next,Later" && names(now, next).join() === NOW.name && names(later).includes(LATER[0].name) &&
      names(next, later).join() === [...STEPS.filter((one) => one.release <= FRIDAYS), ...NEXT].map((one) => one.name).join() && names(later).length === LATER.length + STEPS.length - FRIDAYS;
  }));
  is("the ideas stand in their order, the ones with a Friday each under its day", await page.evaluate(() => {
    const all = [...document.querySelectorAll(".road.is-ideas .road-step")], days = ideaFridays(FRIDAYS);
    return all.length === STEPS.length && all.every((one, at) => one.querySelector(".road-number").textContent === String(at + 1) && one.querySelector("h3").textContent && one.scrollWidth <= one.clientWidth && (one.querySelector(".ma-label")?.textContent || "") === (days[at] || ""));
  }));
  is("a Friday's idea is out by the late morning, and a month's last Friday has none from January 29 on", await page.evaluate(() =>
    ideaFridays(10, new Date(2026, 11, 27, 22)).join() === "January 1,January 8,January 15,January 22,February 5,February 12,February 19,March 5,March 12,March 19" &&
    ideaFridays(1, new Date(2027, 0, 1, 9))[0] === "January 1" && ideaFridays(1, new Date(2027, 0, 1, 11))[0] === "January 8" && ideaFridays(1, new Date(2027, 0, 23, 9))[0] === "February 5"));
  is("what is no Friday's idea has no number", await page.evaluate(() => [...document.querySelectorAll(".road.is-later .road-step")].every((step) => step.querySelector(".road-number").textContent === "+")));
  is("nothing in a drawing hangs out of it", await page.evaluate(() => [...document.querySelectorAll(".road-view")].every((view) => {
    const box = view.getBoundingClientRect();
    return [...view.querySelectorAll(":scope > *:not(.box-light), .road-screen > *")].every((one) => {
      const its = one.getBoundingClientRect();
      return its.left >= box.left - 1 && its.right <= box.right + 1 && its.top >= box.top - 1 && its.bottom <= box.bottom + 1;
    });
  })));
  await shot(page, "roadmap");
  await page.evaluate(() => (scroller().scrollTop = 900));
  await page.waitForTimeout(400);
  await shot(page, "roadmap-lower");
  await page.evaluate(() => (scroller().scrollTop = 0));
  await page.setViewportSize({ width: 1440, height: 2050 });
  await page.waitForTimeout(700);
  await shot(page, "roadmap-whole");
  await page.evaluate(() => (scroller().scrollTop = 99999));
  await page.waitForTimeout(400);
  await shot(page, "roadmap-later");
  await page.evaluate(() => (scroller().scrollTop = 0));
  await page.setViewportSize({ width: 900, height: 600 });
  await page.waitForTimeout(400);
  is("the header holds all its keys in the smallest window", await page.evaluate(() => {
    const boxes = [...document.querySelectorAll("#top .identity, #top nav button, #top .search, #go-history, #go-notices, #go-settings")].map((one) => one.getBoundingClientRect());
    return boxes.length === 11 && boxes.every((box, at) => box.right <= innerWidth && (!at || box.left >= boxes[at - 1].right));
  }));
  await shot(page, "roadmap-small");
  await page.click("#go-favorites");
  await page.waitForTimeout(900);
  await shot(page, "favorites-small");
  await page.close();
  }

  // The tabs at the top: their signs, their names, or both; and out of sight on Now playing.
  if (part("tabs")) {
    page = await open(WIDE);
    const until = (what, of) => page.waitForFunction(what, of, { timeout: 5000 }).then(() => true, () => false);
    is("the tabs have their signs and names, Explore beside Orbits", await page.evaluate(() => [...document.querySelectorAll("#top nav .tab-name")].map((name) => name.textContent).join() === "Orbits,Explore,Library,Playlists,Favorites,Inbox" &&
      [...document.querySelectorAll("#top nav button")].every((tab) => tab.querySelector("svg path, svg circle") && tab.querySelector("svg").getBoundingClientRect().width > 12 && tab.querySelector(".tab-name").offsetWidth > 20)));
    const fits = () => page.evaluate(() => {
      const boxes = [...document.querySelectorAll("#top .identity, #top nav button, #top .search, #go-history, #go-notices, #go-settings")].map((one) => one.getBoundingClientRect());
      return boxes.length === 11 && boxes.every((box, at) => box.right <= innerWidth && box.top >= 0 && box.bottom <= byId("top").getBoundingClientRect().bottom + 1 && (!at || box.left >= boxes[at - 1].right + 6));
    });
    const tight = [];
    await page.click("#go-settings");
    for (const [look, words] of [["icons", "Icons"], ["names", "Names"], ["both", "Icons and names"]]) {
      await page.locator("#tabs-look").getByText(words, { exact: true }).click();
      for (const [width, height] of [[2560, 1300], [2101, 1100], [2100, 1100], [1920, 1080], [1440, 900], [1280, 800], [1261, 700], [1260, 700], [1120, 700], [981, 700], [980, 700], [900, 600]]) {
        await page.setViewportSize({ width, height });
        await page.waitForTimeout(80);
        if (!(await fits())) tight.push(`${look} at ${width}`);
        if (width === 1440 || width === 900) await shot(page, `tabs-${look}-${width}`);
      }
      if (look === "icons") is("with only signs a tab still says its name", await page.evaluate(() => byId("go-library").title === "Library" && byId("go-library").innerText.trim() === "Library" && document.querySelector("#go-library .tab-name").offsetWidth <= 1));
      if (look === "names") is("with only names there is no sign", await page.evaluate(() => document.querySelector("#go-library svg").getBoundingClientRect().width === 0 && !byId("go-library").title));
      is(`"${words}" is kept for the next time`, await page.evaluate((look) => localStorage.getItem("tabs") === look && document.querySelector("#tabs-look .is-on").dataset.value === look, look));
    }
    if (tight.length) console.log(`     too tight: ${tight.join("; ")}`);
    is("they fit in every window, whatever they show", !tight.length);
    await page.setViewportSize(WIDE);
    // Now playing.
    const away = () => page.evaluate(() => byId("page").classList.contains("is-top-away"));
    await whole(page, "albums");
    await page.mouse.move(600, 500);
    await page.waitForTimeout(1700);
    is("on a page of the library they stay", !(await away()));
    await page.click("#open-now");
    is("on Now playing they are there at first", !(await away()));
    is("and slide out of sight", await until(() => byId("page").classList.contains("is-top-away") && getComputedStyle(byId("top")).opacity === "0" && byId("top").getBoundingClientRect().bottom < 2));
    await shot(page, "now-no-tabs");
    await page.mouse.move(600, 400);
    await page.waitForTimeout(200);
    is("a pointer over the song leaves them there", await away());
    await page.mouse.move(600, 12);
    is("at the top of the window they come back", await until(() => getComputedStyle(byId("top")).opacity === "1" && Math.abs(byId("top").getBoundingClientRect().top) < 1));
    await page.waitForTimeout(1700);
    is("and stay for as long as they are pointed at", !(await away()));
    await page.mouse.move(600, 500);
    is("then they go again", await until(() => byId("page").classList.contains("is-top-away")));
    await page.evaluate(() => byId("search").focus());
    is("the keyboard brings them back as well", !(await away()));
    await page.waitForTimeout(1700);
    is("and keeps them while it is in there", !(await away()));
    await page.evaluate(() => document.activeElement.blur());
    await until(() => byId("page").classList.contains("is-top-away"));
    await page.click("#open-now");
    is("back in the library they are there", !(await away()));
    // A tab that was open stands there again at the press, and what is new is asked for behind it. So does one that this
    // computer has a copy of. Else the page says what it waits for.
    await page.evaluate(() => (window.FAKE_FAR = 700));
    const press = (kind) => page.evaluate((kind) => {
      const from = performance.now();
      byId("go-" + kind).click();
      return new Promise((done) => setTimeout(() => done({ ms: performance.now() - from, there: shown && here.kind === kind && view.children.length > 0, words: byId("library-said").textContent, lit: byId("asking").classList.contains("is-on") })));
    }, kind);
    const asked = (name) => page.evaluate((name) => window.FAKE_ASKED.filter(([one]) => one === name).length, name);
    const first = await press("favorites");
    // (in the new look the page before stays for a moment instead: stay-steps.js)
    is("a tab that is opened for the first time says what it waits for", !first.there && first.words === (await page.evaluate(() => refreshOn) ? "" : "Asking Navidrome."));
    await until(() => shown);
    const inbox = await press("inbox");
    is("the Inbox has its own tabs at once, and says so too", inbox.there && inbox.words === "Asking Atlas." && inbox.lit && await page.evaluate(() => document.querySelectorAll("#view .wish-tabs .past-view").length === 5));
    is("and what is in it comes", await until(() => !byId("library-said").textContent && !byId("asking").classList.contains("is-on") && !document.querySelector(".is-unasked") && document.querySelector(".tray-panel:not([hidden])").innerText.length > 20));
    const before = await asked("favorites"), again = await press("favorites");
    is("a tab that was open stands there at once, with the light while it is asked again", again.there && !again.words && again.lit);
    is("and it is asked again", (await asked("favorites")) === before + 1 && await until(() => !byId("asking").classList.contains("is-on")));
    is("the Inbox too", (await press("inbox")).there);
    await page.evaluate(() => (window.FAKE_AT_HAND = true));
    const hand = [];
    for (const kind of ["library", "explore", "playlists"]) hand.push(await press(kind));
    is("one this computer has a copy of stands there at once the first time", hand.every((one) => one.there && !one.words && one.lit));
    await until(() => !byId("asking").classList.contains("is-on"));
    is("and what Navidrome says takes its place", await page.evaluate(() => here.kind === "playlists" && here.saved === false && !here.marks.includes("from before")));
    await page.evaluate(() => { window.FAKE_AT_HAND = false; window.LEFT = document.querySelector("atlas-orbits"); });
    await press("orbits");
    await until(() => shown && document.querySelector("atlas-orbits"));
    await page.evaluate(() => { window.LEFT = document.querySelector("atlas-orbits"); });
    await press("library");
    const maps = await asked("orbit_library"), map = await press("orbits");
    is("the map stands there still, and the library is not asked for again", map.there && !map.lit && (await asked("orbit_library")) === maps && await page.evaluate(() => window.LEFT === document.querySelector("atlas-orbits")));
    // Back goes on working with what was put back.
    await press("favorites");
    await page.click("#back");
    is("Back goes to the tab before", await until(() => here.kind === "orbits" && shown));
    const opens = await page.evaluate(() => {
      const from = performance.now();
      byId("go-settings").click();
      return new Promise((done) => setTimeout(() => done({ ms: performance.now() - from, there: !byId("settings").hidden && byId("settings").innerText.length > 200 })));
    });
    is("Settings opens at once", opens.there);
    console.log(`     at the press: ${[inbox, again, ...hand, map, opens].map((one) => Math.round(one.ms)).join(", ")} ms`);
    await page.evaluate(() => { window.FAKE_FAR = 0; closeSettings(); });
    await page.click("#go-settings");
    await shot(page, "settings-switch");
    await page.locator("#settings").getByText("Hide the tabs", { exact: true }).click();
    await page.click("#open-now");
    await page.mouse.move(600, 500);
    await page.waitForTimeout(1800);
    is("switched off in Settings, they stay on Now playing", !(await away()) && await page.evaluate(() => localStorage.getItem("tabs-now") === "stay"));
    await page.close();
  }

  // Now playing in the look of whoever plays.
  if (part("now")) {
    page = await open(WIDE);
    const until = (what) => page.waitForFunction(what, null, { timeout: 5000 }).then(() => true, () => false);
    await page.evaluate(() => {
      window.GOING = false;
      window.isGoing = () => window.GOING;
      // The knob has asked for the colours of the one before.
      coloursKept.clear();
      window.FAKE_SLEEVE = ["#ffffff", "#d8231f"];
      window.FAKE_LOOK = { video: null, still: { f: "white.webp", w: 1600, h: 900, kind: "wide" }, logo: { f: "logo.webp", w: 600, h: 200 } };
      window.FAKE_PICKS["ar-1"] = { font: { face: "IBM Plex Mono" }, caps: false };
    });
    await page.click("#open-now");
    is("Now playing has the title in the font that was picked for the artist, no larger than it need be, and who it is by in plain letters", await until(() => {
      const title = byId("now-title");
      return title.textContent === "Undertow" && /IBM Plex Mono/.test(title.style.fontFamily) && title.style.textTransform === "none" && parseFloat(getComputedStyle(title).fontSize) <= 54 && !document.querySelector("#now-text img") && byId("now-by").textContent === "Tall Houses · Paper Lanterns";
    }));
    is("the colours of the cover lie over the whole window, and no picture of the artist", await until(() => {
      const box = flow.canvas.getBoundingClientRect();
      let [red, blue] = [0, 0];
      for (let dot = 0; flow.parts && dot < FLOW_WIDE * FLOW_HIGH; dot += 1) [red, blue] = [red + flowColour(dot)[0], blue + flowColour(dot)[2]];
      return getComputedStyle(flow.canvas).opacity === "1" && box.width === innerWidth && box.height === innerHeight && red > 2 * blue && !document.querySelector("#now .artist-stage");
    }));
    // The graphics chip draws them at every dot of the screen, the colours the grid has, with no dot of the grid to be seen.
    const drawn = await page.evaluate(() => {
      drawFlow();
      const chip = flow.canvas.getContext("webgl2"), [wide, high] = [flow.canvas.width, flow.canvas.height], dots = new Uint8Array(wide * high * 4);
      if (!chip) return "no graphics chip";
      chip.readPixels(0, 0, wide, high, chip.RGBA, chip.UNSIGNED_BYTE, dots);
      const at = (x, y) => [0, 1, 2].map((part) => { let sum = 0; for (let n = 0; n < 64; n += 1) sum += dots[((high - 1 - y - (n >> 3)) * wide + x + (n & 7)) * 4 + part]; return sum / 64; });
      const [cell, tall] = [wide / FLOW_WIDE, high / FLOW_HIGH];
      let [off, step] = [0, 0];
      for (let row = 4; row < FLOW_HIGH - 4; row += 5) {
        for (let column = 4; column < FLOW_WIDE - 4; column += 5) {
          const mine = at(Math.round((column + 0.5) * cell) - 4, Math.round((row + 0.5) * tall) - 4), grid = flowColour(row * FLOW_WIDE + column);
          off = Math.max(off, ...mine.map((part, n) => Math.abs(part - grid[n])));
        }
      }
      for (let dot = 4; dot < dots.length; dot += 4) if ((dot / 4) % wide) step = Math.max(step, Math.abs(dots[dot] - dots[dot - 4]));
      return { full: wide === innerWidth * devicePixelRatio && high === innerHeight * devicePixelRatio, off: Math.round(off * 10) / 10, step };
    });
    is(`they are drawn at every dot of the screen, smoothly, in the colours they were worked out in (${JSON.stringify(drawn)})`, drawn.full && drawn.off < 3 && drawn.step <= 4);
    is("a graphics chip that is taken away and comes back leaves the plain glow in between", await page.evaluate(async () => {
      const chip = flow.canvas.getContext("webgl2").getExtension("WEBGL_lose_context"), lit = () => flow.canvas.classList.contains("is-lit"), wait = (what) => new Promise((done) => { const look = () => (what() ? done(true) : setTimeout(look, 20)); look(); setTimeout(done, 3000, false); });
      chip.loseContext();
      const gone = await wait(() => !lit());
      chip.restoreContext();
      return gone && await wait(lit) && !flow.canvas.getContext("webgl2").isContextLost();
    }));
    const still = () => page.evaluate(async () => {
      const from = flow.at;
      await new Promise((done) => setTimeout(done, 400));
      return flow.at === from && !flow.frame;
    });
    is("they lie still while nothing plays", await still());
    await page.evaluate(() => { window.GOING = true; drawBar(); });
    await page.waitForTimeout(700);
    is("they flow while the music does", !(await still()) && await page.evaluate(() => flow.speed > 0.2));
    await page.evaluate(() => { window.GOING = false; drawBar(); });
    is("and come to rest with it, not at once", await page.evaluate(() => flow.speed > 0) && await until(() => flow.speed === 0 && !flow.frame));
    await shot(page, "now-dressed");
    // The next song, by the same artist with a guest, from another album.
    await page.evaluate(() => {
      window.FAKE_SLEEVE = ["#ffffff", "#1f4fd8"];
      nowSong({ ...song2(), title: "A Rather Long Title That Needs Two Lines", artist: "Tall Houses feat. Mira Vale" });
      function song2() { return { ...queue.songs[1], id: "s-31", cover: "c-31", album: "Night Bus", album_id: "al-4" }; }
    });
    is("a song with a guest says who, and a long title takes two lines", await until(() => byId("now-by").textContent === "Tall Houses feat. Mira Vale · Night Bus" && document.querySelectorAll("#now-title span").length === 2));
    is("the colours of the song before turn into its own", await until(() => flow.mix > 0 && flow.mix < 1) && await until(() => flow.mix === 1 && !flow.frame && flow.next.filter((unused, at) => at % 3 === 2).reduce((sum, part) => sum + part, 0) / (flow.next.length / 3) < -0.03));
    is("and only one cover and one set of words are left", await until(() => document.querySelectorAll("#now-album img").length === 1 && document.querySelectorAll(".now-song > .now-text").length === 1 && byId("now-cover").src.endsWith("/cover/c-31/whole")));
    is("nothing of it hangs out of its place", await page.evaluate(() => {
      const box = byId("now-song").getBoundingClientRect();
      return byId("now-song").scrollHeight <= byId("now-song").clientHeight && [...document.querySelectorAll("#now-text > *, #now-album")].every((one) => { const its = one.getBoundingClientRect(); return its.right <= box.right + 1 && its.bottom <= box.bottom + 1; });
    }));
    // Plain, and dressed again. It is kept for the next time.
    const where = () => page.evaluate(() => JSON.stringify(byId("now-album").getBoundingClientRect()));
    const before = await where();
    await page.click("#now-look");
    is("one key has it plain: no colours that flow, the app's own font", await until(() => !byId("now").classList.contains("is-dressed") && getComputedStyle(flow.canvas).opacity === "0" && !byId("now-title").style.fontFamily &&
      byId("now-by").textContent === "Tall Houses feat. Mira Vale · Night Bus" && localStorage.getItem("now-look") === "plain" && byId("now-look").getAttribute("aria-pressed") === "false"));
    is("the cover stays where it was", (await where()) === before);
    await shot(page, "now-plain");
    await page.click("#now-look");
    is("and the same key dresses it again", await until(() => getComputedStyle(flow.canvas).opacity === "1" && localStorage.getItem("now-look") === "dressed"));
    // The logo, for whoever wants it.
    const wears = async () => {
      // The row of tabs is out of sight here until it is pointed at.
      await page.mouse.move(640, 4);
      await page.click("#go-settings");
      await page.locator("#settings").getByText("The artist's logo", { exact: true }).click();
      await page.click("#open-now");
      await page.mouse.move(640, 500);
    };
    await wears();
    is("switched on in Settings, the logo stands in the place of the name", await until(() => document.querySelector("#now-text .now-logo img")?.alt === "Tall Houses" && localStorage.getItem("now-logo") === "on" && document.querySelectorAll(".now-song > .now-text").length === 1) && await page.evaluate(() => {
      const box = byId("now-song").getBoundingClientRect(), logo = document.querySelector(".now-logo img").getBoundingClientRect();
      return logo.width > 60 && logo.right <= box.right && logo.height < 60 && byId("now-by").textContent === "Paper Lanterns";
    }));
    await shot(page, "now-logo");
    is("and the cover is where it was", (await where()) === before);
    await page.evaluate(() => nowSong({ ...queue.songs[1], id: "s-32", artist: "Tall Houses feat. Mira Vale" }));
    is("a song with a guest on it says who beside it", await until(() => byId("now-by").textContent === "Tall Houses feat. Mira Vale · Paper Lanterns" && document.querySelector("#now-text .now-logo img")));
    await wears();
    is("switched off, the name is back", await until(() => byId("now-by").textContent === "Tall Houses · Paper Lanterns" && !document.querySelector("#now-text .now-logo")));
    // An artist nothing is known of, and a cover that can't be read.
    await page.evaluate(() => { window.FAKE_LOOK = null; window.FAKE_PICKS["ar-3"] = {}; nowSong({ ...queue.songs[3], id: "s-33", cover: "c-33" }); });
    is("an artist with no look keeps the title in the app's font, with the name under it", await until(() => byId("now-by").textContent.startsWith("The Quiet Hours · ") && byId("now-title").textContent === "Carousel" && !byId("now-title").style.fontFamily));
    await page.evaluate(() => { window.FAKE_NO_COVERS = true; nowSong({ ...queue.songs[3], id: "s-34", cover: "c-34" }); });
    is("a cover whose colours can't be read leaves the plain glow", await until(() => getComputedStyle(flow.canvas).opacity === "0" && byId("now").classList.contains("is-dressed")));
    await page.evaluate(() => { window.FAKE_NO_COVERS = false; });
    // Words can be read on it whatever the cover, wherever the colours have flowed to.
    const dull = [];
    for (const [at, sleeve] of [["#ffffff", "#ffe600"], ["#ffe600", "#00e5ff"], ["#00ff66", "#ffffff"], ["#ffffff", "#f2f2f2"], ["#ff5ad0", "#ff9000"]].entries()) {
      await page.evaluate(([sleeve, at]) => { window.FAKE_SLEEVE = sleeve; nowSong({ ...queue.songs[1], id: `s-${40 + at}`, cover: `c-${40 + at}` }); }, [sleeve, at]);
      await until(() => flow.canvas.classList.contains("is-lit") && flow.mix === 1 && !flow.frame && document.querySelectorAll(".word-line").length === 6);
      dull.push(...await page.evaluate((sleeve) => {
        showSung(25000);
        document.getAnimations().forEach((one) => one.effect.getComputedTiming().iterations !== Infinity && one.finish());
        const bright = (dots) => dots.map((part) => (part / 255 <= 0.03928 ? part / 3294.6 : ((part / 255 + 0.055) / 1.055) ** 2.4)).reduce((sum, part, at) => sum + part * [0.2126, 0.7152, 0.0722][at], 0);
        const spots = [["#go-library", 4.5], ["#now-title", 3], ["#now-by", 4.5], [".word-line:not(.is-now, .is-sung)", 3], [".word-line.is-sung", 3], [".word-line.is-now", 4.5], [".queue-song .small", 4.5], [".bar-by", 4.5]].map(([one, least]) => {
          const thing = document.querySelector(one), box = thing.getBoundingClientRect(), [r, g, b, solid = 1] = getComputedStyle(thing).color.match(/[\d.]+/g).map(Number);
          const [left, right] = [box.left, box.right].map((x) => Math.min(FLOW_WIDE - 1, Math.max(0, Math.floor((x / innerWidth) * FLOW_WIDE))));
          const [top, foot] = [box.top, box.bottom].map((y) => Math.min(FLOW_HIGH - 1, Math.max(0, Math.floor((y / innerHeight) * FLOW_HIGH))));
          return { one, least, ink: [r, g, b], solid, left, right, top, foot, clear: 99 };
        });
        const from = flow.at;
        for (flow.at = 0; flow.at < 400; flow.at += 4) {
          drawFlow();
          for (const spot of spots) {
            for (let y = spot.top; y <= spot.foot; y += 1) {
              for (let x = spot.left; x <= spot.right; x += 1) {
                const ground = flowColour(y * FLOW_WIDE + x);
                const ink = ground.map((part, at) => part + (spot.ink[at] - part) * spot.solid);
                spot.clear = Math.min(spot.clear, (bright(ink) + 0.05) / (bright(ground) + 0.05));
              }
            }
          }
        }
        flow.at = from;
        drawFlow();
        return spots.map(({ one, least, clear }) => ({ sleeve: sleeve.join(" "), one, least, clear: Math.round(clear * 10) / 10 }));
      }, sleeve));
    }
    const faint = dull.filter(({ clear, least }) => clear < least);
    if (faint.length) console.log(`     too dim: ${faint.map(({ sleeve, one, clear }) => `${one} on ${sleeve} ${clear}`).join("; ")}`);
    is("words can be read on it whatever the cover, wherever the colours have flowed to", dull.length === 40 && !faint.length);
    await page.setViewportSize({ width: 900, height: 600 });
    await page.waitForTimeout(500);
    await shot(page, "now-dressed-small");
    await page.click("#open-now");
    is("closed, the view leaves nothing that moves", await until(() => !flow.frame && !flow.canvas.checkVisibility()));
    await page.close();
  }

  // Your own picks for an artist's page, under the rules the app's window has for what may load.
  if (part("picks")) {
    page = await open(WIDE, "", true);
    const found = { video: { f: "film.mp4", w: 192, h: 108, s: 1 }, still: { f: "white.webp", w: 1600, h: 900, kind: "wide" }, logo: { f: "logo.webp", w: 600, h: 200 } };
    await page.evaluate((look) => { window.FAKE_LOOK = look; return go({ kind: "artist", id: "ar-1" }); }, found);
    const here2 = (what) => page.waitForFunction(what, null, { timeout: 5000 }).then(() => true, () => false);
    await here2(() => document.querySelector(".artist-stage video.is-lit"));
    const menuKey = page.getByRole("button", { name: "Change the look · Tall Houses" });
    await menuKey.click();
    await page.locator(".picks-fonts").waitFor();
    // The settings of an album look the same (album.js), and have the class too.
    const menu = ".picks:not(.album-set)";
    const on = () => page.evaluate((menu) => [...document.querySelectorAll(`${menu} [aria-pressed=true]`)].map((key) => key.getAttribute("aria-label") || key.textContent).join(), menu);
    const kept = () => page.evaluate(() => JSON.stringify(window.FAKE_PICKS["ar-1"] || {}));
    // By its own words: the brackets around a key come from the stylesheet, and count for its name.
    const picksButton = (words) => page.locator(`${menu} button[aria-label="${words}"], ${menu} .ma-btn:text-is("${words}")`);
    const menuPress = async (words) => {
      await picksButton(words).click();
      await page.waitForTimeout(250);
    };
    is("the menu says how the page looks now, and what there is to pick", (await on()) === "Agency FB,Capitals,Theirs,Video" && (await page.locator(".picks-cover").count()) === 8 && (await page.locator(".picks-font").count()) >= 3 && await page.getByRole("button", { name: "Put everything back" }).isDisabled());
    await page.waitForTimeout(400);
    await shot(page, "picks");
    await menuPress("IBM Plex Mono");
    is("a font shows on the page at once, in place of the logo, and is kept", (await kept()) === '{"font":{"face":"IBM Plex Mono"},"logo":"letters"}' && await page.evaluate(() => {
      const name = document.querySelector(".artist-name"), its = getComputedStyle(name);
      return document.querySelectorAll(".artist-name").length === 1 && !name.querySelector("img") && /^"?IBM Plex Mono/.test(its.fontFamily) && its.textTransform === "none" && name.scrollWidth <= name.clientWidth + 1;
    }));
    is("the video plays on meanwhile", await page.evaluate(() => { const video = document.querySelector(".artist-stage video"); return video && !video.paused && document.querySelectorAll(".artist-stage").length === 1; }));
    await menuPress("Capitals");
    is("the name can be set in capitals", await page.evaluate(() => getComputedStyle(document.querySelector(".artist-name")).textTransform === "uppercase") && (await kept()).includes('"caps":true'));
    await menuPress("Theirs");
    is("the logo comes back", await page.evaluate(() => Boolean(document.querySelector(".artist-name img"))) && (await on()).includes("Theirs"));
    await menuPress("Photo");
    is("the photo can stand there without the video", await here2(() => document.querySelectorAll(".artist-stage").length === 1 && document.querySelector(".artist-stage.is-lit img") && !document.querySelector(".artist-stage video")));
    await menuPress("Colours");
    is("or only the colours", await here2(() => !document.querySelector(".artist-stage")) && await page.evaluate(() => document.querySelectorAll(".lights").length === 1));
    await page.evaluate(() => (window.FAKE_SLEEVE = ["#ffffff", "#1f4fd8"]));
    await page.locator(".picks-cover").nth(2).click();
    is("one cover can lie behind the page, large, with its own colours", await here2(() => {
      const picture = document.querySelector(".artist-stage.is-photo.is-lit img"), pick = window.FAKE_PICKS["ar-1"];
      return picture && picture.src.endsWith(`/cover/${encodeURIComponent(pick.cover)}/1200`) && document.querySelector(".sleeve-light").dataset.from === pick.cover && document.querySelectorAll(".lights").length === 1 && document.querySelectorAll(".picks-cover.is-on").length === 1;
    }));
    await page.waitForTimeout(700);
    await shot(page, "picks-cover");
    // Files of his: chosen in the computer's own window.
    const choose = async (words, file) => {
      const [window] = await Promise.all([page.waitForEvent("filechooser"), picksButton(words).click()]);
      await window.setFiles(file);
      await page.waitForTimeout(500);
    };
    const said2 = () => page.locator(`${menu} .picks-said`).innerText();
    await choose("Add a font", { name: "My font.woff2", mimeType: "font/woff2", buffer: require("fs").readFileSync("/work/app/ui/fonts/IBMPlexSans-SemiBold.woff2") });
    is("a font of his own is read, shown and on the list for every artist", (await said2()) === "" && (await on()).startsWith("My font,") && await page.evaluate(() => {
      const name = document.querySelector(".artist-name"), family = getComputedStyle(name).fontFamily.split(",")[0];
      return family.startsWith("pick-") || family.startsWith('"pick-') ? [...document.fonts].some((face) => face.family.replaceAll('"', "") === family.replaceAll('"', "") && face.status === "loaded") : false;
    }));
    await choose("Add a font", { name: "notes.ttf", mimeType: "font/ttf", buffer: Buffer.from("not a font") });
    is("something that is no font is refused in words", /not a font/.test(await said2()) && (await on()).startsWith("My font,"));
    await choose("Add a logo", { name: "logo.svg", mimeType: "image/svg+xml", buffer: Buffer.from('<svg xmlns="http://www.w3.org/2000/svg" width="400" height="400"><path d="M50 150h300v100h-300z" fill="#111"/></svg>') });
    await page.waitForFunction(() => window.FAKE_PICKS["ar-1"].logo === "own" && document.querySelector(".artist-name.has-logo.is-white img"), null, { timeout: 9000 }).catch(() => {});
    is("a logo of his own loses the empty room around it, and a dark one is shown in white", await page.evaluate(() => {
      const { logo, own_logo: own } = window.FAKE_PICKS["ar-1"];
      return logo === "own" && Math.abs(own.w / own.h - 3) < 0.02 && own.white === true && document.querySelector(".artist-name.has-logo.is-white img").src.endsWith(`/pick/${own.f}`);
    }) && (await on()).includes("Yours,White"));
    await menuPress("White");
    is("it can have its own colours", await page.evaluate(() => !document.querySelector(".artist-name.is-white") && Boolean(document.querySelector(".artist-name.has-logo"))));
    const photo = Buffer.from(await page.evaluate(() => {
      const canvas = Object.assign(document.createElement("canvas"), { width: 3000, height: 1500 }), pen = canvas.getContext("2d");
      pen.fillStyle = "#12a07c";
      pen.fillRect(0, 0, 3000, 1500);
      return canvas.toDataURL("image/png").split(",")[1];
    }), "base64");
    await choose("Add a picture", { name: "photo.png", mimeType: "image/png", buffer: photo });
    is("a picture of his own lies behind the page, no larger than it is shown, and gives it its colours", await here2(() => {
      const { back, own_back: own } = window.FAKE_PICKS["ar-1"];
      const picture = document.querySelector(".artist-stage.is-lit:not(.is-photo) img");
      return back === "own" && own.w === 2560 && own.h === 1280 && picture && picture.src.endsWith(`/pick/${own.f}`) && document.querySelector(".sleeve-light").dataset.from === `pick:${own.f}` && document.querySelectorAll(".artist-stage").length === 1;
    }));
    const before = await kept();
    await page.evaluate(() => (window.FAKE_NO_PICKS = true));
    await menuPress("Colours");
    is("a pick that can't be kept is said, and the page stays as it was", /damaged/.test(await said2()) && (await kept()) === before && await page.evaluate(() => Boolean(document.querySelector(".artist-stage"))));
    await page.evaluate(() => (window.FAKE_NO_PICKS = false));
    // The menu and where it stands.
    await page.setViewportSize({ width: 900, height: 600 });
    await page.waitForTimeout(300);
    is("the menu fits in the smallest window, above the player bar", await page.evaluate((menu) => {
      const box = document.querySelector(menu).getBoundingClientRect();
      return box.top >= byId("top").getBoundingClientRect().bottom && box.bottom <= byId("bar").getBoundingClientRect().top && box.right <= innerWidth && [...document.querySelectorAll(`${menu} *`)].every((one) => one.getBoundingClientRect().right <= box.right + 1);
    }, menu));
    await shot(page, "picks-small");
    await page.setViewportSize(WIDE);
    await page.getByRole("button", { name: "Oldest first" }).click({ force: true });
    await page.waitForTimeout(400);
    await menuPress("Letters");
    is("it goes on with the page when that is drawn in another order", await page.evaluate(() => document.querySelectorAll(".artist-name").length === 1 && !document.querySelector(".artist-name img") && document.querySelector(".artist-name").isConnected));
    await page.keyboard.press("Escape");
    is("Esc puts the menu away", await page.locator(menu).isHidden());
    await menuKey.click();
    await page.click("#go-favorites");
    await page.locator(".fav-artist-name.is-picked").first().waitFor({ timeout: 5000 });
    await page.waitForTimeout(700);
    is("another page puts it away too, and Favorites has the artist as picked", await page.locator(menu).isHidden() && await page.evaluate(() => {
      const row = document.querySelectorAll(".fav-artist")[1];
      return row.querySelector(".fav-artist-name").style.fontFamily.includes("pick-") && row.querySelector(".fav-still").src.includes("/pick/") && !document.querySelectorAll(".fav-artist")[0].querySelector(".is-picked");
    }));
    await page.click("#back");
    await page.waitForTimeout(300);
    await menuKey.click();
    await page.locator(".picks-fonts").waitFor();
    await page.getByRole("button", { name: "Take My font off the list" }).click();
    await page.waitForTimeout(400);
    is("a font that is taken off the list is gone from the page", (await on()).startsWith("Agency FB,") && await page.evaluate(() => !document.querySelector(".artist-name.is-picked") && !document.querySelector(".picks-own")));
    await menuPress("Put everything back");
    is("one press puts everything back", (await kept()) === "{}" && await here2(() => document.querySelector(".artist-name img") && document.querySelector(".artist-stage video") && document.querySelectorAll(".artist-stage").length === 1) && (await on()) === "Agency FB,Capitals,Theirs,Video" && await page.getByRole("button", { name: "Put everything back" }).isDisabled());
    await page.close();
  }

  // Folders.
  if (part("playlists")) {
  page = await open(WIDE);
  const card = (words) => page.locator("#view > .grid .card").filter({ hasText: words });
  const drag = async (what, onto, picture) => {
    const [a, b] = [await what.boundingBox(), await onto.boundingBox()];
    await page.mouse.move(a.x + 40, a.y + 40);
    await page.mouse.down();
    await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2, { steps: 6 });
    if (picture) {
      await shot(page, picture);
    }
    await page.mouse.up();
    await now();
  };
  await page.click("#go-playlists");
  await now();
  const makeFolder = async (name) => {
    await page.getByRole("button", { name: "New folder" }).click();
    await page.keyboard.type(name);
    await page.keyboard.press("Enter");
    await now();
  };
  await makeFolder("Moods");
  await makeFolder("Years");
  is("folders are made and come first", (await page.locator("#view > .grid .card").first().innerText()).startsWith("Moods"));
  // What is picked up goes along with the pointer. Escape voids it, and Ctrl+Z takes back what was done.
  const puts = () => page.evaluate(() => window.FAKE_ASKED.filter(([one]) => one === "playlist_put" || one === "folder_move").length);
  const pick = async (what, onto) => {
    const [a, b] = [await what.boundingBox(), await onto.boundingBox()];
    await page.mouse.move(a.x + 40, a.y + 40);
    await page.mouse.down();
    await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2, { steps: 6 });
    return { x: b.x + b.width / 2, y: b.y + b.height / 2 };
  };
  const spot = await pick(card("Late night"), card("Moods"));
  const inHandNow = () => page.evaluate(() => {
    const box = document.querySelector(".in-hand"), cover = box && box.querySelector(".in-hand-cover").getBoundingClientRect(), at = box && box.getBoundingClientRect();
    return box && { left: at.left, top: at.top, wide: cover.width, high: cover.height, name: box.innerText.trim(), sign: Boolean(box.querySelector("svg")) };
  });
  const held = await inHandNow();
  is("a small cover with the name goes beside the pointer", held && Math.abs(held.left - spot.x - 12) < 1 && Math.abs(held.top - spot.y - 10) < 1 && held.wide === 56 && held.high === 56 && held.name === "Late night" && !held.sign);
  await shot(page, "playlist-in-hand");
  await page.keyboard.press("Escape");
  is("Escape voids it, and nothing else happens", !(await inHandNow()) && await page.evaluate(() => !document.querySelector(".is-over, .card.is-held") && !document.body.classList.contains("is-dragging") && here.kind === "playlists" && shown));
  const none = await puts();
  await page.mouse.move(spot.x + 4, spot.y + 4);
  await page.mouse.up();
  await now();
  is("the button let go after that moves nothing and opens nothing", (await puts()) === none && !(await inHandNow()) && (await card("Late night").count()) === 1 && await page.evaluate(() => here.kind === "playlists" && !here.id));
  await drag(card("Late night"), card("Moods"));
  is("into the folder", (await card("Late night").count()) === 0);
  await page.keyboard.press("Control+z");
  await now();
  is("Ctrl+Z takes it out again", (await card("Late night").count()) === 1);
  await drag(card("Years"), card("Moods"));
  await drag(card("Late night"), card("Moods"));
  await page.keyboard.press("Meta+z");
  await now();
  is("the last one first", (await card("Late night").count()) === 1 && (await card("Years").count()) === 0);
  await page.keyboard.press("Control+z");
  await now();
  is("then the folder that was moved before it", (await card("Years").count()) === 1);
  const all = await puts();
  await page.keyboard.press("Control+z");
  await now();
  is("and then there is nothing left to take back", (await puts()) === all);
  await pick(card("Years"), page.locator("#queue"));
  is("a folder has its sign in the hand", (await inHandNow())?.sign === true && await page.evaluate(() => !document.querySelector(".carry-foot")));
  await page.keyboard.press("Escape");
  await page.mouse.up();
  // The folders are out of sight: they stand at the foot.
  await page.setViewportSize({ width: 1440, height: 500 });
  await page.evaluate(() => { const box = scroller(); box.scrollTop = box.scrollHeight; });
  await now();
  const last = page.locator("#view .grid .list-spot .card").last(), lastName = await last.locator(".card-title").innerText();
  await pick(last, page.locator("#bar"));
  is("folders that are out of sight stand at the foot, under Drop it in", await page.evaluate(() => {
    const foot = document.querySelector(".carry-foot"), box = foot && foot.getBoundingClientRect();
    return foot && /Drop it in/i.test(foot.innerText) && [...foot.querySelectorAll(".carry-offer")].map((one) => one.innerText.trim()).join() === "Moods,Years" && box.bottom <= byId("bar").getBoundingClientRect().top && box.left >= scroller().getBoundingClientRect().left;
  }));
  const offer = await page.locator(".carry-offer", { hasText: "Moods" }).boundingBox();
  await page.mouse.move(offer.x + 30, offer.y + 20, { steps: 4 });
  await shot(page, "drop-it-in");
  await page.mouse.up();
  await now();
  is("and can be dropped on there", await page.evaluate(() => !document.querySelector(".carry-foot") && here.kind === "playlists" && !here.id) && await page.evaluate((name) => [...document.querySelectorAll("#view .card.folder")].some((one) => one.innerText.startsWith("Moods") && one.innerText.includes("1 playlists")) && ![...document.querySelectorAll("#view .grid .list-spot .card-title")].some((one) => one.textContent === name), lastName));
  await page.keyboard.press("Control+z");
  await now();
  await page.setViewportSize(WIDE);
  await page.evaluate(() => (scroller().scrollTop = 0));
  await now();
  await drag(card("Late night"), card("Moods"), "folder-drag");
  is("a playlist dragged onto a folder goes into it", (await card("Late night").count()) === 0 && (await card("1 playlists").count()) === 1);
  is("and nothing was opened by it", (await page.locator("#where").innerText()).startsWith("PLAYLISTS"));
  await drag(card("Sunday"), card("Moods"));
  await drag(card("Years"), card("Moods"));
  is("a folder goes into a folder", (await card("Years").count()) === 0);
  await drag(card("Focus"), page.locator("#queue"));
  is("dropped beside every folder, it stays", (await card("Focus").count()) === 1);
  await shot(page, "folders");
  await card("Moods").click();
  await now();
  is("a folder opens with what is in it", (await page.locator("#view > .grid .card").count()) === 3 && (await card("Late night").count()) === 1);
  await shot(page, "folder");
  await card("Years").click();
  await now();
  is("an empty folder says what to do", /Drag a playlist/.test(await page.locator("#library-said").innerText()));
  await page.locator("#view .way").getByText("Moods").click();
  await now();
  await drag(card("Late night"), page.locator("#view .way").getByText("Playlists"));
  is("dropped on the way up, it goes there", (await card("Late night").count()) === 0);
  const folderPencil = () => page.locator("#view .release-actions").getByRole("button", { name: /^Edit · / });
  await folderPencil().click();
  await page.locator(".edit-menu").getByText("Move to folder").click();
  is("a folder is not offered itself or what is in it", (await page.locator("#ask .name").allInnerTexts()).join() === "Not in a folder");
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "Delete · Moods" }).click();
  await page.getByText("Delete it").click();
  await now();
  is("deleting a folder keeps what was in it", (await card("Sunday").count()) === 1 && (await card("Years").count()) === 1);
  await card("Sunday").click();
  await now();
  await folderPencil().click();
  await page.locator(".edit-menu").getByText("Move to folder").click();
  await now();
  await page.locator("#ask").getByText("Years").click();
  await now();
  is("a playlist is moved from its own page", (await page.locator(".several-said").textContent()) === "Sunday is in Years now");
  await page.click("#back");
  await now();
  is("and Back shows it gone from the top", (await card("Sunday").count()) === 0);
  await page.evaluate(() => (window.FAKE_NO_ATLAS = true));
  await page.click("#go-playlists");
  await now();
  is("without Atlas every playlist shows, and why", (await page.getByText("The folders are not here").count()) === 1 && (await page.getByRole("button", { name: "New folder" }).count()) === 0 && (await page.getByRole("button", { name: "New playlist" }).count()) === 1);
  await page.close();

  // AudioMuse's playlists can be switched off under Show, and that is kept.
  page = await open(WIDE);
  await page.addInitScript(() => (window.FAKE_AUDIOMUSE = 3));
  await page.evaluate(() => (window.FAKE_AUDIOMUSE = 3));
  await page.click("#go-playlists");
  await now();
  const listed = async () => [await page.locator("#view > .grid .card").count(), (await page.locator("#where").innerText()).toLowerCase()].join();
  const mixes = () => page.locator("#shows-menu").getByText("AudioMuse playlists", { exact: true });
  is("AudioMuse's playlists are shown at first", (await listed()) === "7,playlists · 7");
  await page.click("#shows");
  await shot(page, "playlists-show");
  await mixes().click();
  await now();
  is("switched off, they go at once and are not counted", (await listed()) === "4,playlists · 4");
  await page.keyboard.press("Escape");
  await shot(page, "playlists-without-audiomuse");
  await page.reload();
  await page.click("#go-playlists");
  await now();
  is("and they stay away the next time", (await listed()) === "4,playlists · 4");
  await page.click("#shows");
  await mixes().click();
  await now();
  is("switched on, they are back", (await listed()) === "7,playlists · 7");
  await page.close();
  }

  // Updates. What the pretend Rust side says of them is kept over a reload, and so is the engine's song.
  if (part("updates")) {
  const asks = (name) => page.evaluate((what) => window.FAKE_ASKED.filter(([one]) => one === what).length, name);
  const tellUpdate = (how) => page.evaluate((what) => {
    window.FAKE_KEEP("update", what);
    window.FAKE_EMIT("update", { version: "0.3.0", why: null, on_show: null, ...what });
  }, how);
  const NEWEST = { number: 17, title: "Fog on the map", made: "2026-12-21T20:45:00-05:00" };
  page = await open(WIDE);
  await page.click("#go-settings");
  await now300(page);
  is("the settings say that the app is up to date, and with what", /Up to date/.test(await page.locator("#update-said").innerText()) && await page.evaluate(() => {
    const [drop] = CHANGES;
    return document.querySelector(".drop-figure").textContent === String(drop.update) && document.querySelector(".drop-title").textContent === drop.name && document.querySelector(".drop-number").textContent.includes(`Version ${drop.version}`) && document.querySelectorAll("#drop-words li").length === drop.new.length + drop.better.length;
  }));
  await page.click("#drop-open");
  is("the key to look again is in what the line opens to", await shown(page, "update-check"));
  await tellUpdate({ state: "key", newest: null });
  is("without a key they ask for one", await shown(page, "update-form") && !(await shown(page, "update-check")));
  await shot(page, "updates-key");
  await page.fill("#update-key", "two words");
  await page.click("#update-save");
  is("what is no key is refused in words", /not a GitHub key/.test(await page.locator("#update-said").innerText()) && await shown(page, "update-form"));
  await page.fill("#update-key", "github_pat_11AB");
  await page.click("#update-save");
  await now300(page);
  is("a key is taken, and is gone from the page", !(await shown(page, "update-form")) && (await page.locator("#update-key").inputValue()) === "" && await shown(page, "update-check"));
  await tellUpdate({ state: "app", newest: NEWEST });
  is("a new app says it waits, and can be had now", await shown(page, "update-restart") && /when you close ATLAS/.test(await page.locator("#update-said").innerText()));
  await shot(page, "updates-app");
  is("nothing restarts by itself", (await asks("update_restart")) === 0);
  await tellUpdate({ state: "trouble", why: "GitHub refused the key.", newest: null });
  is("a failure is said", /refused the key/.test(await page.locator("#update-said").innerText()));
  await page.click("#update-check");
  is("a press to look again says so, for as long as it takes", (await page.locator("#update-said").innerText()) === "Asking GitHub." && (await asks("update_check")) === 1);
  await tellUpdate({ state: "current", newest: NEWEST });
  is("and then what came of it", /Up to date/.test(await page.locator("#update-said").innerText()));
  await page.keyboard.press("Escape");

  // New stylesheets go under what is on show.
  await page.evaluate(() => (window.SAME_PAGE = true));
  await page.waitForTimeout(1600);
  await tellUpdate({ state: "pages", newest: NEWEST, sheets: ["orbits.css"] });
  await page.waitForFunction(() => document.querySelector('link[href^="orbits.css?"]'), null, { timeout: 5000 });
  await now300(page);
  is("a new stylesheet takes the old one's place without a reload", await page.evaluate(() => window.SAME_PAGE === true && document.querySelectorAll('link[href^="orbits.css"]').length === 1 &&
    document.querySelector('link[href^="orbits.css"]').nextElementSibling.getAttribute("href") === "artist.css"));
  is("and the bar says so", (await page.locator("#bar-said").innerText()) === "Updated: Fog on the map");
  await page.close();

  // Anything more loads the page again, with the song playing and everything where it was.
  page = await open(WIDE);
  const PLAYING = { goes: true, by: "engine", play: 4, at: 61, percent: 80 };
  await page.click("#play");
  await page.locator('atlas-orbits [data-does="Genres"]').click();
  await page.locator("atlas-orbits canvas:not(.under)").focus();
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("Equal");
  await now300(page);
  const seenFrom = () => page.evaluate(() => {
    const { mode, rotation, zoom, tag } = document.querySelector("atlas-orbits").state;
    return JSON.stringify({ mode, rotation: Math.round(rotation * 1000), zoom: Math.round(zoom * 1000), tag });
  });
  const looked = await seenFrom();
  await whole(page, "albums");
  await now300(page);
  await page.evaluate(() => (byId("library").scrollTop = 420));
  await page.locator("#view .card").nth(14).evaluate((card) => card.click());
  await now300(page);
  const album = await page.locator("#view h2, #view .display-m").first().innerText();
  await page.focus("#search");
  await page.evaluate(() => (window.SAME_PAGE = true));
  await tellUpdate({ state: "pages", newest: NEWEST });
  await page.waitForTimeout(2300);
  is("nothing changes while the search box has the keyboard", (await asks("update_show")) === 0);
  await page.evaluate((how) => window.FAKE_KEEP("player", how), PLAYING);
  await page.evaluate(() => document.activeElement.blur());
  await page.waitForFunction(() => !window.SAME_PAGE && document.querySelector("#view .track") && window.FAKE_ASKED.some(([name]) => name === "queue"), null, { timeout: 8000 });
  await now300(page);
  is("after an update the same album is on show", (await page.locator("#view h2, #view .display-m").first().innerText()) === album);
  is("the song was never stopped or started", (await asks("player_press")) === 0);
  is("the bar has the song, its time, its volume and Pause",
    (await page.locator("#play").getAttribute("aria-label")) === "Pause" && (await page.locator("#time-at").innerText()) === "1:01" &&
    (await page.locator("#volume").inputValue()) === "80" && (await page.locator("#title").innerText()) === "Undertow");
  is("the bar says what changed", (await page.locator("#bar-said").innerText()) === "Updated: Fog on the map");
  await shot(page, "updated");
  await page.click("#back");
  await page.waitForFunction(() => document.querySelectorAll("#view .card").length === 60 && byId("library").scrollTop > 0, null, { timeout: 5000 });
  is("Back goes to the albums, as far down as they were", (await page.evaluate(() => byId("library").scrollTop)) === 420);
  await page.click("#back");
  is("then to the Library they were opened from", await page.waitForFunction(() => here.kind === "library" && document.querySelectorAll(".shelf").length === 3, null, { timeout: 5000 }).then(() => true, () => false));
  await page.click("#back");
  await page.locator("atlas-orbits canvas:not(.under)").waitFor({ timeout: 5000 });
  is("and then to the map, seen from the same place", (await seenFrom()) === looked);
  await page.waitForTimeout(1500);
  is("the new page says that it works", (await asks("update_alive")) === 1);

  // An error comes up on the new page.
  await page.click("#go-settings");
  await page.evaluate(() => (window.SAME_PAGE = true));
  await page.addInitScript(() => window.addEventListener("load", () => window.dispatchEvent(new ErrorEvent("error", { message: "TypeError: made up" }))));
  await tellUpdate({ state: "pages", newest: NEWEST });
  await page.waitForFunction(() => !window.SAME_PAGE && window.FAKE_ASKED.some(([name]) => name === "queue"), null, { timeout: 8000 });
  await now300(page);
  is("the settings are open again", await shown(page, "settings"));
  await page.waitForTimeout(2300);
  is("a page with an error on it does not say that it works", (await asks("update_alive")) === 0);
  await page.close();

  // The pages before this one had tabs that are not there any more: the Roadmap was on show, and the Wishlist before it.
  page = await open(WIDE, "", false, { before: () => {
    if (!sessionStorage.getItem("was-there")) sessionStorage.setItem("atlas-place", JSON.stringify({ here: { kind: "roadmap" }, scroll: 300, trail: [{ place: { kind: "wishlist" }, title: "Wishlist", scroll: 0 }], settings: false, now: false, search: "", looks: [], lines: 0, noted: [] }));
    sessionStorage.setItem("was-there", "1");
  } });
  is("a page that was on the Roadmap comes back on it, in the Settings", await page.waitForFunction(() => !byId("settings").hidden && !byId("settings-roadmap").hidden && here.kind === "library" && shown, null, { timeout: 5000 }).then(() => true, () => false));
  await page.click("#back");
  await page.click("#back");
  is("and Back goes to what is wanted, on the Inbox", await page.waitForFunction(() => here.kind === "inbox" && here.tab === "wanted" && document.querySelectorAll(".want-row").length > 0, null, { timeout: 5000 }).then(() => true, () => false));
  await page.close();

  page = await open({ width: 800, height: 700 });
  await page.click("#go-settings");
  is("a narrow window shows the settings too", await shown(page, "settings"));
  await shot(page, "settings-narrow");
  await page.close();
  }

  await require("./settings-steps.js")({ part, open, is, shot });
  await require("./yours-steps.js")({ part, open, whole, is, shot });
  await require("./thisday-steps.js")({ part, open, is, shot });
  await require("./getall-steps.js")({ part, open, is, shot });
  await require("./presses-steps.js")({ part, open, is, shot });
  await require("./news-steps.js")({ part, open, whole, is, shot });
  await require("./row-steps.js")({ part, open, whole, is, shot });
  await require("./connect-steps.js")({ part, open, whole, is, shot });
  await require("./there-steps.js")({ part, open, is, shot });
  await require("./update-steps.js")({ part, open, whole, is, shot });
  await require("./art-steps.js")({ part, open, is, shot });
  await require("./refresh-steps.js")({ part, open, whole, is, shot });
  await require("./backup-steps.js")({ part, open, is, shot });
  await require("./slide-steps.js")({ part, open, is, shot });
  await require("./swipe-steps.js")({ part, open, is, shot });
  await require("./stay-steps.js")({ part, open, is, shot });
  await require("./opening-steps.js")({ part, open, is, shot });
  await require("./notices-steps.js")({ part, open, is, shot });
  await require("./knob-steps.js")({ part, open, is, shot });
  await require("./several-steps.js")({ part, open, whole, is, shot });
  await require("./menus-steps.js")({ part, open, is, shot });
  await require("./dial-steps.js")({ part, open, is, shot });
  await require("./album-steps.js")({ part, open, is, shot });
  await require("./whole-steps.js")({ part, open, is, shot });
  await require("./shapes-steps.js")({ part, open, is, shot });
  await require("./playlists-steps.js")({ part, open, is, shot });
  await require("./again-steps.js")({ part, open, is, shot });
  await require("./finger-steps.js")({ part, open, is, shot });
  await require("./orbits-steps.js")({ part, open, is, shot });
  await require("./robust-steps.js")({ part, open, is, shot });
};
