// The list of every song that is loved, the heart of an album on every page of it, an artist's newest release and best known songs,
// and who made a song once the connection is back (app/ui/favorites.js, artist.js and people.js).
// Called at the end of steps.js, and cut into parts as it is.
"use strict";
module.exports = async ({ part, open, is, shot }) => {
  if (!part("loved")) return;
  const page = await open({ width: 1280, height: 800 });
  const see = (what, given) => page.evaluate(what, given);
  const until = (what, of, timeout = 5000) => page.waitForFunction(what, of, { timeout }).then(() => true, () => false);
  const asked = (name) => see((name) => window.FAKE_ASKED.filter(([one]) => one === name).map(([, given]) => given), name);
  const to = async (place) => {
    await see((place) => void go(place), place);
    await until((place) => shown && here.kind === place.kind && here.id === place.id, place);
  };

  // Every song that is loved.
  await page.click("#go-favorites");
  await until(() => here.kind === "favorites" && shown);
  const way = page.locator(".fav-band .shelf-all");
  is("Favorites has a way to all the songs that are loved", await way.isVisible().catch(() => false));
  await way.click({ timeout: 1000 }).catch(() => {});
  is("they are one under the other, with their name, their keys and the tab", await until(() => here.kind === "loved" && shown && document.querySelectorAll("#view .track").length === 24) && await see(() =>
    /^24 songs .* every song you love$/.test(document.querySelector(".fav-band .ma-data").textContent) && document.querySelectorAll(".fav-band .artist-keys button").length === 3 && !document.querySelector(".fav-strip") && byId("go-favorites").classList.contains("is-on")));
  await page.waitForTimeout(900);
  await shot(page, "loved");
  await page.click("#shows");
  is("with what its rows can show", (await page.locator("#shows-menu").innerText()).toLowerCase().startsWith("songs show"));
  await page.keyboard.press("Escape");
  const title = page.locator("#view .track .track-title").nth(4);
  if (await title.count()) await title.click();
  const played = (await asked("queue_play")).pop();
  is("a press on one plays from there on", played?.at === 4 && played.songs.length === 24 && played.from.kind === "favorites");
  const before = (await asked("favorites")).length;
  await page.locator("#view .track .track-heart").nth(2).click({ force: true, timeout: 1000 }).catch(() => {});
  is("a heart that is taken back has the list asked for again", await until((before) => window.FAKE_ASKED.filter(([name]) => name === "favorites").length > before, before));
  await page.click("#back");
  is("Back leads to Favorites", await until(() => here.kind === "favorites" && shown && document.querySelector(".fav-strip")));
  await page.click(".fav-name");
  is("its name leads there too", await until(() => here.kind === "loved" && shown));

  // One album on two pages that are kept for Back.
  await to({ kind: "album", id: "al-1" });
  await to({ kind: "artist", id: "ar-1" });
  await to({ kind: "album", id: "al-1" });
  await page.locator(".release-actions .love-key").click();
  await until(() => /^Loved/.test(document.querySelector(".release-actions .love-key").getAttribute("aria-label")));
  await see(() => back());
  await see(() => back());
  is("the heart of an album is the same on the page that was left before", await see(() => here.kind === "album") && /^Loved/.test(await page.locator(".release-actions .love-key").getAttribute("aria-label")));
  await page.locator(".release-actions .love-key").click();
  await page.waitForTimeout(200);
  is("and it takes it back", (await asked("love_mark")).pop().on === false);
  await page.close();
};
