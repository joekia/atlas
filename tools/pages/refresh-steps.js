// The design refresh (app/ui/refresh.js, app/ui/refresh/): a switch in ATLAS Canary's Settings, off by default, that opens the
// page anew in the other look. Called at the end of steps.js. The pictures "refresh-*" are for looking at.
"use strict";
module.exports = async ({ part, open, whole, is, shot }) => {
  await details({ part, open, is });
  if (!part("refresh")) return;
  let page = await open({ width: 1280, height: 800 }, "");
  const see = (what, given) => page.evaluate(what, given);
  const until = (what, given) => page.waitForFunction(what, given, { timeout: 6000 }).then(() => true, () => false);
  const wait = (long) => page.waitForTimeout(long);
  const tell = (what) => see((what) => {
    const how = { version: "0.5.0", state: "current", why: null, on_show: null, newest: null, running: 13, ready: null, ...what };
    window.FAKE_KEEP("update", how);
    window.FAKE_EMIT("update", how);
  }, what);
  const row = () => page.locator("#set-design-refresh");
  const round = (of) => see((of) => parseFloat(getComputedStyle(document.querySelector(of)).borderTopLeftRadius), of);
  const loaded = () => see(() => performance.getEntriesByType("resource").filter(({ name }) => name.includes("/refresh/")).length + document.querySelectorAll('link[href*="refresh/"]').length);

  await tell({ canary: false });
  await page.click("#go-settings");
  await wait(300);
  is("ATLAS itself has no switch for it, nor a part called Canary", !(await row().isVisible()) && await see(() => ![...document.querySelectorAll(".set-jump, .set-title")].some((one) => one.textContent === "Canary" && one.checkVisibility())));
  await page.fill("#settings-search", "rounded");
  is("nor does the search find one", !(await row().isVisible()) && await page.locator("#settings-none").isVisible());
  await page.fill("#settings-search", "");
  await tell({ canary: true });
  is("Canary has it, and it is off", await row().isVisible() && !(await page.locator("#design-refresh").isChecked()));
  is("off, nothing of the new look is loaded, and the corners are square", (await loaded()) === 0 && (await round("#update-check")) === 0 && !(await see(() => document.documentElement.classList.contains("is-refresh"))));
  await row().scrollIntoViewIfNeeded();
  await shot(page, "refresh-switch");

  // On: as when ATLAS is started.
  await see(() => (window.SAME_PAGE = true));
  await page.click("#design-refresh");
  is("a press opens the page anew", await until(() => !window.SAME_PAGE && typeof byId === "function" && typeof refreshOn !== "undefined" && document.readyState === "complete" && !byId("top").hidden));
  is("in the new look, with the Settings closed", (await see(() => refreshOn && document.documentElement.classList.contains("is-refresh") && byId("settings").hidden)) && await until(() => [...document.styleSheets].at(-1).href.includes("refresh/look.css")));
  is("its stylesheet comes after all the others", await see(() => [...document.querySelectorAll('link[rel="stylesheet"]')].at(-1).getAttribute("href").startsWith("refresh/look.css")));
  is("nothing asked for a restart of ATLAS", await see(() => !window.FAKE_ASKED.some(([name]) => name === "update_restart")));
  await wait(2500);
  await shot(page, "refresh-map");
  await whole(page, "albums");
  await wait(600);
  is("covers are rounded", (await round("#view .card .cover")) >= 6);
  await shot(page, "refresh-albums");
  await page.click("#go-library");
  await wait(500);
  await shot(page, "refresh-library");
  await page.click("#go-playlists");
  await wait(600);
  await shot(page, "refresh-playlists");
  await page.click("#go-favorites");
  await wait(600);
  await shot(page, "refresh-favorites");
  await page.click("#go-inbox");
  await wait(600);
  await shot(page, "refresh-inbox");
  await page.click("#open-now");
  await wait(900);
  await shot(page, "refresh-now");
  await page.click("#open-now");
  await tell({ canary: true, state: "app", ready: { number: 14, version: "0.6.0" } });
  await until(() => byId("bar-update").checkVisibility({ visibilityProperty: true }));
  await page.click("#bar-update-open");
  await wait(400);
  is("so are the panels over the page", (await round("#ask")) >= 10);
  is("the update's panel has its wave of dots on top, and the picture of it is there", await see(async () => {
    const [, from] = getComputedStyle(document.querySelector(".ask-update"), "::before").backgroundImage.match(/^url\("(.*refresh\/contours\.svg)"\)$/) || [], wave = new Image();
    wave.src = from;
    return from && wave.decode().then(() => wave.naturalWidth > 0, () => false);
  }));
  is("Update and Later are of one size, and Update is the light one", await see(() => {
    const [go, later] = [...document.querySelectorAll(".ask-update button")], light = (one) => Number(getComputedStyle(one).backgroundColor.match(/\d+/)[0]);
    return go.offsetWidth === later.offsetWidth && go.offsetHeight === 44 && later.offsetHeight === 44 && light(go) > 200 && light(later) < 60;
  }));
  const noteSeen = () => see(() => getComputedStyle(byId("bar-update")).opacity);
  is("the note it came from is away while it is open", (await noteSeen()) === "0");
  const panel = await page.locator("#ask").boundingBox();
  await page.mouse.move(panel.x + panel.width * 0.67, panel.y + 60);
  await page.mouse.down();
  await wait(400);
  // On Windows a bar to scroll by came up beside them: the strokes reach over the panel's edge while they are held.
  is("held, its strokes come nearer, and nothing in it can be scrolled", await see(() => Number(getComputedStyle(document.querySelector(".update-ground")).scale) > 1.05 && getComputedStyle(byId("ask")).overflow === "hidden"));
  await page.mouse.up();
  await wait(200);
  await shot(page, "refresh-panel");
  await page.keyboard.press("Escape");
  is("and it is back when the panel is shut", await until(() => getComputedStyle(byId("bar-update")).opacity === "1"));
  await page.click("#go-settings");
  await wait(400);
  is("the switch says that it is on", await page.locator("#design-refresh").isChecked());
  await shot(page, "refresh-settings");
  await page.reload();
  is("it is on the next time too", await until(() => typeof byId === "function" && typeof refreshOn !== "undefined" && document.readyState === "complete" && refreshOn && !byId("top").hidden));

  // Off again.
  await page.click("#go-settings");
  await see(() => (window.SAME_PAGE = true));
  await page.click("#design-refresh");
  await until(() => !window.SAME_PAGE && typeof byId === "function" && typeof refreshOn !== "undefined" && document.readyState === "complete" && !byId("top").hidden);
  is("off again, everything is as it was", (await loaded()) === 0 && (await round(".ma-btn")) === 0 && !(await see(() => refreshOn)));
  await page.close();

  // The mini player follows.
  page = await open({ width: 340, height: 110 }, "mini.html");
  is("the mini player has nothing of it while it is off", (await loaded()) === 0);
  await see(() => {
    window.SAME_PAGE = true;
    localStorage.setItem(REFRESH, "on");
    window.dispatchEvent(new StorageEvent("storage", { key: REFRESH }));
  });
  is("and takes it as soon as it is switched", await until(() => !window.SAME_PAGE && typeof refreshOn !== "undefined" && document.readyState === "complete" && refreshOn && document.querySelector('link[href^="refresh/look.css"]')));
  await page.close();
};

