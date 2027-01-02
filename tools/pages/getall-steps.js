// What "Get all" of a playlist asked for, as one import on the Inbox (trayBundle in app/ui/inbox.js).
// Called at the end of steps.js, and cut into parts as it is.
"use strict";
module.exports = async ({ part, open, is, shot }) => {
  if (!part("getall")) return;
  const page = await open({ width: 1280, height: 860 });
  const until = (what, of) => page.waitForFunction(what, of, { timeout: 8000 }).then(() => true, () => false);
  const told = () => page.evaluate(() => window.FAKE_ASKED.filter(([name]) => name === "inbox_tell").map(([, { what }]) => what));
  const card = page.locator(".tray-bundle").first(), key = (words) => card.locator(".tray-card").first().locator("button", { hasText: words });
  const show = (many, more) => page.evaluate(([many, more]) => {
    const { songs, bundle } = window.fakeBundle(many, "pl-1", more);
    const second = { id: "pl-2", name: "A playlist with a name that is a good deal longer than there is room for in one line of a card", list: null, words: "0 of 3 here · 3 on their way", keys: [], folders: [], doing: "", failed: "" };
    const alone = { key: "k1", title: "Paper Lanterns", artist: "Tall Houses", folder: "Tall Houses - Paper Lanterns", sleeve: "rg-1", state: "ready", words: "Ready", facts: "2019 · 10 songs", percent: 98, doing: "", failed: "", bundle: null };
    window.FAKE_TRAY = { waiting: [songs[0], alone, ...songs.slice(1)], bundles: [bundle, second], moving: [], searches: [] };
  }, [many, more]);
  await show(3, {});
  await page.click("#go-inbox");
  is("what a playlist asked for is one card, and its songs do not stand by themselves too", await until(() => document.querySelectorAll(".tray-bundle").length === 2) && await page.evaluate(() => document.querySelectorAll(".tray-waiting-box > .tray-card").length === 1 && document.querySelectorAll(".tray-card").length === 3));
  is("it says how much of it is here, and one key takes in all that need no look", await page.evaluate(() => {
    const [one, two] = document.querySelectorAll(".tray-bundle"), keys = (card) => [...card.querySelectorAll(".tray-keys button")].filter((key) => !key.hidden).map((key) => key.textContent).join();
    return one.querySelector(".tray-title").textContent === "Night drive" && one.querySelector(".tray-words .ma-data").textContent.replaceAll("\u00a0", " ") === "5 of 9 here · 4 on their way · 2 need a look" && keys(one) === "Import 3,Show the songs" && keys(two) === "" && two.querySelector(".tray-title").disabled;
  }));
  is("the number on the tab has it as one", await until(() => document.querySelector("#go-inbox .tab-count").textContent === "2"));
  await until(() => document.querySelector(".tray-bundle .box-light.is-lit"));
  await page.waitForTimeout(500);
  await shot(page, "getall");
  await key("Show the songs").click();
  is("its songs are under it, each with how it stands", await page.evaluate(() => [...document.querySelectorAll(".tray-bundle-songs .tray-card")].map((one) => `${one.querySelector(".tray-title").textContent}: ${one.querySelector(".tray-state").textContent}${one.classList.contains("is-ready") ? "." : ""}`).join("|") ===
    "Song 1: Ready.|Song 2: Joins the album you have.|Song 3: Ready.|Song 4: Needs a look|Song 5: In your library already"));
  is("and each says which album it goes into, as far as that is settled", await page.evaluate(() => [...document.querySelectorAll(".tray-bundle-songs .tray-into")].map((one) => one.textContent).join("|") ===
    "Into Low Orbit · 2019|Into Low Orbit · 2019|Into Low Orbit · 2019|Best match: Low Orbit · 2019|On Low Orbit · 2019"));
  // What each row has: the keys it shows, in words.
  const rowKeys = () => page.evaluate(() => [...document.querySelectorAll(".tray-bundle-songs .tray-keys")].map((keys) => [...keys.children].filter((key) => !key.hidden).map((key) => key.textContent || key.title).join()).join("|"));
  const song = (nth) => page.locator(".tray-bundle-songs .tray-card").nth(nth), bring = (nth) => song(nth).getByRole("button", { name: /^Import · / });
  const menu = () => page.evaluate(() => (editMenu.hidden ? "" : [...editMenu.children].map((row) => row.textContent.trim()).join(" | ")));
  is("a song that needs no look has an Import of its own", await rowKeys() === "Import,Look at it,Throw it out|Import,Look at it,Throw it out|Import,Look at it,Throw it out|Look at it,Throw it out|Look at it,Throw it out");
  const inLine = () => page.evaluate(() => [".tray-state", ".is-danger"].every((of) => new Set([...document.querySelectorAll(`.tray-bundle-songs ${of}`)].map((one) => Math.round(one.getBoundingClientRect().left)).filter(Boolean)).size === 1));
  is("its keys and how each stands are in line from row to row", await inLine());
  await page.waitForTimeout(400);
  await shot(page, "getall-open");
  await song(1).click({ button: "right", position: { x: 300, y: 20 } });
  is("the other button of the mouse has them in words", await menu() === "Import | Look at it | Throw it out");
  await page.waitForTimeout(400);
  is("and its menu stays until something is pressed", await menu() === "Import | Look at it | Throw it out");
  await shot(page, "getall-menu");
  await page.keyboard.press("Escape");
  await song(3).click({ button: "right", position: { x: 300, y: 20 } });
  is("without Import where the song needs a look", await menu() === "Look at it | Throw it out");
  await page.keyboard.press("Escape");
  await page.evaluate(() => (window.FAKE_NO_TELL = "It needs a look first."));
  await bring(0).click();
  is("what Doctor would not do with a song is said in its row, and its key is there again", await until(() => document.querySelector(".tray-bundle-songs .tray-card .is-wrong")?.textContent === "It needs a look first.") && await bring(0).isEnabled());
  await page.evaluate(() => { delete window.FAKE_NO_TELL; window.FAKE_ASKED.length = 0; });
  await bring(1).click();
  is("pressed, that song goes in alone", await until(() => window.FAKE_ASKED.some(([name]) => name === "inbox_tell")) && JSON.stringify(await told()) === JSON.stringify([{ act: "bundle", keys: ["pl-1-1"] }]));
  is("its row says so, and the others keep their keys", await until(() => document.querySelectorAll(".tray-bundle-songs .tray-state")[1].textContent === "Importing" && document.querySelector(".tray-bundle .tray-state").textContent === "Importing 1") &&
    await rowKeys() === "Import,Look at it,Throw it out||Import,Look at it,Throw it out|Look at it,Throw it out|Look at it,Throw it out" && await key("Import 2").isVisible() && await inLine());
  await shot(page, "getall-one");
  await page.evaluate(() => (window.FAKE_ASKED.length = 0));
  await song(2).click({ button: "right", position: { x: 300, y: 20 } });
  await page.locator(".edit-menu .edit-row", { hasText: "Import" }).click();
  is("the same from its menu", await until(() => window.FAKE_ASKED.some(([name]) => name === "inbox_tell")) && JSON.stringify(await told()) === JSON.stringify([{ act: "bundle", keys: ["pl-1-2"] }]) && await until(() => document.querySelectorAll(".tray-bundle-songs .tray-state")[2].textContent === "Importing"));
  await show(3, {});
  await until(() => document.querySelector(".tray-bundle .tray-keys").textContent.includes("Import 3"));
  await page.evaluate(() => (window.FAKE_ASKED.length = 0));
  await page.evaluate(() => (window.kept = document.querySelector(".tray-bundle-songs .tray-card")));
  await key("Import 3").click();
  is("the press names those that are ready", await until(() => window.FAKE_ASKED.some(([name]) => name === "inbox_tell")) && JSON.stringify(await told()) === JSON.stringify([{ act: "bundle", keys: ["pl-1-0", "pl-1-1", "pl-1-2"] }]));
  is("it says what goes in and what is left, also once the page has asked again", await until(() => document.querySelector(".tray-bundle .tray-state").textContent === "Importing 3" && document.querySelector(".tray-bundle .tray-words").textContent.includes("Left: 1 needs a look, 1 is in your library already")) &&
    await page.waitForTimeout(2600).then(() => page.evaluate(() => document.querySelector(".tray-bundle .tray-words").textContent.includes("Left: 1 needs a look"))));
  is("nothing is left to import, so there is no key for it, and the songs stay open", await key("Import").isHidden() && await page.evaluate(() => document.querySelector(".tray-bundle-songs .tray-card") === window.kept && window.kept.classList.contains("is-doing") && window.kept.checkVisibility()));
  await show(1, { failed: "1 song didn't go in" });
  await key("Hide the songs").click();
  is("closed again it still says that one didn't go in", await until(() => document.querySelector(".tray-bundle .tray-words .is-wrong")?.textContent === "1 song didn't go in") && await page.evaluate(() => !document.querySelector(".tray-bundle-songs").checkVisibility()));
  await page.evaluate(() => (window.FAKE_NO_TELL = "Nothing in it can go in without a look."));
  await key("Import 1").click();
  is("what Doctor would not do is said on the card", await until(() => [...document.querySelectorAll(".tray-bundle .tray-words .is-wrong")].some((one) => one.textContent === "Nothing in it can go in without a look.")));
  await page.evaluate(() => { delete window.FAKE_NO_TELL; });
  await show(200, {});
  await until(() => document.querySelector(".tray-bundle .tray-keys").textContent.includes("Import 200"));
  const took = await page.evaluate(() => {
    const from = performance.now();
    document.querySelectorAll(".tray-bundle .tray-keys button")[1].click();
    document.querySelector(".tray-bundle-songs").getBoundingClientRect();
    return performance.now() - from;
  });
  is(`two hundred songs open at once (${Math.round(took)} ms), and scroll under their own key`, took < 400 && await page.evaluate(() => {
    const songs = document.querySelector(".tray-bundle-songs");
    return songs.children.length === 202 && songs.clientHeight <= 560 && songs.scrollHeight > 5000;
  }));
  await page.setViewportSize({ width: 900, height: 640 });
  is("nothing of it is wider than a small window", await page.evaluate(() => [document.querySelector(".tray"), ...document.querySelectorAll(".tray-bundle, .tray-bundle-songs, .tray-card")].every((one) => one.scrollWidth <= one.clientWidth + 1)));
  await page.waitForTimeout(400);
  await shot(page, "getall-small");
  await page.setViewportSize({ width: 1280, height: 860 });
  await page.locator(".tray-bundle-songs .tray-card").first().locator("button", { hasText: "Look at it" }).click();
  is("a song of it opens like any other folder", await until(() => here.kind === "review" && here.id === "pl-1-0"));
  await page.evaluate(() => { window.FAKE_TRAY = { ...window.FAKE_TRAY, bundles: null }; for (const one of window.FAKE_TRAY.waiting) one.bundle = null; window.FAKE_TRAY.waiting.length = 4; });
  await page.click("#go-inbox");
  is("while Atlas has told of none, each stands by itself", await until(() => document.querySelectorAll(".tray-waiting-box > .tray-card").length === 4) && await page.evaluate(() => !document.querySelector(".tray-bundles-box").checkVisibility()));
};
