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
  const wait = (long) => page.waitForTimeout(long);
  const key = (name) => page.locator("#view button", { hasText: new RegExp(`^\\s*${name}\\s*$`) }).first();
  const opened = async (look, width, height) => {
    const before = new Function(`localStorage.setItem("design-refresh", "${look}"); window.FAKE_VIDEOS = [1, 2, 4];`);
    page = await open({ width, height }, "", false, { before });
    await see(() => whoHasVideos());
  };
  const keep = (picture) => page.screenshot({ path: `/out/refresh-${picture}.png` });
  const round = (of) => see((of) => parseFloat(getComputedStyle(document.querySelector(of)).borderTopLeftRadius), of);
  const allRound = async (where, picture) => {
    const left = await see(require("./round.js"));
    is(`${where}: nothing was left square${left.map((one) => `, but ${one}`).join("")}`, !left.length);
    await keep(picture);
  };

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
    if (!all || width < 1280) await page.close();
  }

  // Boxes and keys that stood square in the rounded look.
  await see(() => said("library-said", "1 song added to the queue.", false));
  is("what the map says stands in a round box", (await round("#library-said")) >= 6);
  await allRound("the map", "map-note");
  await see(() => go({ kind: "explore" }));
  await until(() => document.querySelector(".this-day-row.is-here"));
  await page.locator(".this-day-row.is-here").first().hover();
  is("a year of On this day is lit in a round box", (await round(".this-day-row.is-here")) >= 6);
  await allRound("On this day", "this-day");
  await see(() => go({ kind: "artists" }));
  await until(() => document.querySelector(".letter"));
  is("so is a letter", (await round(".letter")) >= 6);
  await see(() => go({ kind: "artist", id: "ar-1" }));
  await until(() => document.querySelector(".clip-frame"));
  await page.locator('[data-sign="look"]').first().click();
  is("the box for how it looks is open", await until(() => document.querySelector(".picks .picks-cover")));
  await wait(400);
  await allRound("an artist's page and the box for how it looks", "picks");
  is("the pictures of videos are round as the covers", (await round(".clip-frame")) === (await round("#view .card .cover")));
  await page.keyboard.press("Escape");
  await see(() => go({ kind: "smart" }));
  await key("Add a rule").click();
  await wait(300);
  await page.locator(".smart-fields .chain-name").nth(1).hover();
  is("a name in a menu is lit in a round box", (await round(".smart-fields .chain-name")) >= 6);
  await keep("smart-fields");
  await key("Genre").click();
  await until(() => document.querySelector(".smart-offers .chain-name"));
  await page.locator(".smart-offers .chain-name").first().hover();
  is("in a list of them too, and it does not touch the menu's edge", (await round(".smart-offers .chain-name")) >= 6 && await see(() => document.querySelector(".smart-offers .chain-name").getBoundingClientRect().left - document.querySelector(".smart-offers").getBoundingClientRect().left > 3));
  await allRound("a smart playlist", "smart");
  await see(() => go({ kind: "album", id: "al-1" }));
  await until(() => document.querySelector("#view .track .mini[data-sign]"));
  is("the small keys of a song are as round as the others", (await round("#view .track .mini[data-sign]")) >= 6);
  await see(() => { window.FAKE_BACKUP = { due: true, folder: { name: "Samsung T7 (E:)", place: "E:\\ATLAS Backup", here: true } }; return backupDoes(); });
  await see(() => go({ kind: "inbox" }));
  is("the reminder of a backup is there", await until(() => document.querySelector(".backup-due")?.checkVisibility()));
  await allRound("a backup that is due", "backup");
  await see(() => go({ kind: "soulseek", id: "sr-1", words: "tall houses paper lanterns" }));
  await until(() => document.querySelector(".seek-lossy button"));
  await page.locator(".seek-lossy button", { hasText: "Show" }).click();
  await page.locator(".seek-lossy .seek-row").first().scrollIntoViewIfNeeded();
  await allRound("what a search found", "soulseek");
  await see(() => go({ kind: "review", id: "k4" }));
  await until(() => document.querySelector(".tray-review-head .box-light.is-lit"));
  await allRound("a folder that needs a look", "review");

  // A video: its keys are circles on the picture.
  await see(() => { pressPlay(); openNow(); });
  await until(() => byId("now-watch").checkVisibility());
  await wait(900);
  await allRound("Now playing", "now");
  await page.click("#now-watch");
  await until(() => watchFilm.currentTime > 0.1);
  await see(() => { watchFilm.pause(); watchSays("This video can't be played.", ["Close", () => {}], ["Try again", () => {}]); wakeWatch(); });
  await wait(500);
  is("the keys on a video are circles", await see(() => [...document.querySelectorAll(".watch .ma-icon")].filter((one) => one.checkVisibility()).every((one) => parseFloat(getComputedStyle(one).borderTopLeftRadius) >= one.offsetWidth / 2)));
  await allRound("a video that says something", "video-says");
  await see(() => { watchSays(""); byId("watch-wait").textContent = "Loading"; byId("watch-wait").classList.add("is-lit"); wakeWatch(); });
  await wait(500);
  await allRound("a video that is waited for", "video-waits");
  await page.close();

  // In both looks.
  for (const look of ["off", "on"]) {
    const named = look === "on" ? "the new look" : "today's look";
    await opened(look, 1280, 800);
    await see(() => openSettings("Settings"));
    await until(() => byId("set-backup-now")?.classList.contains("is-off"));
    await see(() => byId("set-backup-now").scrollIntoView({ block: "center" }));
    is(`${named}: of what can't be set now the name and the key are dim, and the line that says why is not`, await see(() => {
      const row = byId("set-backup-now"), dim = (one) => { let all = 1; for (; one !== row.parentElement; one = one.parentElement) all *= getComputedStyle(one).opacity; return all; };
      return row.querySelector(".set-what").textContent === "Choose a folder first." && dim(row.querySelector(".set-what")) === 1 && [row.querySelector(".set-name"), byId("backup-now")].every((one) => dim(one) < 0.5);
    }));
    await keep(`off-${look}`);
    await see(() => { byId("go-settings").click(); return go({ kind: "inbox" }); });
    await until(() => document.querySelector(".tray-chip.is-running .ma-data"));
    is(`${named}: the line of a search that goes on fades to half and no further, and the small mark as it did`, await see(() => {
      const least = (of, pseudo) => {
        const [fades] = document.querySelector(of).getAnimations({ subtree: true }).filter((one) => one.animationName === "tray-at-it");
        fades.pause();
        fades.currentTime = 700;
        return Number(getComputedStyle(document.querySelector(of), pseudo).opacity);
      };
      const card = document.querySelector(".tray-card .tray-state");
      card.closest(".tray-card").classList.add("is-doing");
      return least(".tray-chip.is-running .ma-data") === 0.5 && least(".tray-card .tray-state", "::before") === 0.25;
    }));
    await page.close();
  }
}
