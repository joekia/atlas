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
    await held("artist", () => void go({ kind: "artist", id: "artist-1" }));
    await wait(500);
    is("after half a second it still stands there", (await seen()).first);
    is("after a second the next one says itself what it waits for", await until(() => view.children.length === 0 && byId("library-said").textContent === "Asking Navidrome." && byId("where").textContent === "", null, 1500));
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
    await to({ kind: "albums", order: "newest" });
    await held("album", () => view.querySelector(".card[data-album]").click());
    const now = await seen();
    is("today's look clears the page at the press, and says what it waits for", now.count === 0 && now.words === "Asking Navidrome." && now.where === "");
    await letGo("album");
    is("and the light of one page is not carried on to the next", await until(() => shown && here.kind === "album") && await see(() => !view.querySelector(".is-before")));
  }
};
