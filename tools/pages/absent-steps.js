// Songs of an imported playlist that are not in the library yet (app/ui/absent.js).
// Called at the end of steps.js, and cut into parts as it is.
"use strict";
module.exports = async ({ part, open, is, shot }) => {
  if (!part("absent")) return;
  const page = await open({ width: 1280, height: 800 }, "", true);
  const until = (what, of) => page.waitForFunction(what, of, { timeout: 5000 }).then(() => true, () => false);
  const asked = (name) => page.evaluate((wanted) => window.FAKE_ASKED.filter(([one]) => one === wanted).map(([, what]) => what), name);
  // The list from top to bottom: a song's number, or what is not here and how it stands.
  const order = () => page.evaluate(() => [...document.querySelectorAll("#view .tracks > *")].map((row) => (row.matches(".track") ? row.querySelector(".track-number").textContent : `${row.querySelector(".absent-title").textContent}: ${row.querySelector(".absent-how").innerText.trim().toLowerCase() || "-"}`)));
  const row = (title) => page.locator("#view .absent", { hasText: title });
  await page.evaluate(() => {
    const one = (after, title, more = {}) => ({ after, title, artist: "Aphex Twin", album: "Drukqs", seconds: 126, wanted: null, line: "", more: "", stands: "", far: null, retry: null, again: { kind: "song", title, artist: "Aphex Twin", album: "Drukqs", source: "playlists", note: "From your Spotify playlist “Late night”" }, ...more });
    window.FAKE_ABSENT = { id: "spotify-X", source: "Spotify", songs: [
      one(0, "Avril 14th", { wanted: "w-1", line: "Waits in your Inbox", stands: "here" }),
      one(2, "QKThr", { wanted: "w-2", line: "No files came through", more: "No files came through. The other user most likely refused them", stands: "wrong", retry: "w-2" }),
      one(2, "Beetles", { wanted: "w-3", line: "Downloading 40%", stands: "moving", far: 0.4 }),
      one(4, "Hy A Scullyas Lyf Adhagrow And Quite A Bit More Of A Name Than There Is Room For"),
      one(8, "Meltphace 6"),
      one(8, "Jynweythek", { line: "Its album: queued in slskd", stands: "moving" }),
    ] };
  });
  await page.click("#go-playlists");
  await page.locator("#view").getByText("Late night").click();
  is("what is not here stands where it belongs", await until(() => document.querySelectorAll("#view .absent").length === 6)
    && JSON.stringify((await order()).map((one) => one.split(":")[0].slice(0, 12))) === JSON.stringify(["Avril 14th", "1", "2", "QKThr", "Beetles", "3", "4", "Hy A Scullya", "5", "6", "7", "8", "Meltphace 6", "Jynweythek"]));
  is("and says how it stands, or can be got", (await order()).filter((one) => one.includes(":")).map((one) => one.slice(one.indexOf(":") + 2)).join("|") === "waits in your inbox|no files came through|downloading 40%|get it|get it|its album: queued in slskd");
  is("the playlist says how many", (await page.locator("#view .about .ma-data").first().innerText()).includes("6 not here yet") && await page.locator("#view .absent-told").getByText("6 songs are not here yet.").isVisible());
  is("only what did not come can be looked for again", (await page.locator('#view .absent button[aria-label^="Have deepcrate look once more"]').count()) === 1);
  is("an album that is wanted is not taken off from here", (await row("Jynweythek").locator("button").count()) === 0 && (await row("Beetles").locator("button.is-on").count()) === 1);
  const fits = () => page.evaluate(() => {
    const found = [];
    if (view.scrollWidth > view.clientWidth) found.push(`the page is ${view.scrollWidth} wide in ${view.clientWidth}`);
    for (const one of document.querySelectorAll("#view .absent")) {
      const box = one.getBoundingClientRect(), all = [...one.querySelectorAll(".absent-title, .absent-artist, .absent-line, button")].filter((it) => !it.closest(".absent-line") || it.matches(".absent-line")).map((it) => [it, it.getBoundingClientRect()]).filter(([, at]) => at.width);
      for (const [nth, [it, at]] of all.entries()) {
        if (at.right > box.right + 1 || at.left < box.left - 1) found.push(`${it.className} hangs out`);
        for (const [other, its] of all.slice(nth + 1)) if (at.left < its.right - 1 && its.left < at.right - 1) found.push(`${it.className} lies over ${other.className}`);
      }
    }
    const [song, away] = [document.querySelector("#view .track .track-artist"), document.querySelector("#view .absent-artist")].map((it) => it.getBoundingClientRect().left);
    if (innerWidth >= 1280 && Math.abs(song - away) > 12) found.push(`the artists stand at ${song} and ${away}`);
    return found.join(", ");
  });
  const clean = async (name) => { const wrong = await fits(); if (wrong) console.log(`     ${wrong}`); is(name, !wrong); };
  await clean("nothing hangs out or lies over something else, and the columns are the songs' own");
  await shot(page, "absent");

  // Only the songs that are here are played.
  await page.locator("#view .track .track-title").first().click();
  is("a press on a song plays the ones that are here", (await asked("queue_play")).pop().songs.length === 8);
  await row("Meltphace 6").locator(".absent-title").click();
  is("one that is not here plays nothing", (await asked("queue_play")).length === 1);

  // Moving a song past them, in the middle of the page: near an end of it the page scrolls on under the hand.
  await page.evaluate(() => document.querySelectorAll("#view .grip")[1].scrollIntoView({ block: "center" }));
  const grip = async (n) => page.locator("#view .grip").nth(n).boundingBox();
  const [from, to] = [await grip(0), await grip(2)];
  await page.mouse.move(from.x + 10, from.y + 8);
  await page.mouse.down();
  await page.mouse.move(to.x + 10, to.y - 30, { steps: 4 });
  await page.mouse.move(to.x + 10, to.y + to.height, { steps: 4 });
  await page.mouse.up();
  await page.waitForTimeout(250);
  const [moved] = (await asked("playlist_places")).pop().songs;
  is(`a song is pulled past them to where the line is (${JSON.stringify(moved)})`, moved.at === 1 && moved.to === 3);

  // One is got, and taken off again.
  await row("Hy A Scullyas").getByRole("button", { name: /^Get it/ }).click();
  is("Get it puts it on the wishlist", await until(() => /On its way to deepcrate/.test([...document.querySelectorAll("#view .absent")].find((one) => /Hy A/.test(one.textContent)).textContent)) && (await asked("want_add")).pop().what.album === "Drukqs");
  is("with one left there is no key for all", (await page.locator("#view .absent-told button").count()) === 0);
  await row("Hy A Scullyas").locator("button.is-on").click();
  is("the bookmark takes it off", await until(() => document.querySelectorAll('#view .absent button[aria-label^="Get it"]').length === 2));

  // All of them.
  const all = page.locator("#view .absent-told button");
  is("one key gets the ones nobody looks for", (await all.innerText()).trim().toLowerCase() === "get the other 2");
  await all.click();
  is("they are on the wishlist then, and it can be undone", await until(() => /^2 songs went on your wishlist/.test(document.querySelector("#view .absent-told").textContent) && !document.querySelector('#view .absent button[aria-label^="Get it"]')) && (await asked("want_all")).pop().list === "spotify-X");
  await shot(page, "absent-all");
  await all.click();
  is("Undo takes those off, and no others", await until(() => document.querySelectorAll('#view .absent button[aria-label^="Get it"]').length === 2) && (await asked("want_none")).pop().ids.length === 2 && (await page.locator("#view .absent button.is-on").count()) === 3);
  await page.evaluate(() => { window.FAKE_NO_WANT = "Atlas can't be reached: it took too long to answer."; });
  await row("Meltphace 6").getByRole("button", { name: /^Get it/ }).click();
  is("a refusal is said, and nothing changes", await until(() => /took too long/.test(byId("library-said").textContent)) && await row("Meltphace 6").getByRole("button", { name: /^Get it/ }).isEnabled());
  await page.evaluate(() => { window.FAKE_NO_WANT = null; });
  await row("QKThr").locator('button[aria-label^="Have deepcrate"]').click();
  is("deepcrate looks once more for one that did not come", await until(() => window.FAKE_ASKED.some(([one, what]) => one === "want_again" && what.id === "w-2")));

  // Hidden, and shown again.
  await page.click("#shows");
  await page.locator("#shows-menu").getByText("Songs that are not here yet").click();
  is("they can be hidden under Show, and it is kept", (await page.locator("#view .absent").first().isHidden()) && (await page.evaluate(() => localStorage.getItem("absent-songs"))) === "hidden");
  await page.locator("#shows-menu").getByText("Songs that are not here yet").click();
  is("and shown again", await page.locator("#view .absent").first().isVisible());
  await page.keyboard.press("Escape");

  // A narrow window, and one with only what is not here.
  await page.setViewportSize({ width: 860, height: 700 });
  await page.waitForTimeout(250);
  await clean("in a narrow window too");
  await shot(page, "absent-860");
  await page.setViewportSize({ width: 1280, height: 800 });
  await row("Avril 14th").getByText("Waits in your Inbox").click();
  is("one in the Inbox leads there", await until(() => here.kind === "inbox"));
  await page.evaluate(() => go({ kind: "playlist", id: "pl-1" }));
  await page.waitForTimeout(250);
  await page.click("#shows");
  is("a playlist that misses nothing has neither rows nor a switch for it", (await page.locator("#view .absent, #view .absent-told").count()) === 0 && (await page.locator("#shows-menu").getByText("not here yet").count()) === 0);
  await page.close();
};
