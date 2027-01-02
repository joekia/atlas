// A finger on the map (bindMap in app/ui/orbit-map.js): a touch screen on Windows, and the iPhone and the iPad, which show the same map.
// It is less exact than a mouse, so its taps have more room. Called at the end of steps.js. The fingers here are made up, and where it
// can be both taps come in one go: what is tried hangs on tenths of a second, which a machine that draws slowly cannot keep to.
"use strict";
module.exports = async ({ part, open, is, shot }) => {
  if (!part("finger")) return;
  const page = await open({ width: 1280, height: 800 });
  const sky = page.locator("atlas-orbits"), see = (what, given) => sky.evaluate(what, given);
  await sky.locator("canvas:not(.under)").waitFor({ timeout: 15000 });
  const rests = () => page.waitForFunction(() => { const m = document.querySelector("atlas-orbits"); return m.frame.intro === 1 && !m.frame.active && !m.next && m.frame.pending() < 0; }, null, { timeout: 15000 }).catch(() => {});
  await see((m) => {
    // (a made-up finger cannot be given the map to keep)
    m.canvas.setPointerCapture = () => {};
    // (`at`: when it was, in ms, where that is not now)
    window.PRESS = (kind, x, y, pointerType = "touch", at = null) => {
      const box = m.canvas.getBoundingClientRect(), event = new PointerEvent(kind, { bubbles: true, cancelable: true, pointerId: 31, pointerType, isPrimary: true, button: 0, buttons: kind === "pointerup" ? 0 : 1, clientX: box.left + x, clientY: box.top + y });
      if (at !== null) Object.defineProperty(event, "timeStamp", { value: at });
      m.canvas.dispatchEvent(event);
    };
    window.TAP = (x, y, type, slip = 0) => {
      PRESS("pointerdown", x, y, type);
      if (slip) PRESS("pointermove", x + slip, y, type);
      PRESS("pointerup", x + slip, y, type);
    };
    // What the map did since it was last asked: what it played, by its key, and where it went.
    window.DID = () => {
      const asked = window.FAKE_ASKED.splice(0), songs = (what) => asked.filter(([name]) => name === what).flatMap(([, one]) => one.songs.map((song) => song.id));
      return { plays: songs("queue_play"), adds: songs("queue_add"), album: here.kind === "album" ? here.id : null };
    };
    DID();
  });
  // A song well inside the map, and a place `beside` dots from it, where the map finds another song (`other`) or none.
  const spot = (beside, other, reach = 16) => see((m, [beside, other, reach]) => {
    const f = m.frame, name = m.callout.getBoundingClientRect(), stage = m.getBoundingClientRect();
    const free = (x, y) => x > 90 && x < f.W - 90 && y > f.room.ceiling + 40 && y < f.room.floor - 150 && !(x > name.left - stage.left - 40 && x < name.right - stage.left + 40 && y > name.top - stage.top - 40 && y < name.bottom - stage.top + 40);
    for (let i = (window.FROM = (window.FROM || 0) + 97); i < f.N; i += 1) {
      const x = f.px[i], y = f.py[i];
      if (i === m.state.tag || f.pa[i] < .3 || !free(x, y) || OrbitMap.pickSong(f, x, y, reach) !== i) continue;
      for (let turn = 0; turn < 6.28; turn += .4) {
        const [x2, y2] = [x + Math.cos(turn) * beside, y + Math.sin(turn) * beside], there = OrbitMap.pickSong(f, x2, y2, reach);
        if (other ? there >= 0 && there !== i && f.model.songs[there].albumKey !== f.model.songs[i].albumKey : there < 0) return { i, x, y, x2, y2, key: f.model.songs[i].key, album: f.model.songs[i].albumKey, there: there < 0 ? null : f.model.songs[there].key };
      }
    }
    return null;
  }, [beside, other, reach]);
  const back = async () => {
    await page.evaluate(() => { if (here.kind !== "orbits") byId("back").click(); });
    await sky.locator("canvas:not(.under)").waitFor({ timeout: 5000 });
    await rests();
  };
  // Two taps, and what came of them.
  const twice = async (on, type) => {
    await see((m, { on, type }) => { DID(); TAP(on.x, on.y, type); TAP(on.x2, on.y2, type); }, { on, type });
    await page.waitForTimeout(800);
    const did = await see(() => DID()).catch(() => page.evaluate(() => DID()));
    await back();
    return did;
  };
  await rests();

  let on = await spot(14, true), did = await twice(on);
  is("two quick taps open the album, also when the second one lands 14 beside the first and on another song", did.album === on.album && !did.plays.length);
  on = await spot(20, false);
  did = await twice(on);
  is("and when it lands on no song at all", did.album === on.album && !did.plays.length);
  on = await spot(30, true);
  did = await twice(on);
  is("one that lands 30 beside it is a tap of its own, and plays its song", did.album === null && did.plays.join() === on.there);

  // One tap that moves a little under the finger.
  const slips = async (slip, type) => {
    const one = await spot(20, true);
    const turned = await see((m, { one, slip, type }) => { const was = m.state.rotation; DID(); TAP(one.x, one.y, type, slip); return m.frame.dragging || was !== m.state.rotation; }, { one, slip, type });
    await page.waitForTimeout(700);
    const { plays } = await see(() => DID());
    await rests();
    return plays.join() === one.key ? "plays" : plays.length ? "plays another" : turned ? "turns" : "nothing";
  };
  is("a tap that slips by 9 still plays its song", (await slips(9)) === "plays");
  is("one that goes further turns the map", (await slips(12)) === "turns");

  // A mouse is exact: it keeps its 4 and its 6.
  is("a mouse that slips by 3 clicks, and by 5 turns the map", (await slips(3, "mouse")) === "plays" && (await slips(5, "mouse")) === "turns");
  on = await spot(8, true, 9);
  did = await twice(on, "mouse");
  is("a mouse's second click 8 beside the first one is about the song it is on", did.album === null && did.plays.join() === on.there);

  // A song that is held.
  const holds = async (type) => {
    const one = await spot(20, true);
    await see((m, { one, type }) => { DID(); PRESS("pointerdown", one.x, one.y, type); }, { one, type });
    await page.waitForFunction((i) => document.querySelector("atlas-orbits").frame.hand.held === i, one.i, { timeout: 5000 }).catch(() => {});
    return one;
  };
  // where it is drawn, from where the finger is
  const lies = (one, x, y) => page.waitForFunction(([i, x, y]) => { const f = document.querySelector("atlas-orbits").frame; return Math.hypot(f.px[i] - x, f.py[i] - y) < 3; }, [one.i, x, y], { timeout: 4000 }).then(() => true, () => false);
  on = await holds();
  await see((m, on) => { for (let n = 1; n <= 8; n += 1) PRESS("pointermove", on.x + 10 * n, on.y + 6 * n); }, on);
  is("a held song goes where the finger goes", await lies(on, on.x + 80, on.y + 48));
  await shot(page, "finger-held");
  await see((m, on) => PRESS("pointerup", on.x + 80, on.y + 48), on);
  is("let go on the map it goes home, and nothing came of it", await lies(on, on.x, on.y) && await see(() => { const did = DID(); return !did.plays.length && !did.adds.length && !did.album; }));
  await rests();
  on = await holds();
  await see((m, on) => { for (let n = 1; n <= 8; n += 1) PRESS("pointermove", on.x, on.y + (m.frame.H - 20 - on.y) * n / 8); PRESS("pointerup", on.x, m.frame.H - 20); }, on);
  await page.waitForTimeout(300);
  did = await see(() => DID());
  is("let go on the player bar it is added to the queue", did.adds.join() === on.key && !did.plays.length);
  await rests();

  const chosen = () => see((m) => m.frame.model.songs[m.state.tag].key);
  // A press that is let go where it was, so many ms later by the times of the touch.
  const presses = async (long) => {
    const one = await spot(20, true);
    await see((m, { one, long }) => { DID(); const at = performance.now(); PRESS("pointerdown", one.x, one.y, "touch", at); PRESS("pointerup", one.x, one.y, "touch", at + long); }, { one, long });
    await page.waitForTimeout(700);
    const { plays, album } = await see(() => DID()), tagged = (await chosen()) === one.key;
    await rests();
    return !tagged || album ? "something else" : plays.join() === one.key ? "plays" : plays.length ? "plays another" : "selects";
  };
  is("a finger that rests on a song and lets go of it there selects it, and does not play it", (await presses(400)) === "selects");
  is("and a slow tap still plays", (await presses(300)) === "plays");
  on = await holds();
  await page.waitForTimeout(400);
  await see((m, on) => PRESS("pointerup", on.x, on.y), on);
  await page.waitForTimeout(700);
  did = await see(() => DID());
  is("so it is with a song that is held up", (await chosen()) === on.key && !did.plays.length && !did.album);
  await rests();
  on = await holds("mouse");
  await see((m, on) => PRESS("pointerup", on.x, on.y, "mouse"), on);
  await page.waitForTimeout(700);
  is("held with a mouse that is a click still, and plays", (await chosen()) === on.key && (await see(() => DID())).plays.join() === on.key);
  await page.close();
};
