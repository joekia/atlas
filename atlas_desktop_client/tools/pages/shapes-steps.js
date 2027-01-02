// A cover that is not square (one in ten of the library's): wherever a cover stands, it fills its square and is cut, never
// pulled out of shape, and nothing on the page is larger or smaller for it. Called at the end of steps.js.
"use strict";
module.exports = async ({ part, open, is, shot }) => {
  if (!part("shapes")) return;
  const WIDE = { width: 1280, height: 800 };
  const picture = (width, height) => `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}"><rect width="100%" height="100%" fill="#274a5c"/><circle cx="${width / 2}" cy="${height / 2}" r="${Math.min(width, height) * 0.3}" fill="none" stroke="#e7c38a" stroke-width="${Math.min(width, height) / 20}"/></svg>`;
  // Every cover that is on show: where it stands, and whether it is pulled out of shape there.
  const covers = (page) => page.evaluate(() => [...document.images].filter((one) => /\/(cover|sleeve)\//.test(one.src) && one.complete && one.naturalWidth && one.checkVisibility()).map((one) => {
    const { width, height } = one.getBoundingClientRect(), own = one.offsetWidth / one.offsetHeight, name = [one.parentElement.id || one.parentElement.className, one.id || one.className].join(" > ");
    return { name, size: `${Math.round(width)}x${Math.round(height)}`, bad: getComputedStyle(one).objectFit === "fill" && Math.abs(own / (one.naturalWidth / one.naturalHeight) - 1) > 0.02 };
  }));
  // The places with covers, and what each needs to be there.
  const places = [
    ["albums", { kind: "albums" }], ["library", { kind: "library" }], ["artists", { kind: "artists" }], ["an album", { kind: "album", id: "al-1" }], ["an artist", { kind: "artist", id: "ar-1" }],
    ["songs", { kind: "songs", order: "title" }], ["playlists", { kind: "playlists" }], ["a playlist", { kind: "playlist", id: "p1" }], ["favorites", { kind: "favorites" }], ["explore", { kind: "explore" }], ["the daily mix", { kind: "mix" }],
    ["on this day", { kind: "thisday" }], ["history", { kind: "history", words: "" }], ["the inbox", { kind: "inbox", tab: "waiting" }], ["arrived", { kind: "inbox", tab: "arrived" }], ["fixes", { kind: "inbox", tab: "fixes" }], ["releases", { kind: "inbox", tab: "releases" }],
  ];
  const seen = {};
  for (const [shape, width, height] of [["square", 1200, 1200], ["wide", 1600, 900], ["tall", 900, 1200]]) {
    const body = picture(width, height), found = (seen[shape] = {});
    const page = await open(WIDE, "", false, { covers: body }), until = (what, of, timeout = 8000) => page.waitForFunction(what, of, { timeout }).then(() => true, () => false);
    await page.evaluate(() => { window.FAKE_QUEUE(8, 1); return tauri.core.invoke("queue").then(took); });
    for (const [name, where] of places) {
      await page.evaluate((where) => { go(where); }, where);
      await until((kind) => shown && here.kind === kind, where.kind, 4000);
      await page.waitForTimeout(700);
      found[name] = await covers(page);
      if (shape !== "square") await shot(page, `shapes-${shape}-${name.replaceAll(" ", "-")}`);
    }
    await page.evaluate(() => openNow());
    await page.waitForTimeout(1500);
    found["now playing"] = await covers(page);
    if (shape !== "square") await shot(page, `shapes-${shape}-now`);
    await page.evaluate(() => (window.isGoing = () => true));
    await page.keyboard.press("f");
    is(`across the room is open with a ${shape} cover`, await until(() => roomIsOpen() && byId("room-veil").hidden && byId("room-stage").classList.contains("is-lit") && document.querySelector(".room-cover .cover")));
    await page.waitForTimeout(900);
    found["across the room"] = await covers(page);
    if (shape !== "square") await shot(page, `shapes-${shape}-room`);
    await page.close();
    const mini = await open({ width: 300, height: 416 }, "mini.html", false, { covers: body });
    await mini.evaluate(() => window.FAKE_EMIT("mini-state", { media: "http://atlas.test", song: { id: "s-1", title: "Song 1", artist: "Somebody", album: "", loved: false }, cover: "http://atlas.test/cover/c-1/1200", moves: null, light: { ground: "rgb(40, 20, 60)", shines: ["rgb(120, 60, 160)"] }, going: true, at: 37, length: 200, jumps: true, can: { previous: true, play: true, next: true, love: true } }));
    await mini.waitForTimeout(900);
    found["the mini player"] = await covers(mini);
    if (shape !== "square") await shot(mini, `shapes-${shape}-mini`);
    await mini.close();
  }
  const name = (one) => `${one.name} ${one.size}`;
  for (const shape of ["wide", "tall"]) {
    for (const [place, all] of Object.entries(seen[shape])) {
      const square = seen.square[place].map(name).sort(), now = all.map(name).sort(), bad = [...new Set(all.filter((one) => one.bad).map(name))], other = now.filter((one, at) => one !== square[at]);
      is(`${place}: ${all.length} ${shape} covers, none out of shape${bad.length ? ` (${bad.slice(0, 4).join(", ")})` : ""}`, !bad.length && all.length > 0);
      is(`${place}: nothing is larger or smaller for a ${shape} one${other.length ? ` (${other.slice(0, 3).join(", ")} for ${square.filter((one) => !now.includes(one)).slice(0, 3).join(", ")}; ${now.length} for ${square.length})` : ""}`, !other.length && now.length === square.length);
    }
  }
};
