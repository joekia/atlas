// What a press in the Inbox came to, where something else went on meanwhile: a folder that is two things, one that became
// another while the question stood, the same failure twice, and what stands on a card of Fixes (app/ui/inbox.js,
// inbox-page.js and fixes.js). Called at the end of steps.js, and cut into parts as it is.
"use strict";
module.exports = async ({ part, open, is, shot }) => {
  if (!part("presses")) return;
  const page = await open({ width: 1280, height: 860 });
  const see = (what, given) => page.evaluate(what, given);
  const until = (what, given, timeout = 9000) => page.waitForFunction(what, given, { timeout }).then(() => true, () => false);
  const told = (name) => see((name) => window.FAKE_ASKED.filter(([one]) => one === name).map(([, { what }]) => what), name);
  const tab = (name) => page.locator(`.box-head [data-tab="${name}"]`);
  const yes = (words) => page.locator("#ask button", { hasText: words }).click();

  // A folder with an album that is new, and a part of one that is here.
  await page.click("#go-inbox");
  await until(() => document.querySelectorAll(".tray-card").length === 5);
  await see(async () => {
    window.FAKE_REVIEW = {};
    const one = (await window.__TAURI__.core.invoke("inbox_review", { key: "k4" })).page.albums[0], option = one.options[0];
    const fresh = { ...one, n: 0, name: "Brand New", options: [{ ...option, title: "Brand New", have: [], dup: "skip" }] };
    const old = { ...one, n: 1, name: "Old One", songs: 1, options: [{ ...option, title: "Old One", have: [{ ...option.have[0], title: "Old One", facts: "2012 · 15 songs", more: true, has: "It has this song already", whole: true }], dup: "here" }] };
    window.FAKE_REVIEW = { albums: [fresh, old] };
    return go({ kind: "review", id: "k4" });
  });
  const keys = () => see(() => [...document.querySelectorAll(".tray-review-head .tray-keys button")].map((one) => one.textContent || one.title).join());
  is("a folder with something new in it is not called nothing new, and its first key throws nothing out", await until(() => document.querySelector(".tray-copies")) && !(await see(() => document.querySelector(".tray-copies").textContent.includes("Nothing in this folder is new"))) && (await keys()) === "Import beside it,Throw the folder out" &&
    await see(() => document.querySelector(".tray-ways .is-on").textContent === "Keep both"));
  await see(() => { window.FAKE_REVIEW = { albums: window.FAKE_REVIEW.albums.slice(1) }; traySoon(); });
  is("one in which all is here still is", await until(() => document.querySelector(".tray-copies")?.textContent.includes("Nothing in this folder is new. It can go to the trash.")) && (await keys()) === "Throw it out");

  // Doctor puts it together with others while the question stands.
  await page.locator(".tray-review-head .tray-keys button").first().click();
  await until(() => byId("ask").open);
  await see(() => { window.FAKE_REVIEW = { key: "k9", folder: "All of it", together: 12 }; traySoon(); });
  await until(() => document.querySelector(".tray-review-head").textContent.includes("All of it"));
  await yes("Throw it out");
  is("a folder that became another one while it was asked about stays, and that is said", await until(() => document.querySelector(".tray-review-head .is-wrong:not([hidden])")?.textContent.startsWith("Doctor put this folder together with others meanwhile")) && !(await told("inbox_tell")).length);
  await page.locator(".tray-review-head").getByTitle("Throw the folder out").click();
  await yes("Throw it out");
  is("asked about once more it goes, as the one it is now", await until(() => window.FAKE_ASKED.some(([name]) => name === "inbox_tell")) && JSON.stringify(await told("inbox_tell")) === JSON.stringify([{ key: "k9", act: "out", keys: ["k9"] }]));

  // It fails as before, and so soon that nobody saw Doctor at it.
  const NO = "Couldn't import it: no room on the disk.";
  const shows = (of, words) => until(([of, words]) => { const line = document.querySelector(of); return line && !line.hidden && line.textContent === words; }, [of, words], 6000);
  await see((NO) => { window.FAKE_REVIEW = { failed: NO }; return go({ kind: "review", id: "k5" }); }, NO);
  await shows(".tray-review-head .tray-words > .small:last-child", NO);
  await see(() => { const own = window.__TAURI__.core.invoke; window.__TAURI__.core.invoke = (name, given) => (name === "inbox_tell" ? Promise.resolve({ said: "Importing it…" }) : own(name, given)); });
  await page.locator(".tray-review-head .ma-btn").first().click();
  is("a folder that fails twice for the same reason says it twice", await shows(".tray-review-head .tray-words > .small:last-child", "Importing it…") && await shows(".tray-review-head .tray-words > .small:last-child", NO));
  await see((NO) => {
    window.FAKE_TRAY = { waiting: [{ key: "k1", title: "Paper Lanterns", artist: "Tall Houses", folder: "x", sleeve: null, state: "ready", words: "Ready", facts: "10 songs", percent: 98, doing: "", failed: NO, bundle: null }] };
    return go({ kind: "inbox", tab: "waiting" });
  }, NO);
  await shows(".tray-card .tray-words > .small", NO);
  await page.locator(".tray-card button", { hasText: /^Import$/ }).click();
  is("and so does one on the list", await shows(".tray-card .tray-words > .small", "Importing it…") && await shows(".tray-card .tray-words > .small", NO));
  await see(() => { delete window.FAKE_TRAY; delete window.FAKE_REVIEW; });

  // What else came with the answer to a press.
  const line = (title) => see((title) => [...document.querySelectorAll(".want-row")].find((row) => row.querySelector(".want-title").textContent === title)?.querySelector(".want-line").textContent, title);
  await tab("wanted").click();
  await until(() => document.querySelectorAll(".want-row").length > 3);
  const was = await line("Soft Static");
  await see(async () => {
    const all = (await askWishes()).page.wants;
    window.FAKE_WISHES = { wants: all.map((one) => (one.title === "Soft Static" ? { ...one, line: "Didn't download: nobody has it" } : one)) };
  });
  await page.locator(".want-row", { hasText: "Glass Harbour" }).locator(".want-key").click();
  is("what was taken off the wishlist stays where it was, and so does all else", await until(() => document.querySelector(".want-row.is-off")) && await page.waitForTimeout(500).then(() => line("Soft Static")) === was);
  await tab("waiting").click();
  await tab("wanted").click();
  is("once another tab was open the list is as it is now", await until(() => !document.querySelector(".want-row.is-off")) && (await line("Soft Static")) === "Didn't download: nobody has it");
  await see(() => { window.FAKE_WISHES = { wants: window.FAKE_WISHES.wants.filter((one) => one.title !== "Soft Static") }; });
  await page.locator(".want-row", { hasText: "Soft Static" }).locator(".want-key").click();
  await until(() => document.querySelector(".want-row.is-off"));
  await see(() => go({ kind: "albums", order: "newest" }));
  await until(() => shown && here.kind === "albums");
  await page.waitForTimeout(1200);
  await see(() => back());
  is("and once another page was", await until(() => shown && here.kind === "inbox" && document.querySelector(".want-row") && !document.querySelector(".want-row.is-off")) && (await line("Soft Static")) === undefined);
  await tab("releases").click();
  await until(() => document.querySelectorAll(".wish-lists .wish-card").length > 3);
  await see(async () => {
    const all = (await askWishes()).page.fresh;
    window.FAKE_WISHES = { ...window.FAKE_WISHES, fresh: [{ ...all[0], id: "rg-77", title: "Came Out Today", wanted: null }, ...all] };
  });
  await page.locator(".wish-lists .wish-card .want-key").nth(3).click();
  const first = () => see(() => document.querySelector(".wish-lists .card-title").textContent);
  is("a release that came with a bookmark does not push the others away", await until(() => document.querySelector('.box-head [data-tab="releases"] .ma-data').textContent === "35") && (await first()) !== "Came Out Today");
  await tab("waiting").click();
  await tab("releases").click();
  is("and is there once another tab was open", (await first()) === "Came Out Today");
  await see(() => { delete window.FAKE_WISHES; });

  // Fixes: what Doctor refused, and more than one press on the same card.
  await tab("fixes").click();
  await until(() => document.querySelectorAll(".fix-card").length === 5);
  const card = (title) => page.locator(".fix-card", { has: page.locator(".tray-title", { hasText: title }) });
  const words = (title) => card(title).evaluate((one) => [...one.querySelectorAll(":scope > :not(.fix-body, .box-light), .fix-said > *")].filter((each) => !each.classList.contains("fix-said") && each.checkVisibility()).map((each) => each.textContent).join(" / "));
  const REFUSED = "Cover Art Archive has no front cover for this release.";
  await see((why) => { window.FAKE_NO_TELL = why; window.FAKE_FIXES = { busy: true }; traySoon(); }, REFUSED);
  await page.waitForTimeout(2500);
  await card("A Very Long Album Title").locator("button", { hasText: "Get one" }).click();
  await page.waitForTimeout(5000);
  is("what Doctor refused stands there until the next press, also while it is busy", (await words("A Very Long Album Title")) === REFUSED && await card("A Very Long Album Title").locator(".is-wrong").isVisible());
  await see(() => { delete window.FAKE_NO_TELL; });
  await card("A Very Long Album Title").locator("button", { hasText: "Get one" }).click();
  is("and is gone with that", await until(() => ![...document.querySelectorAll(".fix-card .is-wrong")].some((one) => one.checkVisibility())) && (await words("A Very Long Album Title")) === "Done.");
  const FINE = "Marked as fine — it won't be flagged again.";
  await card("Paper Lanterns").locator(".fix-wrong").nth(1).getByText("Fine", { exact: true }).click();
  await until(() => document.querySelectorAll(".fix-card")[0].querySelectorAll(".fix-wrong").length === 1);
  await see((why) => { window.FAKE_NO_TELL = why; }, REFUSED);
  await card("Paper Lanterns").locator("button", { hasText: "Get a clean copy" }).click();
  is("a second press on a card leaves the first one its Undo, and says what became of itself under it", await until(() => document.querySelector(".fix-card .is-wrong")) && (await words("Paper Lanterns")) === `${FINE} / Undo / ${REFUSED}`);
  await shot(page, "presses-fixes");
  await see(() => { delete window.FAKE_NO_TELL; });
  await card("Paper Lanterns").locator("button", { hasText: "It's fine" }).click();
  is("each press that can be taken back is, the last one first", await until(() => document.querySelector(".fix-card").classList.contains("is-gone")) && (await words("Paper Lanterns")) === "Marked as fine. If a file changes, Doctor checks it again. / Undo");
  await card("Paper Lanterns").locator(".fix-said button").click();
  is("then the one before it has its Undo again", await until(() => !document.querySelector(".fix-card").classList.contains("is-gone")) && (await words("Paper Lanterns")) === `${FINE} / Undo`);
  await card("Paper Lanterns").locator(".fix-said button").click();
  is("until nothing is left to take back", await until(() => !document.querySelector(".fix-card .fix-said").checkVisibility()) && JSON.stringify((await told("fixes_tell")).slice(-2)) === JSON.stringify([{ act: "unfine", keys: ["inc:1"] }, { act: "unfine", keys: ["inc:1"] }]));
  await page.close();
};
