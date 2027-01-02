// The tab with the playlists from Apple Music that wait to be imported (app/ui/imports.js).
// Called at the end of steps.js, and cut into parts as it is.
"use strict";
module.exports = async ({ part, open, whole, is, shot }) => {
  if (!part("imports")) return;
  const page = await open({ width: 1280, height: 800 }, "", true);
  const until = (what, of) => page.waitForFunction(what, of, { timeout: 6000 }).then(() => true, () => false);
  const asked = (name) => page.evaluate((wanted) => window.FAKE_ASKED.filter(([one]) => one === wanted).map(([, what]) => what), name);
  const row = (id) => page.locator(`#view .import[data-id="${id}"]`);
  const names = () => page.evaluate(() => [...document.querySelectorAll("#view .import")].filter((one) => !one.hidden).map((one) => (one.matches(".is-gone") ? "-" : "") + one.dataset.id).join(" "));
  const tab = (name) => page.locator(`#view .list-tabs [data-tab="${name}"]`);
  await page.click("#go-playlists");
  await page.locator("#view .card").first().waitFor();
  is("with nothing to import there are no tabs on Playlists", (await page.locator("#view .list-tabs").count()) === 0);
  await page.evaluate(() => {
    const one = (id, name, line, more = {}) => ({ id, name, here: 12, line, art: null, faces: [], copy: false, stands: "", said: "", ...more });
    window.FAKE_IMPORTS = [
      one("a", "A Playlist With A Name That Is Quite A Bit Longer Than There Is Any Room For In A Row Of This List, However Wide It Gets", ["165 songs", "40 here", "Changed Oct 22, 2023"], { faces: ["al-1", "al-2", "al-3", "al-4"] }),
      one("b", "City Vibes", ["19 songs", "7 here", "Changed Dec 1, 2024"], { faces: ["al-5"] }),
      one("c", "City Vibes", ["7 songs", "7 here", "Changed Feb 3, 2023"], { copy: true, art: "/cover/al-6/400" }),
      one("d", "Clancy World Tour", ["31 songs", "All here", "Changed Oct 2, 2024"], { art: "/sleeve/none/v1", faces: ["al-7"] }),
      one("e", "Clancy World Tour", ["30 songs", "29 here", "Changed Sep 30, 2024"], { copy: true, faces: ["al-8"] }),
      one("f", "Sleep", ["8 songs", "None here yet", "Changed Jan 9, 2022"], { here: 0 }),
      one("g", "TikTok Songs", ["122 songs", "31 here", "Changed Jun 8, 2024"], { faces: ["al-9"] }),
    ];
  });
  await whole(page, "songs");
  await page.click("#go-playlists");
  is("with some there are two, and the one from Apple Music says how many", await until(() => document.querySelectorAll("#view .list-tabs button").length === 2) && /^Playlists\s*7$/i.test((await tab("own").innerText()).trim().replace(/\n/g, " ")) && /^Apple Music\s*7$/i.test((await tab("apple").innerText()).trim().replace(/\n/g, " ")));
  await page.waitForTimeout(250);
  await shot(page, "imports-tabs");
  const at = () => tab("apple").evaluate((one) => { const box = one.getBoundingClientRect(); return [box.left, box.top, box.width, box.height].map(Math.round).join(); });
  const before = await at();
  await tab("apple").click();
  is("the tab lists what waits", await until(() => document.querySelectorAll("#view .import").length === 7) && (await names()) === "a b c d e f g" && (await tab("apple").getAttribute("aria-pressed")) === "true");
  is("Playlists stays the part that is open, and there is no Show key", (await page.locator("#go-playlists").getAttribute("aria-current")) === "page" && await page.locator("#shows").isHidden());
  await page.waitForTimeout(300);
  const after = await at();
  if (after !== before) console.log(`     ${before} and then ${after}`);
  is("the tabs stand where they stood", after === before);
  is("a copy is marked, and only a copy", (await page.locator("#view .import-copy").count()) === 2 && (await row("c").locator(".import-copy").count()) === 1);
  is("the covers: four albums, one, its own, and a letter", (await row("a").locator(".import-cover img").count()) === 4 && (await row("b").locator(".import-cover img").count()) === 1 && (await row("f").locator(".import-cover b").innerText()) === "S");
  const clean = async (name) => {
    const wrong = await page.evaluate(() => {
      const found = [], box = view.getBoundingClientRect();
      if (view.scrollWidth > view.clientWidth) found.push(`the page is ${view.scrollWidth} wide in ${view.clientWidth}`);
      for (const one of document.querySelectorAll("#view .import, #view .import-song, #view .import-head .line")) {
        const all = [...one.children].map((it) => [it, it.getBoundingClientRect()]).filter(([, at]) => at.width);
        for (const [nth, [it, at]] of all.entries()) {
          if (at.right > box.right + 1 || at.left < box.left - 1) found.push(`${it.className} hangs out`);
          for (const [other, its] of all.slice(nth + 1)) if (at.left < its.right - 1 && its.left < at.right - 1 && at.top < its.bottom - 1 && its.top < at.bottom - 1) found.push(`${it.className} lies over ${other.className}`);
        }
      }
      return found.join(", ");
    });
    if (wrong) console.log(`     ${wrong}`);
    is(name, !wrong);
  };
  await clean("nothing hangs out or lies over something else");
  await shot(page, "imports");

  // One is deleted, brought back, and one is imported.
  await row("b").getByRole("button", { name: /^Delete/ }).click();
  is("the trash can deletes one, with Undo in its place", await until(() => document.querySelector('#view .import[data-id="b"]').matches(".is-gone")) && (await asked("imports_delete")).pop().ids.join() === "b" && /6$/.test((await tab("apple").innerText()).trim()));
  await row("b").getByRole("button", { name: /^Undo/ }).click();
  is("Undo brings it back where it was", await until(() => !document.querySelector("#view .import.is-gone")) && (await names()) === "a b c d e f g" && (await asked("imports_back")).pop().ids.join() === "b");
  await row("g").getByRole("button", { name: /^Import/ }).click();
  is("Import says it is on its way, with no keys left", await until(() => /On its way/.test(document.querySelector('#view .import[data-id="g"]').textContent)) && (await row("g").locator("button").count()) === 1 && (await asked("imports_bring")).pop().ids.join() === "g");
  await page.evaluate(() => { window.FAKE_NO_IMPORT = "Atlas can't be reached: it took too long to answer."; });
  await row("f").getByRole("button", { name: /^Import/ }).click();
  is("a refusal is said, and the row stays as it was", await until(() => /took too long/.test(`${byId("library-said").textContent} ${several.said?.words}`)) && await row("f").getByRole("button", { name: /^Import/ }).isEnabled());
  await page.evaluate(() => { window.FAKE_NO_IMPORT = null; said("library-said", "", false); });

  // One opened.
  await row("a").locator(".import-open").click();
  is("a press on one opens it, with what is missing greyed", await until(() => document.querySelectorAll("#view .import-song").length === 12) && (await page.locator("#view .import-song.is-absent").count()) === 4);
  await clean("the opened one is in order");
  await shot(page, "imports-one");
  await page.locator("#view").getByRole("button", { name: /^Delete/ }).click();
  is("deleted there, the tab comes back with its Undo", await until(() => document.querySelector('#view .import[data-id="a"].is-gone')) && (await names()) === "-a b c d e f g");
  await page.evaluate(() => { window.FAKE_IMPORTS.find((one) => one.id === "g").made = true; });
  await page.evaluate(() => refresh(true));
  is("one that is made leaves the tab, and a deleted one keeps its line", await until(() => !document.querySelector('#view .import[data-id="g"]')) && (await names()) === "-a b c d e f");

  // All the copies, then all the rest.
  const key = (name) => page.locator("#view .import-head").getByRole("button", { name });
  await key(/Delete 2 copies/).click();
  is("one key deletes the copies, and one Undo brings them back", await until(() => /2 deleted/.test(document.querySelector("#view .import-head").textContent)) && (await names()) === "-a b d f");
  await shot(page, "imports-copies");
  await key(/Undo/).click();
  is("Undo above", await until(() => !/deleted\./.test(document.querySelector("#view .import-head").textContent)) && (await names()) === "-a b c d e f");
  await page.evaluate(() => { window.FAKE_IMPORTS.find((one) => one.id === "c").copy = false; });
  await key(/Delete 2 copies/).click();
  is("one that is no copy any more by then is not deleted with them", await until(() => document.querySelector('#view .import[data-id="e"]').matches(".is-gone")) && (await asked("imports_delete")).pop().ids.join() === "e" && (await names()) === "-a b c d -e f");
  await page.evaluate(() => { window.FAKE_IMPORTS.find((one) => one.id === "c").copy = true; });
  await row("e").getByRole("button", { name: /^Undo/ }).click();
  is("and what is a copy is asked for again after each change", await until(() => document.querySelectorAll("#view .import-copy").length === 2 && !document.querySelector('#view .import[data-id="e"].is-gone')));
  await key(/Import all 5/).click();
  is("Import all asks first, and says what comes in empty and what is a copy", /Import all 5 playlists\?.*2 are copies of another one\. 1 starts out empty/.test(await page.locator("#ask").innerText()));
  await page.locator("#ask").getByRole("button", { name: /Cancel/ }).click();
  is("Cancel leaves it all", (await asked("imports_bring")).length === 2);
  await row("d").getByRole("button", { name: /^Import/ }).click();
  await until(() => /On its way/.test(document.querySelector('#view .import[data-id="d"]').textContent));
  await key(/Delete all 4/).click();
  is("the trash can above asks with a warning", await page.locator("#ask .is-danger").first().isVisible());
  await page.locator("#ask").getByRole("button", { name: /Delete them/ }).click();
  is("then only what is on its way is left, and it says so", await until(() => /tab goes once/.test(document.querySelector("#view .import-head").textContent)) && /1$/.test((await tab("apple").innerText()).trim()));
  await page.evaluate(() => { window.FAKE_IMPORTS.find((one) => one.id === "d").made = true; });
  await page.evaluate(() => refresh(true));
  is("with nothing left it says that the tab goes", await until(() => /this tab goes away/.test(document.querySelector("#view .import-head").textContent)));
  await page.waitForTimeout(8600);
  is("and it is gone, with the playlists on show", (await page.locator("#view .list-tabs").count()) === 0 && (await page.locator("#view .card").count()) > 0);

  // Narrow, and the way between the two.
  await page.evaluate(() => { window.FAKE_IMPORTS.forEach((one) => Object.assign(one, { off: false, made: false, stands: "", said: "" })); });
  await page.setViewportSize({ width: 860, height: 700 });
  await page.evaluate(() => refresh(true));
  await until(() => document.querySelector("#view .list-tabs"));
  await tab("apple").click();
  await until(() => document.querySelectorAll("#view .import").length === 7);
  await page.waitForTimeout(250);
  await clean("in a narrow window too");
  await shot(page, "imports-860");
  await tab("own").click();
  is("the other tab leads back", await until(() => document.querySelector("#view .card") && !document.querySelector("#view .import")));
  await page.close();
};
