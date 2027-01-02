// The covers of the Daily mix and On this day (app/ui/dial.js): what they show, how they move, that nothing heavy makes them
// stutter, and where they stand. And that no light on a page zooms in. Called at the end of steps.js, and cut into parts as it is.
"use strict";
module.exports = async ({ part, open, is, shot }) => {
  const WIDE = { width: 1280, height: 800 }, YEAR = new Date().getFullYear();
  let page;
  const see = (what, given) => page.evaluate(what, given);
  const until = (what, of, timeout = 8000) => page.waitForFunction(what, of, { timeout }).then(() => true, () => false);
  const start = async (given = {}, size = WIDE, more = {}) => {
    page = await open(size, "", true, more);
    await see((given) => { Object.assign(window, given); thisDayAsked = thisDayKnown = null; dialStood.clear(); }, given);
  };
  const to = async (kind) => {
    await see((kind) => { go({ kind }); }, kind);
    await until((kind) => shown && here.kind === kind, kind);
  };
  // The covers of the two that ATLAS makes, on Explore: the mix's first.
  const both = (many = 2) => until((many) => [...document.querySelectorAll("#view .dial-cover")].filter((one) => one.offsetParent).length === many, many);
  const MIX = ".album-head .dial-cover", DAY = ".this-day-in .dial-cover";
  // What a cover shows: what it says, where the pointer is in degrees, the picture in the middle and the dot that is large.
  const says = (at = "#view .dial-cover") => see((at) => {
    const cover = document.querySelector(at), near = [...cover.querySelectorAll(".dial-spot")].findIndex((one) => one.classList.contains("is-near"));
    return { said: cover.querySelector(".dial-said").textContent, turn: Number(cover.querySelector(".dial-hand").style.transform.replace(/[^-\d.]/g, "")), middle: cover.querySelector(".dial-middle").lastElementChild.src.split("/cover/")[1], near, spots: cover.querySelectorAll(".dial-spot").length };
  }, at);
  const said = (words, timeout, at = "#view .dial-cover") => until(([at, words]) => document.querySelector(at)?.querySelector(".dial-said").textContent === words, [at, words], timeout);

  if (part("dial")) {
    await start();
    // Joey, Jan 1, 2027: "Keep these two out of playlists and only in explore."
    await to("playlists");
    await until(() => document.querySelector("#view .grid .card"));
    await page.waitForTimeout(700);
    is("Playlists has no Daily mix and no On this day", await see(() => !document.querySelector("#view .dial-cover") && !/Made for you|Daily mix|On this day/i.test(view.innerText)));
    await shot(page, "dial-playlists");
    await to("explore");
    is("Explore has both", await both());
    await page.waitForTimeout(700);
    is("the mix has a dot for each of its first eleven albums", (await says(MIX)).spots === 11);
    const day = DAY;
    is("On this day has one for each year since the first, and those with nothing are hollow", await see((day) => { const cover = document.querySelector(day); return cover.querySelectorAll(".dial-spot").length === 3 && cover.querySelectorAll("svg > .is-hollow").length === 3 && cover.dial.dots.length === 7; }, day));
    is("and begins at the newest", (await says(day)).said === String(YEAR - 1));
    await shot(page, "dial-explore");
    await page.locator(MIX).click();
    is("a press on the mix opens it", await until(() => here.kind === "mix" && shown && document.querySelectorAll("#view .track").length === 30));
    await shot(page, "dial-mix");
    await page.click("#back");
    await until(() => here.kind === "explore" && shown);
    await both();
    await page.locator(DAY).click();
    is("a press on On this day opens it", await until(() => here.kind === "thisday" && shown && document.querySelectorAll("#view .track").length > 40));
    await page.waitForTimeout(700);
    await shot(page, "dial-thisday");
    await page.close();
  }

  // Joey, Jan 2, 2027, to one Daily mix for all devices: "1 Yes". The Rust side tells "mix" when it may be another one.
  if (part("dial-shared")) {
    await start();
    await to("explore");
    await both();
    const first = () => see(() => document.querySelector("#view .track .track-title")?.textContent);
    const elsewhere = () => see(() => tauri.core.invoke("explore", { day: today(), again: true, have: null, saved: false }).then(() => FAKE_EMIT("mix", {})));
    const asked = () => see(() => window.FAKE_ASKED.filter(([name]) => name === "explore").length);
    await page.getByRole("button", { name: "Play · Daily mix" }).click();
    await see(() => { document.querySelector("#view .album-head").stays = true; });
    const before = await asked();
    await see(() => FAKE_EMIT("mix", {}));
    await page.waitForTimeout(400);
    is("told of it with nothing new, Explore asks and is left as it is", (await asked()) === before + 1 && await see(() => document.querySelector("#view .album-head").stays === true && here.marks[0].endsWith(" m0")));
    await elsewhere();
    is("another device gets a new one: it is on Explore by itself", await until(() => here.marks[0].endsWith(" m1") && !document.querySelector("#view .album-head").stays));
    is("and no word of it is said", await see(() => byId("library-said").textContent === ""));
    is("what plays stays in the queue", await see(() => window.FAKE_ASKED.filter(([name]) => name === "queue_play").length === 1));
    await page.locator("#view .album-head .open-name").click();
    await until(() => here.kind === "mix" && shown && document.querySelectorAll("#view .track").length === 30);
    const was = await first();
    await elsewhere();
    is("the mix's own page has it too", await until((was) => document.querySelector("#view .track .track-title").textContent !== was, was));
    await page.click("#back");
    is("and Explore, when one goes back to it", await until(() => here.kind === "explore" && shown && here.marks[0].endsWith(" m2")));
    await to("albums");
    const then = await asked();
    await elsewhere();
    await page.waitForTimeout(300);
    is("on another page nothing is asked", (await asked()) === then + 1);
    await to("explore");
    is("until Explore is opened again", await until(() => here.marks[0].endsWith(" m3")));
  }

  if (part("dial-moves")) {
    await start();
    await to("mix");
    await until(() => document.querySelector("#view .dial-cover"));
    const first = await says();
    is(`it begins at the first album (${JSON.stringify(first)})`, first.said === "01 / 11" && first.near === 0 && first.turn === -214);
    is("and clicks on to the second", await said("02 / 11", 4000));
    // Everything that moves on it, for as long as two rests and two clicks take: only what the graphics chip does by itself.
    const moved = await see(async () => {
      const what = new Set(), cover = document.querySelector("#view .dial-cover"), began = performance.now(), sizes = new Set();
      while (performance.now() - began < 3600) {
        await new Promise(requestAnimationFrame);
        for (const one of cover.getAnimations({ subtree: true })) for (const frame of one.effect.getKeyframes()) Object.keys(frame).filter((name) => !/^(offset|computedOffset|easing|composite)$/.test(name)).forEach((name) => what.add(name));
        for (const one of cover.querySelectorAll(".dial-light canvas, .dial-middle > .cover")) sizes.add(`${one.tagName} ${Math.round(one.getBoundingClientRect().width)}`);
      }
      return { what: [...what].sort().join(" "), sizes: [...sizes].sort().join(", ") };
    });
    is(`only turning, size and see-through move (${moved.what})`, moved.what === "opacity transform");
    is(`neither the light nor the picture in the middle grows as it comes (${moved.sizes})`, moved.sizes.split(", ").length === 2);
    const now = await says();
    is(`the pointer, the large dot, the number and the middle agree (${JSON.stringify(now)})`, now.near === parseInt(now.said, 10) - 1 && Math.abs(now.turn - (-214 + 24.8 * now.near)) < 0.01 && await see(({ near, middle }) => document.querySelectorAll("#view .dial-spot img")[near].src.endsWith(middle), now));
    is("one picture is in the middle and one light behind it once it rests", await until(() => { const cover = document.querySelector("#view .dial-cover"); return cover.querySelector(".dial-middle").children.length === 1 && cover.querySelector(".dial-light").children.length === 1; }));
    // The same one on another page goes on from there.
    const left = parseInt((await says()).said, 10);
    await page.click("#go-explore");
    await until(() => here.kind === "explore" && shown);
    is("on Explore it goes on from there", parseInt((await says()).said, 10) >= left);
    // Pages that were changed by an update come up where they were left, before the last scripts are there.
    await page.route(/\/(artist|room)\.js/, async (route) => { await new Promise((done) => setTimeout(done, 1500)); return route.fallback(); });
    await see(() => keepPlace());
    await page.reload({ waitUntil: "commit" });
    const early = await until(() => document.querySelector("#view .dial-cover") && document.readyState === "loading");
    is("drawn while scripts are still being read, it has its light and goes on once they are", early && await until(() => document.querySelector("#view .dial-light canvas") && document.querySelector("#view .dial-said").textContent === "03 / 11"));
    await to("mix");
    // From the last back to the first.
    await see(() => { const own = document.querySelector("#view .dial-cover").dial; dialAt(own, 10, { picture: coverImage(own.dots[10].cover) }, 0); dialRests(own); });
    is("after the last one comes the first", await said("01 / 11", 4000));
    await page.close();
  }

  // Joey, Dec 31, 2026: "it's based off frame rate and if it comes in during some heavy processes … it becomes very choppy".
  if (part("dial-heavy")) {
    await start();
    await to("mix");
    await said("02 / 11", 4000);
    const heavy = await see(async () => {
      const own = document.querySelector("#view .dial-cover").dial, was = own.nth, seen = [];
      for (let nth = 0; nth < 12; nth += 1) {
        const until = performance.now() + 250;
        while (performance.now() < until);
        await new Promise((done) => setTimeout(done, 5));
        seen.push(own.nth);
      }
      return { was, seen };
    });
    is(`while the page is busy for three seconds it skips none and never hurries (${heavy.seen.join(" ")})`, heavy.seen.every((nth, at) => nth - (at ? heavy.seen[at - 1] : heavy.was) <= 1) && heavy.seen.at(-1) - heavy.was <= 3);
    // The next cover does not come: it rests on the one it has, and goes on once it is there.
    let let_go;
    const held = new Promise((done) => (let_go = done));
    await page.route("**/cover/**", async (route) => { await held; return route.fallback(); });
    await see(() => { mixes = null; }).catch(() => {});
    await see(() => { const own = document.querySelector("#view .dial-cover").dial; own.dots = own.dots.map((dot, at) => ({ ...dot, cover: `al-new-${at}` })); dialRests(own); });
    const stood = (await says()).said;
    await page.waitForTimeout(3500);
    is(`with the next cover not here yet it rests on (${stood})`, (await says()).said === stood);
    let_go();
    is("and goes on when it is", await until((stood) => document.querySelector("#view .dial-said").textContent !== stood, stood));
    // One that can't be had is passed.
    await page.unroute("**/cover/**");
    await page.route("**/cover/al-gone*", (route) => route.fulfill({ status: 404, body: "" }));
    await see(() => { const own = document.querySelector("#view .dial-cover").dial; own.dots = own.dots.map((dot, at) => ({ ...dot, cover: at === 5 ? "al-gone" : dot.cover })); dialAt(own, 4, { picture: coverImage(own.dots[4].cover) }, 0); dialRests(own); });
    is("a cover that can't be had is passed", await said("07 / 11", 15000));
    // Out of sight it rests, and in a hidden window.
    await see(() => (scroller().scrollTop = 900));
    await until(() => !document.querySelector("#view .dial-cover").dial.seen);
    const away = await says();
    await page.waitForTimeout(2500);
    is("scrolled out of sight it rests", (await says()).said === away.said);
    await see(() => (scroller().scrollTop = 0));
    is("and goes on in sight", await until((said) => document.querySelector("#view .dial-said").textContent !== said, away.said));
    await page.click("#open-now");
    await until(() => nowIsOpen());
    await page.waitForTimeout(700);
    const under = (await says()).said;
    await page.waitForTimeout(2500);
    is("under Now playing it rests", (await says()).said === under);
    await page.keyboard.press("Escape");
    is("and goes on once that is closed", await until((said) => document.querySelector("#view .dial-said").textContent !== said, under));
    // For a while not one cover can be had.
    await page.route("**/cover/**", (route) => route.fulfill({ status: 404, body: "" }));
    await see(() => { const own = document.querySelector("#view .dial-cover").dial; own.dots = own.dots.map((dot, at) => ({ ...dot, cover: `al-none-${at}` })); dialRests(own); });
    const alone = (await says()).said;
    await page.waitForTimeout(2500);
    is("with no cover to be had it stays as it is, and will ask again", (await says()).said === alone && await see(() => document.querySelector("#view .dial-middle").children.length === 1 && document.querySelector("#view .dial-cover").dial.timer > 0));
    await page.close();
  }

  if (part("dial-calm")) {
    await start();
    await page.emulateMedia({ reducedMotion: "reduce" });
    await to("explore");
    await both();
    await page.waitForTimeout(3000);
    const [mix, day] = [await says(MIX), await says(DAY)];
    is(`asked for less motion they stand still, on the first album and the newest year (${mix.said}, ${day.said})`, mix.said === "01 / 11" && day.said === String(YEAR - 1));
    is("and nothing on them moves", await see(() => [...document.querySelectorAll(".dial-cover")].every((one) => !one.getAnimations({ subtree: true }).length)));
    await page.close();
  }

  // Dates and libraries of every kind.
  if (part("dial-days")) {
    await start({ FAKE_YEARS: [] });
    await to("explore");
    await page.waitForTimeout(700);
    is("on a date with nothing the mix stands there by itself", await both(1) && await see((mix) => document.querySelector(mix).offsetParent !== null, MIX));
    await to("thisday");
    is("and the page says so", /Nothing was played on this date/.test(await page.locator("#library").innerText()));
    await page.close();
    // Twenty years, no cover in two of them.
    const years = Array.from({ length: 20 }, (unused, at) => [YEAR - 1 - at, 20, at === 4 ? 0 : 12, ["Tall Houses"], at === 4 || at === 9 ? 0 : 3]);
    await start({ FAKE_YEARS: years });
    await to("thisday");
    await until(() => document.querySelector("#view .dial-cover"));
    is("with twenty years no dot lies on another", await see(() => {
      const box = document.querySelector("#view .dial-cover"), spots = [...box.querySelectorAll(".dial-spot:not(.is-near)")].map((one) => one.getBoundingClientRect());
      return spots.length === 17 && spots.every((one, at) => !at || Math.hypot(one.x - spots[at - 1].x, one.y - spots[at - 1].y) >= one.width);
    }));
    is("those with nothing to show are small and full, and are passed", await see(() => document.querySelectorAll("#view .dial-cover > svg > .is-full[r='17']").length === 2));
    await shot(page, "dial-many-years");
    await page.close();
    // Nothing of it is in the library.
    await start({ FAKE_YEARS: [[YEAR - 1, 20, 0, ["Outsider"], 0], [YEAR - 3, 9, 0, ["Stranger 4"], 0]] });
    await to("thisday");
    await until(() => document.querySelector("#view .dial-cover"));
    is("without any cover the day of the month is in the middle, and nothing turns", await see(() => document.querySelector("#view .dial-day").textContent === String(new Date().getDate()) && !document.querySelector("#view .dial-hand")));
    await shot(page, "dial-no-cover");
    await page.close();
    // No picture comes, on Explore, whose cards stay as the page is drawn anew. Then the line is back.
    {
      page = await open(WIDE, "", true);
      let gone = true;
      await page.route("**/cover/**", (route) => (gone ? route.fulfill({ status: 404, body: "" }) : route.fallback()));
      await to("explore");
      // Some of the mix's are there already: the queue has shown them.
      const missing = await until(() => { const covers = [...document.querySelectorAll("#view .dial-cover")]; return covers.length === 2 && covers.every((one) => one.querySelectorAll(".dial-spot .is-missing").length >= 3) && covers[1].querySelector(".dial-middle > .is-missing"); });
      gone = false;
      await see(() => refreshLibrary());
      is("pictures that did not come are asked for again", missing && await until(() => [...document.querySelectorAll("#view .dial-cover")].every((one) => !one.querySelector(".is-missing") && one.querySelector(".dial-middle > .cover").naturalWidth)));
      await page.close();
    }
    // The day turns while Explore is on show.
    await start();
    await to("explore");
    await both();
    const was = await page.locator("#view .dial-date").first().textContent();
    await see(() => { const Real = Date, more = 864e5; window.Date = class extends Real { constructor(...given) { given.length ? super(...given) : super(Real.now() + more); } static now() { return Real.now() + more; } }; lookWhatDayItIs(); });
    is("the next day has covers of its own, with its date", await until((was) => { const dates = [...document.querySelectorAll("#view .dial-date")].map((one) => one.textContent); return dates.length === 2 && dates.every((one) => one !== was); }, was));
    await page.close();
  }

  // What is played from them, on the player bar and in the queue.
  if (part("dial-plays")) {
    await start();
    await to("thisday");
    await until(() => document.querySelectorAll("#view .track").length > 40);
    const years = () => see(() => window.FAKE_ASKED.filter(([name, given]) => name === "this_day_songs" && given.once).length);
    is("the page asks for each year's songs, each song once", (await years()) === 3);
    const all = await page.locator("#view .track").count();
    await page.getByRole("button", { name: "Play · On this day" }).click();
    const played = () => see(() => window.FAKE_ASKED.filter(([name]) => name === "queue_play").pop()?.[1]);
    await until(() => window.FAKE_ASKED.some(([name]) => name === "queue_play"));
    const whole = await played();
    is("Play plays all of it, the newest year first, and says where it is from", whole.songs.length === all && whole.at === 0 && whole.from.kind === "thisday" && whole.from.name === "On this day");
    // The pretend Rust side keeps no queue of what is played: it is put there as the real one answers.
    const plays = (given) => see(({ songs, at, from }) => { queue = { ...queue, songs, serials: songs.map((unused, nth) => nth + 100), at, from }; playing = { ...playing, song: songs[at] }; drawQueue(); drawBar(); coverOnBar(true); }, given);
    await plays(whole);
    is("the bar's cover is the small dial, at its first dot", await until(() => { const small = document.querySelector("#open-now > .dial-small"); return small && [...small.querySelectorAll("circle")].findIndex((one) => one.classList.contains("is-at")) === 0; }));
    await page.locator(".this-day-year-part").nth(0).locator(".track").nth(1).click({ modifiers: ["Control"] });
    await page.locator(".this-day-year-part").nth(1).locator(".track").nth(0).click({ modifiers: ["Control"] });
    is("songs of two years can be picked together", await until(() => document.querySelectorAll("#view .track.is-picked").length === 2 && /^2 /.test(document.querySelector(".several-said").textContent)));
    await page.keyboard.press("Escape");
    const third = page.locator(".this-day-year-part").nth(1).locator(".track").nth(2), title = await third.locator(".track-title").innerText();
    await third.dblclick();
    await until(() => window.FAKE_ASKED.filter(([name]) => name === "queue_play").length > 1);
    const from = await played();
    await plays(from);
    is("a song plays the whole list from there", from.songs.length === all && from.at === 42 && from.songs[from.at].title === title);
    await see(() => openSide(true));
    await until(() => document.querySelector(".queue-part-cover.is-dial"));
    const at = () => see(() => ["#open-now", ".queue-part-cover"].map((one) => { const small = document.querySelector(`${one} > .dial-small`); return small ? [...small.querySelectorAll("circle:not(.dial-ring)")].findIndex((dot) => dot.classList.contains("is-at")) : null; }).join(" "));
    const dot = Math.round((10 * 42) / (all - 1));
    is(`in the queue and on the bar it stands at how far the list is (${await at()})`, (await at()) === `${dot} ${dot}`);
    await page.waitForTimeout(600);
    await shot(page, "dial-bar");
    is("the cover on the bar is the song's", await see(() => byId("cover").src.includes(encodeURIComponent(current().cover))));
    await see(() => { queue.songs[queue.at].added = true; drawDialOnBar(); });
    is("a song that was added by hand has its cover as ever", await see(() => !document.querySelector("#open-now > .dial-small")));
    await see(() => { delete queue.songs[queue.at].added; drawDialOnBar(); queue = { ...queue, from: { kind: "album", id: "al-1", name: "An album" } }; });
    await see(() => drawDialOnBar());
    is("anything else has its cover as ever", await see(() => !document.querySelector("#open-now > .dial-small") && !byId("open-now").classList.contains("is-dial")));
    await page.close();
  }

  // Every size, with the queue open and shut.
  if (part("dial-sizes")) {
    await start();
    for (const kind of ["explore", "thisday", "mix"]) {
      await to(kind);
      await until(() => document.querySelector("#view .dial-cover"));
      const bad = [];
      for (const side of [false, true]) for (const width of [1440, 1280, 1100, 960, 901, 800]) {
        await page.setViewportSize({ width, height: 800 });
        await see((side) => openSide(side), side);
        await page.waitForTimeout(450);
        const found = await see(() => {
          const wrong = [];
          for (const cover of document.querySelectorAll("#view .dial-cover")) {
            const box = cover.getBoundingClientRect();
            if (!box.width) continue;
            if (Math.abs(box.width - box.height) > 1) wrong.push(`not square: ${Math.round(box.width)} x ${Math.round(box.height)}`);
            for (const one of cover.querySelectorAll(".dial-name, .dial-said, .dial-date")) {
              const range = document.createRange();
              range.selectNodeContents(one);
              const at = range.getBoundingClientRect();
              if (at.left < box.left || at.right > box.right || at.bottom > box.bottom) wrong.push(`"${one.textContent}" is cut at ${Math.round(box.width)}`);
              if (parseFloat(getComputedStyle(one).fontSize) < 9) wrong.push(`"${one.textContent}" is too small`);
            }
          }
          if (byId("library").scrollWidth > byId("library").clientWidth) wrong.push("the page can be scrolled sideways");
          return wrong;
        });
        if (found.length) bad.push(`${width}${side ? " with the queue" : ""}: ${found[0]}`);
        if (side && width === 960 || !side && width === 1280) await shot(page, `dial-${kind}-${width}`);
      }
      is(`${kind}: whole and to be read at every size${bad.length ? ` (${bad.slice(0, 3).join("; ")})` : ""}`, !bad.length);
    }
    await page.close();
  }

  // Joey, Dec 31, 2026: "can we get rid of the zooming effect seen on the colors? It's like a zoom in starting from a scale of 0".
  if (part("lights-still")) {
    page = await open(WIDE, "", true);
    for (const kind of ["favorites", "history", "playlists", "explore", "thisday", "mix"]) {
      const grew = await see(async (kind) => {
        const sizes = new Map(), wrong = new Set();
        go({ kind });
        const began = performance.now();
        while (performance.now() - began < 1600) {
          await new Promise(requestAnimationFrame);
          for (const light of document.querySelectorAll("#view .box-light, #view .box-light canvas, #view .dial-light canvas")) {
            const { width, height } = light.getBoundingClientRect(), was = sizes.get(light), scale = new DOMMatrix(getComputedStyle(light).transform).a;
            if (width && was && Math.abs(was - width / height) > 0.02) wrong.add(`${light.className || light.tagName} went from ${was} to ${width / height}`);
            if (width) sizes.set(light, width / height);
            if (scale !== 1) wrong.add(`${light.className || light.tagName} is scaled by ${scale}`);
          }
          for (const one of document.getAnimations()) {
            const on = one.effect.target;
            if (on?.closest?.("#view .box-light, #view .dial-light") && one.effect.getKeyframes().some((frame) => frame.transform || frame.scale || frame.width)) wrong.add(`${on.className || on.tagName} is made to grow`);
          }
        }
        return { seen: sizes.size, wrong: [...wrong].slice(0, 3) };
      }, kind);
      is(`${kind}: no light zooms in (${grew.seen} looked at${grew.wrong.length ? `: ${grew.wrong.join("; ")}` : ""})`, !grew.wrong.length && (kind === "history" || grew.seen > 0));
    }
    await page.close();
  }
};
