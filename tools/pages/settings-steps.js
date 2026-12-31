// The Settings (app/ui/settings.js): the changelog on top, the search over them, every setting, and the Log. Called at the
// end of steps.js. What a setting does is tried where it belongs: the tabs, Now playing, the playlists.
"use strict";
module.exports = async ({ part, open, is, shot }) => {
  if (!part("settings")) return;
  const page = await open({ width: 1280, height: 720 }, "");
  const see = (what, given) => page.evaluate(what, given);
  const until = (what, given) => page.waitForFunction(what, given, { timeout: 5000 }).then(() => true, () => false);
  const names = () => see(() => [...document.querySelectorAll("#settings-groups .set-row")].filter((row) => row.offsetParent).map((row) => row.querySelector(".set-name").textContent));
  await page.click("#go-settings");
  await page.waitForTimeout(300);
  await shot(page, "settings-top");

  // The changelog.
  is("the newest update stands on top in one line, and the settings start under it", await see(() => {
    const [drop] = CHANGES, line = byId("drop-open"), box = byId("drops").getBoundingClientRect();
    return line.querySelector(".drop-figure").textContent === String(drop.update) && line.textContent.includes(`Version ${drop.version}`) && line.querySelector(".drop-title").textContent === drop.name &&
      box.top < 200 && box.height < 110 && byId("drops-whole").hidden && document.querySelector(".set-row").getBoundingClientRect().bottom < innerHeight;
  }));
  await page.click("#drop-open");
  is("a press opens it to what is in it", await see(() => {
    const [drop] = CHANGES, words = byId("drop-words");
    return !byId("drops-whole").hidden && byId("drop-open").getAttribute("aria-expanded") === "true" && [...words.querySelectorAll("li")].map((line) => line.textContent).join("|") === [...drop.new, ...drop.better].join("|");
  }));
  await page.waitForTimeout(700);
  await shot(page, "settings-changelog");
  is("under it are the four before, closed", await see(() => [...document.querySelectorAll(".drop-before")].filter((row) => row.offsetParent).map((row) => row.querySelector(".drop-which").textContent).join() === CHANGES.slice(1, 5).map((drop) => drop.update).join() && !document.querySelector(".drop-before[open]")));
  await page.locator(".drop-before summary").first().click();
  is("a press on one says what was in it", await see(() => document.querySelector(".drop-before[open] li").offsetHeight > 0 && document.querySelector(".drop-before[open] li").textContent === [...CHANGES[1].new, ...CHANGES[1].better][0]));
  await page.click("#drops-all");
  is("and the key shows all of them", await see(() => [...document.querySelectorAll(".drop-before")].every((row) => row.offsetParent) && document.querySelectorAll(".drop-before").length === CHANGES.length - 1 && byId("drops-all").hidden));

  await page.click("#drop-open");
  is("another press closes it", await see(() => byId("drops-whole").hidden && byId("drops").getBoundingClientRect().height < 110));

  // Every setting is built the same way.
  is("every setting has a name, a line that says what it does, and something to set it with", await see(() => {
    const rows = [...document.querySelectorAll("#settings-groups .set-row:not([hidden])")];
    return rows.length === theSettings().flatMap((group) => group.rows).filter(({ only }) => !only || only()).length && rows.every((row) => {
      const key = row.querySelector("input, select, button, [role=group]");
      return row.querySelector(".set-name").textContent && row.querySelector(".set-what").textContent.length > 12 && key && row.querySelector("[aria-labelledby]") && byId(row.querySelector("[aria-labelledby]").getAttribute("aria-labelledby"));
    });
  }));
  is("no two have the same name", new Set(await names()).size === (await names()).length);
  is("and none is wider than its room", await see(() => [...document.querySelectorAll("#settings-groups .set-row")].every((row) => row.scrollWidth <= row.clientWidth + 1)));

  // The list of the parts.
  await page.locator("#settings-index button", { hasText: "Lists" }).click();
  is("a press in the list at the left goes to that part, and marks it", await until(() => {
    const part = document.querySelector('.set-group[aria-label="Lists"]').getBoundingClientRect();
    return part.top > 0 && part.top < innerHeight / 2 && document.querySelector("#settings-index .is-on")?.textContent === "Lists";
  }));

  // The search, over the settings alone.
  const find = async (words) => {
    await page.fill("#settings-search", words);
    await page.waitForTimeout(80);
  };
  await find("mix");
  is("a search shows the settings that say it, marked, and no changelog", (await names()).includes("Mix songs into each other") && await see(() => byId("drops").hidden && document.querySelector("#set-mix-songs mark").textContent === "Mix"));
  await shot(page, "settings-search");
  for (const [words, name] of [["crossfade", "Mix songs into each other"], ["romaji", "How they sound"], ["speakers", "Plays through"], ["screensaver", "Comes by itself"], ["TOKEN", "GitHub key"], ["bpm list", "Songs show"], ["sample rate", "Mix songs into each other"]]) {
    await find(words);
    is(`"${words}" finds "${name}"`, (await names()).includes(name));
  }
  await find("undertow");
  is("a song is not found here, and it says where to look", !(await names()).length && await page.locator("#settings-none").isVisible() && await see(() => byId("settings-groups").offsetHeight === 0 || ![...document.querySelectorAll(".set-title")].some((one) => one.offsetParent)));
  await find("(*[");
  is("signs are only signs", !(await names()).length);
  await page.keyboard.press("Escape");
  is("Esc empties the search first", await see(() => !byId("settings").hidden && byId("settings-search").value === "" && !byId("drops").hidden) && (await names()).length > 20);
  await find("keep playing");
  const was = await see(() => autoplay.on);
  await page.locator("#set-keep-playing").click();
  is("what is found can be set there", await until((was) => autoplay.on === !was && byId("keep-playing").checked === !was, was));

  await find("translation");
  is("English under the lyrics has its switch, and it is the key above the lyrics too", (await names()).join() === "In English" && await see(() => UNDER.english.on && byId("lyric-english").checked));
  await page.locator("#set-lyric-english").click();
  is("switched off it stays off for the next time", await until(() => !UNDER.english.on && !byId("lyric-english").checked && localStorage.getItem("now-english") === "off" && byId("words").classList.contains("no-english") && !byId("words").classList.contains("no-sounds")));

  // The Log.
  await page.locator("#settings-tabs button", { hasText: "Log" }).click();
  is("the Log has what happened, from top to bottom of the window", await page.locator("#log").isVisible() && (await page.locator("#log").innerText()).includes("sound out") && await see(() => byId("settings-all").hidden && byId("log").getBoundingClientRect().bottom <= innerHeight && byId("log").getBoundingClientRect().height > 250));
  await shot(page, "settings-log");
  await see(() => (window.COPIED = "", Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText: async (words) => void (window.COPIED = words) } })));
  await page.click("#log-copy");
  is("one key copies all of it", await until(() => window.COPIED.includes("sound out") && byId("log-copy").textContent === "Copied"));
  await page.fill("#settings-search", "logo");
  is("a search from there goes to the settings", (await names()).join() === "The artist's logo,The opening" && await see(() => byId("settings-log").hidden));
  // The words go, then the field is left, then the settings.
  for (let presses = 0; presses < 3; presses += 1) await page.keyboard.press("Escape");
  is("and Esc once more goes back to where you were", await see(() => byId("settings").hidden && !byId("library").hidden));

  // Smaller windows.
  for (const [width, height] of [[900, 600], [1440, 900], [2560, 1300]]) {
    await page.setViewportSize({ width, height });
    await page.click("#go-settings");
    await page.waitForTimeout(200);
    is(`at ${width} by ${height} nothing is cut off, and the search is at the right`, await see(() => {
      const box = byId("settings"), field = byId("settings-search").getBoundingClientRect(), tabs = byId("settings-tabs").getBoundingClientRect();
      return box.scrollWidth <= box.clientWidth + 1 && Math.abs(field.right - tabs.right) < 2 && field.width < tabs.width / 2 && document.documentElement.scrollWidth <= innerWidth;
    }));
    await shot(page, `settings-${width}`);
    await page.click("#go-settings");
  }
  await page.click("#go-settings");
  is("without a connection the tabs and the search are still there", await see(() => {
    const had = document.body.classList.contains("offline");
    document.body.classList.add("offline");
    const there = byId("settings-tabs").checkVisibility() && byId("settings-search").checkVisibility() && byId("settings-tabs").querySelectorAll(".past-view").length === 3;
    document.body.classList.toggle("offline", had);
    return there;
  }));
  await page.close();
};
