// The menus of a song and what they leave alone, one list at a time, and what is said where the hand is (app/ui/edit.js, several.js,
// queue.js and app.js). Called at the end of steps.js, and cut into parts as it is.
"use strict";
module.exports = async ({ part, open, is, shot }) => {
  let page;
  const see = (what, given) => page.evaluate(what, given);
  const until = (what, of, timeout = 5000) => page.waitForFunction(what, of, { timeout }).then(() => true, () => false);
  const wait = (long) => page.waitForTimeout(long);
  const start = async () => {
    page = await open({ width: 1400, height: 860 });
    await until(() => typeof byId === "function" && !byId("top").hidden && Boolean(here) && shown);
    page.setDefaultTimeout(5000);
  };
  const to = async (place) => {
    await see((place) => void go(place), place);
    await until((place) => shown && here.kind === place.kind && here.id === place.id, place);
  };
  const asked = (name) => see((name) => window.FAKE_ASKED.filter(([one]) => one === name).map(([, what]) => what), name);
  const menu = () => see(() => (editMenu.hidden ? "" : [...editMenu.children].map((row) => row.textContent.trim()).join(" | ")));
  const press = (words) => page.locator(".edit-menu .edit-row", { hasText: words }).click();
  const other = (of) => page.locator(of).first().click({ button: "right" });
  const picked = () => see(() => several.rows.size);

  if (part("menus")) {
    await start();
    await to({ kind: "playlist", id: "pl-0" });
    await until(() => document.querySelectorAll("#view .track").length > 5);

    // The lyrics beside the page go on by themselves.
    await page.click("#toggle-words");
    await until(() => sungRows.length > 4 && wordsOnShow());
    await see(() => showSung(1000));
    await wait(700);
    await page.locator("#view .track").nth(2).click({ button: "right", position: { x: 300, y: 20 } });
    // The app goes by the player's clock meanwhile and can take the line back at any moment, so it is remembered that it moved.
    const goesOn = () => see(async () => {
      const words = byId("words"), was = words.scrollTop, looks = () => (moved ||= words.scrollTop !== was);
      let moved = false;
      words.addEventListener("scroll", looks);
      for (let n = 0; n < 60 && !moved; n++) {
        showSung(60000);
        await new Promise((done) => setTimeout(done, 25));
      }
      await new Promise((done) => setTimeout(done, 100));
      words.removeEventListener("scroll", looks);
      return moved;
    });
    is("a song's menu stays when the lyrics beside the page go to the next line", (await goesOn()) && (await menu()).startsWith("Play | Play next"));
    await see(() => (byId("library").scrollTop += 120));
    is("it goes when the page is scrolled under it", await until(() => editMenu.hidden));
    await see(() => (byId("library").scrollTop = 0));

    // What the player refuses, while the queue is out of sight.
    const told = () => see(() => [byId("bar-said").textContent, byId("bar-said").classList.contains("is-wrong")]), NONE = "There is no other song in the library that could follow this one.";
    await see((none) => (window.FAKE_NO_RADIO = none), NONE);
    await other("#view .track");
    await press("Song radio");
    is("what the player refuses is said over it while the lyrics are in the queue's place", await until((none) => byId("bar-said").textContent === none, NONE) && (await told())[1]);
    await shot(page, "menus-refused");
    await see(() => said("bar-said", "", false));
    await page.click("#toggle-queue");
    await until(() => queueOnShow());
    await wait(400);
    await other("#view .track");
    await press("Song radio");
    is("and in the queue when that is on show, once", await until((none) => byId("queue-said").textContent === none, NONE) && (await told())[0] === "");
    await page.click("#toggle-queue");
    await until(() => !sideIsOpen());
    await wait(400);
    await other("#view .track");
    await press("Song radio");
    is("over the player when it is shut", await until((none) => byId("bar-said").textContent === none, NONE) && (await told())[1]);
    is("and it goes by itself", await until(() => byId("bar-said").textContent === "", null, 12000));
    await see(() => (window.FAKE_NO_RADIO = null));
    await page.click("#toggle-queue");
    await until(() => queueOnShow());

    // The heart.
    const plain = await see(() => [...document.querySelectorAll("#view .track")].findIndex((row) => !row.several.song.loved && row.dataset.song !== current().id));
    const row = `#view .track:nth-child(${plain + 1})`;
    await other(row);
    is("a song's menu has its heart", (await menu()).includes("Take out of the playlist | Love | Go to the album"));
    await press("Love");
    is("and gives it one", await until((row) => document.querySelector(row).classList.contains("is-loved"), row) && (await asked("love_song")).pop().on === true);
    await other(row);
    await press("Take the heart back");
    is("or takes it back", await until((row) => !document.querySelector(row).classList.contains("is-loved"), row) && (await asked("love_song")).pop().on === false);

    // Without a connection.
    await see(() => (window.FAKE_NO_LINE = true));
    await until(() => !lineUp);
    await other(row);
    is("not without a connection", !/Love|heart/.test(await menu()) && (await menu()).startsWith("Play | Play next"));
    await page.keyboard.press("Escape");
    await see(() => void addToQueue([1, 2, 3, 4].map((n) => ({ id: `s-${n}`, title: `Song ${n}` })), false));
    is("how many of them were added is said, and why not all", await until(() => byId("library-said").textContent === "2 of 4 songs added to the queue. The others need a connection."));
    await see(() => void addToQueue([1, 3].map((n) => ({ id: `s-${n}`, title: `Song ${n}` })), true));
    is("all of them are all of them", await until(() => byId("library-said").textContent === "2 songs added to the queue, to play next."));
    await see(() => (window.FAKE_NO_LINE = false));
    await until(() => lineUp && shown);

    // The queue goes on while its menu is open.
    await see(() => void songRadio(view.querySelectorAll(".track")[1].several.song));
    await until(() => queue.songs.length === 26 && queue.at === 0);
    await wait(500);
    const last = await see(() => queue.songs[4].id);
    await page.locator('#queue-box .queue-row[data-at="4"]').click({ button: "right" });
    await see(() => void steer("next"));
    await until(() => queue.at === 1);
    if (await menu()) await press("Play next").catch(() => {});
    is("Play next in the queue's menu goes by the song that plays at the press", await until((last) => queue.songs[queue.at + 1].id === last, last) && (await asked("queue_move")).pop()?.to === 2);

    // On the page it leads to, a row is not there.
    await to({ kind: "artist", id: await see(() => current().artist_id) });
    await wait(500);
    await page.click("#title", { button: "right" });
    is("on the artist's own page no row leads there", !(await menu()).includes("Go to the artist") && (await menu()).includes("Go to the album"));
    await page.keyboard.press("Escape");
    await page.click("#open-now");
    await until(() => nowIsOpen());
    await wait(500);
    await page.click("#title", { button: "right" });
    is("but from Now playing one does", (await menu()).includes("Go to the artist"));
    await page.keyboard.press("Escape");

    // The same on Now playing, whose lyrics are in the middle.
    await see(() => showSung(1000));
    await wait(700);
    await page.click("#now-more");
    is("the menu on Now playing stays at the next line too", (await goesOn()) && (await menu()).startsWith("Go to the artist"));
    await page.keyboard.press("Escape");

    // A release on the wishlist.
    await to({ kind: "history" });
    await until(() => document.querySelector("#view .past-row.is-outside .want-key"));
    await page.locator("#view .past-row.is-outside").first().scrollIntoViewIfNeeded();
    await other("#view .past-row.is-outside");
    is("a song that is not here can be wanted", (await menu()) === "Want it");
    await press("Want it");
    await until(() => document.querySelector("#view .past-row.is-outside .want-key").matches(".is-on"));
    await other("#view .past-row.is-outside");
    is("and its menu says what the press does then", (await menu()) === "Take it off your wishlist");
    await page.keyboard.press("Escape");

    // The songs on Favorites.
    await to({ kind: "favorites" });
    await page.locator("#view .fav-song").nth(1).click({ button: "right" });
    is("a song on Favorites has the menu of a song", (await menu()) === "Play | Play next | Add to queue | Add to playlist | Take the heart back | Go to the album | Go to the artist | Song radio");
    await wait(200);
    await shot(page, "menus-favorites");
    await press("Play next");
    is("which goes for that one", await until(() => window.FAKE_ASKED.some(([name, what]) => name === "queue_add" && what.next && what.songs.length === 1 && what.songs[0].id === "s-4")));
    await page.locator("#view .fav-song").nth(1).click({ button: "right" });
    await press(/^Play$/);
    is("Play plays from there on", await until(() => window.FAKE_ASKED.some(([name, what]) => name === "queue_play" && what.from?.kind === "favorites" && what.at === 1)));
    await page.close();
  }

  if (part("menus-lists")) {
    // This month's playlist ends with what was played most, which is not in it.
    await start();
    await see(() => {
      const day = new Date();
      window.FAKE_MONTHS = { "pl-0": `${day.getFullYear()}-${String(day.getMonth() + 1).padStart(2, "0")}` };
    });
    await to({ kind: "playlist", id: "pl-0" });
    await until(() => document.querySelectorAll(".month-end .track").length > 5);
    const [songs, more] = await see(() => [view.querySelectorAll(".track[data-at]").length, view.querySelectorAll(".month-end .track").length]), bar = () => see(() => document.querySelector(".several-bar").textContent);
    await page.locator("#view .track").nth(1).hover();
    await page.keyboard.press("Control+a");
    is("Ctrl+A keeps to the list that is pointed at", (await picked()) === songs && (await bar()).includes("Take out of the playlist"));
    await shot(page, "menus-one-list");
    await page.keyboard.press("Escape");
    await page.locator(".month-end .track").nth(1).scrollIntoViewIfNeeded();
    await page.locator(".month-end .track").nth(1).hover();
    await page.keyboard.press("Control+a");
    is("and takes the other one when the pointer is there", (await picked()) === more && !(await bar()).includes("Take out of the playlist"));
    await page.keyboard.press("Escape");
    await page.mouse.move(700, 20);
    await page.keyboard.press("Control+a");
    is("with the pointer elsewhere it is the longest", (await picked()) === Math.max(songs, more));
    await page.keyboard.press("Escape");

    // A pull past the end of the list, and Shift.
    await see((songs) => view.querySelectorAll(".track[data-at]")[songs - 1].scrollIntoView({ block: "center" }), songs);
    await wait(150);
    const spot = (of) => see((of) => { const box = document.querySelector(of).getBoundingClientRect(); return [box.left + 300, box.top + box.height / 2]; }, of);
    const from = await spot(`#view .track[data-at="${songs - 1}"]`), end = await spot(".month-end .track:nth-child(2)");
    await page.mouse.move(...from);
    await page.mouse.down();
    await page.mouse.move(...end, { steps: 24 });
    await page.mouse.up();
    is("a pull stays in the list it began in", (await picked()) === 2 && (await bar()).includes("Take out of the playlist"));
    await wait(100);
    await page.locator(".month-end .track").nth(1).locator(".track-artist").click({ modifiers: ["Shift"] });
    is("Shift and a click in another list pick that one song more", (await picked()) === 3);
    await page.keyboard.press("Delete");
    await wait(300);
    is("Delete leaves songs alone that are in no playlist", (await asked("playlist_take")).length === 0 && (await picked()) === 3);
    await page.keyboard.press("Escape");

    // The years of On this day are one list, as they play one after the other.
    await to({ kind: "thisday" });
    await until(() => document.querySelectorAll("#view .track[data-song]").length > 5);
    await wait(500);
    await page.locator("#view .track").first().hover();
    await page.keyboard.press("Control+a");
    is("the years of On this day are one list", (await picked()) === await see(() => view.querySelectorAll(".track[data-song]").length));
    await page.keyboard.press("Escape");
    await to({ kind: "history" });
    await page.locator(".past-view").nth(1).click();
    await until(() => document.querySelectorAll("#view .past-session .track[data-song]").length > 5);
    await page.locator("#view .past-session .track[data-song]").first().scrollIntoViewIfNeeded();
    await page.locator("#view .past-session .track[data-song]").first().hover();
    await page.keyboard.press("Control+a");
    is("a session of History is one", (await picked()) === await see(() => view.querySelector(".past-session").querySelectorAll(".track[data-song]").length));
    await page.close();
  }
};
