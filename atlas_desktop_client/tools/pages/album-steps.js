// An album's own settings: the pencil, the panel, the covers that were found, the name, and importing it again (app/ui/album.js and
// reimport.js). Called at the end of steps.js. What is said and what can be picked is the engine's, and is tried in engine/tests/album.rs.
"use strict";
module.exports = async ({ part, open, is: tells, shot }) => {
  const is = (words, right, found) => tells(right || !found ? words : `${words}: ${found}`, right);
  const WIDE = { width: 1280, height: 800 }, SMALL = { width: 900, height: 600 };
  let page;
  const see = (what, given) => page.evaluate(what, given);
  const until = (what, given, long = 5000) => page.waitForFunction(what, given, { timeout: long }).then(() => true, () => false);
  const asked = (name) => see((name) => window.FAKE_ASKED.filter(([one]) => one === name).map(([, what]) => what), name);
  const last = async (name) => JSON.stringify((await asked(name)).at(-1));
  const text = (where) => see((where) => document.querySelector(where)?.innerText.replace(/\s+/g, " ").trim() ?? null, where);
  const key = (words, where = ".album-set") => page.locator(`${where} button`, { hasText: new RegExp(`^${words}$`) });
  const onAlbum = () => until(() => here?.kind === "album" && shown && view.querySelector(".release-actions [data-sign=edit]"));
  // The page of an album whose panel is open.
  const settings = async (size, before = () => {}) => {
    page = await open(size);
    await see(before);
    await see(() => go({ kind: "album", id: "al-3" }));
    await onAlbum();
    await page.click(".release-actions [data-sign=edit]");
    await until(() => document.querySelector(".album-set .set-now"));
    // (the browser's driver scrolls the page when it finds the key covered by a page that still comes in)
    await see(() => (byId("library").scrollTop = 0));
  };
  // Once what came has come all the way.
  const picture = (name) => page.waitForTimeout(450).then(() => shot(page, name));
  const says = (told) => see((told) => {
    let notes = told;
    window.FAKE_NOTICES = () => {
      const now = { notes };
      notes = [];
      return now;
    };
    noticesSoon();
  }, told);

  if (part("album: its settings")) {
    page = await open(WIDE);
    await see(() => (window.FAKE_NAMES = { 3: { title: "Glass Harbour", disambig: "1994", name: "Glass Harbour (1994)" } }));
    await see(() => go({ kind: "album", id: "al-3" }));
    await onAlbum();
    is("the pencil is the last key, behind a line", await see(() => [...view.querySelectorAll(".release-actions > *")].slice(-2).map((one) => one.dataset.sign || one.className).join()) === "keys-line online-only,edit");
    is("what tells it apart stands under the title, and not in it", await see(() => [".display-m", ".about > .disambig"].map((one) => view.querySelector(one).textContent).join("|")) === "Glass Harbour|1994");
    await picture("album-pencil");
    await page.click(".release-actions [data-sign=edit]");
    is("a press opens the panel", await until(() => document.querySelector(".album-set .set-now")));
    is("it stands where the queue does, over all of it", await see(() => {
      const [panel, queue] = [".album-set", "#queue-box"].map((one) => document.querySelector(one).getBoundingClientRect());
      return Math.abs(panel.right - queue.right) <= 1 && panel.bottom < document.querySelector("#bar").getBoundingClientRect().top && panel.left <= queue.left + 1;
    }));
    is("the key says so, and the keyboard is in the panel", await see(() => view.querySelector("[data-sign=edit]").getAttribute("aria-expanded") === "true" && document.activeElement.matches(".album-set")));
    is("it has the moving cover and the still one", (await text(".set-now")) === "MOVES Moving Shown · 15 s · 7.8 MB Still Under it · 1425 px", await text(".set-now"));
    is("the name stands in two fields", await see(() => [...document.querySelectorAll(".album-set input")].map((one) => one.value).join("|")) === "Glass Harbour|1994");
    is("and Save rests", await key("Save").isDisabled());
    is("the import says what it is now", (await text(".set-match")) === "The Quiet Hours · Glass Harbour As the files said · no release picked Imported Dec 23, 2026 · 10 songs", await text(".set-match"));
    await picture("album-settings");

    await page.fill(".album-set [aria-label=Disambiguation]", "Blue Album");
    is("what is typed says what the folder becomes", await until(() => document.querySelector(".album-set form .set-say").textContent === "The folder becomes (2003) Glass Harbour [Blue Album]. The songs keep playing."), await text(".album-set form .set-say"));
    is("Save is lit", await see(() => document.querySelector(".album-set [type=submit]").matches(".is-on:enabled")));
    await picture("album-name");
    await page.fill(".album-set [aria-label=Title]", "  ");
    is("with no title it can't be saved", (await text(".album-set form .set-say")) === "An album needs a title." && (await key("Save").isDisabled()));
    await page.fill(".album-set [aria-label=Title]", "Glass Harbour");
    await page.press(".album-set [aria-label=Title]", "Enter");
    is("Enter saves", await until(() => window.FAKE_ASKED.some(([one]) => one === "album_set_name")) && (await last("album_set_name")) === '{"id":"al-3","title":"Glass Harbour","disambig":"Blue Album"}', await last("album_set_name"));
    is("the panel says what the NAS is at", await until(() => document.querySelector(".album-set form .set-works")?.textContent === "Writing the name"));
    await see(() => Object.assign(window.FAKE_SET, { told: { undo: { cover: null, release: null, name: { job: "j-1", words: "Glass Harbour is now Blue Album" } } } }));
    // The album has another number now.
    await see(() => window.FAKE_SET.ends({ album_id: "al-13" }));
    is("the page follows the album to its new number", await until(() => here.id === "al-13" && window.FAKE_ASKED.some(([one, what]) => one === "album" && what.id === "al-13")));
    await says([{ ids: ["album/j-1"], kind: "album", label: "Album", title: "Glass Harbour is now Blue Album", more: "", album: "al-13", cover: "c-13", covers: [], sleeve: null, wants: null, undo: "j-1", says: { sign: "rename", before: "", name: "Glass Harbour", after: "is now Blue Album" } }]);
    is("a short note says what was done", await until(() => notesOpen.at(-1)?.node.querySelector(".note-title").textContent === "Glass Harbour is now Blue Album"));
    is("the panel is still open, and the last change can be taken back there too", await until(() => [...document.querySelectorAll(".album-set form button")].map((one) => one.textContent).join() === "Save,Undo"));
    await picture("album-named");
    await page.click(".note.is-on .ma-btn");
    is("Undo on the note takes it back", await until(() => window.FAKE_ASKED.some(([one, what]) => one === "album_set_undo" && what.job === "j-1")));
    await until(() => !document.querySelector(".note"));
    await page.keyboard.press("Escape");
    is("Escape shuts the panel, and the keyboard is at the pencil", await see(() => document.querySelector(".album-set").hidden && document.activeElement === view.querySelector("[data-sign=edit]")));
    await page.click(".release-actions [data-sign=edit]");
    await until(() => document.querySelector(".album-set .set-now"));
    await page.click("#go-library");
    is("another page shuts it too", await until(() => document.querySelector(".album-set").hidden && here.kind === "library"));
    await page.close();

    await settings(SMALL, () => (window.FAKE_NAMES = { 3: { title: "Glass Harbour", disambig: "1994", name: "Glass Harbour (1994)" } }));
    is("in a small window all of it is scrolled to", await see(() => {
      const box = document.querySelector(".set-body");
      box.scrollTop = 9999;
      const foot = box.lastElementChild.getBoundingClientRect();
      return box.scrollHeight > box.clientHeight && foot.bottom <= box.getBoundingClientRect().bottom + 1;
    }));
    await see(() => (document.querySelector(".set-body").scrollTop = 0));
    await picture("album-settings-small");
    await page.close();

    // Only a still cover, in the song files, and something that the NAS refuses.
    await settings(WIDE, () => Object.assign(window.FAKE_SET, { refuses: "Library Doctor says: There is another album of that name in that folder.",
      told: { cover: { shown: "still", where: "In the song files", facts: "Still · 600 px", moving: null, still: { side: 600, bytes: 80000, inside: true, facts: "In the song files · 600 px", picture: "/album-cover/al-3/still/1" } } } }));
    is("one that stands still has one picture", (await text(".set-now")) === "Still In the song files · 600 px", await text(".set-now"));
    await page.fill(".album-set [aria-label=Title]", "Something");
    await key("Save").click();
    is("what the NAS refuses is said, and what was typed stays", (await until(() => document.querySelector(".album-set .picks-said").textContent.startsWith("Library Doctor says: There is"))) && (await page.inputValue(".album-set [aria-label=Title]")) === "Something" && (await key("Save").isEnabled()));
    await picture("album-refused");
    await page.close();

    page = await open(WIDE, "#offline");
    await see(() => go({ kind: "album", id: "al-3" }));
    await onAlbum();
    is("without a connection the pencil rests with the other keys that need one", await see(() => ["edit", "listAdd"].every((sign) => !view.querySelector(`[data-sign=${sign}]`).checkVisibility()) && !view.querySelector(".keys-line").checkVisibility()));
    await page.close();
  }

  if (part("album: on a card")) {
    page = await open(WIDE);
    await see(() => (window.FAKE_NAMES = { 0: { title: "Weezer", disambig: "Blue Album", name: "Weezer (Blue Album)" }, 1: { title: "Weezer", disambig: "Green Album", name: "Weezer (Green Album)" }, 2: { title: "The Dark Side of the Moon", disambig: "50th anniversary remaster", name: "The Dark Side of the Moon (50th anniversary remaster)" } }));
    await see(() => go({ kind: "albums", order: "newest" }));
    await until(() => view.querySelectorAll(".card").length > 10);
    is("what tells them apart stands beside the name", await see(() => [...view.querySelectorAll(".card-title")].slice(0, 2).map((one) => one.textContent).join()) === "Weezer Blue Album,Weezer Green Album");
    is("a long one is cut in both halves, and stays on its line", await see(() => {
      const title = view.querySelectorAll(".card-title")[2], [name, apart] = title.children;
      return name.scrollWidth > name.clientWidth && apart.scrollWidth > apart.clientWidth && apart.getBoundingClientRect().right <= title.getBoundingClientRect().right + 1 && title.clientHeight <= 21;
    }));
    await picture("album-cards");
    await page.close();
  }

  if (part("album: another cover")) {
    await settings(WIDE);
    await key("Look for covers").click();
    is("the press has the NAS look, when nobody has yet", await until(() => window.FAKE_ASKED.some(([one, what]) => one === "album_set_covers" && what.again)));
    await see(() => Object.assign(window.FAKE_SET.covers, { finds: [window.FAKE_SET.find(0)], found: "1 so far" }));
    is("what comes in stands there while it looks", await until(() => document.querySelectorAll(".set-find:not(.is-wait)").length === 2 && document.querySelector(".set-find.is-wait") && document.querySelector(".set-works")));
    is("and the key rests", (await key("Use this one").isDisabled()) && (await text(".set-foot .set-say")) === "The finds are kept on the NAS for 30 days.");
    await picture("album-cover-looks");
    await see(() => Object.assign(window.FAKE_SET.covers, { looking: false, looked: 1, finds: window.FAKE_SET.finds(), found: "4 found", says: "Looked today, 6:42 PM · kept 30 days" }));
    is("then they are all there", await until(() => document.querySelectorAll(".set-find").length === 5 && !document.querySelector(".is-wait")));
    is("the one it has is the first", (await text(".set-find")) === "MOVES What it has NOW In the folder Moves · 15 s · 7.8 MB", await text(".set-find"));
    is("nothing is picked yet", (await text(".set-foot .set-say")) === "Press one to see it on the album's page.");

    // (from the last key that can be seen, Tab goes to the next row)
    await see(() => document.querySelectorAll(".set-find")[3].focus());
    await page.keyboard.press("Tab");
    is("the keyboard goes from row to row, and only the panel scrolls", await see(() => {
      const row = document.activeElement.getBoundingClientRect(), box = document.querySelector(".set-body").getBoundingClientRect();
      return document.activeElement === document.querySelectorAll(".set-find")[4] && row.top >= box.top - 1 && row.bottom <= box.bottom + 1 && byId("library").scrollTop === 0;
    }), await see(() => `the library at ${byId("library").scrollTop}, the panel at ${document.querySelector(".set-body").scrollTop}`));
    await page.locator(".set-find").nth(1).click();
    is("a press puts it on the album's page", await until(() => view.querySelector(".set-look .set-tag")?.textContent === "Looking at it" && view.querySelector(".set-look .cover").src.endsWith("/find/us-0/still/1")));
    is("the page has its light", await until(() => view.querySelector(".sleeve-light").dataset.from === "/album-cover/al-3/find/us-0/still/1"));
    is("the foot says what it is and what becomes of the old one", (await text(".set-foot")).startsWith("Blue Album · still, 3600 px The moving one it has now is put away."), await text(".set-foot"));
    is("the keyboard stays at its row", await see(() => document.activeElement.matches(".set-find.is-on")));
    await picture("album-cover-still");

    await page.locator(".set-find").nth(2).click();
    is("one that moves shows the film's first picture", await until(() => view.querySelector(".set-look .set-tag")?.textContent === "Looking at it · moving" && view.querySelector(".set-look .cover").src.endsWith("/film/1") && view.querySelector(".set-look .set-moves")));
    is("and can be taken moving or still", (await text(".set-foot")).startsWith("Deluxe Edition · it moves Moving Still Moving: the NAS makes it first."), await text(".set-foot"));
    await picture("album-cover-moving");
    await key("Still").click();
    is("Still shows its printed cover", await until(() => view.querySelector(".set-look .set-tag")?.textContent === "Looking at it · still" && view.querySelector(".set-look .cover").src.endsWith("/still/1")));
    is("and says that it is there at once", (await text(".set-foot")).includes("Still: its printed cover, 3000 px. There at once."));
    await picture("album-cover-its-still");
    await page.locator(".set-find").first().click();
    is("a press on what it has goes back to that", await until(() => !view.querySelector(".set-look")));

    await page.locator(".set-find").nth(2).click();
    await key("Use this one").click();
    is("the press says what is to be done", (await until(() => window.FAKE_ASKED.some(([one]) => one === "album_set_cover"))) && (await last("album_set_cover")) === '{"id":"al-3","key":"us-1","moving":true}', await last("album_set_cover"));
    is("its row says that it is made, and the page has its own cover back", await until(() => document.querySelector(".set-find.is-on .is-made")?.textContent === "Being made on the NAS" && !view.querySelector(".set-look")));
    is("the foot lets one go", (await text(".set-foot")) === "Deluxe Edition is being made on the NAS. It can take a while. A note says when it is there. [ SHUT ]" || (await text(".set-foot")).startsWith("Deluxe Edition is being made on the NAS. It can take a while. A note says when it is there."));
    await picture("album-cover-made");
    await see(() => window.FAKE_SET.ends({ cover: "c-77" }));
    is("once it is there the panel is as before, and the album is asked for again", await until(() => !document.querySelector(".is-made") && window.FAKE_ASKED.filter(([one]) => one === "album_set").length > 1));
    await says([{ ids: ["album/j-1"], kind: "album", label: "Album", title: "Moving cover ready: Glass Harbour", more: "", album: "al-3", cover: "c-3", covers: [], sleeve: null, wants: null, undo: null, says: { sign: "video", before: "Moving cover ready:", name: "Glass Harbour", after: "" } },
      { ids: ["album/j-0"], kind: "album", label: "Album", title: "Night Bus has a new cover", more: "", album: "al-4", cover: "c-4", covers: [], sleeve: null, wants: null, undo: "j-0", says: { sign: "picture", before: "", name: "Night Bus", after: "has a new cover" } }]);
    is("the notes say which, and lead to it or take it back", await until(() => notesOpen.map(({ node }) => node.innerText.replace(/\s+/g, " ").trim().toLowerCase().replace(/[[\]] ?/g, "").trim()).join("|") === "night bus has a new cover undo|moving cover ready: glass harbour show"), await see(() => notesOpen.map(({ node }) => node.innerText).join("|")));
    await picture("album-cover-notes");
    await page.keyboard.press("Escape");
    is("Escape shuts it from there as well", await see(() => document.querySelector(".album-set").hidden));
    await page.close();

    await settings(SMALL, () => Object.assign(window.FAKE_SET, { covers: { ...window.FAKE_SET.covers, looked: 1, says: "Looked today, 6:42 PM · kept 30 days", found: "4 found", finds: window.FAKE_SET.finds() } }));
    await key("Look for covers").click();
    await until(() => document.querySelectorAll(".set-find").length === 5);
    is("what was found before is not looked for again", (await asked("album_set_covers")).every((what) => !what.again));
    await page.locator(".set-find").nth(1).click();
    await until(() => view.querySelector(".set-look"));
    is("in a small window the foot stays in sight", await see(() => document.querySelector(".set-foot").getBoundingClientRect().bottom < document.querySelector("#bar").getBoundingClientRect().top));
    await picture("album-cover-small");
    await key("Cancel").click();
    is("Cancel goes back to the settings, and the page to its cover", await until(() => document.querySelector(".set-now") && !view.querySelector(".set-look")));
    await see(() => Object.assign(window.FAKE_SET, { covers: { ...window.FAKE_SET.covers, finds: window.FAKE_SET.finds().slice(0, 1), found: "1 found" } }));
    await key("Look for covers").click();
    await until(() => document.querySelectorAll(".set-find").length === 2);
    await picture("album-cover-one");
    await see(() => Object.assign(window.FAKE_SET, { covers: { ...window.FAKE_SET.covers, finds: [], found: "none" } }));
    await page.locator(".set-head .ma-icon").first().click();
    await key("Look for covers").click();
    is("with none it says so", await until(() => document.querySelector(".album-set").innerText.includes("Nothing found on Apple Music or MusicBrainz.")) && (await text(".set-foot .set-say")) === "The cover it has stays.");
    await picture("album-cover-none");
    await page.close();
  }

  if (part("album: imported again")) {
    for (const [size, name] of [[WIDE, ""], [SMALL, "-small"]]) {
      await settings(size);
      await key("Import again").click();
      is("the import has a page of its own", await until(() => here.kind === "reimport" && shown) && (await text("#where")).toLowerCase() === "album · import again" && (await page.isVisible("#to-album")));
      is("the NAS looks by itself the first time", await until(() => window.FAKE_ASKED.some(([one, what]) => one === "album_set_releases" && what.again) && view.querySelector(".again .set-works")));
      if (!name) await picture("album-import-looks");
      await see(() => Object.assign(window.FAKE_SET.releases, { looking: false, looked: 1, found: "4 found", finds: [0, 1, 2, 3].map((n) => window.FAKE_SET.release(n)) }));
      is("the releases, and the album as it is", await until(() => view.querySelectorAll(".again .tray-option").length === 5 && view.querySelector(".tray-option.is-on").innerText.replace(/\s+/g, " ").trim() === "As it is Keep what the files say of themselves Now"), await text(".again .tray-option.is-on"));
      is("one with fewer songs can't be picked", await page.locator(".again .tray-option").nth(3).isDisabled());
      await picture(`album-import${name}`);
      await page.locator(".again .tray-option").first().click();
      is("a press lists what would change, and what stays", await until(() => view.querySelectorAll(".again-change").length === 5 && view.querySelectorAll(".again-stays li").length === 5));
      is("and it can be seen", await until(() => {
        const box = view.querySelector(".again-what .set-keys").getBoundingClientRect();
        return box.top > 0 && box.top < document.querySelector("#bar").getBoundingClientRect().top;
      }) || size === SMALL);
      await picture(`album-import-changes${name}`);
      await key("Cancel", ".again").click();
      is("Cancel takes the pick back", await until(() => !view.querySelector(".again-what") && view.querySelectorAll(".tray-option.is-on .tray-percent")[0].textContent === ""));
      await page.locator(".again .tray-option").nth(1).click();
      await until(() => view.querySelector(".again-change"));
      await see(() => Object.assign(window.FAKE_SET, { waits: "Waits for the cover of Pacific Daydream", jobs: { now: { job: "x", kind: "cover", title: "Pacific Daydream", state: "works", words: "Making the moving cover", album_id: "al-9", before: "al-9", moving: true }, next: [], done: [] } }));
      await key("Import again", ".again").click();
      is("while the NAS is busy it waits, and says for what", await until(() => view.querySelector(".again-work")?.innerText.replace(/\s+/g, " ").startsWith("Waits for another job on the NAS The NAS does one such job at a time. The cover of Pacific Daydream is being made; this import starts right after it.")), await text(".again-work"));
      is("with the release that was picked", (await last("album_set_release")) === '{"id":"al-3","key":"mb-1"}');
      await picture(`album-import-waits${name}`);
      await see(() => {
        const { jobs } = window.FAKE_SET, one = { ...jobs.next[0], state: "works", words: "Importing again" };
        Object.assign(jobs, { now: one, next: [] });
      });
      is("then it works", await until(() => view.querySelector(".again-work .set-works").textContent === "Importing again"));
      await picture(`album-import-works${name}`);
      if (name) {
        await see(() => window.FAKE_SET.ends({ state: "failed", undo: false, words: "Navidrome did not find the songs again. Everything is as it was." }));
        is("when it fails the page says why, and is as it was", await until(() => view.querySelector(".again .is-wrong")?.textContent.startsWith("Navidrome did not find") && view.querySelector(".again .tray-option")));
        await page.click("#to-album");
        is("the key leads back to the album", await until(() => here.kind === "album" && here.id === "al-3"));
      } else {
        await see(() => window.FAKE_SET.ends({ album_id: "al-23" }));
        is("once it is done the album is on show, under its new number", await until(() => here.kind === "album" && here.id === "al-23" && shown));
        is("and Back does not lead to the import again", await see(() => trail.every(({ place }) => place.kind !== "reimport")));
      }
      await page.close();
    }
  }
};
