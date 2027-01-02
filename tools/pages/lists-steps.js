// The whole lists of the library, all songs and all albums: the next part comes by itself, a list stays as long as it was, and a
// press on a song lines up the whole order (`wholeList` in app/ui/library.js).
// Called at the end of steps.js, and cut into parts as it is.
"use strict";
module.exports = async ({ part, open, is, shot }) => {
  if (!part("lists")) return;
  // A library whose length, whose newest and whose names can be changed while the page is open. What has come in since stands first.
  const before = () => {
    window.LIST = { songs: 430, albums: 230, came: 0, named: {}, fails: "", late: 0 };
    window.FAKE_MORE = ({ many, song, album }) => {
      const SIZES = { songs: 100, albums: 60 };
      const told = (list, from) => {
        const length = window.LIST[list] + window.LIST.came, size = SIZES[list], one = list === "songs" ? song : album;
        const things = many(Math.max(0, Math.min(size, length - from)), (nth) => {
          const n = nth + from - window.LIST.came, thing = { ...one(Math.abs(n)), id: `${list[0]}-${n}` }, name = window.LIST.named[thing.id];
          return list === "songs" ? { ...thing, title: name || `Song ${n}` } : { ...thing, name: name || `Album ${n}` };
        });
        return { [list]: things, next: from + size < length ? from + size : null, ...(list === "songs" && { total: length }) };
      };
      const marked = (page) => ({ mark: JSON.stringify(page), page });
      const asks = async (list, from) => {
        if (window.LIST.late) await new Promise((done) => setTimeout(done, window.LIST.late));
        if (window.LIST.fails) throw window.LIST.fails;
        return marked(told(list, from));
      };
      return {
        albums: ({ from }) => asks("albums", from),
        songs: ({ from, have }) => asks("songs", from).then((got) => (have === got.mark ? { same: true } : got)),
        list_again: async ({ list, have }) => {
          const parts = [];
          for (let from = 0, at = 0; from !== null && at < have.length; at += 1) {
            const got = await asks(list, from);
            parts.push(got.mark === have[at] ? { same: true } : got);
            from = got.page.next;
          }
          return parts.length === have.length && parts.every((one) => one.same) ? { same: true } : { parts };
        },
      };
    };
  };
  const page = await open({ width: 1280, height: 800 }, "", false, { before });
  const see = (what, given) => page.evaluate(what, given);
  const until = (what, of, timeout = 6000) => page.waitForFunction(what, of, { timeout }).then(() => true, () => false);
  const asked = (name) => see((name) => window.FAKE_ASKED.filter(([one]) => one === name).map(([, given]) => given), name);
  const THINGS = "#view .track, #view .grid > .card";
  const count = () => page.locator(THINGS).count();
  const to = async (place) => {
    await see((place) => void go(place), place);
    await until((place) => shown && here.kind === place.kind && here.order === place.order, place);
  };
  // So many things are on show: the end is scrolled to, and More is pressed where that alone does not do.
  const longer = async (many) => {
    for (let times = 0; times < 20 && (await count()) < many; times += 1) {
      const now = await count();
      await see(() => (byId("library").scrollTop = byId("library").scrollHeight));
      if (!(await until(([things, now]) => document.querySelectorAll(things).length > now, [THINGS, now], 700))) await see(() => [...view.querySelectorAll(":scope > .ma-btn")].find((key) => key.textContent === "More" && !key.hidden)?.click());
      await page.waitForTimeout(150);
    }
    return (await count()) >= many;
  };
  // What is at the top of the window, and how far down the page is.
  const at = () => see((things) => {
    const top = byId("library").getBoundingClientRect().top, first = [...document.querySelectorAll(things)].find((one) => one.getBoundingClientRect().top >= top);
    return `${first.dataset.song || first.dataset.album} at ${Math.round(first.getBoundingClientRect().top - top)}`;
  }, THINGS);
  const place = (nth) => see(([things, nth]) => document.querySelectorAll(things)[nth].scrollIntoView({ block: "start" }), [THINGS, nth]);

  for (const [what, order, many, nth] of [["songs", "title", 300, 240], ["albums", "name", 180, 70]]) {
    await see(() => go({ kind: "favorites" }));
    await to({ kind: what, order });
    await page.waitForTimeout(600);
    const first = await count();
    // By itself, near the end.
    await see(() => (byId("library").scrollTop = byId("library").scrollHeight - byId("library").clientHeight - 200));
    is(`${what}: the next ones come by themselves near the end`, await until(([things, first]) => document.querySelectorAll(things).length > first, [THINGS, first]));
    await longer(many);
    await place(nth);
    await page.waitForTimeout(500);
    const was = [await count(), await at()];
    // The line goes, and comes back.
    await see(() => (window.FAKE_NO_LINE = true));
    await until(() => !lineUp, null, 5000);
    await see(() => { view.firstElementChild.before(document.createComment("")); window.OLD = view.querySelector(".track, .grid > .card"); window.FAKE_NO_LINE = false; });
    await until(() => lineUp, null, 5000);
    await until(() => !window.OLD.isConnected, null, 5000);
    const now = [await count(), await at()];
    is(`${what}: the list is as long as it was when the connection is back, and at the same place`, now[0] === was[0] && now[1] === was[1]);
    if (String(now) !== String(was)) console.log(`     it was ${was}, and is ${now}`);
    // One name in the middle is another: only that part is drawn again.
    await see(([things, what]) => {
      window.OLD = [...document.querySelectorAll(things)];
      const id = window.OLD[130].dataset.song || window.OLD[130].dataset.album;
      window.LIST.named[id] = `Another name of ${what}`;
      return refresh(true);
    }, [THINGS, what]);
    is(`${what}: with another name in it, it stays as long, and where it was`, (await count()) === was[0] && (await at()) === was[1] && await see(([things, what]) => document.querySelectorAll(things)[130].textContent.includes(`Another name of ${what}`), [THINGS, what]));
    is(`${what}: and what is as it was is not drawn again`, await see(([things]) => document.querySelectorAll(things)[0] === window.OLD[0] && document.querySelectorAll(things)[130] !== window.OLD[130], [THINGS]));
    // Three came in meanwhile, and everything stands three places further on.
    await see(() => (window.LIST.came = 3));
    await longer(was[0] + 20);
    const ids = await see((things) => [...document.querySelectorAll(things)].map((one) => one.dataset.song || one.dataset.album), THINGS);
    is(`${what}: none comes twice when others came in meanwhile`, ids.length > was[0] && new Set(ids).size === ids.length);
    await see(() => refresh(true));
    is(`${what}: asked for again, the new ones are there too, and none twice`, await see((things) => {
      const ids = [...document.querySelectorAll(things)].map((one) => one.dataset.song || one.dataset.album);
      return /--3$/.test(ids[0]) && new Set(ids).size === ids.length;
    }, THINGS));
    await see(() => { window.LIST.came = 0; window.LIST.named = {}; });
    await see(() => refresh(true));
    // One that is left and opened again from the Library stands there as it was.
    await longer(many);
    const had = await count();
    await page.click("#go-library");
    await until(() => here.kind === "library" && shown);
    await see(() => void (window.LIST.late = 1500));
    await see((what) => [...document.querySelectorAll(".shelf-all")].find((one) => one.textContent === `All ${what}`).click(), what);
    // (All albums opens with the ones added last)
    if (what === "songs") is("songs: opened again, the list is there at once, from its top", (await count()) === had && await see(() => shown && byId("library").scrollTop === 0));
    await see(() => void (window.LIST.late = 0));
    await page.waitForTimeout(1600);
  }

  // A press on a song: what is on show is lined up and plays, and the Rust side puts all that follows behind it.
  await see(() => go({ kind: "favorites" }));
  await to({ kind: "songs", order: "artist" });
  await longer(200);
  const shownNow = await count();
  await place(150);
  await page.locator("#view .track .track-title").nth(151).click();
  await until(() => window.FAKE_ASKED.some(([name]) => name === "queue_play"));
  let pressed = (await asked("queue_play")).pop();
  is("a press on a song in all songs lines up the rest of that order too", pressed.at === 151 && pressed.songs.length === shownNow && JSON.stringify(pressed.rest) === JSON.stringify({ order: "artist", from: shownNow }) && pressed.from.id === "artist");
  await longer(430);
  await page.locator("#view .track .track-title").nth(429).click();
  await until((many) => window.FAKE_ASKED.filter(([name]) => name === "queue_play").length === many, 2);
  pressed = (await asked("queue_play")).pop();
  is("and with all of them on show there is no rest", pressed.at === 429 && pressed.songs.length === 430 && !pressed.rest && await see(() => [...view.querySelectorAll(":scope > .ma-btn")].every((key) => key.hidden)));

  // What goes wrong by itself is not said: More is there to be pressed.
  await see(() => go({ kind: "favorites" }));
  await to({ kind: "albums", order: "artist" });
  await see(() => void (window.LIST.fails = "Navidrome says no."));
  await see(() => (byId("library").scrollTop = byId("library").scrollHeight));
  await page.waitForTimeout(700);
  const quiet = await see(() => byId("library-said").textContent);
  const more = page.locator("#view > .ma-btn", { hasText: "More" });
  const stays = await more.isVisible() && await more.isEnabled();
  await more.click();
  is("when the next ones do not come by themselves, More stays, and says why when it is pressed", quiet === "" && stays && await until(() => byId("library-said").textContent === "Navidrome says no."));
  await see(() => void (window.LIST.fails = ""));
  await more.click();
  is("and pressed again it brings them", await until((things) => document.querySelectorAll(things).length > 60 && byId("library-said").textContent === "", THINGS));

  // Every song of a library as long as Joey's.
  await see(() => { Object.assign(window.LIST, { songs: 5211 }); return go({ kind: "favorites" }); });
  await to({ kind: "songs", order: "newest" });
  const whole = await see(async () => {
    const more = [...view.querySelectorAll(":scope > .ma-btn")].at(-1);
    for (let times = 0; times < 400 && !more.hidden; times += 1) {
      more.click();
      await new Promise((done) => setTimeout(done, 15));
    }
    await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
    const many = view.querySelectorAll(".track").length, from = performance.now();
    await refresh(true);
    const same = performance.now();
    window.LIST.named["s-1600"] = "Another name";
    await refresh(true);
    await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
    return { many, same: Math.round(same - from), one: Math.round(performance.now() - same) };
  });
  console.log(`     ${JSON.stringify(whole)}`);
  is("all 5,211 songs can be on show", whole.many === 5211);
  is("and only the first parts of them are asked for again", (await asked("list_again")).at(-1).have.length === 20);
  await place(2600);
  await page.waitForTimeout(300);
  await shot(page, "lists-songs");
  await page.close();
};
