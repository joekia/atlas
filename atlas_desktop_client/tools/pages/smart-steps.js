// Smart playlists: the editor (app/ui/smart.js), and what a playlist's page says of its rules.
// Called at the end of steps.js, and cut into parts as it is.
"use strict";
module.exports = async ({ part, open, is, shot }) => {
  if (!part("smart")) return;
  const page = await open({ width: 1280, height: 800 }, "", true);
  const until = (what, of) => page.waitForFunction(what, of, { timeout: 5000 }).then(() => true, () => false);
  const lastAsked = (name) => page.evaluate((wanted) => (window.FAKE_ASKED.filter(([one]) => one === wanted).pop() || [])[1], name);
  const sent = () => lastAsked("rules_try").then((it) => it && JSON.stringify(it.draft.rules.map(({ field, way, values }) => [field, way, ...values])));
  // Waits until what is on show answers these rules.
  const tried = async (rules) => {
    for (let go = 0; go < 60; go += 1) {
      if ((await sent()) === JSON.stringify(rules) && (await page.evaluate(() => !document.querySelector("#view .is-asking")))) return true;
      await page.waitForTimeout(50);
    }
    console.log(`     asked for ${await sent()}`);
    return false;
  };
  const key = (name) => page.locator("#view button", { hasText: new RegExp(`^\\s*${name}\\s*$`) }).or(page.locator(`#view button[title="${name}"]`)).first();
  const rows = () => page.evaluate(() => [...document.querySelectorAll(".smart-rule")].map((row) => [row.querySelector(".smart-about").textContent, row.querySelector(".smart-pick")?.selectedOptions[0].textContent, ...[...row.querySelectorAll(".smart-chip, .smart-values .smart-number")].map((one) => (one.matches("input") ? one.value : one.textContent))].join(" ")).join("|"));
  // What hangs out of the page, lies over something else, or can't be read.
  const wrongWith = () => page.evaluate(() => {
    const found = [], box = view.getBoundingClientRect();
    if (view.scrollWidth > view.clientWidth) found.push(`the page is ${view.scrollWidth} wide in ${view.clientWidth}`);
    for (const row of document.querySelectorAll(".smart-rule, .smart-order, .smart-keys")) {
      const all = [...row.querySelectorAll(".smart-about, select, input, button, .body")].filter((one) => one.checkVisibility() && !one.closest(".menu")).map((one) => [one, one.getBoundingClientRect()]);
      for (const [nth, [one, at]] of all.entries()) {
        if (at.right > box.right + 1 || at.left < box.left - 1) found.push(`${one.className} hangs out`);
        for (const [other, its] of all.slice(nth + 1)) if (at.left < its.right - 1 && its.left < at.right - 1 && at.top < its.bottom - 1 && its.top < at.bottom - 1) found.push(`${one.className} lies over ${other.className}`);
      }
    }
    return found.join("; ");
  });

  await page.click("#go-playlists");
  await until(() => document.querySelector("#view .grid"));
  await key("New smart playlist").click();
  is("Playlists leads to the editor, with nothing but examples and a key to add a rule", await until(() => here.kind === "smart" && document.querySelectorAll(".vibe-try").length === 5) && await page.evaluate(() => !document.querySelector(".smart-rule") && document.querySelector(".smart-order").hidden && document.querySelector(".smart-which").hidden && !window.FAKE_ASKED.some(([name]) => name === "rules_try") && byId("go-playlists").classList.contains("is-on")));
  await shot(page, "smart-new");
  await key("Make the playlist").click();
  is("without a rule there is nothing to make, and it says so", await until(() => byId("library-said").textContent === "Add a rule first."));

  await key("Add a rule").click();
  is("the rules there can be are under four heads", await page.evaluate(() => [...document.querySelectorAll(".smart-fields .ma-label")].map((one) => one.textContent).join() === "The song,Your listening,The library,The file" && document.querySelectorAll(".smart-fields .chain-name").length === 20));
  is("the whole list is on the page", await page.evaluate(() => { const menu = document.querySelector(".smart-fields").getBoundingClientRect(), box = view.getBoundingClientRect(); return menu.right <= box.right && menu.left >= box.left - 1; }));
  await page.waitForTimeout(500);
  await shot(page, "smart-fields");
  await page.keyboard.press("Escape");
  is("Esc closes it", await page.evaluate(() => !document.querySelector(".smart-menu") && document.activeElement.textContent === "Add a rule"));
  await key("Add a rule").click();
  await key("Genre").click();
  is("a rule is added, and the genres of the library are there to pick from", await until(() => document.querySelectorAll(".smart-offers .chain-name").length === 9 && document.activeElement.matches(".smart-type")) && (await lastAsked("rules_offer")).about === "genre");
  await page.waitForTimeout(400);
  await shot(page, "smart-offers");
  await page.evaluate(() => { window.HO = [...document.querySelectorAll(".smart-offers .chain-name-words")].map((one) => one.textContent).filter((words) => /ho/i.test(words)); });
  await page.keyboard.type("ho");
  is("what is typed leaves the ones that have it", await until(() => [...document.querySelectorAll(".smart-offers .chain-name-words")].map((one) => one.textContent).join() === window.HO.join()));
  await page.keyboard.press("Enter");
  is("Enter takes the first", await tried([["genre", "is", "House"]]) && (await rows()) === "Genre is House");
  is("and the list stays for another one, without the one that was taken", await until(() => document.querySelectorAll(".smart-offers .chain-name").length === 8 && document.activeElement.matches(".smart-type") && document.activeElement.value === ""));
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  is("the arrows walk through the list", await tried([["genre", "is", "House", "Ambient"]]) && (await page.locator(".smart-values").innerText()).replace(/\s+/g, " ").startsWith("House or Ambient"));
  await page.locator(".smart-most").click();
  is("a press elsewhere closes it", await page.evaluate(() => !document.querySelector(".smart-menu")));
  is("the songs that fit stand under the rules, with how many and how long", await page.evaluate(() => document.querySelector(".smart .ma-data").textContent === "220 songs  //  14 h 7 min" && document.querySelectorAll(".vibe-body .track").length === 100 && document.querySelector(".vibe-body > .ma-label").textContent === "The first 100 of 220 songs that fit now" && document.querySelectorAll(".smart .mix-covers img").length === 4) || (console.log(`     ${await page.evaluate(() => JSON.stringify([document.querySelector(".smart .ma-data").textContent, document.querySelectorAll(".vibe-body .track").length, document.querySelector(".vibe-body > .ma-label").textContent, document.querySelectorAll(".smart .mix-covers img").length, document.querySelector(".smart .vibe-words").placeholder]))}`), false));
  is("until it is given a name, it is called after its rules", await page.evaluate(() => document.querySelector(".smart .vibe-words").placeholder === "Genre House or Ambient" && document.querySelector(".smart .vibe-words").value === ""));

  await key("Add a rule").click();
  await key("Loved").click();
  is("a rule with nothing to fill in counts at once", await tried([["genre", "is", "House", "Ambient"], ["loved", "yes"]]) && await page.evaluate(() => !document.querySelector(".smart-which").hidden));
  await key("Add a rule").click();
  await key("Year").click();
  is("one that is still empty does not", await until(() => window.FAKE_ASKED.filter(([name]) => name === "rules_try").pop()[1].draft.rules.length === 3 && document.querySelector(".smart-rule.is-open .smart-about")?.textContent === "Year") && await until(() => document.querySelector(".smart .ma-data").textContent.startsWith("140 songs")));
  await page.keyboard.type("1990");
  await page.keyboard.press("Tab");
  await page.keyboard.type("nine");
  is("what is wrong with a rule is said under it", await until(() => [...document.querySelectorAll(".smart-rule")][2].querySelector(".smart-wrong").textContent === "That isn't a number it can go by."));
  await page.keyboard.press("Meta+A");
  await page.evaluate(() => document.activeElement.select());
  await page.keyboard.type("1999");
  is("and gone when it is put right", await tried([["genre", "is", "House", "Ambient"], ["loved", "yes"], ["year", "intherange", "1990", "1999"]]) && await until(() => ![...document.querySelectorAll(".smart-wrong")].some((one) => one.textContent)));
  await key("Add a rule").click();
  await key("Last played").click();
  await page.locator(".smart-rule").nth(3).locator(".smart-pick").first().selectOption({ label: "not in the last" });
  await page.locator(".smart-rule").nth(3).locator(".smart-number").fill("6");
  is("a stretch of time has a number and its unit", await tried([["genre", "is", "House", "Ambient"], ["loved", "yes"], ["year", "intherange", "1990", "1999"], ["lastplayed", "notinthelast", "6", "months"]]) && (await rows()).endsWith("Last played not in the last 6"));
  await page.mouse.move(5, 5);
  await page.waitForTimeout(400);
  is("nothing lies over something else", (await wrongWith()) === "");
  // All of it in one picture.
  await page.setViewportSize({ width: 1280, height: 1080 });
  await page.evaluate(() => { document.activeElement.blur(); for (let one = document.querySelector(".smart-rules"); one; one = one.parentElement) one.scrollTop = 0; });
  await page.waitForTimeout(300);
  await shot(page, "smart-rules");
  await page.setViewportSize({ width: 1280, height: 800 });

  await key("Any").click();
  is("one rule that fits can be enough", await until(() => window.FAKE_ASKED.filter(([name]) => name === "rules_try").pop()[1].draft.any === true) && await key("Any").getAttribute("aria-pressed") === "true" && await key("All").getAttribute("aria-pressed") === "false");
  await key("All").click();
  await page.locator(".smart-rule").nth(1).getByRole("button", { name: "Take this rule out" }).click();
  await page.locator(".smart-chip").nth(1).click();
  is("a rule goes with a press, and so does one of its genres", await tried([["genre", "is", "House"], ["year", "intherange", "1990", "1999"], ["lastplayed", "notinthelast", "6", "months"]]));
  await page.keyboard.press("Escape");
  await page.locator(".smart-rule").nth(1).locator(".smart-pick").selectOption({ label: "after" });
  is("another way to say it keeps the number", await tried([["genre", "is", "House"], ["year", "gt", "1990"], ["lastplayed", "notinthelast", "6", "months"]]));
  await key("Add a rule").click();
  await key("Title").click();
  await page.keyboard.type("live at");
  await page.locator(".smart-order .smart-number").fill("30");
  is("words are taken when the field is left", await tried([["genre", "is", "House"], ["year", "gt", "1990"], ["lastplayed", "notinthelast", "6", "months"], ["title", "contains", "live at"]]) && await until(() => document.querySelector(".smart .ma-data").textContent.startsWith("0 songs")) && (await page.locator(".smart .vibe-told").innerText()) === "No song fits right now. It fills once one does.");
  await page.locator(".smart-rule").nth(3).getByRole("button", { name: "Take this rule out" }).click();
  await page.locator(".smart-order .smart-pick").selectOption({ label: "Most played first" });
  is("the order and how many songs go along", await until(() => { const { draft } = window.FAKE_ASKED.filter(([name]) => name === "rules_try").pop()[1]; return draft.sort === "-playcount" && draft.limit === "30"; }) && await until(() => document.querySelectorAll(".vibe-body .track").length === 30) && await page.evaluate(() => document.querySelector(".vibe-body > .ma-label").textContent === "The songs that fit now" && [...document.querySelectorAll(".smart-order .small")].every((one) => one.hidden)));

  // Listening before it is kept, and coming back to it.
  await page.locator(".vibe-body .track-title").nth(2).click();
  is("a press on a song plays all of them from there", await until(() => window.FAKE_ASKED.some(([name]) => name === "queue_play")) && await lastAsked("queue_play").then((it) => it.songs.length === 30 && it.at === 2 && it.from === null));
  await page.click("#go-library");
  await until(() => here.kind === "library" && document.querySelector("#view .grid"));
  await page.click("#back");
  is("Back finds the rules as they were", await until(() => here.kind === "smart") && (await rows()) === "Genre is House|Year after 1990|Last played not in the last 6");

  // Making it.
  await page.evaluate(() => { window.FAKE_SAVE_FAILS = "Navidrome didn't take these rules. Nothing was changed."; });
  await page.locator(".smart .vibe-words").fill("Forgotten  house");
  await key("Make the playlist").click();
  is("why it can't be made is said, and the rules stay", await until(() => [byId("library-said"), document.querySelector(".several-said")].some((said) => said?.textContent.startsWith("Navidrome didn't take"))) && await page.evaluate(() => here.kind === "smart" && document.querySelectorAll(".smart-rule").length === 3));
  await page.evaluate(() => { window.FAKE_SAVE_FAILS = ""; });
  await key("Make the playlist").click();
  is("it is made under its name, and its page opens", await until(() => here.kind === "playlist" && document.querySelector("#view h2").textContent === "Forgotten house") && await lastAsked("rules_save").then((it) => it.id === null && it.name === "Forgotten house" && it.was === null && it.folder === null));
  is("which says what fills it", (await page.locator(".smart-told").innerText()).replace(/\s+/g, " ").toLowerCase() === "fills itself with genre house and 1990 and lastplayed 6 months shuffled, at most 30 songs change the rules" || (console.log(`     ${await page.locator(".smart-told").innerText()}`), false));
  await page.waitForTimeout(400);
  await shot(page, "smart-page");
  await page.click("#back");
  is("Back goes to the playlists, where the new one stands", await until(() => here.kind === "playlists" && [...document.querySelectorAll("#view .card-title")].some((one) => one.textContent === "Forgotten house")));

  // Changing it.
  await page.locator("#view .card", { hasText: "Forgotten house" }).click();
  await until(() => document.querySelector(".smart-told"));
  await page.locator("#view .release-actions").getByRole("button", { name: "Edit · Forgotten house" }).click();
  is("the pencil has the rules too", await page.locator("#edit-menu, .edit-menu").getByText("Change the rules").isVisible());
  await page.keyboard.press("Escape");
  await key("Change the rules").click();
  is("the rules open with what is in them, under the name", await until(() => here.kind === "smart" && document.querySelectorAll(".smart-rule").length === 3 && document.querySelectorAll(".vibe-body .track").length === 30) && (await rows()) === "Genre is House|Year after 1990|Last played not in the last 6" && await page.evaluate(() => document.querySelector(".smart .vibe-words").value === "Forgotten house" && document.querySelector(".vibe-tries").hidden));
  await key("Add a rule").click();
  await key("Artist").click();
  await key("Save the changes").click();
  // (at the foot of the page when its top is out of sight: the new rule was brought into view)
  is("one that is not finished is pointed at", await until(() => [byId("library-said"), document.querySelector(".several-said")].some((said) => said?.textContent === "Rule 4 isn't finished. Fill it in or take it out.")) && await until(() => { const row = document.querySelectorAll(".smart-rule")[3], red = getComputedStyle(row.querySelector(".smart-wrong")).color; return getComputedStyle(row.querySelector(".smart-type")).borderTopColor === red; }) || (console.log(`     ${await page.evaluate(() => `${byId("library-said").textContent} / ${document.querySelector(".smart-rules").className} / ${[...document.querySelectorAll(".smart-rule")].map((row) => row.className)} / ${getComputedStyle(document.querySelectorAll(".smart-rule")[3].querySelector(".smart-type")).borderColor}`)}`), false));
  await page.locator(".smart-rule").nth(3).getByRole("button", { name: "Take this rule out" }).click();
  await page.locator(".smart-rule").nth(2).getByRole("button", { name: "Take this rule out" }).click();
  await key("Save the changes").click();
  is("saved, its page is there again with the new rules", await until(() => here.kind === "playlist" && document.querySelectorAll(".smart-part").length === 2) && await lastAsked("rules_save").then((it) => it.id.startsWith("pl-new") && it.was.made.rules.length === 3 && it.draft.rules.length === 2));
  // Its rules can't be read just now. It is not a playlist without any then, and its page says so.
  const readable = (are) => page.evaluate((are) => {
    const { core } = window.__TAURI__;
    core.real = core.real || core.invoke;
    core.invoke = are ? core.real : async (name, ...given) => {
      const got = await core.real(name, ...given);
      if (name !== "playlist" || !got) return got;
      const { rules, ...page } = got.page;
      return { mark: "no rules", page: { ...page, fixed: true, rules_why: "Its rules could not be read just now. Navidrome's address answered with HTTP 502." } };
    };
    return refresh();
  }, are);
  await readable(false);
  is("rules that could not be read are said", await until(() => !document.querySelector(".smart-told") && [...document.querySelectorAll("#view .about > .small")].map((one) => one.textContent).join("|") === "Navidrome fills this one by itself. Its songs can't be changed here.|Its rules could not be read just now. Navidrome's address answered with HTTP 502.") || (console.log(`     ${await page.locator("#view .about").innerText()}`), false));
  await shot(page, "smart-unread");
  await readable(true);
  is("and once they can be they are there", await until(() => document.querySelectorAll(".smart-part").length === 2));
  await page.click("#back");
  is("and Back does not go through the editor", await until(() => here.kind === "playlists"));

  // One made elsewhere, with a rule the editor has no row for, in a folder.
  await page.evaluate(() => go({ kind: "smart", folder: "f-9" }));
  await until(() => document.querySelectorAll(".vibe-try").length === 5);
  await key("Loved, from the 90s, not played in a year").click();
  is("an example fills in its rules", await tried([["loved", "yes"], ["year", "intherange", "1990", "1999"], ["lastplayed", "notinthelast", "1", "years"]]) && (await rows()) === "Loved yes|Year from 1990 1999|Last played not in the last 1" && !(await page.locator(".vibe-tries").isVisible()));
  await page.evaluate(() => { window.FAKE_TRIED = () => ({ count: null, songs: [], why: "One of these rules was made elsewhere and only Navidrome can go by it. Its songs come once you save." }); });
  await page.evaluate(() => {
    here.draft.rules.push({ kept: { is: { rating: 5 } }, words: "rating is 5" });
    const { draft, offered } = here;
    go({ kind: "smart", id: "pl-6", draft, offered, name: "Five stars", was: {} });
  });
  is("a rule made elsewhere is told and kept, and what that means is said", await until(() => document.querySelector(".smart-rule.is-kept .smart-kept")?.textContent === "rating is 5" && document.querySelector(".smart .vibe-told").textContent.startsWith("One of these rules was made elsewhere")) && (await wrongWith()) === "");
  await shot(page, "smart-kept");
  await page.evaluate(() => { window.FAKE_TRIED = null; });

  for (const [width, height] of [[1000, 700], [860, 640]]) {
    await page.setViewportSize({ width, height });
    await page.waitForTimeout(300);
    is(`in a window ${width} wide all of it is there`, (await wrongWith()) === "" || (console.log(`     ${await wrongWith()}`), false));
    await key("Add a rule").click();
    await page.waitForTimeout(400);
    is(`and so is the list of rules`, await page.evaluate(() => { const menu = document.querySelector(".smart-fields").getBoundingClientRect(), box = view.getBoundingClientRect(); return menu.right <= box.right + 1 && menu.width > 200; }));
    await shot(page, `smart-${width}`);
    await page.keyboard.press("Escape");
  }
  await page.setViewportSize({ width: 1280, height: 800 });

  // Without a line the rules stay, and are tried once it is back.
  await page.evaluate(() => { window.FAKE_NO_LINE = true; lineUp = false; here.draft.rules.pop(); document.querySelector(".smart-order .smart-number").value = "12"; document.querySelector(".smart-order .smart-number").dispatchEvent(new Event("input")); });
  is("with no connection it says so", await until(() => document.querySelector(".smart .vibe-told").textContent.startsWith("Navidrome can't be reached")));
  await page.evaluate(() => { window.FAKE_NO_LINE = false; lineUp = true; refresh(); });
  is("and asks again once there is one", await until(() => window.FAKE_ASKED.filter(([name]) => name === "rules_try").pop()[1].draft.limit === "12" && !document.querySelector(".smart .vibe-told").textContent));
  await page.close();
};
