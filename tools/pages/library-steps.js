// The Library tab: the albums that came last, the artists and the songs that are played most, and the way to the whole lists
// (app/ui/shelves.js).
// Called at the end of steps.js, and cut into parts as it is.
"use strict";
module.exports = async ({ part, open, whole, is, shot }) => {
  if (!part("shelves")) return;
  const page = await open({ width: 1280, height: 800 });
  const until = (what, of, timeout = 5000) => page.waitForFunction(what, of, { timeout }).then(() => true, () => false);
  const asked = (what) => page.evaluate((name) => window.FAKE_ASKED.filter(([one]) => one === name).map(([, given]) => given), what);
  const at = () => page.evaluate(() => Math.round(byId("library").scrollTop));
  await page.click("#go-library");
  is("Library has its three parts under each other, each with how many there are and the way to all", await until(() => document.querySelectorAll(".shelf").length === 3) && await page.evaluate(() =>
    [...document.querySelectorAll(".shelf-head")].map((one) => [...one.children].map((part) => part.textContent).join(" ")).join() === "Albums 385 All albums,Artists 120 All artists,Songs 4,819 All songs" && byId("go-library").classList.contains("is-on") && byId("go-library").getAttribute("aria-current") === "page"));
  is("there is no other name over it, and no Show", await page.evaluate(() => byId("where-line").hidden && byId("shows").hidden));
  // One row, whatever the window: what does not fit is not there, and the last card isn't cut. In the new look the rest of the
  // row is there too, and scrolls sideways.
  const oneRow = () => page.evaluate(() => [...document.querySelectorAll(".shelf .one-row")].map((row) => {
    const box = row.getBoundingClientRect(), seen = [...row.children].filter((card) => card.getBoundingClientRect().top < box.bottom - 4).map((card) => card.getBoundingClientRect());
    if (document.documentElement.classList.contains("is-refresh")) {
      return seen.length === row.children.length && seen.every((card) => Math.abs(card.top - seen[0].top) < 1 && card.bottom <= box.bottom + 1) && (row.scrollWidth > row.clientWidth || seen.at(-1).right <= box.right + 1) ? "" : `${seen.length} of ${row.children.length} beside each other`;
    }
    return seen.length > 2 && seen.every((card) => card.top === seen[0].top && card.right <= box.right + 1 && card.bottom <= box.bottom + 1) && box.right - seen.at(-1).right < seen[0].width ? "" : `${seen.length} of ${row.children.length} in ${Math.round(box.width)}`;
  }).filter(Boolean).join("; "));
  const wrong = [];
  for (const [width, height] of [[1280, 800], [900, 600], [1100, 700], [1440, 900], [1920, 1080], [2560, 1300]]) {
    await page.setViewportSize({ width, height });
    await page.waitForTimeout(250);
    const why = await oneRow();
    if (why) wrong.push(`${width}: ${why}`);
    if ([900, 1440, 1920].includes(width)) await shot(page, `library-${width}`);
  }
  if (wrong.length) console.log(`     ${wrong.join("\n     ")}`);
  is("albums and artists are one row each, in every window", !wrong.length);
  await page.setViewportSize({ width: 1280, height: 800 });
  await until(() => document.querySelectorAll(".shelf .artist-card .is-lit").length > 1);
  await page.mouse.move(5, 500);
  await page.waitForTimeout(500);
  await shot(page, "library");
  await page.locator(".shelf .track .track-title").nth(2).click();
  is("a song there plays, with the others of the row behind it", await until(() => window.FAKE_ASKED.some(([name]) => name === "queue_play")) && await page.evaluate(() => { const [, told] = window.FAKE_ASKED.filter(([name]) => name === "queue_play").pop(); return told.songs.length === 8 && told.at === 2; }));
  // The whole lists, and the way back.
  const sorted = [];
  for (const [what, facts] of [["albums", "albums show"], ["artists", "artists show"], ["songs", "songs show"]]) {
    await page.click("#go-library");
    await until(() => here.kind === "library" && shown);
    await page.evaluate(() => (byId("library").scrollTop = 140));
    const was = await at(), before = (await asked("library")).length;
    // Pressed where it is: the key may be above what can be seen.
    await page.locator(".shelf-all", { hasText: `All ${what}` }).evaluate((one) => one.click());
    const there = await until((kind) => here.kind === kind && shown && document.querySelector("#view .card, #view .artist-card, #view .track, #view .name"), what);
    const orders = await page.evaluate(() => [...document.querySelectorAll("#view > .line .ma-btn")].map((one) => one.textContent).join());
    await page.click("#shows");
    const menu = (await page.locator("#shows-menu").innerText()).toLowerCase();
    await page.keyboard.press("Escape");
    sorted.push([what, there, orders, menu.startsWith(facts), await page.evaluate(() => byId("go-library").classList.contains("is-on"))]);
    await page.click("#back");
    is(`"All ${what}" opens all of them, and Back returns to the same place on the page`, there && await until(() => here.kind === "library" && shown) && (await at()) === was && was > 60 && (await asked("library")).length === before);
    if ((await at()) !== was || was <= 60) console.log(`     it was at ${was}, and is at ${await at()}`);
  }
  console.log(`     ${JSON.stringify(sorted)}`);
  is("the whole lists keep their orders, their Show menu, and the tab", sorted.every(([, there, , menu, on]) => there && menu && on) && sorted[0][2].split(",").length > 2 && sorted[2][2].split(",").length > 1);
  await page.locator(".shelf-name", { hasText: "Artists" }).click();
  is("the name of a part leads there as well", await until(() => here.kind === "artists" && shown));
  await page.click("#back");
  await until(() => here.kind === "library" && shown);
  // An album from there, and the page asked for again.
  await page.locator(".shelf .card").first().click();
  is("an album opens from there, and the tab stays lit", await until(() => here.kind === "album" && shown) && await page.evaluate(() => byId("go-library").classList.contains("is-on")));
  await page.click("#back");
  await until(() => here.kind === "library" && shown);
  await page.evaluate(() => (window.SAME_SHELF = document.querySelector(".shelf")));
  await page.evaluate(() => refresh(true));
  is("asked for again with nothing new it is not drawn again", await page.evaluate(() => window.SAME_SHELF.isConnected));
  await page.evaluate(() => { window.FAKE_LIBRARY = { artists: { count: 0, often: [] }, songs: { count: 12, most: [] } }; return refresh(true); });
  is("a part with nothing in it is not there", await until(() => document.querySelectorAll(".shelf").length === 1));
  await page.evaluate(() => { window.FAKE_LIBRARY = { albums: { count: 0, newest: [] }, artists: { count: 0, often: [] }, songs: { count: 0, most: [] } }; return refresh(true); });
  is("and with no music at all it says so", await until(() => !document.querySelector(".shelf") && byId("library-said").textContent === "Navidrome lists no music yet." && byId("library-said").offsetParent));
  await page.evaluate(() => { delete window.FAKE_LIBRARY; });
  // Without photos.
  await page.evaluate(() => refresh(true));
  await whole(page, "artists");
  await page.click("#shows");
  await page.locator("#shows-menu").getByText("Photos", { exact: true }).click();
  await page.keyboard.press("Escape");
  await page.click("#back");
  is("with the photos of artists switched off it has their names, also when it was kept for Back", await until(() => here.kind === "library" && document.querySelectorAll(".shelf .name").length >= 6 && !document.querySelector(".shelf .artist-card")));
  await page.waitForTimeout(300);
  await shot(page, "library-names");
  // The key for History, and the Roadmap beside the Settings.
  await page.click("#go-history");
  is("History opens from its key at the top, which is lit while it is on show", await until(() => here.kind === "history" && shown) && await page.evaluate(() => byId("go-history").classList.contains("is-on") && !document.querySelector("#top nav .is-on") && getComputedStyle(byId("go-history")).backgroundColor === getComputedStyle(byId("go-history")).borderTopColor));
  await page.waitForTimeout(400);
  await shot(page, "history-key");
  await page.click("#go-settings");
  is("the Settings open on their own tab", await page.evaluate(() => !byId("settings-all").hidden && byId("settings-roadmap").hidden && [...document.querySelectorAll("#settings-tabs button")].map((one) => `${one.textContent}${one.classList.contains("is-on") ? "*" : ""}`).join() === "Settings*,Log,Roadmap") && await page.evaluate(() => byId("go-settings").classList.contains("is-on") && !byId("go-history").classList.contains("is-on")));
  await page.waitForTimeout(300);
  await shot(page, "settings-tabs");
  await page.close();
};
