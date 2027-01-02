// An album's page with the songs of its release that are not here (app/ui/absent.js). Called at the end of steps.js. What is said of them
// is the engine's, and is tried in engine/tests/absent.rs: here it is put together the same way from `RELEASE` and what was wished for.
"use strict";
module.exports = async ({ part, open, is: tells, shot }) => {
  const is = (words, right, found) => tells(right || found === undefined ? words : `${words}: ${JSON.stringify(found)}`, right);
  const WIDE = { width: 1280, height: 860 };
  let page;
  const see = (what, given) => page.evaluate(what, given);
  const until = (what, given) => page.waitForFunction(what, given, { timeout: 5000 }).then(() => true, () => false);
  const asked = (name) => see((name) => window.FAKE_ASKED.filter(([one]) => one === name).map(([, what]) => what), name);
  const row = (title) => page.locator("#view .absent", { hasText: title });
  const mark = (title) => row(title).locator(".absent-mark");
  const line = () => see(() => document.querySelector("#view .whole-told").innerText.replace(/\s+/g, " ").trim());
  const facts = () => see(() => document.querySelector("#view .about .ma-data").textContent);
  // The list from top to bottom: a song of ours with its number, what is missing in brackets, and what stands between them.
  const order = () => see(() => [...document.querySelectorAll("#view .album-songs > *")].filter((one) => one.checkVisibility()).map((one) => (one.matches(".track") ? one.querySelector(".track-number").textContent : one.matches(".absent") ? `(${one.querySelector(".track-number").textContent})` : one.innerText.trim())).join(" "));
  const settled = () => until(() => !document.querySelector("#view .is-sliding") && !view.getAnimations({ subtree: true }).some((one) => one.playState === "running"));

  // Albums by their number, `{ songs: [[title, seconds, disc, number]], here: numbers from 1, others, discs, more }`, as the engine tells them.
  const setUp = () => see(() => {
    const womack = [["Fly Me to the Moon", 129], ["Baby! You Oughta Think It Over", 156], ["I’m a Midnight Mover", 125], ["What Is This", 151], ["Somebody Special", 162], ["Take Me", 160], ["Moonlight in Vermont", 164],
      ["Love, the Time Is Now", 208], ["I’m in Love", 157], ["California Dreamin’", 202], ["No Money in My Pocket", 178], ["Lillie Mae", 131]];
    window.RELEASE = { "al-1": { title: "Fly Me to the Moon", artist: "Bobby Womack", year: 1968, songs: womack, here: [10] } };
    window.STANDS = {};
    // What is wished for by now: a wish that was refused is none.
    const wishes = () => {
      const on = new Map();
      for (const [name, what] of window.FAKE_ASKED) {
        if (name === "want_add" && !what.what.refused) on.set(`w-new-${what.what.mbid || what.what.title}`, what.what);
        if (name === "want_remove") on.delete(what.id);
      }
      return on;
    };
    window.FAKE_ALBUM = (id, song) => {
      const one = window.RELEASE[id];
      if (!one) return {};
      const own = (at) => ({ ...song(at), id: `s-${id}-${at}`, title: one.songs[at - 1][0], artist: one.artist, album: one.title, album_id: id, seconds: one.songs[at - 1][1], disc: one.songs[at - 1][2] || 1, track: one.songs[at - 1][3] || at, loved: false });
      const tracks = [...one.here.map(own), ...(one.others || []).map((title, at) => ({ ...song(40 + at), id: `s-${id}-x${at}`, title, artist: one.artist, track: 20 + at, disc: 1 }))];
      return { id, name: one.title, title: one.title, artist: one.artist, year: one.year, disambig: "", discs: new Set(tracks.map((track) => track.disc)).size, seconds: tracks.reduce((sum, track) => sum + track.seconds, 0), tracks };
    };
    window.FAKE_RELEASE = (id, ours) => {
      const one = window.RELEASE[id];
      if (!one || one.state) return { state: one?.state || "unsure", ...(one?.state === "none" ? { line: "ATLAS does not know which release this is, so it cannot tell which songs are missing." } : {}), again_in: one?.state === "looking" ? 1 : null };
      const on = wishes(), whole = [...on].find(([, what]) => what.kind === "album" && what.title === one.title)?.[0] || null;
      const missing = one.songs.length - one.here.length, long = missing > 25;
      let away = 0, wished = 0;
      const rows = one.songs.map(([title, seconds, disc = 1, number], at) => {
        if (one.here.includes(at + 1)) return { disc, song: `s-${id}-${at + 1}` };
        away += 1;
        const wanted = [...on].find(([, what]) => what.kind === "song" && what.title === title)?.[0] || null;
        if (wanted) wished += 1;
        const with_album = Boolean(!wanted && whole), elsewhere = (!wanted && !whole && one.elsewhere?.[title]) || null;
        return { disc, absent: { number: number || at + 1, title, artist: one.artist, who: one.who?.[title] || "", album: one.title, seconds, late: long && away > 10, with_album, elsewhere, again: { kind: "song", title, artist: one.artist, album: one.title, mbid: `rec-${id}-${at + 1}`, source: "musicbrainz" },
          wanted, line: with_album ? "With the album" : wanted ? "On your wishlist" : elsewhere ? `You have it on “${elsewhere.album}”` : "", more: "", stands: "", far: null, retry: null, ...(wanted ? window.STANDS[title] : {}) } };
      });
      const others = ours.filter((song) => !rows.some((row) => row.song === song)).map((song) => ({ disc: null, song })), left = missing - wished;
      if (!missing) return { state: "known" };
      return {
        state: "known", missing, discs: new Set(rows.map((row) => row.disc)).size, more: long ? `Show all ${missing}` : null, again_in: wished || whole ? 30 : null,
        count: `${one.here.length} of ${one.songs.length} songs${others.length ? `, ${others.length} more` : ""}`, rows: [...rows, ...others],
        ...(whole ? { line: "The album is on your wishlist.", off: { words: "Take it off", id: whole }, ...window.STANDS.album }
          : { line: !wished ? `This release has ${one.songs.length} songs. ${missing === 1 ? "One is" : `${missing} are`} not in your library.` : wished === missing ? `All ${missing} are on your wishlist.` : wished === 1 ? `One of the ${missing} is on your wishlist.` : `${wished} of the ${missing} are on your wishlist.`,
            all: left > 1 ? { words: wished ? `Bookmark the other ${left}` : `Bookmark all ${missing}`, what: { kind: "album", title: one.title, artist: one.artist, mbid: `rg-${id}`, why: "replace", ref: "a548", source: "doctor" } } : null }),
      };
    };
  });
  const album = async (id = "al-1") => {
    await see((id) => go({ kind: "album", id }), id);
    await until((id) => here.id === id && shown, id);
    await settled();
  };
  const begin = async (size = WIDE) => {
    page = await open(size, "", true);
    await setUp();
  };

  const wrongIn = () => see(() => {
    const found = [], box = (one) => one.getBoundingClientRect(), songs = document.querySelector("#view .album-songs");
    if (view.scrollWidth > view.clientWidth) found.push(`the page is ${view.scrollWidth} wide in ${view.clientWidth}`);
    for (const one of songs.querySelectorAll(".absent")) {
      const its = [...one.querySelectorAll(".track-number, .absent-title, .absent-artist, .absent-line, .absent-time, button.ma-icon")].map((it) => [it, box(it)]).filter(([, at]) => at.width);
      for (const [nth, [it, at]] of its.entries()) {
        if (at.right > box(one).right + 1 || at.left < box(one).left - 1 || at.top < box(one).top - 1 || at.bottom > box(one).bottom + 1) found.push(`${it.className} hangs out`);
        for (const [other, to] of its.slice(nth + 1)) if (at.left < to.right - 1 && to.left < at.right - 1 && at.top < to.bottom - 1 && to.top < at.bottom - 1) found.push(`${it.className} lies over ${other.className}`);
      }
    }
    const [ours, away] = [songs.querySelector(".track"), songs.querySelector(".absent")];
    for (const [one, other] of [[".track-number", ".track-number"], [".track-time", ".absent-time"]]) if (Math.abs(box(ours.querySelector(one)).right - box(away.querySelector(other)).right) > 1) found.push(`${one} ends at ${box(ours.querySelector(one)).right} and ${box(away.querySelector(other)).right}`);
    if (Math.abs(box(ours.querySelector(".track-title")).left - box(away.querySelector(".absent-title")).left) > 1) found.push("the titles do not stand under each other");
    return [...new Set(found)].join(", ");
  });
  const clean = async (words) => is(words, !(await wrongIn()), await wrongIn());

  if (part("album: every song of its release")) {
    await begin();
    await album();
    is("every song of the release stands in its order", (await order()) === "(1) (2) (3) (4) (5) (6) (7) (8) (9) 10 (11) (12)", await order());
    is("beside the year it says how many are here", (await facts()) === "1968  //  1 of 12 songs  //  3:22", await facts());
    is("under the keys how many are not, with one key for all", /^This release has 12 songs\. 11 are not in your library\. Bookmark all 11$/i.test(await line()), await line());
    is("each has its bookmark in sight, and is greyed", await see(() => [...document.querySelectorAll("#view .absent")].every((one) => getComputedStyle(one.querySelector(".absent-mark")).opacity === "1" && one.querySelector(".absent-mark").offsetWidth === 32 && getComputedStyle(one.querySelector(".absent-title")).opacity === "0.5")));
    await clean("numbers, titles and lengths stand under those of the songs");
    await shot(page, "whole-album");

    await row("Take Me").locator(".absent-title").click();
    is("one that is missing plays nothing", !(await asked("queue_play")).length);
    await page.click("#view .release-actions [data-sign=play]");
    is("Play plays what is here", await until(() => window.FAKE_ASKED.some(([one]) => one === "queue_play")) && (await asked("queue_play")).at(-1).songs.map(({ title }) => title).join() === "California Dreamin’", (await asked("queue_play")).at(-1));

    // Bookmarks.
    for (const title of ["I’m a Midnight Mover", "Take Me", "Moonlight in Vermont"]) await see((title) => (window.STANDS[title] = { "I’m a Midnight Mover": { line: "In line at deepcrate" }, "Take Me": { line: "Downloading 40%", stands: "moving", far: 0.4 }, "Moonlight in Vermont": { line: "Waits in your Inbox", stands: "here" } }[title]), title);
    const calls = (await asked("album")).length;
    await mark("Fly Me to the Moon").click();
    is("a bookmark puts the song on the wishlist", await until(() => /On your wishlist/.test(document.querySelector("#view .absent").innerText)) && (await asked("want_add")).at(-1).what.title === "Fly Me to the Moon", (await asked("want_add")).at(-1));
    is("and the keyboard stays on it", await see(() => document.activeElement === document.querySelector("#view .absent .absent-mark") && document.activeElement.getAttribute("aria-pressed") === "true"));
    is("the album itself is not asked for again, and nothing else is drawn again", (await asked("album")).length === calls);
    for (const title of ["I’m a Midnight Mover", "Take Me", "Moonlight in Vermont"]) {
      await mark(title).click();
      await until((title) => [...document.querySelectorAll("#view .absent")].find((one) => one.textContent.includes(title)).querySelector(".absent-line"), title);
    }
    is("the line counts them, and the key is for the others", /^4 of the 11 are on your wishlist\. Bookmark the other 7$/i.test(await line()), await line());
    is("each says how it stands", await see(() => [...document.querySelectorAll("#view .absent-line")].filter((one) => one.closest(".absent")).map((one) => one.textContent).join("|")) === "On your wishlist|In line at deepcrate|Downloading 40%|Waits in your Inbox");
    await page.mouse.move(5, 5);
    await see(() => document.activeElement.blur());
    await clean("what they say has its room");
    await shot(page, "whole-album-wanted");
    await mark("Take Me").click();
    is("a press on a filled one takes it off", await until(() => /^3 of the 11/.test(document.querySelector("#view .whole-told").innerText)) && (await asked("want_remove")).at(-1).id === "w-new-rec-al-1-6", (await asked("want_remove")).at(-1));

    // All of them, as one album.
    await page.locator("#view .whole-key").click();
    is("the key for all wants the album as one", await until(() => /^The album is on your wishlist\./.test(document.querySelector("#view .whole-told").innerText)) && await see(() => {
      const last = window.FAKE_ASKED.filter(([one]) => one === "want_add").at(-1)[1].what;
      return last.kind === "album" && last.why === "replace" && last.ref === "a548";
    }), await line());
    is("its songs are marked with it, and those that had a bookmark keep theirs", (await see(() => [...document.querySelectorAll("#view .absent-mark")].filter((one) => one.disabled).length)) === 8 && await see(() => [...document.querySelectorAll("#view .absent-mark")].every((one) => one.dataset.sign === "wanted")));
    await shot(page, "whole-album-as-one");
    await see(() => (window.STANDS.album = { line: "The album is on your wishlist: no files came through.", stands: "wrong", retry: "w-new-rg-al-1" }));
    await see(() => here.whole.ask());
    await until(() => document.querySelector("#view .whole-told [data-sign=again]"));
    await page.locator("#view .whole-told [data-sign=again]").click();
    is("when it did not come, deepcrate can look once more", await until(() => window.FAKE_ASKED.some(([one, what]) => one === "want_again" && what.id === "w-new-rg-al-1")));
    await page.locator("#view .whole-key").click();
    is("and it is taken off the same way", await until(() => /^3 of the 11/.test(document.querySelector("#view .whole-told").innerText)) && (await asked("want_remove")).at(-1).id === "w-new-rg-al-1", await line());

    // One came in.
    await see(() => window.RELEASE["al-1"].here.push(7));
    await see(() => refresh(true));
    is("a song that came in is a song of the album", await until(() => document.querySelectorAll("#view .album-songs .track").length === 2) && (await order()) === "(1) (2) (3) (4) (5) (6) 7 (8) (9) 10 (11) (12)", await order());
    await page.click("#view .release-actions [data-sign=play]");
    is("and plays in the release's order", await until(() => window.FAKE_ASKED.filter(([one]) => one === "queue_play").length === 2) && (await asked("queue_play")).at(-1).songs.map(({ title }) => title).join() === "Moonlight in Vermont,California Dreamin’", (await asked("queue_play")).at(-1).songs.map(({ title }) => title));
    await page.locator("#view .track .track-title").last().click();
    is("a press on a song starts there", await until(() => window.FAKE_ASKED.filter(([one]) => one === "queue_play").length === 3) && (await asked("queue_play")).at(-1).at === 1);
    await page.mouse.move(5, 5);
    await see(() => document.activeElement.blur());
    await page.keyboard.press("Control+a");
    is("several are picked of the songs that are here only", await see(() => several.rows.size === 2 && !document.querySelector("#view .absent.is-picked")), await see(() => several.rows.size));
    await page.keyboard.press("Escape");

    // The switch.
    await page.click("#shows");
    is("the menu under Show has the switch, for albums", /Albums show\s*Songs that are not here yet/i.test(await see(() => byId("shows-menu").innerText)), await see(() => byId("shows-menu").innerText));
    await page.locator("#shows-menu").getByText("Songs that are not here yet").click();
    is("it hides them, and the line stays", (await order()) === "7 10" && /of the 10/.test(await line()), await order());
    await page.locator("#shows-menu").getByText("Songs that are not here yet").click();
    await page.keyboard.press("Escape");

    await page.close();
    await begin();
    await see(() => (window.STANDS["Take Me"] = { line: "Waits in your Inbox", stands: "here" }));
    await album();
    await mark("Take Me").click();
    await row("Take Me").getByText("Waits in your Inbox").click();
    is("one that waits in the Inbox leads there", await until(() => here.kind === "inbox"));
    await page.close();
  }

  if (part("album: when its songs come in")) {
    await begin();
    // The page is there before it is known what it lacks.
    await see(() => (window.FAKE_RELEASE_WAIT = 1200));
    const from = Date.now();
    await see(() => go({ kind: "album", id: "al-1" }));
    await until(() => here.id === "al-1" && shown);
    is("the page opens without waiting for them", Date.now() - from < 1100 && (await order()) === "10" && (await facts()) === "1968  //  1 song  //  3:22", [Date.now() - from, await order(), await facts()]);
    await see(() => (window.OWN = document.querySelector("#view .track")));
    await until(() => document.querySelector("#view .absent"));
    is("they come in softly", await see(() => matchMedia("(prefers-reduced-motion: reduce)").matches || document.querySelectorAll("#view .absent.is-sliding").length === 11));
    await settled();
    is("and the row that was there is the same one", await see(() => window.OWN === document.querySelector("#view .track") && window.OWN.isConnected) && (await order()).includes("(9) 10 (11)"));
    // Opened again they are there at once.
    await see(() => go({ kind: "library" }));
    await until(() => here.kind === "library" && shown);
    await see(() => go({ kind: "album", id: "al-1" }));
    await until(() => here.id === "al-1" && shown);
    is("opened again they are there at once", await see(() => document.querySelectorAll("#view .absent").length === 11 && !document.querySelector("#view .is-sliding")));

    // Scrolled down: what is looked at stays where it is.
    await see(() => {
      const songs = Array.from({ length: 50 }, (_, at) => [`Number ${at + 1}`, 100 + at]);
      window.RELEASE["al-2"] = { title: "Fifty", artist: "Bobby Womack", year: 1970, songs, here: songs.map((_, at) => at + 1).filter((at) => at > 20) };
    });
    await see(() => go({ kind: "album", id: "al-2" }));
    await until(() => here.id === "al-2" && shown);
    await see(() => (scroller().scrollTop = 500));
    const at = () => see(() => Math.round(document.querySelectorAll("#view .track")[12].getBoundingClientRect().top));
    const before = await at();
    await until(() => document.querySelector("#view .absent"));
    await page.waitForTimeout(250);
    is("somebody who has scrolled down keeps the place", Math.abs((await at()) - before) <= 1, [before, await at()]);

    // MusicBrainz is asked for the first time.
    await see(() => {
      window.FAKE_RELEASE_WAIT = 0;
      window.RELEASE["al-3"] = { ...window.RELEASE["al-1"], title: "Another", state: "looking" };
    });
    await album("al-3");
    is("while MusicBrainz is asked the page is as it was", (await order()) === "10" && (await line()) === "");
    await see(() => delete window.RELEASE["al-3"].state);
    is("and it comes by itself", await until(() => document.querySelectorAll("#view .absent").length === 11));

    // Without the NAS.
    await see(() => byId("page").classList.add("offline"));
    is("away from the NAS there is no bookmark and no key", await see(() => ![...document.querySelectorAll("#view .absent-mark, #view .whole-told button")].some((one) => one.checkVisibility()) && document.querySelectorAll("#view .absent").length === 11));
    await see(() => byId("page").classList.remove("offline"));
    await see(() => (window.FAKE_RELEASE = () => ({})));
    await see(() => here.whole.ask());
    is("when nobody can tell any more, what stands there stays", (await see(() => document.querySelectorAll("#view .absent").length)) === 11);
    await see(() => delete window.RELEASE["al-1"]);
    await album("al-4");
    is("an Atlas from before this: the page is as it is today", await see(() => !document.querySelector("#view .absent") && document.querySelectorAll("#view .track").length === 10 && !document.querySelector("#view .whole-told").childNodes.length) && /\/\/ {2}10 songs {2}\/\//.test(await facts()), await facts());
    await page.click("#shows");
    is("and there is no switch for what is not there", !/not here yet/i.test(await see(() => byId("shows-menu").innerText)));
    await page.close();
  }

  if (part("album: no release, discs and long ones")) {
    await begin();
    await see(() => {
      const one = window.RELEASE["al-1"];
      window.RELEASE["al-5"] = { ...one, state: "none" };
      window.RELEASE["al-6"] = { ...one, title: "Two Discs", songs: [["Alpha", 200, 1, 1], ["Beta", 200, 1, 2], ["Gamma", 200, 2, 1], ["Delta", 200, 2, 2], ["Sigma", 200, 3, 1]], here: [1, 4], others: ["Left Over", "And Another"], who: { Beta: "Bobby Womack feat. Somebody With A Long Name" },
        elsewhere: { Gamma: { song: "s-9", album: "The Best of Bobby Womack", album_id: "al-9" } } };
      window.RELEASE["al-7"] = { ...one, title: "Radio", songs: Array.from({ length: 57 }, (_, at) => [`Station ${at + 1}`, 150 + at]), here: [3, 40] };
      window.RELEASE["al-8"] = { ...one, title: "All Of It", here: one.songs.map((_, at) => at + 1).reverse() };
    });
    await album("al-5");
    is("without a release only the songs that are here, and one line that says why", (await order()) === "10" && (await facts()) === "1968  //  1 song  //  3:22" && (await see(() => document.querySelector("#view .whole-none").innerText.replace(/\s+/g, " "))).startsWith("ATLAS does not know which release this is, so it cannot tell which songs are missing."), await facts());
    await shot(page, "whole-album-no-release");
    await page.locator("#view .whole-none button").click();
    is("its key leads to Import again", await until(() => here.kind === "reimport" && here.id === "al-5"));

    await album("al-6");
    is("discs have their headings, and what is on no track stands at the end", (await order()) === "DISC 1 1 (2) DISC 2 (1) 2 DISC 3 (1) NOT ON THIS RELEASE 20 21", await order());
    is("the count says so", (await facts()).includes("2 of 5 songs, 2 more"), await facts());
    await clean("who else plays on one has its room");
    await shot(page, "whole-album-discs");
    await row("Gamma").locator(".absent-title").click({ button: "right" });
    is("a right click has what its keys do", await until(() => /Go to the album\s*Want it/i.test(document.querySelector(".edit-menu")?.innerText || "")), await see(() => document.querySelector(".edit-menu")?.innerText));
    await page.keyboard.press("Escape");
    await row("Gamma").getByText("You have it on").click();
    is("one that is on another album leads to it", await until(() => here.id === "al-9"));
    await see(() => back());
    await until(() => here.id === "al-6");
    await see(() => setAbsent(false));
    is("hidden, a disc with nothing else has no heading", (await order()) === "DISC 1 1 DISC 2 2 NOT ON THIS RELEASE 20 21", await order());
    await see(() => setAbsent(true));

    await album("al-7");
    const short = await order();
    is("of a long release the first ten that are missing stand there", short === "(1) (2) 3 (4) (5) (6) (7) (8) (9) (10) (11) SHOW ALL 55 40", short);
    await page.locator("#view .absent-rest").scrollIntoViewIfNeeded();
    await shot(page, "whole-album-long");
    await page.locator("#view .absent-rest button").click();
    is("the row shows all of them, and the keyboard is on the first", (await see(() => document.querySelectorAll("#view .absent").length)) === 55 && await see(() => document.activeElement.closest(".absent")?.textContent.includes("Station 12")));

    await album("al-8");
    is("an album that is whole stays as it is, in its own order", (await order()) === "12 11 10 9 8 7 6 5 4 3 2 1" && (await line()) === "" && !(await facts()).includes(" of "), await order());

    // Small, and beside the queue.
    await page.setViewportSize({ width: 900, height: 700 });
    await see(() => window.FAKE_ASKED.push(["want_add", { what: { kind: "song", title: "Take Me" } }], ["want_add", { what: { kind: "song", title: "What Is This" } }]));
    await see(() => Object.assign(window.STANDS, { "Take Me": { line: "No files came through", stands: "wrong", retry: "w-new-Take Me" } }));
    await album();
    await clean("a small window has room for all of it");
    await shot(page, "whole-album-900");
    await page.setViewportSize({ width: 700, height: 700 });
    await page.waitForTimeout(250);
    await clean("and a very small one");
    await shot(page, "whole-album-700");
    await page.close();
  }
};
