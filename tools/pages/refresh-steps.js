// The design refresh (app/ui/refresh.js, app/ui/refresh/): a switch in ATLAS Canary's Settings, off by default, that opens the
// page anew in the other look. Called at the end of steps.js. The pictures "refresh-*" are for looking at.
"use strict";
module.exports = async ({ part, open, whole, is, shot }) => {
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
  await shot(page, "refresh-panel");
  await page.keyboard.press("Escape");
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
