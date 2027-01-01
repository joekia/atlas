// One page at a time in the new look: the page that is seen stays until the next one answers, for a second at the most, and the light
// behind it turns into the next one's (`stays` in app/ui/library.js, `lightGoesOn` in artist.js). Today's look clears the page at
// the press. Called at the end of steps.js, and cut into parts as it is.
"use strict";
module.exports = async ({ part, open, is, shot }) => {
  const WIDE = { width: 1280, height: 800 };
  let page;
  const see = (what, given) => page.evaluate(what, given);
  const until = (what, of, timeout = 6000) => page.waitForFunction(what, of, { timeout }).then(() => true, () => false);
  const wait = (long) => page.waitForTimeout(long);
  const start = async (look = "on") => {
    page = await open(WIDE, "");
    await see((look) => localStorage.setItem("design-refresh", look), look);
    await page.reload();
    await until(() => typeof byId === "function" && document.readyState === "complete" && !byId("top").hidden && Boolean(here) && shown);
    // `LATE` is how many ms an answer takes, by its name, and `HELD` the ones that come only when they are let go. `FAILS` is why there is none.
    await see(() => {
      const own = window.__TAURI__.core.invoke;
      Object.assign(window, { LATE: {}, FAILS: {}, HELD: {}, ASKS: [] });
      window.__TAURI__.core.invoke = async (name, ...given) => {
        window.ASKS.push(name);
        if (window.HELD[name]) await new Promise((done) => (window.HELD[name] = done));
        if (window.LATE[name]) await new Promise((done) => setTimeout(done, window.LATE[name]));
        if (window.FAILS[name]) throw window.FAILS[name];
        return own(name, ...given);
      };
    });
  };
  const to = async (place) => {
    await see((place) => void go(place), place);
    await until((place) => shown && here.kind === place.kind && (!place.id || here.id === place.id), place);
  };
  // What is seen just now.
  const seen = () => see(() => ({
    here: here.kind, shown, first: view.firstElementChild === window.FIRST, count: view.children.length, where: byId("where").textContent, line: !byId("where-line").hidden,
    words: byId("library-said").textContent, tab: document.querySelector(".top nav .is-on")?.id, map: byId("page").classList.contains("on-map"), shows: !byId("shows").hidden,
  }));
  const mark = () => see(() => void (window.FIRST = view.firstElementChild));
  // Lets go what is held, and presses what comes before it.
  const held = async (name, press, given) => {
    await see((name) => void (window.HELD[name] = true), name);
    await see(press, given);
    await until((name) => typeof window.HELD[name] === "function", name);
  };
  const letGo = (name) => see((name) => { const go = window.HELD[name]; delete window.HELD[name]; go(); }, name);

  if (part("stay")) {
    await start();
    await to({ kind: "albums", order: "newest" });
    await mark();
    const before = await seen();
    await held("album", () => view.querySelector(".card[data-album]").click());
    const while_ = await seen();
    is("in the new look a page stays while the next one is asked for", while_.here === "album" && !while_.shown && while_.first && while_.where === before.where && while_.line === before.line && while_.shows === before.shows);
    is("and nothing is said that would push it down", while_.words === "");
    await see(() => view.querySelector(".card[data-album]").click());
    is("pressed twice it is asked for once", await see(() => window.ASKS.filter((name) => name === "album").length === 1 && trail.filter(({ place }) => place.kind === "albums").length === 1));
    await letGo("album");
    is("then the next one takes its place, whole", await until(() => shown && here.kind === "album" && view.querySelector(".release-cover") && !view.querySelector(".grid")) && (await seen()).where === "Album");

    // Back while it is asked for.
    await to({ kind: "songs" });
    await see(() => { byId("library").scrollTop = 200; });
    await mark();
    await held("favorites", () => byId("go-favorites").click());
    is("the tab that was pressed has its light at once", (await seen()).tab === "go-favorites");
    await see(() => { byId("library").scrollTop = 260; turnPage(back); });
    const again = await seen();
    is("Back then leaves the page where it is, and nothing slides", again.shown && again.here === "songs" && again.first && again.tab === "go-library" && await see(() => byId("library").scrollTop === 260 && !document.documentElement.classList.contains("is-turning")));
    await letGo("favorites");
    await wait(300);
    is("the answer that comes late is let go", (await seen()).here === "songs" && (await seen()).first);

    // Longer than a second, and one that fails.
    await held("artist", () => {
      const from = performance.now();
      window.STOOD = 0;
      void go({ kind: "artist", id: "artist-1" });
      const look = () => (view.children.length ? requestAnimationFrame(look) : (window.STOOD = performance.now() - from));
      look();
    });
    is("after a second the next one says itself what it waits for", await until(() => window.STOOD && byId("library-said").textContent === "Asking Navidrome." && byId("where").textContent === ""));
    const stood = await see(() => window.STOOD);
    is("and not before", stood > 950 && stood < 1700, `${Math.round(stood)} ms`);
    await letGo("artist");
    is("and comes all the same", await until(() => shown && here.kind === "artist" && view.querySelector(".artist-page")));
    await to({ kind: "songs" });
    await see(() => void (window.FAILS.playlist = "Navidrome says no."));
    await see(() => go({ kind: "playlist", id: "list-1" }));
    const failed = await seen();
    is("what went wrong is said on a page of its own", failed.words === "Navidrome says no." && !failed.shown && failed.count === 0 && failed.where === "");

    // Another order of the same list.
    await to({ kind: "albums", order: "newest" });
    await mark();
    await held("albums", () => [...view.querySelectorAll(".line .ma-btn")].find((key) => !key.classList.contains("is-on")).click());
    is("another order says nothing either", (await seen()).first && (await seen()).words === "");
    await wait(1100);
    is("and when it takes longer, the list stands there with the words", (await seen()).first && (await seen()).words === "Asking Navidrome.");
    await letGo("albums");
    await until(() => shown);
    await mark();
    await held("albums", () => [...view.querySelectorAll(".line .ma-btn")].find((key) => !key.classList.contains("is-on")).click());
    await see(() => [...view.querySelectorAll(".line .ma-btn")].findLast((key) => !key.classList.contains("is-on")).click());
    await wait(1200);
    is("two orders one after the other leave it there as well", (await seen()).first && (await seen()).words === "Asking Navidrome.");
    await letGo("albums");
    await until(() => shown);

    // The Library has no line over it, and a page with one keeps it until then.
    await held("library", () => byId("go-library").click());
    is("the line over a page goes with its page", (await seen()).line);
    await letGo("library");
    is("the Library comes without", await until(() => shown && here.kind === "library" && byId("where-line").hidden));
    is("what comes in is in sight from its first moment", await see(() => {
      view.querySelector(".shelf").classList.remove("has-come");
      const one = view.querySelector(".shelf"), [own] = (one.style.animation = "none", one.offsetWidth, one.style.animation = "", one.getAnimations());
      own.pause();
      own.currentTime = 0;
      return Number(getComputedStyle(one).opacity) >= 0.45;
    }));

    // From the Settings, and the map.
    await page.click("#go-settings");
    await until(() => !byId("settings").hidden);
    await held("album", () => goTo({ kind: "album", id: "album-3" }));
    const fromSettings = await seen();
    is("from the Settings there is no page to stay", fromSettings.count === 0 && fromSettings.words === "Asking Navidrome.");
    await letGo("album");
    await until(() => shown);
    await to({ kind: "orbits" });
    await until(() => document.querySelector("atlas-orbits"));
    await mark();
    await held("history", () => byId("go-history").click());
    const overMap = await seen();
    is("the map stays as it is until the next page is there", overMap.map && overMap.first && !overMap.shown);
    await letGo("history");
    is("and then the window is the page's", await until(() => shown && here.kind === "history" && !byId("page").classList.contains("on-map") && !document.querySelector("#view atlas-orbits")));

    // At the start the first page can answer before the last scripts are read.
    await page.route(/\/(artist|story|swipe)\.js/, async (route) => { await new Promise((done) => setTimeout(done, 1200)); return route.fallback(); });
    await see(() => sessionStorage.clear());
    await page.reload({ waitUntil: "commit" });
    is("the first page comes while scripts are still being read", await until(() => document.readyState === "loading" && typeof shown !== "undefined" && shown && view.children.length > 0));
  }

  // What is pressed on the page that is seen still, or over it, while the next one is asked for.
  if (part("stay-press")) {
    await start();
    await to({ kind: "playlists" });
    const typed = (words) => see((words) => { byId("search").value = words; search(); }, words);
    await typed("a");
    await until(() => shown && here.kind === "search");
    await held("search", () => { byId("search").value = "ab"; search(); });
    await see(() => void go({ kind: "artist", id: "artist-1" }));
    await until(() => shown && here.kind === "artist");
    await letGo("search");
    await see(() => back());
    is("Back leads to what was found, when a name in it was pressed while more was typed", await see(() => here.kind === "search" && here.words === "a"));
    await see(() => back());
    is("and then to the page before the search", await see(() => here.kind === "playlists"));

    // Something else is typed then, in two goes, before the first of them has answered.
    await typed("a");
    await until(() => shown && here.kind === "search");
    await held("artist", () => void go({ kind: "artist", id: "artist-1" }));
    await held("search", () => { byId("search").value = "x"; search(); });
    await typed("xy");
    await letGo("search");
    await until(() => shown && here.words === "xy");
    await letGo("artist");
    await see(() => back());
    is("nor does Back skip it when something else was typed in two goes", await see(() => here.kind === "search" && here.words === "a"));
    await see(() => back());
    is("and it is there once", await see(() => here.kind === "playlists"));

    // Its own tab.
    await to({ kind: "favorites" });
    await mark();
    await held("artist", () => void go({ kind: "artist", id: "artist-2" }));
    await see(() => byId("go-favorites").click());
    is("its own tab leaves it there", await until(() => shown && here.kind === "favorites") && (await seen()).first && await see(() => trail.filter(({ place }) => place.kind === "favorites").length === 0));
    await letGo("artist");

    // An artist's other order.
    await to({ kind: "artist", id: "artist-3" });
    await held("album", () => void go({ kind: "album", id: "album-2" }));
    await see(() => [...view.querySelectorAll(".artist-kind .ma-btn")].find((key) => !key.classList.contains("is-on")).click());
    await until(() => shown && here.kind === "artist" && here.order);
    await letGo("album");
    is("another order of an artist takes the place of the one that is seen", await see(() => here.id === "artist-3" && trail.filter(({ place }) => place.kind === "artist").length === 0));

    // Something over it.
    await to({ kind: "songs" });
    await see(() => { byId("library").scrollTop = 400; });
    await held("album", () => void go({ kind: "album", id: "album-1" }));
    await page.click("#open-now");
    await letGo("album");
    await until(() => shown && here.kind === "album");
    await page.click("#open-now");
    is("the next page begins at its top when Now playing was opened over the one before", await until(() => !nowIsOpen()) && await see(() => byId("library").scrollTop === 0));
    await held("artist", () => void go({ kind: "artist", id: "artist-1" }));
    await page.locator("#title").click({ button: "right", force: true });
    await until(() => !editMenu.hidden);
    await letGo("artist");
    await until(() => shown && here.kind === "artist");
    is("the menu of the song on the player bar stays when the page comes", await see(() => !editMenu.hidden));
    await page.keyboard.press("Escape");

    // It is deleted while somebody is on the way elsewhere.
    await to({ kind: "playlist", id: "pl-1" }).catch(() => {});
    await held("history", () => { window.GONE = here; byId("go-history").click(); });
    await see(() => leave(null, window.GONE));
    await letGo("history");
    is("what is deleted meanwhile does not take the next page away", await until(() => shown && here.kind === "history") && await see(() => !trail.some(({ place }) => samePlace(place, window.GONE))));
  }

  if (part("stay-light")) {
    await start();
    await to({ kind: "album", id: "album-1" });
    await until(() => view.querySelector(":scope > .sleeve-light.is-lit > .lights.is-lit"));
    await wait(1200);
    // How much light there is, in each picture of the window: the light as a whole times the strongest layer in it. And how many pictures
    // had nothing on the page.
    await see(() => {
      window.LIGHT = { least: 1, empty: 0, pictures: 0, far: 0 };
      window.LIT = view.querySelector(":scope > .sleeve-light");
      const at = (one) => { const { x, y } = one.getBoundingClientRect(); return [x, y]; };
      let was = null;
      const look = () => {
        const light = view.querySelector(":scope > .sleeve-light"), all = light ? [...light.querySelectorAll(":scope > .lights")] : [];
        const strong = all.length ? Math.max(...all.map((one) => Number(getComputedStyle(one).opacity))) : 0;
        window.LIGHT.least = Math.min(window.LIGHT.least, light ? Number(getComputedStyle(light).opacity) * strong : 0);
        window.LIGHT.empty += view.children.length === 0;
        window.LIGHT.pictures += 1;
        const first = all[0]?.firstElementChild;
        if (first && was && light !== was.light) window.LIGHT.far = Math.hypot(...at(first).map((one, nth) => one - was.at[nth]));
        if (first) was = { light, at: at(first) };
        window.LIGHT.on = requestAnimationFrame(look);
      };
      look();
      window.LATE = { album: 300, artist: 300 };
      // So far into its way the light stands well beside where it began.
      for (const one of window.LIT.querySelectorAll("canvas")) for (const way of one.getAnimations()) way.currentTime = 15000;
    });
    is("the cover that moves is still the one of the page that is seen", await see(() => { void go({ kind: "artist", id: "artist-2" }); return movingPlace().of === "album-1" && here.kind === "artist"; }));
    await until(() => shown && here.kind === "artist" && view.querySelector(":scope > .sleeve-light.is-lit"));
    await wait(1400);
    const first = await see(() => ({ ...window.LIGHT, lights: view.querySelectorAll(":scope > .sleeve-light > .lights").length, before: view.querySelectorAll(".is-before").length, other: view.querySelector(":scope > .sleeve-light") !== window.LIT }));
    is("from an album to an artist no picture is without a page", first.pictures > 20 && first.empty === 0 && first.other);
    is("nor darker than the light was", first.least > 0.99, JSON.stringify(first));
    is("the old light goes on from where it had drifted to", first.far < 12, `${first.far} px`);
    is("and is gone once the new one is there", first.lights === 1 && first.before === 0);
    await see(() => cancelAnimationFrame(window.LIGHT.on));
    await see(() => back());
    is("Back has the album with its own light", await until(() => shown && here.kind === "album" && view.querySelector(":scope > .sleeve-light") === window.LIT && window.LIT.querySelectorAll(".lights.is-lit").length === 1));
    // Halfway from one light to the next, to be looked at.
    await shot(page, "stay-before");
    await see(() => { window.LATE = { artist: 300 }; void go({ kind: "artist", id: "artist-4" }); });
    await wait(150);
    await shot(page, "stay-while");
    await until(() => shown && here.kind === "artist" && view.querySelector(".is-before ~ .lights.is-lit"));
    await see(() => { for (const one of document.getAnimations()) if (one.transitionProperty === "opacity") { one.pause(); one.currentTime = 110; } });
    await shot(page, "stay-half");
    await see(() => document.getAnimations().forEach((one) => one.transitionProperty && one.finish()));
    await wait(1200);
    await shot(page, "stay-after");
    await see(() => back());
    await until(() => here.id === "album-1");
    // With nothing to read its colours from.
    await see(() => { window.LATE = {}; coloursKept.clear(); window.coverColours = async () => ({ read: 0, found: [], cast: null, light: 0.5 }); });
    await to({ kind: "album", id: "album-5" });
    is("a page whose covers can't be read does not get the light of another", await until(() => here.id === "album-5" && !view.querySelector(".lights") && !view.querySelector(".sleeve-light.is-lit")));
    await see(() => back());
    await until(() => here.id === "album-1");
    await see(() => { window.coverColours = () => new Promise((done) => setTimeout(() => done({ read: 0, found: [], cast: null, light: 0.5 }), 500)); });
    await to({ kind: "album", id: "album-6" });
    is("nor does it keep what it began with, once that is known", await see(() => view.querySelectorAll(".lights.is-before").length === 1) && await until(() => !view.querySelector(".lights") && !view.querySelector(".sleeve-light.is-lit")));
  }

  if (part("stay-off")) {
    await start("off");
    await to({ kind: "artist", id: "artist-1" });
    await until(() => view.querySelector(".sleeve-light.is-lit .lights"));
    await held("album", () => view.querySelector(".card[data-album]").click());
    const now = await seen();
    is("today's look clears the page at the press, and says what it waits for", now.count === 0 && now.words === "Asking Navidrome." && now.where === "");
    await letGo("album");
    is("and the light of one page is not carried on to the next", await until(() => shown && here.kind === "album") && await see(() => !view.querySelector(".is-before")));
  }
};
