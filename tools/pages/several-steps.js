// Several songs at once, and the menu of a song (app/ui/several.js).
// Called at the end of steps.js, and cut into parts as it is.
"use strict";
module.exports = async ({ part, open, whole, is, shot }) => {
  if (!part("several") && !part("several-keys") && !part("several-narrow")) return;
  const page = await open({ width: 1280, height: 800 });
  const until = (what, of) => page.waitForFunction(what, of, { timeout: 5000 }).then(() => true, () => false);
  const asked = (name) => page.evaluate((wanted) => window.FAKE_ASKED.filter(([one]) => one === wanted).map(([, what]) => what), name);
  const titles = () => page.locator("#view .track .track-title").allInnerTexts();
  // Which rows are picked, by their place in the list, and what the bar says and offers.
  const picked = () => page.evaluate(() => [...document.querySelectorAll("#view .track")].flatMap((row, at) => (row.classList.contains("is-picked") ? [at] : [])).join());
  const bar = () => page.evaluate(() => (!byId("several") || byId("several").hidden ? "" : document.querySelector(".several-bar").innerText.trim().replace(/\s*\n\s*/g, " | ")));
  const menu = () => page.locator(".edit-menu .edit-row").allInnerTexts().then((all) => all.map((one) => one.trim()).join(" | "));
  const row = (nth) => page.locator("#view .track").nth(nth);
  const spot = async (nth, aside = 300) => { const box = await row(nth).boundingBox(); return [box.x + aside, box.y + box.height / 2]; };
  const pull = async (from, to, aside) => {
    await page.mouse.move(...(await spot(from, aside)));
    await page.mouse.down();
    await page.mouse.move(...(await spot(to, aside)), { steps: 8 });
  };
  const calm = () => page.waitForTimeout(250);
  const list = async (name) => {
    await page.click("#go-playlists");
    await page.locator("#view").getByText(name).first().click();
    await until(() => here.kind === "playlist" && document.querySelectorAll("#view .track").length > 5);
  };
  await list("Late night");
  const before = await titles(), plays = async () => (await asked("queue_play")).length;

  if (part("several")) {
    is("a song in a playlist has its cover, behind its number", await page.evaluate(() => [...document.querySelectorAll("#view .track")].every((row) => {
      const [number, cover, name] = [...row.children].map((one) => one.getBoundingClientRect());
      return row.children[0].matches(".grip") && row.children[1].matches("img.cover") && cover.width === 40 && cover.height === 40 && number.right <= cover.left && cover.right <= name.left;
    })));
    await pull(1, 4);
    is("pulling over songs picks them, and moves none", (await picked()) === "1,2,3,4" && await page.evaluate(() => !document.querySelector(".in-hand")));
    is("the bar says how many and what can be done", (await bar()) === "4 songs | Play next | Add to queue | Add to playlist | Take out of the playlist");
    await page.mouse.move(...(await spot(2)), { steps: 3 });
    is("back again it lets go of the last ones", (await picked()) === "1,2");
    await page.mouse.move(...(await spot(0)), { steps: 5 });
    is("and past the first it goes the other way", (await picked()) === "0,1");
    await page.mouse.move(...(await spot(3)), { steps: 5 });
    await page.mouse.up();
    await calm();
    is("let go, they stay picked and nothing plays", (await picked()) === "1,2,3" && (await plays()) === 0);
    is("the bar stands over the player and in sight", await page.evaluate(() => { const box = document.querySelector(".several-bar").getBoundingClientRect(); return box.bottom <= byId("bar").getBoundingClientRect().top && box.top > innerHeight / 2 && box.width > 300; }));
    await shot(page, "several");
    // What the player says stands at its left, over the page's foot.
    is("a message over the player lies on top of the bar", await page.evaluate(() => {
      const said = byId("bar-said"), was = said.textContent;
      said.textContent = "Something to read that goes on for a while, so that it reaches the bar with the songs in it.";
      const box = said.getBoundingClientRect(), bar = document.querySelector(".several-bar").getBoundingClientRect();
      const over = box.right > bar.left && box.bottom > bar.top, at = [Math.max(box.left, bar.left) + 20, Math.max(box.top, bar.top) + 10], top = document.elementFromPoint(...at);
      said.textContent = was;
      return over && said.contains(top) ? true : (console.log(`over ${over}, on top: ${top.className}`), false);
    }));
    is("and it stands above a note that stays", await page.evaluate(() => {
      const note = byId("bar-news"), bar = document.querySelector(".several-bar");
      byId("bar-news-said").textContent = "Playlists with a memory, and a name that is longer than most of them are";
      stackComes(note);
      const clear = bar.getBoundingClientRect().bottom <= note.getBoundingClientRect().top;
      stackGoes(note);
      return clear;
    }));
    await page.locator(".several-said").click({ button: "right" });
    is("the other button on the bar opens no menu of the song under it", await page.locator(".edit-menu").isHidden());
    await row(5).locator(".track-artist").click();
    await row(2).locator(".track-artist").click();
    is("a click picks one more, or lets one go", (await picked()) === "1,3,5" && (await plays()) === 0);
    await row(1).locator(".grip").click();
    is("so does one on its check", (await picked()) === "3,5");
    await pull(5, 7);
    await page.mouse.up();
    is("a pull from one that is picked lets go of them", (await picked()) === "3");
    await pull(4, 6);
    await page.keyboard.press("Escape");
    await page.mouse.up();
    is("Escape voids a pull, and what was picked before stays", (await picked()) === "3");
    await page.keyboard.press("Escape");
    is("Escape lets go of all of them, and the playlist stays on show", (await picked()) === "" && (await bar()) === "" && await page.evaluate(() => here.kind === "playlist"));
    await row(2).locator(".track-artist").click();
    is("then a click plays again", (await plays()) === 1 && (await picked()) === "");

    // Out, and back again.
    await pull(1, 3);
    await page.mouse.up();
    await page.locator(".several-key", { hasText: "Take out of the playlist" }).click();
    await until(() => document.querySelectorAll("#view .track").length === 5);
    is("they are taken out, all in one request", (await titles()).join() === [0, 4, 5, 6, 7].map((at) => before[at]).join() && (await asked("playlist_take")).length === 1 && (await asked("playlist_take"))[0].songs.map(({ at }) => at).join() === "2,3,4");
    is("the bar says so, with an Undo", (await bar()) === "3 songs taken out | UNDO" || (await bar()).toLowerCase() === "3 songs taken out | undo");
    await shot(page, "several-undo");
    await page.locator(".several-bar").getByText("Undo").click();
    await until(() => document.querySelectorAll("#view .track").length === 8);
    is("Undo puts them back where they were", (await titles()).join() === before.join() && (await bar()) === "");
    await page.keyboard.press("Control+a");
    is("Ctrl+A picks the whole list", (await picked()) === "0,1,2,3,4,5,6,7");
    await page.keyboard.press("Delete");
    await until(() => document.querySelectorAll("#view .track").length === 0);
    await page.keyboard.press("Control+z");
    is("Delete takes them out, and Ctrl+Z puts them back", await until(() => document.querySelectorAll("#view .track").length === 8) && (await titles()).join() === before.join() && (await bar()) === "");
    await row(6).hover();
    await row(6).getByText("x", { exact: true }).click();
    await until(() => document.querySelectorAll("#view .track").length === 7);
    is("the x of a row has the same Undo", (await bar()).toLowerCase() === `"${before[6]}" taken out | undo`.toLowerCase());
    await page.keyboard.press("Control+z");
    await until(() => document.querySelectorAll("#view .track").length === 8);
    await page.evaluate(() => (window.FAKE_CHANGED = true));
    await pull(0, 1);
    await page.mouse.up();
    await page.locator(".several-key", { hasText: "Take out of the playlist" }).click();
    await calm();
    const changed = await page.evaluate(() => byId("library-said").innerText || several.said?.words || "");
    is(`when it was changed meanwhile, that is said and they stay picked (${changed}; ${await picked()})`, changed.startsWith("The playlist was changed") && (await picked()) === "0,1");
    await page.evaluate(() => (window.FAKE_CHANGED = false));

    // By the number, all that are picked go together.
    const grip = async (nth) => { const box = await row(nth).locator(".grip").boundingBox(); return [box.x + box.width / 2, box.y + box.height / 2]; };
    // What is said over the list pushed it down, and WebKit scrolls after it once the hand moves.
    // At the end of the page, so that the sixth row is not at the edge, where the page would scroll on.
    await page.evaluate(() => (scroller().scrollTop = scroller().scrollHeight));
    await row(0).hover();
    await calm();
    const [x, y] = await grip(5);
    await page.mouse.move(...(await grip(0)));
    await page.mouse.down();
    await page.mouse.move(x, y + 26, { steps: 8 });
    is("the number moves all that are picked", await page.evaluate(() => document.querySelector(".in-hand").innerText.trim() === "2 songs" && document.querySelectorAll(".is-held").length === 2));
    await shot(page, "several-moved");
    await page.mouse.up();
    await until((first) => document.querySelector("#view .track-title").innerText === first, before[2]);
    is("they stand together where the line was", (await titles()).join() === [2, 3, 4, 5, 0, 1, 6, 7].map((at) => before[at]).join() && (await picked()) === "");
    await page.keyboard.press("Control+z");
    is("and Ctrl+Z takes that back", await until((first) => document.querySelector("#view .track-title").innerText === first, before[0]) && (await titles()).join() === before.join());

    // The menu of a row.
    const opens = async (nth, aside = 300) => { const at = await spot(nth, aside); await page.mouse.click(...at, { button: "right" }); return at; };
    const at = await opens(2);
    await page.waitForTimeout(250);
    is(`the other button opens a song's menu at the pointer (${await menu()})`, (await menu()) === "Play | Play next | Add to queue | Add to playlist | Take out of the playlist | Love | Go to the album | Go to the artist | Song radio | Pick several"
      && await page.evaluate(([x, y]) => { const box = document.querySelector(".edit-menu").getBoundingClientRect(); return Math.abs(box.left - x) < 2 && box.top <= y + 1 && box.bottom >= y - 1 && box.bottom < byId("bar").getBoundingClientRect().top; }, at));
    await shot(page, "several-menu");
    await page.locator(".edit-row", { hasText: "Play next" }).click();
    await calm();
    is("Play next puts it there", (await asked("queue_add")).pop().songs.length === 1 && (await page.evaluate(() => `${byId("library-said").innerText} ${document.querySelector(".several-said").innerText}`)).includes("to play next"));
    await opens(2);
    await page.locator(".edit-row", { hasText: "Pick several" }).click();
    is("Pick several begins with it", (await picked()) === "2");
    await row(4).locator(".track-artist").click({ modifiers: ["Shift"] });
    is("Shift and a click pick all up to there", (await picked()) === "2,3,4");
    await opens(3);
    is("on one that is picked the menu is for all of them", (await menu()) === "Play | Play next | Add to queue | Add to playlist | Take out of the playlist | Let them go");
    await page.keyboard.press("Escape");
    is("Escape shuts the menu first, and they stay picked", (await page.locator(".edit-menu").isHidden()) && (await picked()) === "2,3,4");
    await opens(0);
    is("on another one it is for that one", (await menu()).includes("Go to the album"));
    await page.keyboard.press("Escape");
    await opens(3);
    await page.locator(".edit-row", { hasText: "Add to queue" }).click();
    await until(() => !several.rows.size);
    is("Add to queue takes them in their order, says so at the foot, and lets go of them", (await asked("queue_add")).pop().songs.map(({ title }) => title).join() === [2, 3, 4].map((at) => before[at]).join()
      && (await bar()) === "3 songs added to the queue." && (await page.locator("#library-said").innerText()) === "");
    await pull(0, 1);
    await page.mouse.up();
    await page.locator(".several-key", { hasText: "Add to playlist" }).click();
    await page.locator("#ask .name").first().waitFor();
    await page.keyboard.press("Escape");
    await calm();
    is("a box that is shut without an answer leaves them picked", (await picked()) === "0,1");
    await page.locator(".several-key", { hasText: "Add to playlist" }).click();
    await page.locator("#ask .name").first().click();
    is("into another playlist", await until(() => !several.rows.size) && (await asked("playlist_add")).pop().songs.length === 2);
    await pull(0, 1);
    await page.mouse.up();
    await page.click("#go-explore");
    await calm();
    is("another page lets go of them", (await bar()) === "" && await page.evaluate(() => several.rows.size === 0 && !document.querySelector(".is-picked")));
  }

  if (part("several-keys")) {
    // Drawn again, they are still picked.
    await pull(1, 2);
    await page.mouse.up();
    await page.evaluate(() => { here.marks = []; return refresh(true); });
    is("a page that is drawn again has them picked still", (await picked()) === "1,2" && await page.evaluate(() => [...several.rows].every((row) => row.isConnected)));
    await page.keyboard.press("Escape");

    // In every other list.
    await page.click("#go-explore");
    await page.locator("#view .open-name").first().click();
    await until(() => here.kind === "mix" && document.querySelectorAll("#view .track").length > 20);
    is("the daily mix has covers behind its numbers too", await page.evaluate(() => [...document.querySelectorAll("#view .track")].every((row, at) => row.children[0].textContent === String(at + 1) && row.children[1].matches("img.cover"))));
    await page.locator("#view .track").nth(1).scrollIntoViewIfNeeded();
    await pull(0, 2);
    await page.mouse.up();
    is("there they can be picked, and taken out of nothing", (await bar()) === "3 songs | Play next | Add to queue | Add to playlist");
    // Near the foot of the page a pull scrolls it.
    await page.keyboard.press("Escape");
    const foot = await page.evaluate(() => byId("bar").getBoundingClientRect().top);
    await page.mouse.move(...(await spot(1)));
    await page.mouse.down();
    await page.mouse.move((await spot(1))[0], foot - 10, { steps: 6 });
    is("held at the foot of the page, it scrolls on and picks", await until(() => scroller().scrollTop > 400 && several.rows.size > 14));
    await page.mouse.up();
    await page.keyboard.press("Escape");
    await whole(page, "albums");
    await page.locator("#view .card").first().click();
    await until(() => here.kind === "album" && document.querySelectorAll("#view .track").length > 4);
    await row(1).locator(".track-title").click({ modifiers: ["Control"] });
    await row(3).locator(".track-title").click({ modifiers: ["Control"] });
    is("on an album Ctrl and a click pick one by one", (await picked()) === "1,3" && (await plays()) === 0);
    await shot(page, "several-album");
    await page.mouse.click(...(await spot(3)), { button: "right" });
    await page.locator(".edit-row", { hasText: /^Play$/ }).click();
    is("Play plays the ones that are picked", await until(() => window.FAKE_ASKED.some(([one]) => one === "queue_play")) && (await asked("queue_play")).pop().songs.length === 2);
    await page.mouse.click(...(await spot(0)), { button: "right" });
    is("on its own album a song does not lead there", !(await menu()).includes("Go to the album") && (await menu()).includes("Go to the artist"));
    await page.keyboard.press("Escape");
    await whole(page, "songs");
    await page.keyboard.press("Control+a");
    is("Ctrl+A on Songs picks those on show", await page.evaluate(() => several.rows.size > 50 && several.rows.size === document.querySelectorAll("#view .track").length));
    await page.keyboard.press("Escape");
    await page.click("#go-history");
    await until(() => here.kind === "history" && document.querySelectorAll("#view .track[data-song]").length > 3);
    await page.locator("#view .track[data-song]").first().scrollIntoViewIfNeeded();
    await page.locator("#view .track[data-song] .track-title").nth(0).click({ modifiers: ["Control"] });
    await page.locator("#view .track[data-song] .track-title").nth(2).click({ modifiers: ["Shift"] });
    const many = await page.evaluate(() => several.rows.size);
    await page.locator(".several-key", { hasText: "Add to queue" }).click();
    is("in the History too, where the songs are asked for first", many >= 2 && await until(() => !several.rows.size) && (await asked("history_songs")).length > 0 && (await asked("queue_add")).pop().songs.length > 0);

    // What is not here can't be picked, and its menu has what its keys do.
    await page.evaluate(() => (window.FAKE_ABSENT = { id: "spotify-X", source: "Spotify", songs: [{ after: 2, title: "QKThr", artist: "Aphex Twin", album: "Drukqs", seconds: 126, wanted: null, line: "", more: "", stands: "", far: null, retry: null, again: { kind: "song", title: "QKThr", artist: "Aphex Twin", album: "Drukqs", source: "playlist" } }] }));
    await list("Late night");
    await until(() => document.querySelector("#view .absent"));
    await pull(0, 3);
    await page.mouse.up();
    is("a song that is not here is passed over", (await bar()).startsWith("4 songs") && await page.evaluate(() => !document.querySelector(".absent.is-picked")));
    await page.keyboard.press("Escape");
    await page.locator("#view .absent").click({ button: "right" });
    is("its menu has what its own key does", (await menu()).toLowerCase() === "get it");
    await page.keyboard.press("Escape");

    // A finger: held, and then others are tapped or pulled over. A finger that moves at once scrolls.
    const finger = (kind, nth, by = 0) => page.evaluate(([kind, nth, by]) => {
      const row = document.querySelectorAll("#view .track")[nth], box = row.getBoundingClientRect(), at = { clientX: box.left + 300, clientY: box.top + box.height / 2 + by };
      (kind === "pointerdown" ? row.querySelector(".track-artist") : window).dispatchEvent(new PointerEvent(kind, { ...at, pointerId: 7, pointerType: "touch", isPrimary: true, bubbles: true, button: kind === "pointermove" ? -1 : 0, buttons: 1 }));
    }, [kind, nth, by]);
    await finger("pointerdown", 1);
    await finger("pointermove", 1, 30);
    await page.waitForTimeout(550);
    is("a finger that moves at once picks nothing", (await picked()) === "");
    await finger("pointerup", 1);
    await finger("pointerdown", 1);
    await page.waitForTimeout(550);
    is("a finger that holds a song picks it", (await picked()) === "1");
    await finger("pointermove", 3);
    is("and pulls over the others", (await picked()) === "1,2,3");
    await finger("pointerup", 3);
    await page.waitForTimeout(100);
    await row(6).locator(".track-artist").click();
    is("a tap picks one more", (await picked()) === "1,2,3,6");
    await page.setViewportSize({ width: 820, height: 640 });
    await calm();
    is("in a narrow window the bar has its signs only, and stands over the player", await page.evaluate(() => {
      const box = document.querySelector(".several-bar").getBoundingClientRect(), key = document.querySelector(".several-key span"), line = view.getBoundingClientRect();
      return box.left >= line.left - 1 && box.right <= line.right + 1 && box.bottom <= byId("bar").getBoundingClientRect().top + 1 && (line.width > 680 || !key.checkVisibility());
    }));
    await shot(page, "several-small");
  }

  // Every list of songs beside the queue, from the narrowest window that has it at the side (Dec 31, 2026: one letter of each name was left).
  if (part("several-narrow")) {
    const wrong = [], narrow = async (name) => {
      for (const width of [901, 960, 1080, 1180, 1280, 1440]) {
        await page.setViewportSize({ width, height: 700 });
        await page.waitForTimeout(150);
        for (const pointed of [false, true]) {
          if (pointed) await page.locator("#view .track").first().hover();
          else await page.mouse.move(2, 2);
          await page.waitForTimeout(150);
          const bad = await page.evaluate(() => [...document.querySelectorAll("#view .track, #view .absent")].slice(0, 12).flatMap((row) => {
            const box = row.getBoundingClientRect(), title = row.querySelector(".track-title, .absent-title"), bad = [];
            if (title.scrollWidth > title.clientWidth + 1 && title.clientWidth < 100) bad.push(`"${title.textContent}" has ${title.clientWidth}`);
            const all = [...row.querySelectorAll(".track-number, .cover, .track-title, .track-artist, .fact, .track-rate, .track-time, .mini, .found-line, .absent-title, .absent-artist, .absent-line, .absent-how button")]
              .filter((one) => one.checkVisibility({ opacityProperty: true, visibilityProperty: true })).map((one) => [one, one.getBoundingClientRect()]).filter(([, at]) => at.width && at.height);
            for (const [nth, [one, at]] of all.entries()) {
              if (at.right > box.right + 1 || at.left < box.left - 1 || at.bottom > box.bottom + 1 || at.top < box.top - 1) bad.push(`${one.className} hangs out`);
              for (const [other, its] of all.slice(nth + 1)) if (!one.contains(other) && at.left < its.right - 1 && its.left < at.right - 1 && at.top < its.bottom - 1 && its.top < at.bottom - 1) bad.push(`${one.className} lies over ${other.className}`);
            }
            return bad;
          }).concat(view.scrollWidth > view.clientWidth + 1 ? [`the page is ${view.scrollWidth} wide in ${view.clientWidth}`] : []));
          if (bad.length) wrong.push(`${name} at ${width}${pointed ? ", pointed at" : ""}: ${[...new Set(bad)].slice(0, 3).join("; ")}`);
          if (pointed && width === 960) await shot(page, `narrow-${name}`);
        }
      }
      await page.setViewportSize({ width: 1280, height: 800 });
    };
    await page.evaluate(() => openSide(true));
    await narrow("playlist");
    await page.evaluate(() => go({ kind: "mix" }));
    await until(() => here.kind === "mix" && document.querySelector("#view .track"));
    await narrow("mix");
    await page.evaluate(() => go({ kind: "songs", order: "title" }));
    await until(() => here.kind === "songs" && document.querySelector("#view .track"));
    await narrow("songs");
    // And the ones with columns of their own.
    await page.evaluate(() => go({ kind: "album", id: current().album_id }));
    await until(() => here.kind === "album" && document.querySelector(".album-songs .track"));
    await narrow("album");
    await page.evaluate(() => go({ kind: "chain", id: "ar-1 ar-3" }));
    await until(() => here.kind === "chain" && document.querySelector(".chain-step .track"));
    await narrow("chain");
    await page.click("#toggle-people");
    await page.locator("#people .person-row").first().click();
    await until(() => here.kind === "person" && document.querySelector(".person-songs .track"));
    await page.evaluate(() => (scroller().scrollTop = 200));
    await narrow("person");
    is(`beside the queue a song's name can be read in every window${wrong.length ? `: ${wrong.join(" | ")}` : ""}`, !wrong.length);
  }
  await page.close();
};
