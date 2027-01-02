// What is said of a change and how it is taken back, and what another device changed meanwhile (app/ui/playlists.js, carry.js,
// several.js and library.js). Called at the end of steps.js, and cut into parts as it is.
"use strict";
module.exports = async ({ part, open, is, shot }) => {
  let page;
  const see = (what, given) => page.evaluate(what, given);
  const until = (what, of, timeout = 5000) => page.waitForFunction(what, of, { timeout }).then(() => true, () => false);
  const wait = (long) => page.waitForTimeout(long);
  // `FAILS` is why something is not answered. `AGO` is added to what the clock says, in ms: so much later it is then. With
  // `OLD_COPY` a playlist is the copy that was kept.
  const start = async (size = { width: 1280, height: 800 }) => {
    page = await open(size, "");
    await until(() => typeof byId === "function" && !byId("top").hidden && Boolean(here) && shown);
    await see(() => {
      const own = window.__TAURI__.core.invoke, now = performance.now.bind(performance);
      Object.assign(window, { FAILS: {}, AGO: 0 });
      performance.now = () => now() + window.AGO;
      window.__TAURI__.core.invoke = async (name, ...given) => {
        if (window.FAILS[name]) {
          window.FAKE_ASKED.push([name, given[0]]);
          throw window.FAILS[name];
        }
        const got = await own(name, ...given);
        return window.OLD_COPY && name === "playlist" && got.page ? { mark: `${got.mark} old`, page: { ...got.page, offline: true } } : got;
      };
    });
  };
  const to = async (place) => {
    await see((place) => void go(place), place);
    await until((place) => shown && here.kind === place.kind && here.id === place.id, place);
  };
  const asked = (name) => see((name) => window.FAKE_ASKED.filter(([one]) => one === name).map(([, what]) => what), name);
  const titles = () => page.locator("#view .track .track-title").allInnerTexts();
  const many = (count) => until((count) => view.querySelectorAll(".track").length === count, count);
  // What stands over the page, and in the bar at its foot.
  const top = () => see(() => byId("library-said").textContent);
  const bar = () => see(() => (!byId("several") || byId("several").hidden ? "" : document.querySelector(".several-bar").innerText.trim().replace(/\s*\n\s*/g, " | ").toLowerCase()));
  const undo = () => page.locator(".several-bar").getByText("Undo").click();
  // The menu opens at its key, and goes when the page scrolls.
  const edit = async (name, words) => {
    const key = page.locator(`#view button[aria-label^="Edit · "][aria-label*="${name}"]:not([tabindex="-1"])`).first();
    await key.evaluate((key) => key.scrollIntoView({ block: "center" }));
    await wait(200);
    await key.evaluate((key) => key.click());
    await page.locator(".edit-menu").getByText(words).click();
  };

  if (part("playlists-undo")) {
    await start();
    await to({ kind: "playlist", id: "pl-0" });
    const before = await titles();
    await see(() => severalOut([view.querySelectorAll(".track")[1]]));
    await many(before.length - 1);
    await see(() => (window.FAILS.playlist_back = "Navidrome took too long to answer."));
    await undo();
    is("an Undo that nobody answered says why, and can be pressed again", await until(() => /took too long/.test(document.querySelector(".several-bar").textContent)) && (await bar()) === "navidrome took too long to answer. | undo" && (await top()) === "");
    await wait(300);
    is("and that stays said when the page was asked for again", (await bar()) === "navidrome took too long to answer. | undo" && (await top()) === "");
    await shot(page, "playlists-undo-failed");
    await see(() => (window.FAILS.playlist_back = null));
    await undo();
    is("then they are back where they were", await many(before.length) && (await titles()).join() === before.join() && (await bar()) === "");
    const [first, last] = (await asked("playlist_back")).slice(-2);
    is("it says how many there are without them, so that it can go on where it stopped", first.left === before.length - 1 && JSON.stringify(first) === JSON.stringify(last));

    // Without a connection, and one that can't be taken back at all.
    await see(() => severalOut([view.querySelectorAll(".track")[1]]));
    await many(before.length - 1);
    await see(() => (window.FAKE_NO_LINE = true));
    await until(() => !lineUp);
    for (const nth of [1, 2, 3]) await page.keyboard.press("Control+z");
    is("without a connection an Undo is kept, however often it is pressed", (await asked("playlist_back")).length === 2 && (await bar()).startsWith("reconnect to edit playlists."));
    await see(() => (window.FAKE_NO_LINE = false));
    await until(() => lineUp && shown);
    await wait(300);
    await page.keyboard.press("Control+z");
    is("and it goes once the connection is back", await many(before.length) && (await titles()).join() === before.join());

    // The Rust side found out before the page did.
    await see(() => ((window.OLD_COPY = true), refreshUnasked()));
    is("a playlist that is a kept copy says that there is no connection", await until(() => !lineUp && !byId("no-line").hidden) && await many(before.length));
    const looked = (await asked("playlist")).length;
    await see(() => (window.OLD_COPY = false));
    is("and is asked for again once there is one", await until((looked) => lineUp && byId("no-line").hidden && window.FAKE_ASKED.filter(([name]) => name === "playlist").length > looked, looked));
    await until(() => !again);
    await see(() => severalOut([view.querySelectorAll(".track")[0]]));
    await many(before.length - 1);
    await see(() => severalOut([view.querySelectorAll(".track")[0]]));
    await many(before.length - 2);
    await see(() => (window.FAILS.playlist_back = "The playlist was changed from somewhere else meanwhile. Nothing was done. Try again."));
    const told = (await asked("playlist_back")).length;
    for (const nth of [1, 2]) {
      await page.keyboard.press("Control+z");
      await until((count) => window.FAKE_ASKED.filter(([name]) => name === "playlist_back").length === count && !carry.back, told + nth);
    }
    await see(() => (window.FAILS.playlist_back = null));
    await page.keyboard.press("Control+z");
    is("one that fails twice is let go, and the one before it has its turn", await many(before.length - 1) && (await asked("playlist_back")).at(-1).songs[0].song !== (await asked("playlist_back")).at(-2).songs[0].song);

    // What was moved has an Undo in sight too.
    const now = await titles();
    await see(() => view.querySelector(".grip").focus());
    await page.keyboard.press("ArrowDown");
    await until((first) => view.querySelector(".track-title").textContent !== first, now[0]);
    is("a song that was moved says so at the foot, with an Undo", (await bar()) === `"${now[0]}" moved | undo`.toLowerCase());
    await shot(page, "playlists-moved");
    await undo();
    is("and Undo puts it back", await until((first) => view.querySelector(".track-title").textContent === first, now[0]) && (await titles()).join() === now.join());

    // Into a folder, by the menu.
    await see(() => window.__TAURI__.core.invoke("folder_make", { name: "Moods", parent: null }));
    await see(() => window.__TAURI__.core.invoke("folder_make", { name: "Years", parent: null }));
    await to({ kind: "playlists" });
    const top_ = (name) => see((name) => [...view.querySelectorAll(":scope > .grid .card-title")].some((one) => one.textContent === name), name);
    await edit("Late night", "Move to folder");
    await page.locator("#ask").getByText("Moods").click();
    is("a playlist that goes into a folder by the menu has an Undo", await until(() => /Late night is in Moods now/.test(document.querySelector(".several-bar")?.textContent)) && await until(() => ![...view.querySelectorAll(":scope > .grid .card-title")].some((one) => one.textContent === "Late night")) && (await bar()).endsWith("| undo"));
    await shot(page, "playlists-in-folder");
    await page.keyboard.press("Control+z");
    is("and Ctrl+Z takes it out again", await until(() => [...view.querySelectorAll(":scope > .grid .card-title")].some((one) => one.textContent === "Late night")));
    await edit("Years", "Move to folder");
    await page.locator("#ask").getByText("Moods").click();
    await until(() => ![...view.querySelectorAll(":scope > .grid .card-title")].some((one) => one.textContent === "Years"));
    is("so does a folder", (await bar()) === "years is in moods now | undo" && !(await top_("Years")));
    await undo();
    is("which comes back too", await until(() => [...view.querySelectorAll(":scope > .grid .card-title")].some((one) => one.textContent === "Years")));
    await to({ kind: "playlist", id: "pl-1" });
    const name = await see(() => view.querySelector(".display-m").textContent);
    await edit(name, "Move to folder");
    await page.locator("#ask").getByText("Years").click();
    await until(() => byId("several") && !byId("several").hidden);
    is("moved from its own page it says so there", (await bar()) === `${name} is in years now | undo`.toLowerCase());
    await page.keyboard.press("Control+z");
    await until(() => window.FAKE_ASKED.filter(([one]) => one === "playlist_put").at(-1)[1].folder === null);
    is("and Ctrl+Z takes back that there, and nothing of its songs", (await asked("playlist_put")).at(-1).id === "pl-1" && (await bar()) === "");
    await page.close();
  }

  if (part("playlists-says")) {
    await start();
    await to({ kind: "songs" });
    await until(() => view.querySelectorAll(".track").length > 40);
    const add = async () => {
      await see(() => { const row = [...view.querySelectorAll(".track")].find((one) => one.getBoundingClientRect().top > 200); row.querySelector('[data-sign="listAdd"]').click(); });
      await page.locator("#ask .ask-list button").first().click();
    };
    await add();
    await until(() => /added to/.test(byId("library-said").textContent));
    is("at the top of a list what came of adding a song is said over it", /^1 song added to .+\.$/.test(await top()) && (await bar()) === "");
    await see(() => { said("library-said", "", false); scroller().scrollTop = 1500; });
    await add();
    is("further down it is said at the foot, where it is seen", await until(() => byId("several") && !byId("several").hidden) && /^nothing new for .+ 1 was in it already\.$|^1 song added to .+\.$/.test(await bar()) && (await top()) === "");
    is("and the list stays where it was", (await see(() => scroller().scrollTop)) === 1500);
    await shot(page, "playlists-added");
    await see(() => (window.FAILS.playlist_add = "Navidrome can't be reached."));
    // What is picked stays picked, and its keys stay there.
    await see(() => { const all = [...view.querySelectorAll(".track")], at = all.findIndex((one) => one.getBoundingClientRect().top > 200); severalPick(new Set(all.slice(at, at + 3))); });
    await page.locator(".several-key", { hasText: "Add to playlist" }).click();
    await page.locator("#ask .ask-list button").first().click();
    is("so is a refusal, in red, and what was picked stays picked", await until(() => /^navidrome can't be reached/i.test(document.querySelector(".several-said").textContent)) && await see(() => several.rows.size === 3 && document.querySelector(".several-said").classList.contains("is-wrong") && document.querySelectorAll(".several-key").length > 2));
    await shot(page, "playlists-refused");
    await see(() => several.rows.size && severalPick(new Set([...several.rows].slice(0, 2))));
    is("the next pick says how many again", (await bar()).startsWith("2 songs |") && await see(() => !document.querySelector(".several-said.is-wrong")));
    await see(() => (window.FAILS.playlist_add = null));
    await page.locator(".several-key", { hasText: "Add to queue" }).click();
    is("and what was done with them is said there", await until(() => document.querySelector(".several-said")?.textContent === "2 songs added to the queue.") && (await top()) === "" && await see(() => !several.rows.size));
    await page.close();

    // A new one in a folder, while Atlas is away.
    await start();
    await see(() => window.__TAURI__.core.invoke("folder_make", { name: "Moods", parent: null }));
    await to({ kind: "playlists", id: "f-0" });
    const make = async (name) => {
      await page.getByRole("button", { name: "New playlist" }).click();
      await page.keyboard.type(name);
      await page.keyboard.press("Enter");
      return until((name) => shown && here.kind === "playlist" && view.querySelector(".display-m")?.textContent === name, name);
    };
    is("a playlist that is made in a folder goes into it", await make("Rain") && (await asked("playlist_make")).at(-1).folder === "f-0" && /^Nothing in it yet/.test(await top()));
    await page.click("#back");
    is("and stands there", await until(() => shown && here.id === "f-0" && [...view.querySelectorAll(".card-title")].some((one) => one.textContent === "Rain")));
    await see(() => (window.FAKE_NO_ATLAS = true));
    is("when it does not get there its page says why", await make("Snow") && (await top()) === "It is made, but it is not in the folder. Atlas can't be reached: it took too long to answer.");
    await page.close();

    // A photo from an iPhone.
    await start();
    await to({ kind: "playlist", id: "pl-0" });
    const choose = page.waitForEvent("filechooser");
    await edit("Late night", "New cover");
    const chooser = await choose;
    is("the window for a cover offers no kind of picture that can't be read", await see(() => /\.jpg/.test(fileKey.accept) && !/hei|image\/\*/.test(fileKey.accept)));
    await chooser.setFiles({ name: "IMG_0042.HEIC", mimeType: "image/heic", buffer: Buffer.from("ftypheic") });
    is("and for a HEIC it says what to do", await until(() => /^HEIC photos can't be read here\. Save it as a JPG first/.test(byId("library-said").textContent)) && (await asked("playlist_cover")).length === 0);
    await page.close();
  }

  // Small and large covers (listSizeKey in app/ui/playlists.js).
  if (part("playlists-size")) {
    await start();
    await to({ kind: "playlists" });
    const key = page.locator("#view .list-size");
    is("where none is pinned the playlists have no heading, and no key", (await key.count()) === 0);
    const folder = await see(async () => {
      const ask = window.__TAURI__.core.invoke, { id } = await ask("folder_make", { name: "Moods", parent: null });
      for (const list of ["pl-1", "pl-2", "pl-3", "pl-4"]) await ask("playlist_put", { id: list, folder: id });
      await ask("playlist_pin", { id: "pl-0", on: true });
      await refresh(true);
      return id;
    });
    await until(() => view.querySelector(".pins") && view.querySelector(".lists-grid .folder-covers .cover"));
    // How wide a card is and how many stand in a row, and the sizes of what is in it.
    const grid = () => see(() => {
      const all = [...view.querySelectorAll(".lists-grid > *")], box = (one) => one.getBoundingClientRect(), top = box(all[0]).top, type = (of) => { const how = getComputedStyle(view.querySelector(`.lists-grid ${of}`)); return `${how.fontSize}/${how.lineHeight}`; };
      const covers = view.querySelector(".lists-grid .folder-covers"), [one, two] = covers ? [...covers.children].map(box) : [];
      return { wide: box(all[0]).width, row: getComputedStyle(view.querySelector(".lists-grid")).gridTemplateColumns.split(" ").length, name: type(".card-title"), count: type(".card > .small"), around: one && Math.round(one.left - box(covers).left), between: two && Math.round(two.left - one.right), pin: view.querySelector(".pin") && box(view.querySelector(".pin")).width };
    });
    const says = () => key.evaluate((one) => `${one.dataset.sign}: ${one.title}`);
    const large = await grid();
    is("they start large, with the key at the end of the heading", large.wide >= 150 && (await says()) === "small: Show them smaller" && await see(() => {
      const head = view.querySelector(".list-size").closest(".artist-kind"), right = (one) => one.getBoundingClientRect().right;
      return head.querySelector("h3").textContent === "All playlists" && head.nextElementSibling.matches(".lists-grid") && Math.abs(right(view.querySelector(".list-size")) - right(head)) < 1;
    }));
    await see(() => view.querySelector(".lists-grid").scrollIntoView({ block: "end" }));
    await wait(500);
    await shot(page, "playlists-large");
    // Where everything is right after the press: where it was. The page is at its end, and gets shorter.
    const jump = await see(() => {
      const spots = () => [...view.querySelectorAll(".lists-grid > *"), view.querySelector(".list-size"), view.querySelector(".pin")].map((one) => one.getBoundingClientRect()), were = spots();
      view.querySelector(".list-size").click();
      return Math.max(...spots().map((now, nth) => Math.max(Math.abs(now.left - were[nth].left), Math.abs(now.top - were[nth].top), Math.abs(now.width - were[nth].width))));
    });
    is(`pressed, each goes from where it was and as large as it was, and nothing else jumps (${jump.toFixed(1)} px off)`, jump < 2);
    await until(() => !view.getAnimations({ subtree: true }).some((one) => one.id === "size"));
    const small = await grid();
    is("then they are small, more in a row, and what is pinned is as it was", small.wide >= 112 && small.wide < 150 && small.row > large.row && small.pin === large.pin);
    is("with small words, and less room around a folder's covers", `${small.name} ${small.count} ${small.around} ${small.between}` === "12px/16px 11px/14px 8 5" && `${large.around} ${large.between}` === "13 8");
    is("the key says the way back, and the choice is kept", (await says()) === "large: Show them larger" && (await see(() => localStorage.getItem("lists-small"))) === "on");
    const last = page.locator("#view .list-spot:not(.has-edit-only)").first();
    await last.hover();
    await wait(300);
    is("the pencil and the pin come with the mouse, both on the cover", await last.evaluate((spot) => {
      const cover = spot.querySelector(".cover").getBoundingClientRect(), keys = [...spot.querySelectorAll(".mini")];
      return keys.length === 2 && keys.every((one) => { const box = one.getBoundingClientRect(); return getComputedStyle(one).opacity === "1" && box.left >= cover.left && box.right <= cover.right && box.top >= cover.top; });
    }));
    await shot(page, "playlists-small");
    await to({ kind: "playlists", id: folder });
    is("in a folder they are small too, without a key", (await grid()).wide === small.wide && (await key.count()) === 0);
    await see(() => back());
    await until(() => shown && here.kind === "playlists" && !here.id);
    await see(async () => { await window.__TAURI__.core.invoke("playlist_pin", { id: "pl-0", on: false }); await refresh(true); });
    is("small ones have the heading with none pinned too, so that there is a way back", await until(() => !view.querySelector(".pins")) && (await says()) === "large: Show them larger");
    await key.click();
    await until(() => !view.getAnimations({ subtree: true }).some((one) => one.id === "size"));
    is("and pressed again they are as large as before", (await grid()).wide === large.wide && (await says()) === "small: Show them smaller" && (await see(() => localStorage.getItem("lists-small"))) === "off");
    await key.click();
    await page.reload();
    await until(() => typeof byId === "function" && !byId("top").hidden && Boolean(here) && shown);
    await to({ kind: "playlists" });
    is("opened anew they are as they were chosen", (await grid()).wide === small.wide && (await says()) === "large: Show them larger");
    await page.setViewportSize({ width: 820, height: 700 });
    await wait(300);
    is("a small window has them in the same way", await see(() => view.scrollWidth <= view.clientWidth + 1) && (await grid()).wide >= 112 && (await grid()).row >= 3);
    await shot(page, "playlists-small-window");
    await page.close();
  }

  if (part("playlists-again")) {
    await start();
    await to({ kind: "playlists" });
    await to({ kind: "playlist", id: "pl-1" });
    const elsewhere = (name) => see((name) => window.__TAURI__.core.invoke("playlist_rename", { id: "pl-0", name }), name);
    const sees = (name) => until((name) => view.textContent.includes(name), name, 1500);
    await elsewhere("From the phone");
    await see(() => back());
    await wait(300);
    is("Back to a page that was there a moment ago asks nothing", !(await see(() => view.textContent.includes("From the phone"))));
    await to({ kind: "playlist", id: "pl-1" });
    await see(() => (window.AGO += 20000));
    await see(() => back());
    is("Back brings what another device changed meanwhile", await sees("From the phone"));
    await elsewhere("And again");
    const comes = () => see(() => window.dispatchEvent(new Event("focus")));
    await comes();
    await wait(700);
    is("coming to the front at once asks nothing either", !(await see(() => view.textContent.includes("And again"))));
    await see(() => (window.AGO += 20000));
    await see(() => byId("ask-inside").replaceChildren() || byId("ask").showModal());
    await comes();
    await wait(700);
    is("nor does it while something is being asked", !(await see(() => view.textContent.includes("And again"))));
    await see(() => byId("ask").close());
    await comes();
    is("later it does", await sees("And again"));

    // An edit on a page that is old by then.
    await to({ kind: "playlist", id: "pl-0" });
    const count = (await titles()).length;
    await see(() => window.__TAURI__.core.invoke("playlist_take", { id: "pl-0", songs: [{ at: 1, song: view.querySelector(".track").dataset.song }] }));
    await see(() => severalOut([view.querySelectorAll(".track")[2]]));
    is("what was refused because it was changed elsewhere says so, and the page is as it is now", await many(count - 1) && await until(() => /^The playlist was changed from somewhere else meanwhile/.test(byId("library-said").textContent)) && await see(() => byId("library-said").classList.contains("is-wrong")));
    await see(() => severalOut([view.querySelectorAll(".track")[2]]));
    is("so that the next press goes", await many(count - 2));
    await page.close();

    // What is not here yet, and a look that nobody answers. Half a minute is a moment here.
    await start();
    await see(() => {
      const own = window.setTimeout;
      window.setTimeout = (what, long, ...more) => own(what, long === 30000 ? 150 : long, ...more);
      window.FAKE_ABSENT = { id: "x", source: "Apple Music", songs: [{ after: 1, title: "QKThr", artist: "Aphex Twin", album: "Drukqs", seconds: 86, wanted: "w-1", line: "Downloading 40%", more: "", stands: "moving", far: 0.4, retry: "w-1", again: {} }] };
    });
    await to({ kind: "playlist", id: "pl-0" });
    const looks = () => see(() => window.FAKE_ASKED.filter(([name]) => name === "playlist").length);
    await see(() => (window.FAILS.playlist = "Navidrome took too long to answer."));
    await until(() => /took too long/.test(byId("library-said").textContent));
    await see(() => (window.FAILS.playlist = null));
    const then = await looks();
    await wait(700);
    is("after a look that nobody answered it is looked again", (await looks()) > then + 1);
    await see(() => void go({ kind: "explore" }));
    await until(() => shown && here.kind === "explore");
    await wait(400);
    const away = await looks();
    await see(() => back());
    await wait(700);
    is("and once Back brings the page", (await looks()) > away + 1);
    // The same answer as before: the key is there to be pressed again.
    await see(() => { const own = window.__TAURI__.core.invoke; window.__TAURI__.core.invoke = async (name, ...given) => { const got = await own(name, ...given); return name === "playlist" && given[0].have ? { same: true } : got; }; });
    const once = page.locator('#view button[aria-label^="Have deepcrate look once more"]');
    await once.click();
    await until(() => window.FAKE_ASKED.some(([name]) => name === "want_again"));
    await wait(200);
    is("a key that changed nothing can be pressed again", await once.isEnabled());
    await page.close();

    // A song held at the edge, with the mouse still.
    await start({ width: 1280, height: 560 });
    await to({ kind: "playlist", id: "pl-0" });
    await see(() => (scroller().scrollTop = 0));
    const grip = await page.locator("#view .grip").first().boundingBox();
    await page.mouse.move(grip.x + 8, grip.y + 8);
    await page.mouse.down();
    const edge = await see(() => Math.min(scroller().getBoundingClientRect().bottom, byId("bar").getBoundingClientRect().top) - 10);
    await page.mouse.move(grip.x + 8, edge, { steps: 3 });
    is("a song that is held at the edge of the page scrolls it on, also with the mouse still", await until(() => scroller().scrollTop > scroller().scrollHeight - scroller().clientHeight - 2));
    is("and the line of where it goes comes along", await see(() => view.querySelector(".track:last-of-type").matches(".is-after")));
    await page.keyboard.press("Escape");
    const stood = await see(() => { scroller().scrollTop = 0; return new Promise((done) => setTimeout(() => done(scroller().scrollTop), 200)); });
    is("let go, it stands", stood === 0);
    await page.mouse.up();
    await page.close();

    // More like it, when nobody answers.
    await start();
    await to({ kind: "vibe", words: "Sad, slow" });
    await many(25);
    await page.getByText("More like it").click();
    await many(50);
    await see(() => (window.FAILS.vibe = "Atlas can't be reached."));
    await page.getByText("More like it").click();
    await until(() => /can't be reached/.test(document.querySelector(".vibe-told").textContent));
    await see(() => { window.FAILS.vibe = null; refreshLibrary(); });
    is("more that did not come is asked for again under what there is", await many(60));
    await page.close();
  }
};
