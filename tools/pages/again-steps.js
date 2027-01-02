// What could not be had when a song began, or was slow to come, comes all the same: the cover and the words on Now playing, how the
// lines sound, a small cover that moves, and the song's video across the room. And the row of an artist's videos, after one
// of them was the wrong one and when Next is pressed twice. Called at the end of steps.js, and cut into parts as it is.
"use strict";
module.exports = async ({ part, open, is, shot }) => {
  let page;
  // The covers whose id has this in it do not come.
  let broken = null;
  const see = (what, given) => page.evaluate(what, given);
  const until = (what, of, timeout = 6000) => page.waitForFunction(what, of, { timeout }).then(() => true, () => false);
  const start = async () => {
    page = await open({ width: 1280, height: 800 });
    await page.route("**/cover/**", (route) => (broken && route.request().url().includes(broken) ? route.fulfill({ status: 502, body: "" }) : route.fallback()));
    // `LATE` is how many ms an answer takes, by its name, and `FAILS` is why there is none.
    await see(() => {
      const own = window.__TAURI__.core.invoke;
      Object.assign(window, { LATE: {}, FAILS: {} });
      window.__TAURI__.core.invoke = async (name, ...given) => {
        if (window.LATE[name]) await new Promise((done) => setTimeout(done, window.LATE[name]));
        if (window.FAILS[name]) throw window.FAILS[name];
        return own(name, ...given);
      };
    });
  };
  const plays = (n, more = {}) => see(([n, more]) => {
    window.FAKE_QUEUE(3, 0, (at) => (at ? {} : { id: `s-${n}`, title: `Song ${n}`, ...more }));
    return tauri.core.invoke("queue").then(took);
  }, [n, more]);
  // The line was away, and the page sees it come back.
  const lineBack = () => see(() => ((lineUp = false), checkLine()));

  if (part("again")) {
    await start();
    await plays(61, { cover: "c-1", album_id: "al-1" });
    await page.click("#open-now");
    const coverIs = (id, timeout) => until((id) => byId("now-cover").src.includes(`/cover/${id}/`) && byId("now-cover").naturalWidth > 0 && !byId("now-cover").classList.contains("is-missing"), id, timeout);
    const noCover = (id) => until((id) => byId("now-cover").src.includes(`/cover/${id}/`) && byId("now-cover").classList.contains("is-missing") && document.querySelectorAll("#now-album img").length === 1, id);
    await coverIs("c-1");
    broken = "c-71";
    await plays(62, { cover: "c-71", album_id: "al-71" });
    is("a cover that does not come leaves its place empty, and not the one before", await noCover("c-71"));
    broken = null;
    await plays(63, { cover: "c-71", album_id: "al-71" });
    is("the next song of the album has it", await coverIs("c-71", 1500));
    broken = "c-72";
    await plays(64, { cover: "c-72", album_id: "al-72" });
    await noCover("c-72");
    broken = null;
    await lineBack();
    is("when the line is back, the song that is on has it too", await coverIs("c-72", 1500));
    broken = "c-73";
    await plays(65, { cover: "c-73", album_id: "al-73" });
    await noCover("c-73");
    broken = null;
    is("and after a break too short to be seen it comes by itself", await coverIs("c-73", 9000));

    // The words.
    await see(() => {
      window.SAID = [];
      new MutationObserver(() => byId("now-said").textContent !== window.SAID.at(-1) && window.SAID.push(byId("now-said").textContent)).observe(byId("now-said"), { childList: true, characterData: true, subtree: true });
      window.FAILS.lyrics = "Navidrome did not answer.";
    });
    await plays(66);
    is("words that could not be asked for say so", await until(() => byId("now-said").textContent === "The lyrics could not be asked for. Navidrome did not answer."));
    await page.waitForTimeout(5600);
    await see(() => delete window.FAILS.lyrics);
    is("and come by themselves, with nothing blinking meanwhile", await until(() => document.querySelectorAll("#words .word-line").length > 5, null, 14000) && await see(() => window.SAID.join("|") === "Looking for the lyrics.|The lyrics could not be asked for. Navidrome did not answer.|"));

    // Each time it waits twice as long, and after six it is given up.
    const waited = await see(async () => {
      const real = window.setTimeout, waits = [];
      window.setTimeout = (what, ms, ...more) => (ms >= WORDS_AGAIN && !(ms % WORDS_AGAIN) ? (waits.push(ms), real(what, 1)) : real(what, ms, ...more));
      window.FAILS.lyrics = "Navidrome did not answer.";
      wordsOf.delete(nowFor.id);
      askWords(nowFor);
      await new Promise((done) => real(done, 1500));
      window.setTimeout = real;
      delete window.FAILS.lyrics;
      wordsOf.delete(nowFor.id);
      await askWords(nowFor);
      return waits;
    });
    is("words that never come are not asked for without an end", waited.join() === "5000,10000,20000,40000,80000,160000,320000");

    // How the lines sound: Atlas was too slow for it at first. The English of them is there already.
    await see(() => {
      const line = (n, text, english, sound) => ({ from: n * 4000, at: n * 4000, end: n * 4000 + 3800, text, english, ...(sound && { sound: sound.join("").trim(), sounds: sound.map((text, nth) => ({ at: n * 4000 + nth * 900, end: n * 4000 + (nth + 1) * 900, text })) }) });
      const told = (sounds) => ({ timing: "lines", lang: "", says: "", english: true, ...(sounds ? { sound: true } : { no_sound: "Atlas took too long." }), lines: [line(0, "夜の海", "The sea at night", sounds && ["yoru ", "no ", "umi"]), line(1, "Paper boats"), ...Array.from({ length: 9 }, (unused, n) => line(n + 2, "君はもういない", "You are not here any more", sounds && ["kimi ", "wa ", "mou ", "inai"]))] });
      const { core } = window.__TAURI__, real = core.invoke;
      let times = 0;
      core.invoke = async (name, ...given) => (name === "lyrics" && given[0].id === "s-67" ? told((times += 1) > 1) : real(name, ...given));
    });
    await plays(67);
    await until(() => document.querySelectorAll("#words .word-english").length === 10);
    await see(() => { window.ROW = document.querySelector("#words .word-line"); followOn(false); });
    is("how the lines sound comes under them when Atlas has it, and the rows stay", await until(() => {
      const sound = window.ROW.querySelector(".word-sound");
      return window.ROW.isConnected && sound && sound.textContent === "yoru no umi" && sound.nextElementSibling.className === "word-english" && document.querySelectorAll("#words .word-sound").length === 10 && !byId("now-sound").hidden && !byId("words").classList.contains("no-sounds");
    }, null, 12000));
    is("words that are read by hand are still that", await see(() => !following && byId("words").classList.contains("is-read")));
    await see(() => { followAgain(); showSung(1350); });
    is("and it lights up with the words", await see(() => [...window.ROW.querySelectorAll(".word-sound .word-piece")].map((one) => one.style.getPropertyValue("--sung")).join() === "1.000,0.500,0.000"));
    await page.waitForTimeout(600);
    await shot(page, "again-sounds");
    await page.click("#open-now");

    // A small cover that moves: the one on the player bar stays for as long as the album plays.
    await see(() => { window.FAKE_SMALLS = ["al-3"]; smalls.albums = new Set(["al-3"]); moving.again = 300; window.FAILS.moving_small = "Atlas can't be reached."; });
    await plays(68, { cover: "c-3", album_id: "al-3" });
    await until(() => smalls.on.has(cover));
    await page.waitForTimeout(300);
    await see(() => delete window.FAILS.moving_small);
    is("a small cover whose video did not come moves a little later", await until(() => cover.classList.contains("is-moving")));
    await page.close();
  }

  if (part("again-videos")) {
    await start();
    const row = () => see(() => [...document.querySelectorAll(".clip")].map((card) => card.querySelector(".clip-still").src.match(/\/(?:video\/|cover\/c-)(\d)/)[1]).join());
    // The one on show, once it plays.
    const on = (n) => until((n) => watchFilm.src.includes(`/video/${n}${n}${n}${n}`) && !watchFilm.paused && watchFilm.classList.contains("is-lit"), n);
    const step = (by) => see((by) => stepWatch(by), by);
    await see(() => { window.FAKE_VIDEOS = [1, 2, 4]; whoHasVideos(); return go({ kind: "artist", id: "ar-1" }); });
    await until(() => document.querySelectorAll(".clip").length === 3);
    await page.locator(".clip").nth(1).click();
    await on(2);
    const wrong = async (answer) => {
      await see(() => { window.FAKE_OTHER_VIDEO = true; byId("watch-wrong").click(); });
      await until(() => !byId("watch-says").hidden && watchFilm.src.includes("/video/9999"));
      await page.locator("#watch-says-keys button", { hasText: answer }).click();
      await until(() => byId("watch-says").hidden);
    };
    await wrong("Undo");
    is("Undo after \"Not this video\" has the row as it was", await on(2) && await row() === "1,2,4");
    await wrong("Keep it");
    await step(1);
    await on(4);
    await step(-1);
    is("after \"Not this video\", Previous comes back to the other one", await on(9) && await see(() => byId("watch-title").textContent === "Half Light"));
    is("and its card has the picture of that", await row() === "1,9,4");

    // One that has no other goes out of the row.
    await see(() => { window.FAKE_OTHER_VIDEO = false; byId("watch-wrong").click(); });
    await until(() => byId("watch-says-what").textContent.includes("won't show this video any more"));
    await step(-1);
    await on(1);
    await step(1);
    is("one that is no video of its song is passed over", await on(4) && await see(() => byId("watch-next").disabled && !byId("watch-previous").disabled));
    await see(() => closeWatch());
    is("and its card is gone", await until(() => watchBox.hidden && !watch.on) && await row() === "1,4");
    await see(() => { const key = document.querySelector(".artist-keys").lastElementChild; key.click(); });
    is("the key under the name plays what is left", await on(1) && await see(() => watch.on.row.length === 2 && document.querySelector(".artist-keys").lastElementChild.title === "Watch the 2 videos · Tall Houses"));
    await see(() => closeWatch());
    await until(() => watchBox.hidden && !watch.on);

    // Two presses in a row.
    await see(() => go({ kind: "albums" }).then(() => go({ kind: "artist", id: "ar-1" })));
    await until(() => document.querySelectorAll(".clip").length === 3);
    await page.locator(".clip").first().click();
    await on(1);
    await see(() => { byId("watch-next").click(); byId("watch-next").click(); });
    is("Next pressed twice goes two on", await on(4) && await see(() => watch.on.at === 2 && byId("watch-next").disabled));
    await see(() => { stepWatch(-1); stepWatch(-1); });
    is("and Previous two back", await on(1) && await see(() => watch.on.at === 0 && byId("watch-previous").disabled));
    await see(() => { stepWatch(1); watchFilm.dispatchEvent(new Event("ended")); });
    is("a video that ends on its way out does not skip one", await on(2) && await see(() => watch.on.at === 1));
    await see(() => closeWatch());
    await until(() => watchBox.hidden && !watch.on);

    // Across the room. The song's clock runs here, and can be put somewhere else.
    await see(() => {
      window.isGoing = () => true;
      window.FAKE_SONG_AT = (at) => (window.FAKE_CLOCK = performance.now() - at * 1000);
      window.playingAt = () => (performance.now() - window.FAKE_CLOCK) / 1000;
      Object.assign(window, { FAKE_ROOM: "stay", FAKE_VIDEOS: [7, 8], FAKE_BESIDE: 1 });
      window.FAILS.video_of = "Atlas can't be reached.";
      return Promise.all([whoHasVideos(), setRoom({ shows: "videos" })]);
    });
    await plays(7);
    await page.keyboard.press("f");
    const scene = (kind, n) => until(([kind, n]) => roomOn.kind === kind && roomOn.scene.includes(`s-${n}"`) && byId("room-stage").classList.contains("is-lit") && (kind === "cover" ? !byId("room-cover").hidden && !document.querySelector("#room-film video") : document.querySelector("#room-film.is-lit video.is-lit")), [kind, n], 9000);
    is("a video that could not be asked for leaves the song to the cover", await scene("cover", 7));
    await see(() => { delete window.FAILS.video_of; window.FAKE_SONG_AT(0); });
    await plays(8);
    await scene("video", 8);
    await see(() => window.FAKE_SONG_AT(0));
    await plays(7);
    is("and comes the next time the song plays", await scene("video", 7));
    await see(() => { window.FAKE_SONG_AT(1); window.LATE.video_beside = 1900; });
    await page.waitForTimeout(2600);
    await see(() => { window.LATE.video_beside = 0; window.FAILS.video_beside = "Atlas can't be reached."; });
    await page.waitForTimeout(700);
    is("an Atlas that is slow, or away for a moment, does not take it off", await see(() => roomOn.kind === "video" && Boolean(document.querySelector("#room-film.is-lit video.is-lit")) && !document.querySelector("#room-film video").paused));
    await see(() => { delete window.FAILS.video_beside; window.FAKE_SONG_AT(10.5); });
    is("its end still does", await scene("cover", 7));

    // The cover there.
    broken = "c-74";
    await plays(69, { cover: "c-74", album_id: "al-74" });
    await until(() => roomOn.scene.includes("s-69") || byId("room-text").textContent.startsWith("Song 69"));
    await page.waitForTimeout(700);
    broken = null;
    await lineBack();
    is("a cover that did not come is there once the line is back", await until(() => !byId("room-cover").hidden && document.querySelector("#room-cover .cover")?.src.includes("c-74") && document.querySelectorAll("#room-cover .cover").length === 1));
    await page.close();
  }
};
