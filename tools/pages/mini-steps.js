// The mini player: the small window (app/ui/mini.html, mini.js) and the page that plays (app/ui/pop.js), each on a page of
// its own, with what they say to each other passed on here, as the app does it.
// Called at the end of steps.js, and cut into parts as it is.
"use strict";
module.exports = async ({ part, open, is, shot }) => {
  const WIDE = { width: 1280, height: 720 }, STRIP = { width: 380, height: 104 }, COVER = { width: 300, height: 416 };
  const until = (page, what, of, timeout = 5000) => page.waitForFunction(what, of, { timeout }).then(() => true, () => false);
  const names = new Map();
  // What the one says, the other hears, also what was said before the two were joined.
  async function join(big, small) {
    for (const [page, name] of [[big, "main"], [small, "mini"]]) names.set(name, page);
    for (const page of [big, small]) {
      await page.exposeFunction("FAKE_WIRE", (to, name, payload) => names.get(to).evaluate(([name, payload]) => window.FAKE_EMIT(name, payload), [name, payload]).catch(() => {}));
    }
    for (const page of [big, small]) await page.evaluate(() => window.FAKE_SENT.forEach((one) => window.FAKE_WIRE(...one)));
  }
  // What it says, without what is on its way out.
  const says = (small, title, by) => until(small, ([title, by]) => {
    const all = document.querySelectorAll(".mini-said");
    return all.length === 1 && all[0].querySelector(".mini-title").textContent === title && (all[0].querySelector(".mini-by")?.textContent || "") === by;
  }, [title, by]);
  // What stands outside of the window, over something else, or is cut.
  const wrongWith = (small) => small.evaluate(() => {
    const found = [], all = [...document.querySelectorAll(".mini button, .mini-song, .mini-line, #mini-at, #mini-all")].map((one) => ({ name: one.id || one.className, at: one.getBoundingClientRect() })).filter(({ at }) => at.width);
    for (const [nth, { name, at }] of all.entries()) {
      if (at.left < 5 || at.top < 3 || at.right > innerWidth - 5 || at.bottom > innerHeight - 3) found.push(`${name} stands at ${[at.left, at.top, at.right, at.bottom].map(Math.round)}`);
      for (const other of all.slice(nth + 1)) if (at.left < other.at.right - 0.5 && other.at.left < at.right - 0.5 && at.top < other.at.bottom - 0.5 && other.at.top < at.bottom - 0.5) found.push(`${name} lies over ${other.name}`);
    }
    const cover = document.getElementById("mini-cover").getBoundingClientRect();
    if (Math.abs(cover.width - cover.height) > 1 || cover.left > 0.5 || cover.top > 0.5) found.push(`the cover is ${cover.width} by ${cover.height} at ${cover.left}, ${cover.top}`);
    if (document.documentElement.scrollHeight > innerHeight || document.documentElement.scrollWidth > innerWidth) found.push("it can be scrolled");
    return found.join("; ");
  });
  // The music goes, as far as the page can tell, and what is pressed is written down.
  const going = (big) => big.evaluate(() => {
    window.GOING = true;
    window.PRESSED = [];
    isGoing = () => window.GOING;
    playingAt = () => window.AT ?? 65;
    pressPlay = () => { window.GOING = !window.GOING; window.PRESSED.push("play"); drawBar(); };
    pressNext = () => window.PRESSED.push("next");
    pressPrevious = () => window.PRESSED.push("previous");
    pressLove = () => window.PRESSED.push("love");
    window.FAKE_PLAYER({ by: "engine" });
    jumpTo = (seconds) => { window.PRESSED.push(seconds); window.AT = seconds; };
    drawBar();
    drawTime();
  });
  const plays = (big, at, how = "() => ({})") => big.evaluate(([at, how]) => {
    window.FAKE_QUEUE(5, at, (0, eval)(`(${how})`));
    return tauri.core.invoke("queue").then(took);
  }, [at, how]);

  if (part("mini")) {
    const big = await open(WIDE, "", true);
    const sent = () => big.evaluate(() => window.FAKE_SENT.filter(([to]) => to === "mini").length);
    is("the mini player has a key at the end of the player bar", await big.evaluate(() => byId("toggle-pop").matches(".bar-side > :last-child") && byId("toggle-pop").title === "Mini player, over your other apps" && byId("toggle-pop").getAttribute("aria-pressed") === "false"));
    for (const [width, height] of [[1280, 720], [1100, 700], [961, 640], [900, 600]]) {
      await big.setViewportSize({ width, height });
      await big.waitForTimeout(150);
      is(`with it the bar still fits in a window ${width} wide`, await big.evaluate(() => byId("bar").scrollWidth <= byId("bar").clientWidth && byId("toggle-pop").getBoundingClientRect().right <= innerWidth - 20 && byId("time-at").getBoundingClientRect().left >= byId("repeat").getBoundingClientRect().right && byId("wave").clientWidth > (document.documentElement.classList.contains("is-refresh") ? 60 : 90)));
      if (width === 900) await shot(big, "mini-key-narrow");
    }
    await big.setViewportSize(WIDE);
    await big.click("#toggle-pop");
    const toggled = (on) => on.evaluate(() => window.FAKE_ASKED.filter(([name]) => name === "mini_toggle").length);
    is("the key asks for the window", (await toggled(big)) === 1);
    await big.keyboard.press("Control+Shift+M");
    is("Ctrl, Shift and M do the same", (await toggled(big)) === 2);
    await big.waitForTimeout(700);
    is("nobody is told anything while there is none", (await sent()) === 0);
    await going(big);
    await big.evaluate(() => window.FAKE_EMIT("mini", true));
    is("once it is there, the key says so", await big.evaluate(() => byId("toggle-pop").getAttribute("aria-pressed") === "true" && byId("toggle-pop").title === "Close the mini player"));

    const small = await open(STRIP, "mini.html", true);
    is("before anybody has said anything it is empty, and nothing can be pressed", await small.evaluate(() => !document.querySelector(".mini-said") && [...document.querySelectorAll(".mini button:not(.mini-small), .mini input")].every((one) => one.disabled)));
    await join(big, small);
    is("it shows the song that plays, and who it is by", await says(small, await big.evaluate(() => current().title), await big.evaluate(() => current().artist)));
    is("with its cover, sharp enough for the large form", await until(small, () => {
      const picture = document.querySelector(".mini-sleeve img");
      return picture && picture.naturalWidth > 0 && /\/cover\/[^/]+\/1200$/.test(picture.src);
    }));
    is("in the colours of the cover", await until(small, () => document.querySelectorAll(".mini-lit").length === 1 && document.querySelectorAll(".mini-lit i").length === 5 && getComputedStyle(document.querySelector(".mini-lit i")).animationPlayState === "running"));
    is("and where the song is", await until(small, () => document.getElementById("mini-at").textContent === "1:05" && document.getElementById("mini-all").textContent === "3:37" && Math.abs(new DOMMatrix(getComputedStyle(document.getElementById("mini-done")).transform).a - 65 / 217) < 0.01));
    is("every key has its sign and says what it does", await small.evaluate(() => [...document.querySelectorAll(".mini button")].every((one) => one.querySelector("svg path") && one.title && one.getAttribute("aria-label") === one.title)));
    is("nothing on it is cut or lies over something else", (await wrongWith(small)) === "" || (console.log(await wrongWith(small)), false));
    is("the window is moved by anything on it that is not a key", await small.evaluate(() => document.getElementById("mini").dataset.tauriDragRegion === "deep" && !document.querySelector(".mini [data-tauri-drag-region]")));
    await small.waitForTimeout(600);
    await shot(small, "mini-strip");

    const pin = () => small.evaluate(() => {
      const key = document.getElementById("mini-pin"), asked = window.FAKE_ASKED.filter(([name]) => name === "mini_pin");
      return { on: key.getAttribute("aria-pressed"), sign: key.dataset.sign, says: key.title, lit: getComputedStyle(key).backgroundColor === "rgb(246, 246, 244)", asked: asked.map(([, what]) => what.pinned).join() };
    });
    is("it has a pin, which is off until it is pressed", (({ on, sign, says, lit, asked }) => on === "false" && sign === "pin" && says === "Pin: it stays when you hide ATLAS" && !lit && !asked)(await pin()));
    await small.click("#mini-pin");
    await small.mouse.move(150, 60);
    is("pressed, it is lit and full, and the Rust side is told", (({ on, sign, says, lit, asked }) => on === "true" && sign === "pinned" && says.startsWith("Pinned") && lit && asked === "true")(await pin()));
    await small.waitForTimeout(300);
    await shot(small, "mini-pinned");
    await small.click("#mini-pin");
    is("pressed again it lets go", (({ on, sign, asked }) => on === "false" && sign === "pin" && asked === "true,false")(await pin()));
    await small.evaluate(() => (window.FAKE_NO_PIN = true));
    await small.click("#mini-pin");
    is("a pin that could not be set does not say that it is", await until(small, () => window.FAKE_ASKED.filter(([name]) => name === "mini_pin").length === 3 && document.getElementById("mini-pin").getAttribute("aria-pressed") === "false"));
    await small.evaluate(() => (window.FAKE_NO_PIN = false));

    const pressed = () => big.evaluate(() => window.PRESSED.splice(0).join());
    await small.click("#mini-play");
    is("its play key pauses the music, and becomes Play", await until(small, () => document.getElementById("mini-play").title === "Play") && (await pressed()) === "play");
    is("the colours stand still then", await small.evaluate(() => getComputedStyle(document.querySelector(".mini-lit i")).animationPlayState === "paused"));
    await small.keyboard.press("Space");
    is("Space does the same, once, also after a key was pressed", await until(small, () => document.getElementById("mini-play").title === "Pause") && (await pressed()) === "play");
    await small.click("#mini-next");
    await small.click("#mini-previous");
    await small.click("#mini-love");
    await small.keyboard.press("Control+Shift+M");
    is("Ctrl, Shift and M close it from here", (await toggled(small)) === 1);
    await small.keyboard.press("Meta+ArrowRight");
    await small.waitForTimeout(100);
    is("next, previous and the heart are the player bar's", (await pressed()) === "next,previous,love,next");
    const line = await small.locator("#mini-seek").boundingBox();
    await small.mouse.move(line.x + line.width * 0.2, line.y + 7);
    await small.mouse.down();
    await small.mouse.move(line.x + line.width * 0.5, line.y + 7, { steps: 4 });
    is("while the line is held it shows where the hand is, and the music goes on", await until(small, () => /^1:4\d$/.test(document.getElementById("mini-at").textContent)) && (await pressed()) === "");
    await small.waitForTimeout(700);
    is("also when it is told where the song is meanwhile", await small.evaluate(() => /^1:4\d$/.test(document.getElementById("mini-at").textContent)));
    await small.mouse.up();
    await small.waitForTimeout(200);
    const to = Number(await pressed());
    is("let go of, it jumps there, once, and stays there", to > 100 && to < 118 && await small.evaluate(() => /^1:[45]\d$/.test(document.getElementById("mini-at").textContent)));

    await plays(big, 3, `(n) => (n === 3 ? { title: "A title that is a good deal longer than the window is wide, (Live at the Forum)", artist: "Somebody with a long name & the Others", loved: true, cover: "c-9" } : {})`);
    await small.waitForTimeout(120);
    is("another song comes over the one before", await small.evaluate(() => document.querySelectorAll(".mini-said").length === 2));
    is("and nothing is left of that", await says(small, "A title that is a good deal longer than the window is wide, (Live at the Forum)", "Somebody with a long name & the Others") && await until(small, () => document.querySelectorAll(".mini-sleeve").length === 1 && document.querySelectorAll(".mini-lit").length === 1 && document.querySelector(".mini-sleeve img").src.includes("c-9")));
    is("a loved one has its heart full", await small.evaluate(() => document.getElementById("mini-love").dataset.sign === "loved"));
    is("a long title is cut at the end, and stands whole in its tip", await small.evaluate(() => {
      const title = document.querySelector(".mini-title");
      return title.scrollWidth > title.clientWidth && document.querySelector(".mini-said").title.startsWith(title.textContent);
    }) && (await wrongWith(small)) === "");
    await small.waitForTimeout(500);
    await shot(small, "mini-strip-long");

    // Its other form. The window is the Rust side's, so its size is changed here.
    await small.click("#mini-turn");
    is("before the window changes, what is on it goes", await until(small, () => window.FAKE_ASKED.some(([name]) => name === "mini_turn")) && await small.evaluate(() => document.getElementById("mini").classList.contains("is-turning")));
    await small.setViewportSize(COVER);
    is("and is back once it has", await until(small, () => !document.getElementById("mini").classList.contains("is-turning") && document.getElementById("mini-turn").title === "Smaller"));
    is("the cover is as wide as the window, and nothing is cut or lies over something else", (await wrongWith(small)) === "" || (console.log(await wrongWith(small)), false));
    await small.waitForTimeout(500);
    await shot(small, "mini-cover-long");
    await small.click("#mini-pin");
    is("the pin is there in this form too, at the left of the cover", (await pin()).on === "true" && await small.evaluate(() => document.getElementById("mini-pin").getBoundingClientRect().left < 20) && (await wrongWith(small)) === "");
    await plays(big, 1);
    await small.waitForTimeout(1200);
    await shot(small, "mini-cover");
    await small.click("#mini-turn");
    await until(small, () => window.FAKE_ASKED.filter(([name]) => name === "mini_turn").length === 2);
    is("a window that does not change has everything back on it soon", await until(small, () => !document.getElementById("mini").classList.contains("is-turning"), null, 2000));

    await small.click("#mini-back");
    await small.click("#mini-close");
    is("one key leads back to ATLAS, one closes it", await small.evaluate(() => window.FAKE_ASKED.map(([name]) => name).slice(-2).join() === "mini_back,mini_toggle"));
    await big.evaluate(() => window.FAKE_EMIT("mini", false));
    const before = await sent();
    await big.evaluate(() => { window.AT = 12; drawBar(); });
    await big.waitForTimeout(700);
    is("closed, it is told nothing any more", (await sent()) === before && await big.evaluate(() => byId("toggle-pop").getAttribute("aria-pressed") === "false"));
    await big.close();
    await small.close();
  }

  if (part("mini-states")) {
    const kept = await open(STRIP, "mini.html", true, { before: () => (window.FAKE_PINNED = true) });
    await kept.evaluate(() => window.FAKE_EMIT("mini-state", { signs: { pinned: "<path d='M1 1h1'/>" }, can: {} }));
    is("one that was pinned the last time says so", await until(kept, () => document.getElementById("mini-pin").getAttribute("aria-pressed") === "true" && document.getElementById("mini-pin").dataset.sign === "pinned"));
    await kept.close();
    const big = await open(WIDE, "", true), small = await open(STRIP, "mini.html", true);
    await going(big);
    await big.evaluate(() => { window.FAKE_SMALLS = ["al-1"]; whoMoves(); });
    await small.evaluate(() => (window.FAKE_SMALLS = ["al-1"]));
    await join(big, small);
    is("a small window that is there first is told all the same", await says(small, await big.evaluate(() => current().title), await big.evaluate(() => current().artist)));
    await big.waitForFunction(() => smalls.albums);
    await plays(big, 2, `(n) => ({ album_id: "al-1", cover: "c-" + n })`);
    is("a cover that moves does so here too", await until(small, () => document.querySelector(".mini-sleeve video")?.currentTime > 0.1));
    await small.click("#mini-play");
    is("and rests with the music", await until(small, () => document.querySelector(".mini-sleeve video").paused));
    await small.click("#mini-play");

    // A song with no cover, and one whose cover can't be had.
    await plays(big, 3, `() => ({ cover: null })`);
    is("a song without a cover has an empty sleeve, and no colours", await until(small, () => document.querySelectorAll(".mini-sleeve").length === 1 && !document.querySelector(".mini-sleeve img") && document.querySelector(".mini-sleeve svg path") && document.querySelectorAll(".mini-lit").length === 1 && !document.querySelector(".mini-lit i")));
    await shot(small, "mini-no-cover");

    // A music video goes instead of the song.
    await plays(big, 1);
    await big.evaluate(() => { window.FAKE_VIDEOS = [1]; whoHasVideos(); });
    await until(big, () => !byId("watch-key").hidden);
    await big.click("#watch-key");
    await until(big, () => watchFilm.currentTime > 0.3 && !watchFilm.paused);
    is("while a music video is on, it goes by that", await until(small, () => document.getElementById("mini-all").textContent === "0:12" && document.getElementById("mini-play").title === "Pause"));
    await big.evaluate(() => (window.PRESSED = []));
    await small.click("#mini-play");
    is("and its keys are the video's", await until(big, () => watchFilm.paused) && await big.evaluate(() => window.PRESSED.length === 0) && await until(small, () => document.getElementById("mini-play").title === "Play"));
    await big.evaluate(() => closeWatch());
    is("after it, it goes by the song again", await until(small, () => document.getElementById("mini-all").textContent === "3:37"));

    // Nothing plays.
    await big.evaluate(() => {
      window.GOING = false;
      window.AT = 0;
      window.FAKE_QUEUE(0, null);
      return tauri.core.invoke("queue").then(took);
    });
    is("with nothing in the queue it says so, and only the keys of the window can be pressed", await says(small, "Nothing is playing", "") && await until(small, () => [...document.querySelectorAll(".mini button")].every((one) => one.disabled !== one.classList.contains("mini-small")) && document.getElementById("mini-seek").disabled));
    await small.waitForTimeout(500);
    is("and nothing lies over something else then", (await wrongWith(small)) === "");
    await shot(small, "mini-nothing");
    await small.setViewportSize(COVER);
    await small.waitForTimeout(400);
    await shot(small, "mini-nothing-cover");
    await small.close();

    // The large window's page is loaded again for an update while the small window is open.
    await big.evaluate(() => sessionStorage.setItem("fake-mini", "1"));
    await big.reload();
    is("new pages find the small window open, and tell it how things stand", await until(big, () => byId("toggle-pop").getAttribute("aria-pressed") === "true" && window.FAKE_SENT.some(([to, name, { song }]) => to === "mini" && name === "mini-state" && song.title)));
    await big.close();

    // Somebody who has asked their system for less motion.
    const calm = await open(STRIP, "mini.html", true);
    await calm.emulateMedia({ reducedMotion: "reduce" });
    const state = (n) => ({ media: "http://atlas.test", song: { id: `s-${n}`, title: `Song ${n}`, artist: "Somebody", album: "", loved: false }, cover: `http://atlas.test/cover/c-${n}/1200`, moves: "al-1", light: { ground: "rgb(40, 20, 60)", shines: ["rgb(120, 60, 160)"] }, going: true, at: 3700, length: 7300, jumps: true, can: { previous: true, play: true, next: true, love: true } });
    for (const n of [1, 2]) await calm.evaluate((state) => window.FAKE_EMIT("mini-state", state), state(n));
    await calm.waitForTimeout(300);
    is("with less motion asked for, nothing drifts or fades and no cover moves", await calm.evaluate(() => document.querySelectorAll(".mini-said").length === 1 && document.querySelectorAll(".mini-lit").length === 1 && !document.querySelector("video") && getComputedStyle(document.querySelector(".mini-lit i")).animationName === "none"));
    is("an hour has its place", await calm.evaluate(() => document.getElementById("mini-at").textContent === "1:01:40" && document.getElementById("mini-all").textContent === "2:01:40") && (await wrongWith(calm)) === "");
    await calm.close();

    const pc = await open(STRIP, "mini.html", false, { before: () => Object.defineProperty(navigator, "userAgent", { value: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Edg/143.0.0.0" }) });
    is("on Windows it fills the corners, and its edge is as round as Windows cuts them", await pc.evaluate(() => [null, "::after"].map((of) => getComputedStyle(document.getElementById("mini"), of).borderRadius).join() === "0px,8px"));
    await pc.close();
  }
};
