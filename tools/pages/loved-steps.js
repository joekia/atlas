// The list of every song that is loved, the heart of an album on every page of it, an artist's newest release and best known songs,
// and who made a song once the connection is back (app/ui/favorites.js, artist.js and people.js).
// Called at the end of steps.js, and cut into parts as it is.
"use strict";
module.exports = async ({ part, open, is, shot }) => {
  if (!part("loved")) return;
  const page = await open({ width: 1280, height: 800 });
  // (a press that can't be made is a check that misses, and not half a minute)
  page.setDefaultTimeout(5000);
  const see = (what, given) => page.evaluate(what, given);
  const until = (what, of, timeout = 5000) => page.waitForFunction(what, of, { timeout }).then(() => true, () => false);
  const asked = (name) => see((name) => window.FAKE_ASKED.filter(([one]) => one === name).map(([, given]) => given), name);
  const to = async (place) => {
    await see((place) => void go(place), place);
    await until((place) => shown && here.kind === place.kind && here.id === place.id, place);
  };

  // Every song that is loved.
  await page.click("#go-favorites");
  await until(() => here.kind === "favorites" && shown);
  const way = page.locator(".fav-band .shelf-all");
  is("Favorites has a way to all the songs that are loved", await way.isVisible().catch(() => false));
  await way.click().catch(() => {});
  is("they are one under the other, with their name, their keys and the tab", await until(() => here.kind === "loved" && shown && document.querySelectorAll("#view .track").length === 24) && await see(() =>
    /^24 songs .* every song you love$/.test(document.querySelector(".fav-band .ma-data").textContent) && document.querySelectorAll(".fav-band .artist-keys button").length === 3 && !document.querySelector(".fav-strip") && byId("go-favorites").classList.contains("is-on")));
  await page.waitForTimeout(900);
  await shot(page, "loved");
  await page.click("#shows");
  is("with what its rows can show", (await page.locator("#shows-menu").innerText()).toLowerCase().startsWith("songs show"));
  await page.keyboard.press("Escape");
  const title = page.locator("#view .track .track-title").nth(4);
  if (await title.count()) await title.click();
  const played = (await asked("queue_play")).pop();
  is("a press on one plays from there on", played?.at === 4 && played.songs.length === 24 && played.from.kind === "favorites");
  const before = (await asked("favorites")).length;
  await page.locator("#view .track .track-heart").nth(2).click({ force: true }).catch(() => {});
  is("a heart that is taken back has the list asked for again", await until((before) => window.FAKE_ASKED.filter(([name]) => name === "favorites").length > before, before));
  await page.click("#back");
  is("Back leads to Favorites", await until(() => here.kind === "favorites" && shown && document.querySelector(".fav-strip")));
  await page.click(".fav-name");
  is("its name leads there too", await until(() => here.kind === "loved" && shown));

  // The heart comes right after Play (Joey, Jan 2, 2027): as the page reads, from left to right, and by the Tab key.
  const inOrder = async (row) => {
    const read = await see((row) => [...document.querySelectorAll(`${row} button`)].map((key) => key.dataset.sign).join(), row);
    const seen = await see((row) => [...document.querySelectorAll(`${row} button`)].sort((a, b) => a.getBoundingClientRect().left - b.getBoundingClientRect().left).map((key) => key.dataset.sign).join(), row);
    const byTab = [];
    await page.locator(`${row} button`).first().focus();
    for (const unused of read.split(",")) {
      byTab.push(await see(() => document.activeElement.dataset.sign));
      await page.keyboard.press("Tab");
    }
    return seen === read && byTab.join() === read ? read : `read ${read}, seen ${seen}, by Tab ${byTab}`;
  };
  // One album on two pages that are kept for Back.
  await to({ kind: "album", id: "al-1" });
  const ofAlbum = await inOrder(".release-actions");
  is("an album's keys are Play, the heart, Play next, Add to queue, Add to playlist and its settings", ofAlbum === "play,love,playNext,playLast,listAdd,edit");
  await shot(page, "album-keys");
  await to({ kind: "artist", id: "ar-1" });
  const ofArtist = await inOrder(".artist-keys");
  is("an artist's are Play, the heart, Shuffle, Add to queue and the look", ofArtist === "play,love,shuffle,playLast,look");
  if (!/^play,love,playNext/.test(ofAlbum) || !/^play,love,shuffle/.test(ofArtist)) console.log(`     the album: ${ofAlbum}. The artist: ${ofArtist}`);
  await shot(page, "artist-keys");
  await to({ kind: "album", id: "al-1" });
  await page.locator(".release-actions .love-key").click();
  await until(() => /^Loved/.test(document.querySelector(".release-actions .love-key").getAttribute("aria-label")));
  await see(() => back());
  await see(() => back());
  is("the heart of an album is the same on the page that was left before", await see(() => here.kind === "album") && /^Loved/.test(await page.locator(".release-actions .love-key").getAttribute("aria-label")));
  await page.locator(".release-actions .love-key").click();
  await page.waitForTimeout(200);
  is("and it takes it back", (await asked("love_mark")).pop().on === false);

  // The artist's page.
  const best = () => see(() => ({
    head: document.querySelector(".artist-best-songs h3")?.textContent, rows: [...document.querySelectorAll(".artist-best-songs :is(.track, .absent)")].map((row) => `${row.querySelector(".track-number").textContent} ${row.querySelector(".track-title, .absent-title").textContent}${row.matches(".absent") ? "*" : ""}`),
    newest: document.querySelector(".artist-newest .card-title")?.textContent, top: Math.round(document.querySelector(".artist-page > .artist-kind")?.getBoundingClientRect().top), part: document.querySelector(".artist-best")?.hidden,
  }));
  await to({ kind: "artist", id: "ar-1" });
  await page.waitForTimeout(600);
  const plain = await best();
  is("an artist nobody knows more of has no best known songs", !plain.head && !plain.newest);
  await see(() => {
    window.FAKE_ARTIST = { newest: 4, genre: "House" };
    window.FAKE_TOP = ({ many, song }) => many(20, (n) => (n === 1 || n === 7 ? { release: { id: `rec-${n}`, title: `Not here ${n}`, artist: "Tall Houses", of: "Low Orbit", kind: "song", wanted: null } } : { song: song(n) }));
  });
  await see(() => go({ kind: "explore" }));
  await to({ kind: "artist", id: "ar-1" });
  await until(() => document.querySelectorAll(".artist-best-songs :is(.track, .absent)").length === 5);
  let now = await best();
  is("an artist has the five best known songs, and the newest release beside them", now.head === "Top songs" && now.rows.length === 5 && now.rows[0] === "1 Opening" && now.rows[1] === "2 Not here 1*" && Boolean(now.newest));
  is("and the genre stands with the facts", await until(() => document.querySelector(".artist-facts")?.textContent.startsWith("House")));
  is("they are asked for with the artist's albums", JSON.stringify((await asked("artist_top")).pop()) === JSON.stringify({ id: "ar-1", name: "Tall Houses", albums: Array.from({ length: 8 }, (unused, n) => `al-${n}`) }));
  await page.waitForTimeout(700);
  await shot(page, "artist-best");
  const mark = page.locator(".artist-best .absent .want-key").first();
  await mark.click().catch(() => {});
  is("the bookmark puts one that is not here on the wishlist", await until(() => document.querySelector(".artist-best .absent .absent-line")?.textContent === "On your wishlist") && (await asked("want_add")).pop().what.source === "top-songs");
  // How light its sign is, and the ground it stands on.
  const sign = () => see(() => {
    const { color, backgroundColor } = getComputedStyle(document.querySelector(".artist-best .absent .want-key")), light = (words) => { const [red, , , solid = 1] = words.match(/[\d.]+/g).map(Number); return red * solid; };
    return light(color) - light(backgroundColor);
  });
  await page.waitForTimeout(400);
  const pointed = await sign();
  await page.mouse.move(5, 400);
  await see(() => document.activeElement.blur());
  await page.waitForTimeout(400);
  is("its sign can be seen, pointed at and not", pointed < -120 && (await sign()) > 120);
  await shot(page, "artist-best-wanted");
  await page.locator(".artist-best .track .track-title").nth(1).click().catch(() => {});
  const line = (await asked("queue_play")).pop();
  is("a press on one plays the ones that are here", line.at === 1 && line.songs.length === 4 && line.from.kind === "artist");
  await page.locator(".artist-best .shelf-all").click().catch(() => {});
  now = await best();
  is("More brings all twenty, and goes", now.rows.length === 20 && now.rows[19].startsWith("20 ") && !(await page.locator(".artist-best .shelf-all").isVisible()) && await see(() => Boolean(document.activeElement.closest(".artist-best"))));
  await see(() => refresh(true));
  is("drawn again there are still twenty", (await best()).rows.length === 20);
  await see(() => { window.FAKE_TOP_WAIT = 1500; return go({ kind: "artist", id: "ar-1", order: "name" }); });
  is("in another order they are there at once", await see(() => here.order === "name") && (await best()).rows.length === 5);
  await see(() => delete window.FAKE_TOP_WAIT);
  await page.setViewportSize({ width: 700, height: 800 });
  await page.waitForTimeout(400);
  await shot(page, "artist-best-narrow");
  await page.setViewportSize({ width: 1280, height: 800 });

  // Nobody knows them: the ones that were played most here. And then they are known after all.
  await see(() => {
    window.FAKE_MOST = ({ many, song }) => many(7, (n) => ({ song: song(n + 30) }));
    window.FAKE_TOP_WAIT = 2500;
    return go({ kind: "explore" });
  });
  await to({ kind: "artist", id: "ar-2" });
  const room = await best();
  is("the ones that are played most stand there while the best known ones are on their way", await until(() => document.querySelector(".artist-best-songs h3")?.textContent === "Most played", null, 2000));
  now = await best();
  is("and the albums stay where they are", now.top === room.top && now.rows.length === 5);
  is("then the best known ones take their place", await until(() => document.querySelector(".artist-best-songs h3")?.textContent === "Top songs") && (await best()).top === room.top);
  if (now.top !== room.top) console.log(`     the albums were at ${room.top}, and are at ${now.top}`);
  await see(() => { delete window.FAKE_TOP; delete window.FAKE_TOP_WAIT; return go({ kind: "explore" }); });
  await to({ kind: "artist", id: "ar-3" });
  is("where nobody says what they are, it is the ones played most", await until(() => document.querySelector(".artist-best-songs h3")?.textContent === "Most played"));
  await see(() => { delete window.FAKE_MOST; delete window.FAKE_ARTIST; return go({ kind: "explore" }); });
  await to({ kind: "artist", id: "ar-4" });
  await page.waitForTimeout(500);
  is("and with neither there is no room left open", await see(() => !document.querySelector(".artist-best")?.offsetHeight));

  // Who made the song that plays, when it could not be asked for.
  await see(() => { window.FAKE_PEOPLE = () => { throw "Atlas can't be reached."; }; window.FAKE_NO_LINE = true; });
  await until(() => !lineUp);
  await page.click("#toggle-people");
  await until(() => byId("people-said").textContent.includes("Atlas can't be reached."));
  await page.waitForTimeout(5200);
  await see(() => { delete window.FAKE_PEOPLE; window.FAKE_NO_LINE = false; });
  is("who made the song is asked for again when the connection is back", await until(() => document.querySelectorAll("#people .person-row").length === 5 && !byId("people-said").textContent));
  await page.close();
};
