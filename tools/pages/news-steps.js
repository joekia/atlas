// The screen after an update (app/ui/news-screen.js), with made-up releases (made-up-news.json), and at the end with
// the ones that are really in the app. Called at the end of steps.js, and cut into parts as it is.
"use strict";
module.exports = async ({ part, open, whole, is, shot }) => {
  const WIDE = { width: 1280, height: 720 };
  const PLAYING = { goes: true, by: "engine", play: 4, at: 61, percent: 80 };
  let page;
  const wait = (long) => page.waitForTimeout(long);
  const see = (what, given) => page.evaluate(what, given);
  const isOpen = () => see(() => newsIsOpen());
  const until = (what, of, timeout = 9000) => page.waitForFunction(what, of, { timeout }).then(() => true, () => false);
  const opened = () => page.waitForFunction(() => newsIsOpen(), null, { timeout: 20000 }).then(() => wait(1000));
  // The key of a release in the changelog, brought on show: an earlier update is closed at first.
  const fromSettings = () => see(() => {
    openDrops(true);
    const row = document.querySelector("#drops [data-release]").closest("details");
    Object.assign(row, { hidden: false, open: true });
  });
  const asks = (name) => see((what) => window.FAKE_ASKED.filter(([one]) => one === what).length, name);
  const onShow = () => see(() => `${document.querySelector(".news-thing.is-on h2").textContent}, ${byId("news-which").textContent.split("  //  ").slice(1).join(", ")}`);
  const names = () => page.locator(".news-name").allInnerTexts().then((all) => all.map((one) => one.replace(/\s+/g, " ")).join(", "));
  const kept = () => see(() => localStorage.getItem("news-seen"));
  // Whose the middle of the page is for a press, and whether Tab can get to what is under the screen.
  const under = () => see(() => {
    const at = document.elementFromPoint(innerWidth / 2, innerHeight / 2);
    return byId("page").contains(at) && !byId("page").inert;
  });
  // Everything that stands outside its place, on the release that is on show.
  const outside = () => see(() => {
    const box = byId("news-things").getBoundingClientRect(), foot = byId("news-foot").getBoundingClientRect(), found = [];
    for (const one of document.querySelectorAll(".news-thing.is-on *")) {
      const at = one.getBoundingClientRect();
      if (at.width && (at.top < box.top - 1 || at.bottom > box.bottom + 1 || at.right > box.right + 1 || at.left < box.left - 4)) found.push(`${one.tagName}.${one.className}`);
    }
    const words = document.querySelector(".is-on > .news-words").getBoundingClientRect(), drawing = document.querySelector(".is-on > .news-drawing").getBoundingClientRect();
    for (const one of document.querySelectorAll(".is-on > .news-words > *, .news-also > *")) if (one.scrollWidth > one.clientWidth + 1 && one.tagName !== "BUTTON") found.push(`${one.tagName} is cut`);
    for (const id of ["news-shut", "news-things", "news-foot"]) if (byId(id).getBoundingClientRect().right > innerWidth - 20) found.push(`${id} is wider than the window`);
    if (words.right > drawing.left) found.push("the words are on the drawing");
    if (foot.bottom > byId("bar").getBoundingClientRect().top + 1) found.push("the foot is on the bar");
    return found.slice(0, 5).join(", ");
  });

  // The Rust side has new pages, and they are taken.
  const update = async () => {
    await see(() => {
      window.SAME_PAGE = true;
      const told = { version: "0.3.0", state: "pages", why: null, on_show: null, newest: { number: 17, title: "Release 1: You and this song", made: "2026-12-25T10:00:00-05:00" } };
      window.FAKE_KEEP("update", told);
      window.FAKE_EMIT("update", told);
    });
    // (the new page may not have read its scripts yet)
    await page.waitForFunction(() => !window.SAME_PAGE && typeof shown !== "undefined" && !byId("top").hidden && shown, null, { timeout: 9000 });
  };

  // ATLAS is opened with its first release in it, and nothing was ever kept.
  if (part("news")) {
  page = await open(WIDE, "", false, { releases: 1 });
  is("the library is on show first, not the new release", !(await isOpen()) && await under());
  await opened();
  is("then the release opens by itself", (await onShow()) === "You and this song, Release 1, Dec 25, 2026");
  is("it is counted as seen when it opens", (await kept()) === "1");
  is("with one there are no names, no Back, and the key says Done", (await names()) === "" && (await page.locator(".news-keys").innerText()) === "DONE");
  is("the small things are along the bottom", /ALSO IN IT\s+The queue keeps its place/i.test(await page.locator(".news-also").innerText()));
  is("nothing under it can be pressed or reached", !(await under()) && await see(() => {
    byId("go-library").focus();
    return document.activeElement === byId("news");
  }));
  is("its colours come from covers", await see(() => document.querySelectorAll(".news-light.is-on.is-lit canvas").length === 3));
  const reached = [];
  for (let at = 0; at < 4; at += 1) {
    await page.keyboard.press("Tab");
    reached.push(await see(() => document.activeElement.id || document.activeElement.textContent));
  }
  is("Tab goes through it and on to the player bar", reached.join(", ") === "news-shut, Show me, Done, open-now");
  await page.keyboard.press("ArrowRight");
  is("an arrow does not close it", await isOpen());
  await page.keyboard.press("Space");
  await wait(300);
  is("Space plays, and it stays open", (await isOpen()) && (await page.locator("#play").getAttribute("aria-label")) === "Pause" && (await asks("player_press")) === 1);
  await page.locator(".news-keys button").focus();
  await page.keyboard.press("Space");
  await wait(300);
  is("Space pauses also with Done under the keyboard, and does not press it", (await isOpen()) && (await page.locator("#play").getAttribute("aria-label")) === "Play");
  await page.click("#play");
  await wait(300);
  is("the bar's own Play works", (await isOpen()) && (await page.locator("#play").getAttribute("aria-label")) === "Pause");
  const sounds = () => see(() => window.FAKE_ASKED.filter(([name]) => /^(player_(?!lines)|queue_)/.test(name)).length);
  const heard = await sounds();
  // Asked at the moment of the press, and not looked at: without a graphics chip there may be no frame before it is gone.
  await see(() => document.querySelector(".news-keys button").addEventListener("click", () => {
    const fade = byId("news").getAnimations().find((one) => one.transitionProperty === "opacity");
    window.FADES = !newsIsOpen() && !byId("news").hidden && Boolean(fade) && fade.effect.getKeyframes().at(-1).opacity === "0" && fade.effect.getComputedTiming().duration;
  }, { once: true }));
  await page.click(".news-keys button");
  is("Done closes it, and what is under it can be pressed at once", !(await isOpen()) && await under());
  const fades = await see(() => window.FADES);
  is(`it fades (${fades} ms)`, fades > 100);
  await wait(700);
  is("then it is gone", await see(() => byId("news").hidden && !byId("news-things").children.length) && await under());
  await whole(page, "albums");
  await page.locator("#view .card").first().waitFor({ timeout: 5000 });
  is("closing it did nothing to the song", (await sounds()) === heard);
  await page.click("#go-settings");
  await fromSettings();
  is("the changelog has a key to the release that has a screen", await see(() => document.querySelectorAll("#drops [data-release]").length === 1 && document.querySelector("#drops [data-release]").closest("details").querySelector(".drop-name").textContent === "You and this song"));
  await shot(page, "news-settings");
  await page.focus(".drop-lines [data-release]");
  await page.keyboard.press("Enter");
  await opened();
  is("it opens the release again, over a song too", (await onShow()).startsWith("You and this song"));
  await page.keyboard.press("Escape");
  is("Escape closes only it, and the keyboard is where it was", !(await isOpen()) && await page.locator("#settings").isVisible() && await see(() => document.activeElement === document.querySelector("#drops [data-release]")));
  await wait(700);
  await page.click(".drop-lines [data-release]");
  await opened();
  await page.click("#news-shut");
  is("a press in the list opens it, and the cross closes it", !(await isOpen()));
  await wait(700);
  await page.click(".drop-lines [data-release]");
  await opened();
  await page.click(".news-words button");
  await wait(700);
  is("Show me closes it and goes there", !(await isOpen()) && (await page.locator("#go-library").getAttribute("aria-current")) === "page" && !(await page.locator("#settings").isVisible()));
  // What the bar brings up is under it, and so is the search.
  for (const [how, press, does] of [["the album on the bar", () => page.click("#bar-album"), () => here.kind === "album"], ["the cover on the bar", () => page.click("#open-now"), () => nowIsOpen()], ["Command and K", () => page.keyboard.press("Meta+k"), () => document.activeElement === searchBox]]) {
    await page.click("#go-settings");
    await fromSettings();
    await page.click(".drop-lines [data-release]");
    await opened();
    await press();
    await wait(200);
    is(`${how} closes it, and is on show`, !(await isOpen()) && await see(does));
    await see(() => (document.activeElement.blur(), closeNow()));
    await wait(600);
  }
  await page.reload();
  await wait(3000);
  is("the next time ATLAS is opened it stays away", !(await isOpen()) && await see(() => !byId("go-settings").classList.contains("has-news")));
  await page.close();

  // After missing two: all of them, the newest first.
  page = await open(WIDE, "", false, { releases: 3, before: () => localStorage.getItem("news-seen") || localStorage.setItem("news-seen", "1") });
  await opened();
  is("after two that were missed both are there, the newest first", (await onShow()) === "Playlists with a memory, Release 3, Jan 8, 2027" && (await names()) === "3 Playlists with a memory, 2 On this day");
  is("both are counted as seen", (await kept()) === "3");
  is("Back rests on the first", await page.locator(".news-keys button").first().isDisabled());
  await page.keyboard.press("Enter");
  is("Enter turns to the next", (await onShow()).startsWith("On this day, Release 2") && (await page.locator(".news-keys .is-on").innerText()) === "DONE");
  await page.keyboard.press("ArrowRight");
  is("an arrow at the last one stays there", (await isOpen()) && (await onShow()).startsWith("On this day"));
  await page.keyboard.press("ArrowLeft");
  is("an arrow goes back", (await onShow()).startsWith("Playlists with a memory"));
  await page.click(".news-name >> nth=1");
  is("so does a press on a name go on", (await onShow()).startsWith("On this day") && await see(() => document.querySelector(".news-name.is-on").innerText.includes("On this day")));
  await page.locator(".news-keys button").first().focus();
  await page.keyboard.press("Enter");
  is("Back lets go of the keyboard when it is used up", (await onShow()).startsWith("Playlists") && await see(() => document.activeElement === document.querySelector(".news-keys .is-on")));
  await wait(3000);
  is("it never turns by itself", (await onShow()).startsWith("Playlists"));
  await page.focus("#volume");
  await page.keyboard.press("ArrowLeft");
  is("the volume keeps its arrows", (await onShow()).startsWith("Playlists") && (await page.locator("#volume").inputValue()) === "99");
  await page.close();

  page = await open(WIDE, "", false, { releases: 3 });
  await opened();
  is("where nothing was ever kept only the newest is shown", (await onShow()).startsWith("Playlists with a memory") && (await names()) === "");
  await page.close();
  }

  // Not before anyone is signed in, and not while something is typed or asked.
  if (part("news-waits")) {
  page = await open(WIDE, "#signed-out", false, { releases: 1 });
  await wait(2500);
  is("nobody is signed in: nothing opens, and nothing is counted", !(await isOpen()) && (await kept()) !== "1");
  await page.close();
  // (out of sight until the search box has the keyboard: on a slow machine the release was quicker)
  page = await open(WIDE, "", false, { releases: 1, before: () => Object.defineProperty(document, "hidden", { configurable: true, get: () => window.OUT_OF_SIGHT !== false }) });
  await page.focus("#search");
  await see(() => (window.OUT_OF_SIGHT = false));
  await wait(3500);
  is("it does not open over the search box in use", !(await isOpen()) && (await kept()) !== "1");
  await see(() => {
    document.activeElement.blur();
    byId("ask").showModal();
  });
  await wait(3000);
  is("nor over a question", !(await isOpen()));
  await see(() => byId("ask").close());
  await opened();
  is("it opens once that is done", await isOpen());
  await page.close();

  // A release goes in while a song plays, then something small, then ATLAS is opened again.
  page = await open(WIDE);
  await wait(1500);
  is("without a release the changelog has none to show", await see(() => !document.querySelector("#drops [data-release]") && !byId("bar-news").matches(".is-on")));
  await page.click("#go-explore");
  await see((how) => window.FAKE_KEEP("player", how), PLAYING);
  page.releases = 1;
  await update();
  await wait(1500);
  is("while a song plays only the bar says so", !(await isOpen()) && (await page.locator("#bar-news-said").innerText()) === "You and this song" && await page.locator("#bar-news").isVisible() && (await page.locator("#bar-said").innerText()) === "");
  is("and a square is on the Settings key", await see(() => byId("go-settings").classList.contains("has-news") && /something new/.test(byId("go-settings").getAttribute("aria-label"))));
  await shot(page, "news-while-a-song-plays");
  is("it is not counted as seen", (await kept()) === "0");
  is("the song was not touched", (await asks("player_press")) === 0);
  await wait(8500);
  is("the line goes, the square stays", !(await page.locator("#bar-news").isVisible()) && await see(() => byId("go-settings").classList.contains("has-news")));
  await see((how) => window.FAKE_KEEP("player", how), { ...PLAYING, goes: false });
  await wait(2500);
  is("a pause does not bring it up", !(await isOpen()));
  await update();
  await wait(3000);
  is("nor does something small that goes in while nothing plays", !(await isOpen()) && await see(() => byId("go-settings").classList.contains("has-news")));
  await page.reload();
  await opened();
  is("the next time ATLAS is opened it opens, also with a song that is paused", (await onShow()).startsWith("You and this song") && await see(() => !byId("go-settings").classList.contains("has-news")));
  await see(() => {
    window.SAME_PAGE = true;
    const told = { version: "0.3.0", state: "pages", why: null, on_show: null, newest: { number: 18, title: "Small", made: "2026-12-25T11:00:00-05:00" } };
    window.FAKE_KEEP("update", told);
    window.FAKE_EMIT("update", told);
  });
  await wait(2500);
  is("no update takes the page away while it is read", (await isOpen()) && (await asks("update_show")) === 0);
  await page.keyboard.press("Escape");
  await page.waitForFunction(() => !window.SAME_PAGE && typeof shown !== "undefined" && !byId("top").hidden, null, { timeout: 9000 });
  await wait(3000);
  is("the update goes in after it, and it does not come again", !(await isOpen()));
  await page.close();
  }

  // The key on the bar's line. And a release that goes in while nothing plays.
  if (part("news-comes")) {
  page = await open(WIDE);
  await page.click("#go-explore");
  await see((how) => window.FAKE_KEEP("player", how), PLAYING);
  page.releases = 1;
  await update();
  await page.locator("#bar-news").waitFor({ state: "visible", timeout: 5000 });
  await page.click("#bar-news-open");
  await opened();
  is("the key on the bar opens it, and the line and the square go", (await onShow()).startsWith("You and this song") && await see(() => !byId("bar-news").classList.contains("is-on") && !byId("go-settings").classList.contains("has-news")) && (await page.locator("#play").getAttribute("aria-label")) === "Pause");
  await page.keyboard.press("Escape");
  await see((how) => window.FAKE_KEEP("player", how), { ...PLAYING, goes: false });
  await see(() => window.FAKE_PLAYER({ goes: false }));
  // An older one from the list, while the newest is still to be seen.
  await see((how) => window.FAKE_KEEP("player", how), PLAYING);
  await see(() => window.FAKE_PLAYER({ goes: false }));
  page.releases = 2;
  await update();
  await page.locator("#bar-news").waitFor({ state: "visible", timeout: 5000 });
  await see(() => openNews(NEWS.slice(1)));
  await opened();
  is("an older one opened from the list leaves the square for the newest", (await onShow()).startsWith("You and this song") && (await kept()) === "1" && await see(() => byId("go-settings").classList.contains("has-news")));
  await page.keyboard.press("Escape");
  await see((how) => window.FAKE_KEEP("player", how), { ...PLAYING, goes: false });
  await see(() => window.FAKE_PLAYER({ goes: false }));
  page.releases = 3;
  await update();
  await opened();
  is("a release that goes in while nothing plays opens", (await onShow()).startsWith("Playlists") && (await names()).endsWith("2 On this day") && (await page.locator("#bar-said").innerText()) === "");
  await page.keyboard.press("Escape");
  await wait(700);
  await see(() => openNews(NEWS.slice(1, 2)));
  await opened();
  is("with nothing small in it there is no strip", (await page.locator(".news-also").count()) === 0);
  await page.close();

  // Nothing can be kept on this computer: it still opens once in a run.
  page = await open(WIDE, "", false, { releases: 1, before: () => {
    const broken = () => { throw new Error("no room"); };
    Object.defineProperty(window, "localStorage", { value: { getItem: broken, setItem: broken } });
  } });
  await opened();
  await page.keyboard.press("Escape");
  await wait(2500);
  is("where nothing can be kept it opens once", !(await isOpen()));
  await update();
  await wait(3000);
  is("and not again after an update", !(await isOpen()) && await see(() => !byId("go-settings").classList.contains("has-news")));
  await page.close();

  // What is loved can't be had, or is slow to come. And less motion is asked for.
  page = await open(WIDE, "", false, { releases: 1, before: () => {
    window.FAKE_MORE = () => ({ favorites: () => new Promise(() => {}) });
  } });
  await page.emulateMedia({ reducedMotion: "reduce" });
  await wait(2000);
  await page.click("#go-settings");
  await fromSettings();
  await page.click(".drop-lines [data-release]");
  await opened();
  is("without covers it opens all the same, and soon after a press", (await isOpen()) && await see(() => document.querySelectorAll(".news-drawing .cover.is-missing").length === 1) && !(await outside()));
  is("with less motion it fades, and nothing moves", await see(() => getComputedStyle(byId("news")).transitionDuration === "0.6s" && getComputedStyle(document.querySelector(".news-words")).transform === "none" && getComputedStyle(document.querySelector(".news-words")).transitionDuration === "0s"));
  await shot(page, "news-without-covers");
  await page.close();
  }

  // How it looks, at three sizes and at the smallest the window gets, with the app's own rules for a page.
  if (part("news-looks")) {
  for (const [width, height] of [[1440, 900], [1280, 720], [960, 640], [900, 600]]) {
    page = await open({ width, height }, "", true, { releases: 4, before: () => localStorage.setItem("news-seen", "0") });
    await opened();
    for (const [at, name] of ["long", "lists", "days", "weeks"].entries()) {
      await see((to) => turnNews(to), at);
      await wait(1000);
      const wrong = await outside();
      is(`at ${width} by ${height} "${name}" stands where it should${wrong && `: ${wrong}`}`, !wrong);
      await shot(page, `news-${name}-${width}`);
    }
    await page.keyboard.press("Escape");
    await wait(700);
    for (const [release, name] of [[1, "one"], [4, "one-long"]]) {
      await see((which) => openNews(NEWS.filter((one) => one.release === which)), release);
      await opened();
      const wrong = await outside();
      is(`at ${width} by ${height} "${name}" by itself stands where it should${wrong && `: ${wrong}`}`, !wrong);
      await shot(page, `news-${name}-${width}`);
      await page.keyboard.press("Escape");
      await wait(700);
    }
    await page.close();
  }

  // A press on the newest of those that were missed brings the older ones too.
  page = await open(WIDE, "", false, { releases: 3, before: () => {
    localStorage.setItem("news-seen", "3");
  } });
  await wait(500);
  await see(() => (newsSeen = 1));
  await see(() => openNews(newsFor(NEWS[1])));
  await opened();
  is("one that was missed is shown by itself when none before it was", (await onShow()).startsWith("On this day") && (await names()) === "" && (await see(() => newsSeen)) === 2);
  await page.keyboard.press("Escape");
  await see(() => (newsSeen = 1));
  await wait(700);
  await see(() => openNews(newsFor(NEWS[0])));
  await opened();
  is("the newest pressed in the list has the older one behind it, and both are seen", (await names()) === "3 Playlists with a memory, 2 On this day" && (await see(() => newsSeen)) === 3);
  await page.keyboard.press("Escape");
  await wait(700);
  await see(() => openNews(newsFor(NEWS[0])));
  await opened();
  is("once it was seen it is shown by itself", (await names()) === "");
  await page.close();
  }

  // The map alone has no player bar: everything waits until it is back.
  if (part("news-map")) {
  page = await open(WIDE, "", false, { releases: 1 });
  await page.keyboard.press("h");
  await wait(3500);
  is("it does not open over the map alone", await see(() => byId("page").classList.contains("map-only")) && !(await isOpen()) && (await kept()) !== "1");
  await page.keyboard.press("h");
  await opened();
  is("it opens when the player bar is back", (await isOpen()) && await page.locator("#play").isVisible());
  // The map rests under it. How often it is drawn in a while, or until that is often enough: a busy NAS manages five or
  // six in half a second, and that it moves is the question, not how fast.
  const drawn = (enough, long) => see(async ([enough, long]) => {
    const map = document.querySelector("atlas-orbits"), draw = map.frame.draw;
    let times = 0;
    map.frame.draw = (...given) => (times += 1, draw(...given));
    map.state.motion = true;
    map.paint();
    for (const from = performance.now(); times < enough && performance.now() - from < long;) await new Promise((later) => setTimeout(later, 50));
    map.frame.draw = draw;
    return times;
  }, [enough, long]);
  is("the map is not drawn under it", (await drawn(1, 600)) === 0);
  await page.keyboard.press("Escape");
  await wait(700);
  is("and moves again after it", (await drawn(6, 10000)) >= 6);
  await page.close();
  page = await open(WIDE);
  await wait(800);
  await page.keyboard.press("h");
  await see((how) => window.FAKE_KEEP("player", how), PLAYING);
  page.releases = 1;
  await update();
  await wait(2500);
  is("nor is anything said while the map is alone", await see(() => byId("page").classList.contains("map-only") && !byId("bar-news").classList.contains("is-on")));
  await page.keyboard.press("h");
  await page.locator("#bar-news").waitFor({ state: "visible", timeout: 3000 });
  await page.keyboard.press("h");
  await wait(9000);
  await page.keyboard.press("h");
  is("the bar says it once it is back, and the time it was away does not count", await page.locator("#bar-news").isVisible());
  await page.click("#bar-news-shut");
  await wait(500);
  is("the line can be sent away, and the square stays", !(await page.locator("#bar-news").isVisible()) && await see(() => byId("go-settings").classList.contains("has-news")));
  await page.close();

  // In a window that nobody can see.
  page = await open(WIDE, "", false, { releases: 1, before: () => Object.defineProperty(document, "hidden", { get: () => window.OUT_OF_SIGHT !== false }) });
  await wait(3500);
  is("it does not open in a window that is hidden", !(await isOpen()) && (await kept()) !== "1");
  await see(() => (window.OUT_OF_SIGHT = false));
  await opened();
  is("it opens when the window is back", await isOpen());
  await page.close();
  }

  // The keys of the bar whose thing is there already, under the screen.
  if (part("news-keys")) {
  page = await open(WIDE, "", false, { releases: 1, before: () => localStorage.setItem("news-seen", "1") });
  await wait(500);
  await page.click("#go-explore");
  await wait(500);
  const barKeys = [["#toggle-queue", "the queue", () => queueOnShow()], ["#toggle-people", "the credits", () => peopleOnShow()], ["#toggle-words", "the lyrics", () => wordsOnShow()], ["#open-now", "Now playing", () => nowIsOpen()]];
  for (const [key, name, does] of barKeys) {
    if (!(await see(does))) await page.click(key);
    await wait(600);
    const before = await see(does);
    await see(() => openNews(NEWS));
    await opened();
    await page.click(key);
    await wait(700);
    is(`${name} under it stays when its key is pressed`, before && !(await isOpen()) && await see(does));
  }
  await page.click("#open-now");
  await wait(300);
  is("after it the key does what it always does", !(await see(() => nowIsOpen())));
  // A question that comes up over it has the keys.
  await see(() => openNews(NEWS));
  await opened();
  await see(() => void askName("Name", "", "Keep"));
  await page.keyboard.press("Escape");
  await wait(300);
  is("Escape closes a question over it first", (await isOpen()) && !(await see(() => byId("ask").open)));
  await page.close();

  // Pressed for, but slow to come, and the person has gone on.
  for (const [what, does, still] of [
    ["the search box in use", async () => {
      await whole(page, "albums");
      await page.click("#search");
      await page.keyboard.type("half li", { delay: 300 });
    }, () => searchBox.value === "half li" && document.activeElement === searchBox],
    ["another page", () => whole(page, "albums"), () => here.kind === "albums"],
    ["a question", () => see(() => void askName("Name", "", "Keep")), () => byId("ask").open],
  ]) {
    page = await open(WIDE, "", false, { releases: 1, before: () => {
      localStorage.setItem("news-seen", "1");
      window.FAKE_MORE = () => ({ favorites: () => new Promise(() => {}) });
    } });
    await wait(500);
    await page.click("#go-settings");
    await fromSettings();
    await page.click(".drop-lines [data-release]");
    await does();
    await wait(4000);
    is(`one that comes late does not open over ${what}`, !(await isOpen()) && await see(still));
    await page.close();
  }
  }

  // Across the room (room.js) and this screen are never there together. The window is out of sight until each page stands
  // as it should.
  const roomHere = () => until(() => roomIsOpen() && !roomOn.running);
  const roomGone = () => until(() => !roomIsOver());
  const free = () => see(() => !byId("page").inert && byId("news").inert && byId("news").hidden);
  const unseen = () => Object.defineProperty(document, "hidden", { configurable: true, get: () => window.OUT_OF_SIGHT !== false });
  if (part("news-room")) {
  page = await open(WIDE, "", false, { releases: 1, before: unseen });
  await page.click("#go-history");
  await page.locator(".past-span").nth(2).focus();
  await see(() => {
    window.OUT_OF_SIGHT = false;
    wantRoom(true, true);
  });
  await wait(200);
  is("the way to the picture for the whole screen counts as that already", await see(() => !roomIsOpen() && !barOnShow() && !newsMayOpen()));
  is("the picture comes", await roomHere());
  await wait(4000);
  is("the release does not open over the picture for the whole screen", !(await isOpen()) && (await kept()) !== "1" && await see(() => byId("news").hidden && roomIsOpen()));
  await page.keyboard.press("Escape");
  is("Escape there brings back the page", await roomGone() && !(await isOpen()));
  await wait(3500);
  is("nor does the release open as soon as somebody is back", !(await isOpen()) && await see(() => roomIsNear() && document.activeElement === document.querySelectorAll(".past-span")[2]));
  await opened();
  is("a moment later it does, over History", (await onShow()).startsWith("You and this song") && !(await under()) && await see(() => here.kind === "history" && byId("page").inert && document.activeElement === byId("news")));

  // While it is open nothing calls the picture.
  await see(() => {
    window.isGoing = () => true;
    window.FAKE_ROOM = "come";
    return askRoom();
  });
  is("the rule is told that the window is taken, and nothing comes over the release", await see(() => window.ROOM_TOLD.busy && !roomOn.wanted) && await isOpen());
  const calls = await asks("room_whole");
  await page.keyboard.press("f");
  await see(() => byId("open-now").focus());
  await page.keyboard.press("f");
  await see(() => wantRoom(true, true));
  await wait(600);
  is("F does not call it either", await see(() => !roomOn.wanted && !roomIsOver()) && (await asks("room_whole")) === calls && await isOpen());
  await see(() => byId("news").focus());
  await page.keyboard.press("Escape");
  await wait(700);
  is("closed over History, the page is free and the keyboard is on the key it was on", await free() && !(await isOpen()) && await see(() => here.kind === "history" && document.activeElement === document.querySelectorAll(".past-span")[2]));
  await see(() => askRoom());
  is("then the picture comes by itself", await roomHere() && !(await see(() => window.ROOM_TOLD.busy)));
  await see(() => (window.FAKE_ROOM = "stay"));
  for (const key of ["Enter", "ArrowRight", "Tab"]) {
    if (key !== "Enter") {
      await see(() => wantRoom(true, true));
      await roomHere();
    }
    await page.keyboard.press(key);
    is(`${key} in the picture brings the page back, free, and no release`, await roomGone() && !(await isOpen()) && await free() && await see(() => document.activeElement === document.querySelectorAll(".past-span")[2]));
  }
  // Pressed for, it does not wait until somebody is back for good.
  await page.click("#go-settings");
  await fromSettings();
  await page.click(".drop-lines [data-release]");
  await opened();
  is("a press in the changelog opens it also right after the picture", (await isOpen()) && await see(() => roomIsNear()));
  await page.keyboard.press("Escape");
  await wait(700);
  await page.click("#room-now");
  is("the key in Settings shows the picture once the release is closed", await roomHere() && !(await isOpen()));
  await page.keyboard.press("Escape");
  is("and comes back to Settings, with the keyboard on that key", await roomGone() && await free() && await see(() => !byId("settings").hidden && document.activeElement === byId("room-now")));
  await page.click(".drop-lines [data-release]");
  await opened();
  await page.keyboard.press("Meta+,");
  await wait(700);
  is("the key for Settings closes the release over them", !(await isOpen()) && await free() && await page.locator("#room-minutes").isVisible());
  await page.click("#open-now");
  await see(() => openNews(NEWS));
  await opened();
  is("the picture's key on Now playing is under the release", await see(() => {
    const at = byId("now-room").getBoundingClientRect();
    byId("now-room").focus();
    return byId("news").contains(document.elementFromPoint(at.left + at.width / 2, at.top + at.height / 2)) && document.activeElement !== byId("now-room");
  }));
  await page.keyboard.press("Escape");
  await wait(700);
  await page.click("#now-room");
  is("and works again after it", await roomHere());
  await page.keyboard.press("Escape");
  is("back on Now playing", await roomGone() && await free() && await see(() => nowIsOpen()));
  await page.close();

  // Pressed for, and then F before its covers are here.
  page = await open(WIDE, "", false, { releases: 1, before: () => {
    localStorage.setItem("news-seen", "0");
    window.FAKE_MORE = () => ({ favorites: () => new Promise(() => {}) });
    Object.defineProperty(document, "hidden", { get: () => true });
  } });
  await see(() => {
    clearInterval(newsWait);
    newsWait = 0;
    void openNews(newsUnseen());
  });
  await page.keyboard.press("f");
  is("the picture comes before a release that is slow to come", await roomHere());
  await wait(3500);
  is("which then stays away, and leaves its square", !(await isOpen()) && (await kept()) === "0" && await see(() => !newsComing && byId("go-settings").classList.contains("has-news")));
  await page.close();
  }

  // While a song plays: the line on the bar waits for whoever is back.
  if (part("news-room-bar")) {
  page = await open(WIDE, "", false, { releases: 1, before: unseen });
  await see(() => {
    window.isGoing = () => true;
    wantRoom(true, true);
    window.OUT_OF_SIGHT = false;
  });
  await roomHere();
  await wait(1500);
  is("nothing is said on the bar under the picture", await see(() => !byId("bar-news").classList.contains("is-on")));
  await page.keyboard.press("Escape");
  is("it is said once the page is back", await roomGone() && await until(() => byId("bar-news").classList.contains("is-on")) && !(await isOpen()));
  await wait(2000);
  await see(() => wantRoom(true, true));
  await roomHere();
  is("the picture takes the line out of sight", await see(() => getComputedStyle(byId("bar-news")).visibility === "hidden" && getComputedStyle(byId("bar-news-open")).visibility === "hidden"));
  await wait(9000);
  await page.keyboard.press("Escape");
  await roomGone();
  is("the time under the picture does not count: the line is still there after", await page.locator("#bar-news").isVisible() && (await kept()) === "0");
  await page.click("#bar-news-open");
  await opened();
  is("and its key opens the release", (await onShow()).startsWith("You and this song"));
  await page.close();

  // History under it, with something asked for, and as a place to go.
  // Something open holds the release back until there is something typed: on a busy computer it came before the first press.
  page = await open(WIDE, "", false, { releases: 1, before: () => {
    localStorage.setItem("news-seen", "0");
    document.addEventListener("DOMContentLoaded", () => byId("page").append(Object.assign(document.createElement("i"), { id: "held-back", className: "picks", style: "position: fixed; width: 0; height: 0; padding: 0; border: 0" })));
  } });
  await wait(2000);
  is("a release does not open over a menu", !(await isOpen()));
  await page.click("#go-history");
  await page.fill(".past-ask .field", "mira");
  await see(() => byId("held-back").remove());
  await until(() => document.querySelector(".past-name").textContent === "mira");
  await wait(2500);
  is("it does not open while something is typed in History", !(await isOpen()));
  await see(() => {
    byId("library").scrollTop = 200;
    document.activeElement.blur();
  });
  const past = () => see(() => [here.kind, document.querySelector(".past-name").textContent, document.querySelector(".past-ask .field").value, byId("library").scrollTop].join());
  const was = await past();
  await opened();
  for (const key of ["PageDown", "End", "x"]) await page.keyboard.press(key);
  await page.keyboard.press("Escape");
  await wait(700);
  is("History under it hears no key, and is as it was", (await past()) === was && was === "history,mira,mira,200" && await free());
  await whole(page, "albums");
  await see(() => openNews([{ ...NEWS[0], go: "history" }]));
  await opened();
  await page.click(".news-words button");
  is("Show me goes to History, on all time", await until(() => here.kind === "history" && document.querySelector(".past-name")?.textContent === "All time") && !(await isOpen()) && (await page.locator("#go-history").getAttribute("aria-current")) === "page");
  await page.close();
  }

  // The line on the bar and the keys of the map.
  if (part("news-line")) {
  for (const [width, height, queue] of [[1440, 900], [960, 640], [1240, 800, true], [960, 640, true], [900, 600, true]]) {
    page = await open({ width, height }, "", false, { releases: 1, before: () => localStorage.setItem("news-seen", "1") });
    await wait(800);
    if (queue !== await see(() => queueOnShow())) await see((on) => on !== undefined && changeSide(() => openSide(on)), queue);
    await wait(700);
    await see(() => sayNews());
    await wait(500);
    const covered = await see(() => [...document.querySelectorAll(":is(.orbit-actions, .orbit-tools) > *")].filter((key) => {
      const at = key.getBoundingClientRect();
      return byId("bar-news").contains(document.elementFromPoint(at.left + at.width / 2, at.top + at.height / 2));
    }).map((key) => key.dataset.does || key.tagName).join(", "));
    is(`at ${width} by ${height}${queue ? " with the queue" : ""} the line leaves the map's keys free${covered && `: ${covered}`}`, !covered && await page.locator("#bar-news").isVisible());
    await shot(page, `news-line-map-${width}${queue ? "-queue" : ""}`);
    await page.close();
  }

  // Its header stands on the page's own.
  const place = (one) => page.locator(one).evaluate((node) => {
    const { left, top, width, height } = node.getBoundingClientRect();
    return [left, top, width, height].map(Math.round).join(" ");
  });
  const left = (one) => page.locator(one).evaluate((node) => node.getBoundingClientRect().left);
  for (const [width, height] of [[2560, 1440], [1440, 900], [1280, 720], [960, 640], [900, 600]]) {
    page = await open({ width, height }, "", false, { releases: 3, before: () => localStorage.setItem("news-seen", "0") });
    await opened();
    is(`at ${width} by ${height} its header stands on the page's own`, Math.abs(await left(".news-top .wordmark") - await left("#back")) < 1 && (await place(".news-top")) === (await place(".top")) && (await place("#news-shut")) === (await place("#go-settings")));
    await page.close();
  }
  }

  // Its keys, too much in it, and words that are too long.
  if (part("news-much")) {
  page = await open({ width: 960, height: 640 }, "", true, { releases: 3, before: () => localStorage.setItem("news-seen", "0") });
  await opened();
  is("a key that can't be pressed is dim", await see(() => getComputedStyle(document.querySelector(".news-keys :disabled")).opacity === "0.35"));
  await page.locator(".news-keys .is-on").focus();
  await page.keyboard.press("Shift+Tab");
  is("the line round a name leaves its number free, and is not cut off", await see(() => {
    const name = document.activeElement, row = name.parentElement.getBoundingClientRect(), at = name.getBoundingClientRect(), { outlineOffset, outlineWidth } = getComputedStyle(name);
    const out = parseFloat(outlineOffset) + parseFloat(outlineWidth);
    return name.matches(".news-name:focus-visible") && parseFloat(outlineOffset) >= 2 && at.top - out >= row.top && at.bottom + out <= row.bottom;
  }));
  await see(() => document.querySelector(".news-name").focus());
  await shot(page, "news-name-focus");
  await page.close();
  const small = Array.from({ length: 14 }, (unused, at) => `Small thing number ${at + 1} that was put right in this release`);
  const much = { name: "Playlists with a memory", line: "Atlas keeps every playlist as it was each night. If one is changed by mistake, here or in Narjo, you bring the old one back.", where: "On a playlist: the pencil, then Earlier versions. Also in Settings, under Playlists." };
  for (const [width, height] of [[1440, 900], [1280, 720], [960, 640], [900, 600]]) {
    page = await open({ width, height }, "", true, { releases: 1, before: () => localStorage.setItem("news-seen", "1") });
    await wait(500);
    const draw = async (name, what) => {
      await see((given) => openNews([{ ...NEWS[0], ...given }]), what);
      await opened();
      const wrong = await outside();
      is(`at ${width} by ${height} ${name} stands where it should${wrong && `: ${wrong}`}`, !wrong);
      await shot(page, `news-${name.replaceAll(" ", "-")}-${width}`);
    };
    const shut = async () => {
      await page.keyboard.press("Escape");
      await wait(700);
    };
    for (const many of [6, 9, 14]) {
      await draw(`one with ${many} small things`, { ...much, fixed: small.slice(0, many) });
      if (many < 14) await shut();
    }
    is("small things that do not fit can be scrolled to", await see(() => {
      const strip = document.querySelector(".news-also"), last = strip.lastElementChild;
      strip.focus();
      strip.scrollTop = 1e6;
      return document.activeElement === strip && strip.matches(".is-more") && last.getBoundingClientRect().bottom <= strip.getBoundingClientRect().bottom - 15;
    }));
    await shut();
    await draw("a long word", { name: "Recommendations" });
    is("a long word in a name is not broken", await see(() => {
      const name = document.querySelector(".is-on > .news-words h2");
      return name.getBoundingClientRect().height < 1.5 * parseFloat(getComputedStyle(name).fontSize);
    }));
    await shut();
    await draw("words without an end", { line: "x".repeat(120), where: "y".repeat(90), fixed: ["z".repeat(200)] });
    await page.close();
  }

  // After a long time away: more names than fit, and the one on show is always among those in sight.
  page = await open({ width: 960, height: 640 }, "", true, { releases: 12, before: () => localStorage.setItem("news-seen", "0") });
  await opened();
  await shot(page, "news-many");
  const seen = [];
  for (let at = 0; at < 12; at += 1) {
    await wait(600);
    seen.push(await see(() => {
      const row = document.querySelector(".news-names").getBoundingClientRect(), one = document.querySelector(".news-name.is-on").getBoundingClientRect();
      return one.left >= row.left - 1 && one.right <= row.right - 40;
    }));
    if (at === 5) await shot(page, "news-many-later");
    if (at < 11) await page.keyboard.press("ArrowRight");
  }
  is("with twelve of them the name on show is always in sight", seen.every(Boolean) && (await onShow()).includes("Release 1,") && !(await outside()));
  await page.close();

  // The releases that are in the app: every drawing is drawn and has room.
  for (const [width, height] of [[1440, 900], [1280, 720], [960, 640], [900, 600]]) {
    page = await open({ width, height }, "", true, { releases: "real" });
    for (const release of await see(() => NEWS.map((one) => one.release))) {
      await wait(600);
      await see((which) => openNews(NEWS.filter((one) => one.release === which)), release);
      await opened();
      const wrong = await outside();
      is(`release ${release} at ${width} by ${height} has its drawing, and all of it has room${wrong && `: ${wrong}`}`, !wrong && await see(() => document.querySelector(".is-on > .news-drawing").childElementCount === 1));
      await shot(page, `release-${release}-${width}`);
      await page.keyboard.press("Escape");
    }
    if (width === 1440) {
      await see(() => openSettings("Roadmap"));
      is("on the Roadmap a release that is in has left the list, and the next one is first", await until(() => {
        const left = [...document.querySelectorAll(".road.is-ideas .road-number")].map((one) => Number(one.textContent)), here = NEWS.map((one) => one.release);
        return document.querySelector(".road-later") && left.length + here.length === STEPS.length && !left.some((one) => here.includes(one)) && (!left.length || left[0] === Math.max(...here) + 1);
      }));
    }
    await page.close();
  }
  }

  // A music video over it, from the key on the player bar.
  if (part("news-video")) {
  page = await open(WIDE, "", true, { releases: 1, before: () => localStorage.setItem("news-seen", "99") });
  await wait(600);
  await see(() => { window.FAKE_VIDEOS = [1, 2, 4]; whoHasVideos(); });
  await until(() => !byId("watch-key").hidden);
  await see(() => openNews(NEWS));
  await opened();
  await page.click("#watch-key");
  is("a video opens over the screen, which can't be reached under it", await until(() => watchIsOpen() && document.body.classList.contains("is-watching")) && await see(() =>
    byId("news").inert && byId("page").inert && byId("bar").inert && watchBox.contains(document.elementFromPoint(innerWidth / 2, innerHeight / 2))));
  await page.keyboard.press("Escape");
  is("closed again, the screen is there as it was, and the page is still out of reach", await until(() => watchBox.hidden && !watchIsOpen()) && await isOpen() && await see(() =>
    !byId("news").inert && !byId("bar").inert && byId("page").inert && byId("news").contains(document.elementFromPoint(innerWidth / 2, innerHeight / 3))));
  await page.keyboard.press("Escape");
  is("and the page can be reached once the screen is closed too", await until(() => !newsIsOpen() && !byId("page").inert && byId("news").hidden));
  // While a video is on, a release waits, and so does the line on the bar that one is in.
  await see(() => { sayNews(); openWatch(current()); });
  await until(() => watchIsOpen());
  is("a release does not open over a video", await see(() => newsInTheWay()));
  await wait(9500);
  is("the line that it is in waits until the video is closed", await see(() => byId("bar-news").classList.contains("is-on")));
  await page.keyboard.press("Escape");
  is("and goes a while after that", await until(() => !watchIsOpen()) && await until(() => !byId("bar-news").classList.contains("is-on"), null, 12000));
  await page.close();
  }
};
