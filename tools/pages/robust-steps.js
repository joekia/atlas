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

  }

  if (part("robust-long")) {
    await start();

  }
};
