// What is looked at, in order.
"use strict";
module.exports = async ({ open, is, shot }) => {
  const WIDE = { width: 1280, height: 800 };
  const shown = (page, id) => page.locator(`#${id}`).isVisible();
  let page = await open(WIDE, "#signed-out");
  is("signed out: the sign-in form is on show", await shown(page, "sign-in"));
  await shot(page, "sign-in");
  await page.close();

  page = await open(WIDE);
  is("the albums are on show at the start", (await page.locator("#view .card").count()) === 60);
  is("no Keys box, name, address or sign-out", !/sign out|ts\.net|play or pause/i.test(await page.locator("body").innerText()));
  await shot(page, "albums");
  await page.locator("#library").evaluate((box) => (box.scrollTop = 700));
  await page.click("#go-settings");
  is("the settings take the library's place", (await shown(page, "settings")) && !(await shown(page, "library")));
  is("the settings hold the devices and the record", (await page.locator("#sound-devices .device").count()) === 2 && (await page.locator("#log").innerText()).includes("sound out"));
  await shot(page, "settings");
  await page.keyboard.press("Escape");
  is("Esc goes back to the library where it was", (await shown(page, "library")) && (await page.locator("#library").evaluate((box) => box.scrollTop)) === 700);
  await page.evaluate(() => window.FAKE_EMIT("open-settings"));
  is("the menu bar opens the settings", await shown(page, "settings"));
  await page.evaluate(() => window.FAKE_EMIT("open-settings"));
  is("the menu bar pressed again leaves them open", await shown(page, "settings"));
  await page.click("#back");
  is("Back closes the settings", await shown(page, "library"));
  await page.keyboard.press("Control+,");
  is("Ctrl and a comma opens the settings", await shown(page, "settings"));
  await page.fill("#search", "tall");
  await page.click("#search-go");
  await page.waitForTimeout(300);
  is("a search from the settings shows what was found", (await shown(page, "library")) && (await page.locator("#view .track").count()) === 8);
  await shot(page, "search");
  await page.locator("#view .card").first().click();
  await page.waitForTimeout(300);
  await shot(page, "album");
  await page.click("#go-songs");
  await page.waitForTimeout(300);
  is("Songs shows the first hundred and how many there are", (await page.locator("#view .track").count()) === 100 && /4,287/.test(await page.locator("#where").innerText()));
  is("the key of the part on show is marked", await page.locator("#go-songs.is-on").isVisible());
  const fact = (name) => page.locator(`#view .track >> nth=1 >> .is-song-${name} >> nth=0`).isVisible();
  is("at first the bitrate shows and the genres do not", (await fact("rate")) && !(await fact("genres")));
  await page.click("#shows");
  for (const words of ["Genres", "BPM and key", "Plays", "Download size", "Year"]) {
    await page.locator("#shows-menu .menu-part").first().getByText(words, { exact: true }).click();
  }
  is("switched on, genres, tempo, plays and size show", (await fact("genres")) && (await fact("tempo")) && (await fact("plays")) && (await fact("size")));
  is("the key from Atlas is there", (await page.locator("#view .track .is-key").first().innerText()) === "F#m 11A");
  await shot(page, "songs-menu");
  await page.keyboard.press("Escape");
  is("Esc closes the menu", !(await shown(page, "shows-menu")));
  await page.locator("#view > .ma-btn").click();
  await page.waitForTimeout(300);
  is("More adds the next hundred", (await page.locator("#view .track").count()) === 200);
  await page.locator("#view .track >> nth=150").click();
  const played = await page.evaluate(() => window.FAKE_ASKED.filter(([name]) => name === "queue_play").pop()[1]);
  is("a press lines up the songs on show and starts there", played.songs.length === 200 && played.at === 150);
  await page.locator("#library").evaluate((box) => (box.scrollTop = 0));
  await shot(page, "songs");
  await page.click("#go-albums");
  await page.waitForTimeout(300);
  await page.click("#shows");
  for (const words of ["Genres", "Plays", "How many songs", "Release date"]) {
    await page.locator("#shows-menu .menu-part").nth(1).getByText(words, { exact: true }).click();
  }
  await page.keyboard.press("Escape");
  await shot(page, "albums-facts");
  await page.reload();
  await page.waitForTimeout(500);
  is("what lists show is kept for the next time", await page.locator("#view .card .is-album-genres").first().isVisible());
  await page.click("#go-artists");
  await page.waitForTimeout(300);
  await shot(page, "artists");
  await page.close();

  page = await open({ width: 800, height: 700 });
  await page.click("#go-settings");
  is("a narrow window shows the settings too", await shown(page, "settings"));
  await shot(page, "settings-narrow");
  await page.close();
};