// What is small, and easily left behind in one of the two looks. Each page opens in the look that it is about.
async function details({ part, open, is }) {
  if (!part("refresh-details")) return;
  let page;
  const see = (what, given) => page.evaluate(what, given);
  const until = (what, given) => page.waitForFunction(what, given, { timeout: 6000 }).then(() => true, () => false);
  const opened = async (look, width, height) => {
    const before = new Function(`localStorage.setItem("design-refresh", "${look}"); window.FAKE_VIDEOS = [1, 2, 4];`);
    page = await open({ width, height }, "", false, { before });
    await see(() => whoHasVideos());
  };
  const keep = (picture) => page.screenshot({ path: `/out/refresh-${picture}.png` });

  // The song's name, its artist and its album in the player bar, with the key for its video there.
  for (const [width, height, all] of [[1100, 700, true], [900, 600, false], [1280, 800, true]]) {
    await opened("on", width, height);
    await until(() => !byId("watch-key").hidden);
    const bar = await see(() => {
      const box = (one) => one.getBoundingClientRect(), whole = (id) => byId(id).clientWidth >= byId(id).scrollWidth;
      const blocks = [...byId("bar").children].filter((one) => one.checkVisibility() && !one.matches(".notes")).map(box);
      return {
        names: whole("title") && whole("bar-artist"), album: whole("bar-album") ? "whole" : byId("bar-album").clientWidth, wave: box(document.querySelector(".bar .time-scale")).width,
        apart: blocks.every((one, nth) => !nth || one.left >= blocks[nth - 1].right) && box(byId("toggle-pop")).right < box(byId("bar")).right,
      };
    });
    is(`${width} wide, the song and its artist are whole in the player bar, and of the album there is ${all ? "all" : "a part"}`, bar.names && (bar.album === "whole" || (!all && bar.album > 16)));
    is("the waveform is wide enough to press, and nothing there lies over something else", bar.wave >= 64 && bar.apart);
    await keep(`bar-${width}`);
    await page.close();
  }
}
