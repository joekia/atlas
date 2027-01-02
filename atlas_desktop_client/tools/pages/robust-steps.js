// What ATLAS makes of fast presses, late answers, an update in the middle of something, and weeks without being closed. Called at
// the end of steps.js, and cut into parts as it is.
"use strict";
module.exports = async ({ part, open, is, shot }) => {
  let page;
  const see = (what, given) => page.evaluate(what, given);
  const until = (what, of, timeout = 6000) => page.waitForFunction(what, of, { timeout }).then(() => true, () => false);
  const wait = (long) => page.waitForTimeout(long);
  const stands = () => until(() => typeof byId === "function" && document.readyState === "complete" && !byId("top").hidden && Boolean(here) && shown);
  // `LATE` is how many ms a question takes to get there, by its name, and `SLOW` how many its answer takes to come back. `FAILS` is
  // why there is none.
  const start = async (size = { width: 1280, height: 800 }, more = {}) => {
    page = await open(size, "", false, more);
    await stands();
    await see(() => {
      const own = window.__TAURI__.core.invoke, late = (how, name) => how[name] && new Promise((done) => setTimeout(done, how[name]));
      Object.assign(window, { LATE: {}, SLOW: {}, FAILS: {} });
      window.__TAURI__.core.invoke = async (name, ...given) => {
        await late(window.LATE, name);
        if (window.FAILS[name]) throw window.FAILS[name];
        const answer = await own(name, ...given);
        await late(window.SLOW, name);
        return answer;
      };
    });
  };
  const to = async (place) => {
    await see((place) => void go(place), place);
    return until((place) => shown && here.kind === place.kind && (!place.id || here.id === place.id), place);
  };
  const asked = (name) => see((name) => window.FAKE_ASKED.filter(([one]) => one === name).map(([, given]) => given), name);
  const songs = () => see(() => [...view.querySelectorAll(".track")].map((row) => row.dataset.song).join());

  if (part("robust")) {
    await start();

    // ---- What was just done shows, also when the page was being asked for already
    await see(() => {
      const one = (after, title) => ({ after, title, artist: "Aphex Twin", album: "Drukqs", seconds: 126, wanted: null, line: "", more: "", stands: "", far: null, retry: null, again: { kind: "song", title, artist: "Aphex Twin", album: "Drukqs", source: "playlists" } });
      window.FAKE_ABSENT = { id: "spotify-X", source: "Spotify", songs: [one(1, "First gone"), one(2, "Second gone"), one(3, "Third gone")] };
      window.SLOW.playlist = 500;
    });
    await to({ kind: "playlist", id: "pl-0" });
    const gets = page.locator("#view .absent .ma-btn", { hasText: "Get it" });
    await gets.nth(0).click();
    await wait(250);
    await gets.nth(1).click();
    is("two missing songs that are got one right after the other both say that they are on the wishlist", await until(() => [...view.querySelectorAll(".absent")].map((row) => Boolean(row.querySelector("[aria-pressed=true]"))).join() === "true,true,false", null, 3000));
    await see(() => Object.assign(window, { FAKE_ABSENT: null, FAKE_AUDIOMUSE: 2, SLOW: {} }));
    await to({ kind: "playlists" });
    await see(() => setAudiomuse(true));
    await until(() => byId("where").textContent.startsWith("Playlists"));
    await wait(300);
    const all = await see(() => byId("where").textContent);
    await see(() => (window.SLOW.playlists = 500));
    await see(() => setAudiomuse(false));
    await wait(150);
    await see(() => setAudiomuse(true));
    await wait(1600);
    is("a switch that is turned off and on again leaves the page as it says", (await see(() => byId("where").textContent)) === all);
    await see(() => (window.SLOW = {}));

    // ---- Two fast presses in a playlist
    await to({ kind: "playlist", id: "pl-1" });
    await see(() => (window.LATE.playlist_take = 250));
    const whole = (await songs()).split(",");
    await page.locator('#view .track [title="Take out of the playlist"]').nth(2).dblclick({ delay: 20 });
    await until((many) => view.querySelectorAll(".track").length === many - 1, whole.length);
    await wait(500);
    is("an x that is pressed twice takes its song out once, and no red line comes", (await asked("playlist_take")).length === 1 && (await songs()) === whole.filter((unused, at) => at !== 2).join() && await see(() => !document.querySelector(".is-wrong:not(:empty, [hidden])")?.checkVisibility()));
    await to({ kind: "playlist", id: "pl-2" });
    await see(() => Object.assign(window.LATE, { playlist_places: 250 }));
    const order = (await songs()).split(",");
    await page.locator("#view .grip").nth(0).focus();
    await page.keyboard.press("ArrowDown");
    await wait(60);
    await page.keyboard.press("ArrowDown");
    await wait(1200);
    is("the arrow pressed twice moves a song by two", (await songs()) === [order[1], order[2], order[0], ...order.slice(3)].join());
    is("and the keyboard is still on it", await see((song) => document.activeElement.matches(".grip") && document.activeElement.closest(".track").dataset.song === song, order[0]));
    await see(() => (window.LATE = { month_make: 250 }));
    await to({ kind: "playlists" });
    await page.locator("#view .month .ma-btn", { hasText: "Make it" }).dblclick({ delay: 20 });
    await wait(900);
    is("Make it, pressed twice, makes the month's playlist once", (await asked("month_make")).length === 1 && await see(() => Boolean(view.querySelector('.month [data-sign="play"]'))));
    await see(() => Object.assign(window, { LATE: {}, SLOW: { playlists: 400 } }));
    await until(() => view.querySelectorAll(".month-more .month-song").length > 6);
    const [added, where] = await see(() => {
      const strip = view.querySelector(".month-more .month-strip"), some = [...strip.children].slice(3, 5);
      strip.scrollLeft = 150;
      some[0].querySelector(".mini").click();
      setTimeout(() => some[1].querySelector(".mini").click(), 250);
      // (the new look has it stop at a cover)
      return [some.map((one) => one.dataset.song), strip.scrollLeft];
    });
    is("two songs that are added to the month one right after the other are both in it, and the row stays where it was", await until((added) => added.every((song) => view.querySelector(`.month-in > .month-strip [data-song="${song}"]`)), added, 3000) && await until((where) => view.querySelector(".month-more .month-strip").scrollLeft === where, where, 1000));
    await see(() => (window.SLOW = {}));

    // ---- The end of a press that the page does not hear of
    is("a mouse that moves with no button down ends the press", await see(() => {
      byId("top").dispatchEvent(new PointerEvent("pointerdown", { bubbles: true, buttons: 1 }));
      const held = pressed;
      byId("top").dispatchEvent(new PointerEvent("pointermove", { bubbles: true, buttons: 1 }));
      const pulled = pressed;
      byId("top").dispatchEvent(new PointerEvent("pointermove", { bubbles: true, buttons: 0 }));
      return held && pulled && !pressed;
    }));

    // ---- The queue beside the months
    await see(() => {
      window.FAKE_QUEUE(4, 0);
      noted.length = 0;
      return tauri.core.invoke("queue").then(took);
    });
    await see(() => markFiles());
    await wait(500);
    is("the queue says what is on this computer, also beside the months", await see(() => {
      const rows = [...document.querySelectorAll("#queue-box [data-song]")];
      return rows.length > 1 && Boolean(view.querySelector(".month-song[data-song]")) && rows.every((row) => row.matches(".on-disk, .needs-download") && row.querySelector(".queue-song").title);
    }));
    is("and a song of the month keeps the words on its key", await see(() => view.querySelector(".month-play").title.startsWith("Play ")));

    // ---- A search that still waits
    for (const [what, opens, isOpen] of [["Now playing", () => openNow(), () => nowIsOpen()], ["the Settings", () => openSettings(), () => !byId("settings").hidden]]) {
      await to({ kind: "albums", order: "newest" });
      await page.click("#search");
      await page.keyboard.type("tall", { delay: 30 });
      await see(opens);
      await wait(900);
      is(`${what} stays open when something was typed right before`, await see(isOpen));
      await see(() => closeSettings());
    }

    // ---- Songs that can't be played
    await to({ kind: "favorites" });
    await see(() => (window.FAILS.queue_play = "Navidrome can't be reached right now."));
    const shuffle = page.locator('#view [data-sign="shuffle"]').first(), shuffled = (await asked("player_shuffle")).length;
    await shuffle.click();
    await wait(400);
    is("Shuffle stays as it was when the songs can't be played", (await asked("player_shuffle")).length === shuffled);
    await see(() => (window.FAILS = {}));
    await shuffle.click();
    await wait(400);
    is("and goes on when they can", (await asked("player_shuffle")).length === shuffled + 1);

    // ---- An update that can't be put in
    const WHY = "ATLAS can't close right now.";
    await see((why) => {
      window.FAILS.update_restart = why;
      const how = { version: "0.5.0", why: null, on_show: null, newest: null, canary: false, running: 75, state: "app", ready: { number: 76, version: "0.6.0" } };
      window.FAKE_KEEP("update", how);
      window.FAKE_EMIT("update", how);
      openUpdate();
    }, WHY);
    await page.keyboard.press("Enter");
    is("an update that is refused says why, and can be tried again", await until((why) => document.querySelector(".ask-update .is-wrong")?.textContent === why && !document.querySelector(".ask-update button").disabled, WHY, 1500));
    await shot(page, "robust-update");
    await page.keyboard.press("Escape");
    await see(() => openSettings());
    await see(() => byId("update-restart").click());
    is("so does Restart in the Settings", await until((why) => byId("update-said").textContent === why, WHY, 1500));
    await see(() => closeSettings());
    await page.close();

    // ---- The window is Windows' from a press on its top row on
    await start({ width: 1280, height: 800 }, { before: () => (window.FAKE_PC = { large: false, whole: false, front: true }) });
    await page.mouse.move(640, 4);
    await page.mouse.down();
    is("a press that moves the window is over for the page", (await asked("window_drag")).length === 1 && !(await see(() => pressed)));
    await page.mouse.up();
    await page.close();

    // ---- A word without an end
    await start({ width: 900, height: 600 });
    await see(() => {
      const own = window.__TAURI__.core.invoke;
      window.__TAURI__.core.invoke = async (name, ...given) => {
        const got = await own(name, ...given);
        if (name === "explore" && got?.page) got.page.mix[0].artist = "Averyveryverylongwordwithoutanyspaceinitatall".repeat(4);
        return got;
      };
    });
    await to({ kind: "explore" });
    is("a word that is wider than the page breaks under the Daily mix", await until(() => [...view.querySelectorAll(".about .small")].some((line) => line.textContent.includes("Averyvery")), null, 3000) && await see(() => [...view.querySelectorAll(".about .small")].every((line) => line.getBoundingClientRect().right <= view.getBoundingClientRect().right + 1)));
    await shot(page, "robust-word");
    await page.close();
  }

  if (part("robust-long")) {
    await start();

    // ---- An update of the pages in the middle of something
    const comes = () => see(() => {
      window.FAKE_KEEP("update", { state: "pages", why: null });
      window.FAKE_EMIT("update", { ...updates, state: "pages" });
    });
    const anew = async (act, long) => {
      let came = false;
      const hears = () => (came = true);
      page.once("load", hears);
      await act();
      for (let waited = 0; !came && waited < long; waited += 100) await wait(100);
      page.off("load", hears);
      if (came) await stands();
      return came;
    };
    await to({ kind: "playlist", id: "pl-1" });
    await see(() => severalPick(new Set([...view.querySelectorAll(".track")].slice(1, 4))));
    is("songs that are picked hold an update of the pages back", !(await anew(comes, 4000)) && await see(() => several.rows.size === 3));
    is("until they are let go", await anew(() => see(() => severalLetGo()), 6000));
    await to({ kind: "smart" });
    await page.locator("#view button", { hasText: "Never played" }).first().click();
    await page.locator("#view input").first().fill("Dusty ones");
    await see(() => document.activeElement.blur());
    await wait(500);
    const rules = await see(() => here.draft.rules.length);
    is("a smart playlist that is being made is there after an update", await anew(comes, 9000) && rules === 1 && await until(() => here.kind === "smart" && here.draft?.rules.length === 1 && view.querySelectorAll(".smart-pick").length > 0 && view.querySelector("input").value === "Dusty ones"));
    await shot(page, "robust-smart");

    // ---- What is left behind
    await see(() => {
      const add = document.addEventListener;
      Object.assign(window, { HEARS: 0, FAKE_LOOK: { video: { f: "film.mp4", w: 192, h: 108, s: 1 } } });
      document.addEventListener = function (kind, ...more) {
        if (kind === "visibilitychange") window.HEARS += 1;
        return add.call(this, kind, ...more);
      };
    });
    let films = 0;
    for (let n = 0; n < 3; n += 1) {
      await to({ kind: "artist", id: `ar-${n}` });
      if (await until(() => view.querySelector(".artist-stage video"), null, 3000)) films += 1;
    }
    is("an artist's video leaves no listener behind", films === 3 && (await see(() => window.HEARS)) === 0);
    await see(() => (window.FAKE_LOOK = null));

    // ---- Weeks without being closed
    const KEPT = 20;

    const cdp = process.env.ATLAS_BROWSER === "chromium" ? await page.context().newCDPSession(page) : null;
    await cdp?.send("Performance.enable");
    const weighs = async () => {
      if (!cdp) return 0;
      // (a light that goes out on the page before takes a moment)
      await wait(1200);
      await cdp.send("HeapProfiler.collectGarbage");
      return (await cdp.send("Performance.getMetrics")).metrics.find((one) => one.name === "Nodes").value;
    };
    await to({ kind: "artist", id: "ar-9" });
    const spot = await see(() => ((scroller().scrollTop = 300), scroller().scrollTop)), mark = await see(() => trail.length);
    const walk = async (from, many) => {
      for (let n = from; n < from + many; n += 1) await to(n % 2 ? { kind: "album", id: `al-${n}` } : { kind: "artist", id: `ar-${n}` });
    };
    await walk(40, KEPT + 10);
    const before = await weighs();
    await walk(40 + KEPT + 10, KEPT + 10);
    const after = await weighs();
    is(`pages from long ago are let go (${before} things, then ${after})`, after <= before * 1.15 && (await see(() => trail.filter((was) => was.nodes).length)) <= KEPT + 5);
    const ways = await see(() => trail.length + ahead.length);
    const turn = async (by, where) => {
      for (let n = 0; n < 2 * KEPT + 20; n += 1) {
        await see((by) => (by < 0 ? back() : forward()), by);
        if (!(await until(() => shown))) return false;
        if (await see(({ id, mark }) => here.id === id && (mark === undefined || trail.length === mark), where)) return true;
      }
      return false;
    };
    is("Back still leads to them, and to the place in them", spot > 100 && await turn(-1, { id: "ar-9", mark }) && await until((spot) => Math.abs(scroller().scrollTop - spot) < 3, spot, 2000));
    is("and Forward all the way back again", await turn(1, { id: `al-${40 + 2 * KEPT + 19}` }) && (await see(() => ahead.length)) === 0 && (await see(() => trail.length + ahead.length)) === ways);
    await page.close();
  }
};
