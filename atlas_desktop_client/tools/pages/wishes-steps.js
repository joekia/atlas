// The Inbox's tabs that come from the wishlist: Wanted, Releases and Arrived (app/ui/inbox-page.js, wishes.js). And what is
// missing at the end of an artist's page.
// Called at the end of steps.js, and cut into parts as it is.
"use strict";
module.exports = async ({ part, open, whole, is, shot }) => {
  if (!part("wishes")) return;
  const page = await open({ width: 1280, height: 800 });
  const until = (what, of, timeout = 5000) => page.waitForFunction(what, of, { timeout }).then(() => true, () => false);
  const asked = (what) => page.evaluate((name) => window.FAKE_ASKED.filter(([one]) => one === name).map(([, given]) => given), what);
  const titles = (of) => page.evaluate((which) => [...document.querySelectorAll(`${which} .artist-kind h3`)].filter((one) => one.offsetParent).map((one) => one.textContent).join(), of);
  const tab = (name) => page.locator(`.box-head [data-tab="${name}"]`);
  const onTab = (name) => page.evaluate((which) => [...document.querySelectorAll(".box-head .past-view")].filter((one) => one.classList.contains("is-on")).map((one) => one.dataset.tab).join() === which && [...document.querySelectorAll(".tray > .tray-panel")].filter((one) => !one.hidden).map((one) => one.className).join() === `tray-panel is-${which}`, name);
  const LONG = "A Very Long Album Title That Does Not Fit On One Line";
  const rows = () => page.evaluate(() => ["theirs", "mine", "clean"].map((which) => [...document.querySelectorAll(`.want-side.is-${which} .want-title`)].filter((one) => one.offsetParent).map((one) => one.textContent).join()).join(" | "));
  const settled = async () => {
    await page.mouse.move(5, 500);
    await page.waitForTimeout(700);
  };
  // Nothing hangs out of its card or row.
  const inside = () => page.evaluate(() => [...document.querySelectorAll(".tray-panel:not([hidden]) :is(.wish-out, .wish-card, .box-row)")].filter((one) => one.offsetParent).every((card) => {
    const box = card.getBoundingClientRect();
    return [...card.querySelectorAll(":scope > *:not(.box-light, .wish-undo, .want-far, .tray-far)")].every((one) => one.getBoundingClientRect().right <= box.right + 1 && one.getBoundingClientRect().left >= box.left - 1);
  }));
  is("nothing is said to be new the first time", await until(() => localStorage.getItem("wish-seen") === "1000") && await page.evaluate(() => !byId("go-inbox").classList.contains("has-news")));

  // What is wanted, and what is on its way.
  await page.click("#go-inbox");
  await tab("wanted").click();
  is("Wanted has what is on its way first, then who finds what", await onTab("wanted") && await until(() => document.querySelectorAll(".want-row").length === 6 && document.querySelectorAll(".tray-load").length === 5) &&
    (await titles(".is-wanted")) === "On its way,deepcrate looks for these,Do it myself,Clean copies");
  is("one that is on its way is not on its list as well", (await rows()) === `Low Orbit,Soft Static,${LONG} | Glass Harbour | Cedar & Salt`);
  is("the tab counts all that is wanted, and the downloads nobody had on the list", await page.evaluate(() => document.querySelector('.box-head [data-tab="wanted"] .ma-data').textContent) === "9");
  is("each row says how it stands, with a mark, and most say nothing", await page.evaluate(() => {
    const all = [...document.querySelectorAll(".want-row")].filter((row) => row.offsetParent), by = (title) => all.find((row) => row.querySelector(".want-title").textContent === title), keys = (title) => [...by(title).querySelectorAll(".wish-keys button")].filter((one) => !one.hidden).map((one) => one.title.split(" · ")[0]).join();
    return keys("A Very Long Album Title That Does Not Fit On One Line") === "Have deepcrate look once more,Find it on Soulseek,Do it myself,Take it off your wishlist" && keys("Glass Harbour") === "Find it on Soulseek,Send it to deepcrate,Take it off your wishlist" &&
      by("Glass Harbour").querySelector(".want-line").textContent === "You deleted its download in the Inbox";
  }));
  is("nothing hangs out of its row", await inside());
  is("the keys of all rows are in one line at the right", await page.evaluate(() => new Set([...document.querySelectorAll(".want-row .want-key")].filter((one) => one.offsetParent).map((one) => Math.round(one.getBoundingClientRect().right))).size === 1));
  await settled();
  await shot(page, "inbox-wanted");
  await page.evaluate(() => (byId("library").scrollTop = document.querySelector(".want-lists").offsetTop - 60));
  await settled();
  await shot(page, "inbox-wanted-lists");
  const lowOrbit = page.locator(".want-row", { hasText: "Low Orbit" });
  await lowOrbit.locator(".want-key").click();
  is("a row taken off says so, with a way back", await until(() => document.querySelector(".want-row.is-off .want-line")?.textContent === "Taken off your wishlist"));
  await page.locator(".want-row.is-off .want-key").click();
  is("and the way back puts it on again", await until(() => !document.querySelector(".want-row.is-off")) && (await asked("want_add")).length === 1);
  await page.evaluate(() => (window.WAS_ROW = [...document.querySelectorAll(".want-row")].find((row) => row.querySelector(".want-title").textContent === "Soft Static")));
  await page.locator(".want-row", { hasText: LONG }).locator(".want-over").click();
  is("one can be taken over from deepcrate, and its row goes to the other list", await until(() => document.querySelectorAll(".is-mine .want-row").length === 2) && JSON.stringify(await asked("want_hand_over")) === JSON.stringify([{ id: "w-8", mine: true }]));
  is("the rows that stay are the same ones, not new ones", await page.evaluate(() => window.WAS_ROW.isConnected));
  await page.locator(".want-row", { hasText: "Glass Harbour" }).locator(".want-over").click();
  is("and one can be sent back to deepcrate", await until(() => document.querySelectorAll(".is-mine .want-row").length === 1) && (await asked("want_hand_over"))[1].mine === false);
  await page.locator(".want-row", { hasText: LONG }).locator(".want-over").click();
  await until(() => document.querySelectorAll(".is-mine .want-row").length === 0);
  is("a list with nothing on it says how something gets there", await page.evaluate(() => document.querySelector(".want-side.is-mine > .small").textContent.startsWith("Nothing. The person on a row brings it here")));
  await page.evaluate(() => { window.FAKE_WISHES = { hunting: false }; return refresh(true); });
  is("with deepcrate switched off that is said, and nothing can be handed to it", await until(() => document.querySelector(".is-theirs h3").textContent === "What you want") && await page.evaluate(() => document.querySelector(".is-theirs > .small").textContent.startsWith("deepcrate is switched off on Atlas") && document.querySelector(".want-side.is-mine").hidden && [...document.querySelectorAll(".want-over")].every((one) => one.hidden)));
  await page.evaluate(() => (window.FAKE_WISHES = { wants: [{ id: "w-1", kind: "album", title: "Paper Lanterns", artist: "Tall Houses", year: "2019", list: "theirs", stands: "wrong", far: null, retry: true, line: "No files came through", quiet: false, sleeve: null, album: null, again: {} }] }));
  await page.evaluate(() => refresh(true));
  await page.locator(".want-row", { hasText: "No files came through" }).locator(".want-again").click();
  is("deepcrate can be told to look once more, and what it answers is said", await until(() => byId("library-said").textContent.startsWith("deepcrate will try")) && JSON.stringify(await asked("want_again")) === JSON.stringify([{ id: "w-1" }]) && await until(() => document.querySelector(".is-theirs .want-row:last-child .want-line").textContent.startsWith("Waiting for deepcrate")));
  await page.evaluate(() => { delete window.FAKE_WISHES; byId("library-said").textContent = ""; return refresh(true); });
  await until(() => document.querySelectorAll(".want-row").length > 3);

  // What comes out, and what is new.
  await tab("releases").click();
  is("Releases has what comes out and what is new, and its name says how many", await onTab("releases") && await until(() => document.querySelectorAll(".wish-out").length === 4) && (await titles(".is-releases")) === "Coming out,New" && await page.evaluate(() => document.querySelector('.box-head [data-tab="releases"] .ma-data').textContent === "34"));
  is("each that comes out has its day and the light of its cover", await until(() => document.querySelectorAll(".wish-out .box-light.is-lit").length === 4) && await page.evaluate(() => {
    const [first, , third, last] = document.querySelectorAll(".wish-out"), said = (card, what) => card.querySelector(what).textContent;
    return said(first, ".wish-date") === "Friday" && first.querySelector(".wish-date").title === "in 3 days" && said(first, ".wish-words .ma-data") === "EP" && first.querySelector("img").src.endsWith("/sleeve/rg-1/500") &&
      said(third, ".wish-words .ma-data") === "Some of its songs are here" && third.querySelector(".wish-open") && !third.querySelector(".wish-ignore") && last.querySelector(".wish-date").title === "The day is not known yet";
  }));
  is("they stand two beside each other", await page.evaluate(() => { const [one, two, three] = [...document.querySelectorAll(".wish-out")].map((card) => card.getBoundingClientRect()); return one.top === two.top && three.top > one.bottom && Math.abs(one.width - two.width) < 1; }));
  is("an album nobody has a sleeve of has its name there", await until(() => document.querySelectorAll(".wish-out")[3].querySelector(".wish-bare")) && await page.evaluate(() => document.querySelectorAll(".wish-out")[3].querySelector(".wish-bare").textContent === "Night Bus"));
  is("what is on the list is marked, and nothing hangs out of its card", await inside() && await page.evaluate(() => [...document.querySelectorAll(".wish-out .want-key")].map((key) => key.getAttribute("aria-pressed")).join() === "false,true,true,false"));
  is("new ones stand in a grid, so many at first, with one key that says whose", await page.evaluate(() => {
    const some = document.querySelector(".wish-lists");
    return some.querySelectorAll(".wish-card").length === 24 && some.querySelector(".wish-pick-key").textContent === "Your artists" && some.querySelector(".wish-part > .ma-btn").textContent === "More · 6" && some.querySelector(".artist-kind .ma-data").textContent === "30";
  }));
  is("a card has its bookmark at once, and the others when it is pointed at", await page.evaluate(() => {
    const card = document.querySelectorAll(".wish-lists .wish-card")[0], seen = (key) => getComputedStyle(key).opacity;
    return seen(card.querySelector(".want-key")) === "1" && seen(card.querySelector(".find-key")) === "0" && seen(card.querySelector(".wish-ignore")) === "0";
  }));
  await settled();
  await shot(page, "inbox-releases");
  await page.locator(".wish-part > .ma-btn").first().click();
  is("More shows the rest", await page.evaluate(() => { const some = document.querySelector(".wish-lists"); return some.querySelectorAll(".wish-card").length === 30 && some.querySelector(".wish-part > .ma-btn").hidden; }));
  await page.click(".wish-pick-key");
  is("the key has the other lists under it, with how many are on each", await until(() => document.querySelector(".wish-picks")) && await page.evaluate(() => {
    const menu = document.querySelector(".wish-picks"), box = menu.getBoundingClientRect(), key = document.querySelector(".wish-pick-key").getBoundingClientRect();
    return [...menu.querySelectorAll("button")].map((one) => one.innerText.replace(/\s+/g, " ").trim()).join() === "Your artists 30,Guests on your songs 5,Singles 3" && Math.abs(box.right - key.right) < 2 && box.top >= key.bottom - 1 && box.top < key.bottom + 20;
  }));
  await page.waitForTimeout(300);
  await shot(page, "inbox-releases-pick");
  await page.locator(".wish-picks button", { hasText: "Singles" }).click();
  is("another list takes its place, and the menu is shut", await page.evaluate(() => !document.querySelector(".wish-picks") && document.querySelectorAll(".wish-lists .wish-card").length === 3 && document.querySelector(".wish-lists .wish-card > .ma-data").textContent.endsWith(" · Single") && document.querySelector(".wish-pick-key").textContent === "Singles"));
  await page.click(".wish-pick-key");
  await page.locator(".wish-picks button", { hasText: "Your artists" }).click();

  // Wanting one.
  await page.locator(".wish-lists .wish-card .want-key").first().click();
  is("a press on the bookmark wants an album, and the tab beside it counts one more", await until(() => document.querySelector('.box-head [data-tab="wanted"] .ma-data').textContent === "10") && await page.evaluate(() => {
    const key = document.querySelector(".wish-lists .want-key");
    return key.classList.contains("is-on") && key.title.startsWith("On your wishlist");
  }) && (await asked("want_add")).at(-1).what.source === "releases");
  is("the rest of the page stays as it is", await page.evaluate(() => document.querySelectorAll(".wish-lists .wish-card").length === 24 && !byId("library-said").textContent));
  await page.evaluate(() => (window.FAKE_NO_WANT = "Atlas says: the wishlist is full (5,000 items)"));
  await page.locator(".wish-lists .wish-card .want-key").nth(1).click();
  is("a refusal is said, and nothing is marked", await until(() => byId("library-said").textContent.includes("the wishlist is full")) && await page.evaluate(() => !document.querySelectorAll(".wish-lists .want-key")[1].classList.contains("is-on")));
  await page.evaluate(() => { delete window.FAKE_NO_WANT; byId("library-said").textContent = ""; });

  // Leaving one out.
  const card = page.locator(".wish-lists .wish-card").nth(3);
  await card.hover();
  await card.locator(".wish-ignore").click();
  is("one that is left out fades, with a way back over it", await until(() => document.querySelectorAll(".wish-lists .wish-card")[3].classList.contains("is-left-out")) && await card.locator(".wish-undo").isVisible() && (await asked("release_ignore"))[0].on === true);
  await page.mouse.move(5, 500);
  await page.waitForTimeout(300);
  await shot(page, "inbox-left-out");
  await card.locator(".wish-undo").click();
  is("and comes back", await until(() => !document.querySelector(".wish-lists .is-left-out")) && (await asked("release_ignore"))[1].on === false);
  await page.locator(".wish-looked .ma-btn").click();
  is("Atlas can be told to look now, and says that it does", await until(() => document.querySelector(".wish-looked").textContent.startsWith("Atlas is looking for new releases.")) && (await asked("releases_look")).length === 1 && await onTab("releases"));

  // What came.
  await tab("arrived").click();
  is("Arrived has what just came in first, then what was wanted, by when it came", await onTab("arrived") && await until(() => document.querySelectorAll(".tray-came").length === 7) && (await titles(".is-arrived")) === "Just came in,The last 7 days,December,In the trash");
  is("what just came in is not there twice", await page.evaluate(() => {
    const albums = [...document.querySelectorAll(".is-arrived .wish-came")].map((one) => one.dataset.album);
    return albums.join() === "al-1,al-7,al-8,al-9,al-1" && !document.querySelector(".is-arrived .is-news");
  }));
  is("both kinds of cards are of one size, in one grid", await page.evaluate(() => {
    const [one, other] = [".tray-came", ".wish-came"].map((which) => document.querySelector(which).getBoundingClientRect());
    return Math.abs(one.width - other.width) < 1 && Math.abs(one.left - other.left) < 1;
  }));
  await settled();
  await shot(page, "inbox-arrived");
  await page.locator(".wish-came").first().click();
  is("a press on what came opens it", await until(() => here.kind === "album" && here.id === "al-1" && shown));
  await page.click("#back");
  is("and Back is at the same tab", await until(() => here.kind === "inbox" && shown) && await onTab("arrived"));
  await tab("releases").click();
  await whole(page, "albums");

  // Something comes while another page is open.
  await page.evaluate(() => { window.FAKE_WISHES = { arrived: [{ id: "w-6", kind: "album", title: "Kilo", artist: "Ines Duarte", album: "al-8", day: "Today", came: 2000, when: "The last 7 days" }, { id: "w-20", kind: "album", title: "Kilo", artist: "Ines Duarte", album: "al-9", day: "December 1", came: 1000, when: "December" }], coming: [], guests: [], singles: [], fresh: [], wants: [], hunting: true }; return lookForNews(); });
  is("when something wanted has come, the Inbox says so", await page.evaluate(() => !byId("go-inbox").classList.contains("has-news") && /5 albums wait. 1 album you wanted came/.test(byId("go-inbox").getAttribute("aria-label"))));
  await shot(page, "inbox-news");
  await page.click("#go-inbox");
  is("it opens with what waits all the same, and the tab with what came is marked", await until(() => here.kind === "inbox" && shown && document.querySelector('.box-head [data-tab="arrived"]').classList.contains("has-news")) && await onTab("waiting"));
  await page.waitForTimeout(400);
  await shot(page, "inbox-news-inside");
  await tab("arrived").click();
  is("what came is marked there, and the marks on the tabs are gone", await until(() => document.querySelector(".wish-came.is-news")) && await page.evaluate(() => {
    const [one, other] = document.querySelectorAll(".wish-came");
    return one.innerText.toLowerCase().endsWith("new · today") && !other.classList.contains("is-news") && !document.querySelector(".box-head .has-news") && !byId("go-inbox").classList.contains("has-news") && localStorage.getItem("wish-seen") === "2000";
  }));
  await page.evaluate(async () => { for (const one of (await askWishes()).page.wants) await tauri.core.invoke("want_remove", { id: one.id }); });
  const nothing = [];
  for (const name of ["releases", "wanted"]) {
    await tab(name).click();
    await page.evaluate(() => (window.FAKE_TRAY = { moving: [] }));
    await page.evaluate(() => refresh(true));
    nothing.push(await page.evaluate((which) => document.querySelector(`.tray-panel.is-${which}`).innerText.toLowerCase(), name));
  }
  is("with nothing on it, each tab says what it is for", nothing[0].includes("nothing new in the last three months.") && !nothing[0].includes("coming out") && nothing[1].includes("the bookmark on an album puts it here.") && !nothing[1].includes("on its way"));
  await settled();
  await shot(page, "inbox-wanted-empty");
  await page.evaluate(() => { delete window.FAKE_TRAY; window.FAKE_WISHES.arrived = [{ ...window.FAKE_WISHES.arrived[0], id: "w-30", came: 3000 }, ...window.FAKE_WISHES.arrived]; return refresh(true); });
  is("something that comes while the page is open marks its tab, and nothing jumps", await until(() => document.querySelector('.box-head [data-tab="arrived"]').classList.contains("has-news")) && await onTab("wanted"));
  await page.evaluate(() => { window.FAKE_TRAY = { waiting: [] }; });
  await whole(page, "albums");
  await page.evaluate(() => { noticesSoon(); return lookForNotices(); });
  await page.click("#go-inbox");
  is("when nothing waits it opens with the tab that was open last", await until(() => here.kind === "inbox" && shown) && await onTab("wanted"));
  await page.evaluate(() => { delete window.FAKE_WISHES; delete window.FAKE_TRAY; });
  await page.setViewportSize({ width: 900, height: 600 });
  for (const name of ["wanted", "releases", "arrived"]) {
    await tab(name).click();
    await page.evaluate(() => refresh(true));
    await settled();
    is(`in a small window nothing of ${name} is wider than the page`, await inside() && await page.evaluate(() => document.querySelector(".tray").scrollWidth <= document.querySelector(".tray").clientWidth + 1));
    await shot(page, `inbox-${name}-small`);
  }
  await page.setViewportSize({ width: 1280, height: 800 });

  // The end of an artist's page.
  await page.evaluate(() => go({ kind: "artist", id: "ar-1" }));
  await until(() => document.querySelectorAll(".connected-one").length);
  is("nobody asks what is missing of an artist before the end of the page is near", (await asked("artist_missing")).length <= 1);
  await page.evaluate(() => (byId("library").scrollTop = 99999));
  is("an artist's page has what is not in the library, before who they are connected with", await until(() => document.querySelectorAll(".missing .wish-card").length === 12) && await page.evaluate(() => {
    const part = document.querySelector(".missing"), keys = [...part.querySelectorAll(".line .ma-btn")].map((key) => key.textContent).join();
    return part.querySelector("h3").textContent === "Not in your library" && keys === "Albums and EPs 14,Singles 3" && part.nextElementSibling.classList.contains("connected") && !part.querySelector(".wish-ignore, .wish-artist") && part.querySelector(".wish-card > .ma-data").textContent === "2024";
  }));
  await page.locator(".missing").scrollIntoViewIfNeeded();
  await page.locator(".missing .want-key").nth(1).click();
  is("and a bookmark on each", await until(() => document.querySelectorAll(".missing .want-key")[1].classList.contains("is-on")) && (await asked("want_add")).at(-1).what.source === "discography");
  await page.evaluate(() => (byId("library").scrollTop = document.querySelector(".missing").offsetTop - 160));
  await page.waitForTimeout(700);
  await shot(page, "missing");
  await page.evaluate(() => { window.FAKE_MISSING = () => { throw "Atlas says: MusicBrainz is busy right now. Try again in a minute."; }; return go({ kind: "artist", id: "ar-2" }); });
  await page.evaluate(() => (byId("library").scrollTop = 99999));
  is("when MusicBrainz is busy that is said, with a key to try again", await until(() => { const part = document.querySelector(".missing"); return part && part.textContent.includes("MusicBrainz is busy") && part.querySelector(".ma-btn"); }));
  await page.evaluate(() => { window.FAKE_MISSING = () => null; });
  await page.locator(".missing .ma-btn").click();
  is("and with nothing to show, nothing is there", await until(() => !document.querySelector(".missing").childNodes.length));
  await page.evaluate(() => { delete window.FAKE_MISSING; });
  await page.close();
};
