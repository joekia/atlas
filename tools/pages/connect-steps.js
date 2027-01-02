// Your devices (app/ui/connect.js): the panel, the bar as the remote control of another device, and the way back to this PC.
// Called at the end of steps.js. What a press does on the other device is tried in engine/tests/connect.rs.
"use strict";
module.exports = async ({ part, open, is, shot }) => {
  if (!part("devices")) return;
  const page = await open({ width: 1280, height: 720 }, "");
  const see = (what, given) => page.evaluate(what, given);
  const until = (what, given) => page.waitForFunction(what, given, { timeout: 5000 }).then(() => true, () => false);
  const wait = (long) => page.waitForTimeout(long);
  const text = (id) => see((id) => byId(id).textContent, id);
  const sent = () => see(() => window.FAKE_ASKED.filter(([name]) => name === "connect_send").map(([, { what }]) => what));
  const rows = () => see(() => [...document.querySelectorAll(".device-row")].map((row) => row.innerText.replace(/\s*\n\s*/g, " | ")));
  const cards = () => see(() => [...document.querySelectorAll(".device-card")].map((card) => card.innerText.replace(/\s*\n\s*/g, " | ")));
  const ALL = ["play", "pause", "next", "previous", "seek", "repeat", "shuffle", "jump", "load"];
  const song = (n, title) => ({ id: `s-${n}`, title, artist: "Tall Houses", album: "Low Rooms", albumId: `al-${n}`, cover: `al-${n}`, length: 200 });
  const mac = { device: "mac", here: true, name: "MacBook Pro", kind: "mac", takes: ALL, playing: true, at: 40, repeat: "off", shuffle: false, song: song(31, "Lanterns"), sound: "FLAC 24/96", queue: { stamp: "a", index: 2, of: 12 } };
  const phone = { device: "phone", here: true, name: "iPhone", kind: "iphone", takes: ALL, playing: false, at: 12, repeat: "all", shuffle: true, song: song(47, "Salt Roads"), sound: "", queue: { stamp: "b", index: 0, of: 3 } };
  const pad = { device: "pad", here: false, name: "iPad", kind: "ipad", away: 2 * 3600e3 + 5000 };
  const tells = (...others) => see((others) => FAKE_EMIT("connect", (window.FAKE_FAR_LIST = { me: "pc", name: "Gaming PC", on: true, devices: [{ device: "pc", here: true, name: "Gaming PC", kind: "windows" }, ...others] })), others);

  // Before Atlas was reached once.
  await page.click("#go-explore");
  is("there is no key for devices before Atlas has answered once", !(await page.locator("#toggle-devices").isVisible()));
  await tells();
  is("then it stands between the queue and the mini player", await until(() => byId("toggle-devices").checkVisibility()) && await see(() => byId("toggle-queue").nextElementSibling.contains(byId("toggle-devices")) && byId("toggle-pop").previousElementSibling.contains(byId("toggle-devices"))));
  await page.click("#toggle-devices");
  is("it opens the panel in the queue's place, with this PC on top", await until(() => byId("devices-box").checkVisibility() && !byId("queue-box").checkVisibility()) && (await page.locator(".device-card h3").innerText()).toUpperCase() === "GAMING PC");
  is("alone, it says how another device gets there", (await text("devices")).includes("ATLAS on your other devices shows here once it is open there."));

  // The others.
  await tells(mac, phone, pad);
  await until(() => document.querySelectorAll(".device-card").length === 4);
  await wait(300);
  await shot(page, "devices");
  const seen = await rows();
  const each = await cards();
  is("each device has a card like this PC's: the song, the artist, the album and the time", /^MacBook Pro \| 0:4\d \/ 3:20 \| Lanterns \| Tall Houses · Low Rooms \| PLAY HERE$/i.test(each[1]) && /^iPhone \| 0:12 \/ 3:20 \| Salt Roads \| Tall Houses · Low Rooms \| Paused \| PLAY HERE$/i.test(each[2]) && /^iPad \| 2 h ago$/i.test(each[3]));
  if (!/PLAY HERE/i.test(each[1])) console.log(JSON.stringify(each));
  is("and its cover, as large as this PC's", await see(() => { const [own, mac, phone] = [...document.querySelectorAll(".device-what > .cover")].map((one) => one.getBoundingClientRect().width); return own > 40 && own === mac && own === phone; }));
  is("the red bars are at the one that plays, and nowhere else among the others", await see(() => [...document.querySelectorAll(".device-card")].slice(1).map((card) => Boolean(card.querySelector(".plays-mark"))).join() === "true,false,false"));
  const ran = () => see(() => [...document.querySelectorAll(".device-card .device-top .ma-data")].slice(1, 3).map((time) => time.textContent));
  const [first, still] = await ran();
  await wait(1300);
  const later = await ran();
  is("the time runs on where music plays, and stands where it is paused", later[0] > first && later[1] === still);
  is("the sound of this PC is under them", seen.length === 3 && /^What the system plays through \| in use$/i.test(seen[0]) && seen[1] === "Scarlett Solo USB");
  const gone = () => see(() => document.querySelectorAll(".device-card")[3].querySelector(".ma-data").textContent);
  await tells(mac, phone, { ...pad, away: 58500 });
  const justNow = await gone();
  await wait(2200);
  is("how long one has been gone goes on by itself", justNow === "Just now" && (await gone()) === "1 min ago");
  await tells(mac, phone, { ...pad, away: 58500 });
  await see(() => { far.told -= 2000, farSettle("mac", farOthers()[0]); });
  await wait(400);
  is("also after a press on another one", (await gone()) === "1 min ago");
  await tells(mac, phone, pad);
  is("one that is gone can't be pressed", await see(() => !document.querySelectorAll(".device-card")[3].querySelector("button")));
  await page.locator(".device-row button", { hasText: "Scarlett" }).click();
  is("an output is picked there", await see(() => window.FAKE_ASKED.some(([name, given]) => /^sound_/.test(name) && Object.values(given || {}).includes("Scarlett Solo USB"))));

  // The bar controls the Mac.
  await see(() => window.FAKE_PLAYER({ goes: false }));
  const own = await text("title");
  await page.locator("[data-at='take mac']").click();
  is("a press on a device gives the bar to it", await until(() => byId("title").textContent === "Lanterns") && await see(() => byId("mode").textContent === "On the Mac" && byId("readout").textContent === "FLAC 24/96" && byId("device-held").textContent === "MacBook Pro" && byId("play").title.startsWith("Pause on MacBook Pro")));
  await wait(500);
  await shot(page, "devices-control");
  is("the panel shows the card of the one that was pressed", await see(() => byId("devices").scrollTop === 0));
  is("the card on top is the Mac's, and this PC has one with the way back", /^MacBook Pro \| you control it/i.test((await cards())[0]) && /^Gaming PC \| this PC \| .+ \/ .+ \| Paused \| BACK$/i.test((await cards())[1]));
  const at = await see(() => timeOnBar().at);
  await wait(700);
  is("its time runs on by itself", await see((at) => timeOnBar().at > at + 0.5 && timeOnBar().at < at + 3, at) && await see(() => Number(byId("seek").value) >= 40));
  is("the volume and the heart rest", await see(() => byId("volume").disabled && byId("love").disabled));
  is("Now playing, the queue and the system's keys stay with this PC", await see((own) => current().title === own && navigator.mediaSession.metadata?.title !== "Lanterns", own));

  await page.locator("#title").click({ button: "right", force: true });
  is("its song has a menu on the bar, without what is the Mac's own", await until(() => !editMenu.hidden) && await see(() => [...editMenu.children].map((row) => row.textContent)).then((all) => all.length > 0 && !all.some((one) => /radio|Take out/.test(one)) && all.slice(0, 2).join() === "Play there,Add to playlist"));
  await page.keyboard.press("Escape");
  await page.click("#open-now");
  is("its cover on the bar leads to the devices, not to this PC's Now playing", await until(() => !devicesOnShow() && !nowIsOpen()));
  await page.click("#open-now");
  await until(() => devicesOnShow());

  // Presses go to it, and show at once.
  await see(() => { window.FAKE_FAR_WAITS = new Promise((go) => (window.FAKE_FAR_GO = go)); });
  await page.click("#play");
  is("pause shows before the Mac has answered", await until(() => byId("play").title.startsWith("Play on MacBook Pro")));
  await see(() => window.FAKE_FAR_GO());
  await wait(200);
  is("and stays", await see(() => byId("play").title.startsWith("Play on MacBook Pro")));
  await page.click("#next");
  await page.click("#shuffle");
  await page.click("#repeat");
  await see(() => { byId("seek").value = 120; byId("seek").dispatchEvent(new Event("input")); byId("seek").dispatchEvent(new Event("change")); });
  await wait(200);
  const what = await sent();
  is("every key sends its own command to the Mac", JSON.stringify(what) === JSON.stringify([{ to: "mac", do: "pause" }, { to: "mac", do: "next" }, { to: "mac", on: true, do: "shuffle" }, { to: "mac", mode: "all", do: "repeat" }, { to: "mac", at: 120, do: "seek" }]));
  if (what.length !== 5) console.log(JSON.stringify(what));
  await page.locator("#view").focus().catch(() => {});
  await page.keyboard.press("Space");
  await wait(150);
  is("the space bar too, and nothing goes to this PC's player", (await sent()).at(-1).do === "play" && await see(() => !window.FAKE_ASKED.some(([name, given]) => name === "player_press" && given.what === "play")));
  await see(() => (window.FAKE_FAR_REFUSES = "MacBook Pro didn't answer."));
  await page.click("#shuffle");
  is("a refused press is put back, and says why", await until(() => document.querySelector(".device-said")?.textContent === "MacBook Pro didn't answer.") && (await see(() => byId("shuffle").title.startsWith("Shuffle is on"))));
  await shot(page, "devices-refused");
  await see(() => (window.FAKE_FAR_REFUSES = null));

  // Back, and to the phone, which goes away.
  await page.locator(".device-card .device-key", { hasText: "Back" }).click();
  is("Back gives the bar to this PC again", (await text("title")) === own && await see(() => byId("device-held").textContent === "" && !byId("volume").disabled));
  await page.locator("[data-at='take phone']").click();
  await until(() => byId("title").textContent === "Salt Roads");
  await tells(mac, { device: "phone", here: false, name: "iPhone", kind: "iphone", away: 100 });
  is("when a device goes, the bar comes back and says so", (await text("title")) === own && (await text("bar-said")) === "iPhone can't be reached any more.");

  // Music that is put on here brings the bar back too.
  await page.locator("[data-at='take mac']").click();
  await until(() => byId("title").textContent === "Lanterns");
  await see(() => pressPlay());
  is("music that begins here brings the bar back", await until((own) => byId("title").textContent === own, own));

  // Play here.
  await page.locator("[data-at='take mac']").click();
  await see(() => { window.FAKE_FAR_WAITS = new Promise((go) => (window.FAKE_FAR_GO = go)); });
  await page.locator("[data-at='here mac']").click();
  is("Play here says that it takes a moment", await until(() => /One moment/i.test(document.querySelector(".device-card .device-key").textContent) && document.querySelector(".device-card .device-key").disabled));
  await see(() => window.FAKE_FAR_GO());
  is("asks for the Mac's music, and the bar is this PC's", await until(() => !byId("device-held").textContent) && await see(() => window.FAKE_ASKED.filter(([name]) => name === "connect_here").map(([, given]) => given.device).join() === "mac"));

  // Atlas can't be reached.
  await see(() => FAKE_EMIT("connect", (window.FAKE_FAR_LIST = { me: "pc", name: "Gaming PC", on: false, devices: [{ device: "pc", here: true, name: "Gaming PC", kind: "windows" }] })));
  is("without Atlas the key stays, and the panel says what is wrong", await until(() => byId("devices").textContent.includes("Atlas can't be asked right now.")) && await page.locator("#toggle-devices").isVisible());

  // Every size, with the longest names, and the bar in another device's hand.
  await tells({ ...mac, name: "Somebody's Very Long Studio Computer Name", song: { ...song(31, "A Title That Goes On For Much Longer Than Any Panel Is Wide"), artist: "An Artist With A Long Name As Well" } }, phone, pad);
  await page.locator("[data-at='take mac']").click();
  for (const [width, height] of [[900, 600], [960, 640], [1040, 700], [1440, 900], [800, 700]]) {
    await page.setViewportSize({ width, height });
    await wait(400);
    is(`at ${width} by ${height} nothing hangs out, and the wave keeps its room`, await see(() => {
      const box = byId("devices-box").getBoundingClientRect(), bar = byId("bar"), end = byId("toggle-pop").getBoundingClientRect(), held = byId("device-held").getBoundingClientRect(), last = byId("devices").getBoundingClientRect();
      const out = [...document.querySelectorAll("#devices-box *:not(.device-light)")].filter((one) => { const its = one.getBoundingClientRect(); return its.width && (its.right > box.right + 1 || its.left < box.left - 1); });
      const said = { out: out.map((one) => one.className).slice(0, 4), bar: [bar.scrollWidth, bar.clientWidth], end: [end.right, innerWidth], wave: byId("wave").clientWidth, held: [held.left, held.right, held.bottom, innerHeight], last: last.height };
      const good = !out.length && bar.scrollWidth <= bar.clientWidth && end.right <= innerWidth && byId("wave").clientWidth > (innerWidth < 900 ? 40 : document.documentElement.classList.contains("is-refresh") ? 60 : 100) && held.right <= innerWidth && held.bottom <= innerHeight && last.height > 100;
      if (!good) window.FAKE_WHY = JSON.stringify(said);
      return good;
    }));
    const why = await see(() => { const why = window.FAKE_WHY; window.FAKE_WHY = ""; return why; });
    if (why) console.log(why);
    await shot(page, `devices-${width}`);
  }

  // The speakers of the house, on Windows (engine/src/airplay.rs). They come a moment after the panel.
  await page.setViewportSize({ width: 1280, height: 720 });
  await see(() => { window.FAKE_SPEAKERS = ["Kitchen (AirPlay)", "Living Room (AirPlay)"]; return openSound(); });
  const sounds = () => see(() => [...document.querySelectorAll("#devices .device-row")].map((row) => row.innerText.replace(/\s*\n\s*/g, " / ")).join(" | "));
  is("the speakers of the house come into the list by themselves", await until(() => byId("devices").innerText.includes("Living Room")) && (await sounds()).includes("Kitchen / AirPlay"));
  await see(() => [...document.querySelectorAll("#devices .device-take")].find((key) => key.textContent.includes("Kitchen")).click());
  is("a press has the song go on there, and its own loudness is there", await until(() => document.querySelector(".device-loud input")?.value === "35") && (await sounds()).includes("Kitchen / AirPlay / in use") &&
    (await see(() => byId("devices").innerText.includes("Play is heard there two seconds after the press."))));
  await see(() => document.querySelector(".device-loud").scrollIntoView({ block: "center" }));
  await shot(page, "devices-speakers");
  await see(() => { const slide = document.querySelector(".device-loud input"); window.SLIDE = slide; slide.value = "50"; slide.dispatchEvent(new Event("input")); drawDevices(); });
  is("it is set as the hand moves, and stays under the hand", (await see(() => window.SLIDE.isConnected && JSON.stringify(window.FAKE_ASKED.filter(([name]) => name === "airplay_volume").at(-1)[1]))) === '{"percent":50}');
  await see(() => { window.FAKE_UNREACHED = "Living Room could not be had: it does not answer"; [...document.querySelectorAll("#devices .device-take")].find((key) => key.textContent.includes("Living Room")).click(); });
  is("one that does not answer is said so, and the one before stays in use", await until(() => byId("devices").innerText.includes("The device could not be chosen: Living Room could not be had: it does not answer.")) &&
    (await sounds()).includes("Kitchen / AirPlay / in use"));
  // An output with a very long name, in use, in both lists (Joey, Dec 29, 2026: "the device its playing out of is not sized properly
  // and flows off screen").
  await see(async () => {
    delete window.FAKE_UNREACHED;
    window.FAKE_SPEAKERS = ["Somebody's Extraordinarily Long Speaker Name In The Upstairs Hallway (AirPlay)", "Kitchen (AirPlay)"];
    window.FAKE_CHOSEN = window.FAKE_SPEAKERS[0];
    await openSound();
  });
  for (const [width, height] of [[1280, 720], [900, 600], [800, 700]]) {
    await page.setViewportSize({ width, height });
    await wait(300);
    is(`at ${width} by ${height} the longest name of an output stays in the panel`, await see(() => {
      const box = byId("devices-box").getBoundingClientRect(), rows = [...document.querySelectorAll("#devices .device-row")];
      return rows.some((row) => row.innerText.includes("Upstairs Hallway")) && box.right <= innerWidth && document.documentElement.scrollWidth <= innerWidth && rows.every((row) => [row, ...row.querySelectorAll("*")].every((one) => one.getBoundingClientRect().right <= box.right + 1));
    }));
  }
  await shot(page, "devices-long-output");
  await page.setViewportSize({ width: 1280, height: 720 });
  await see(() => { delete window.FAKE_SPEAKERS; window.FAKE_CHOSEN = null; return openSound(); });

  await see(() => dispatchEvent(new Event("online")));
  is("the network comes back: what is asked of Atlas is asked anew", await until(() => window.FAKE_ASKED.some(([name]) => name === "connect_again")));

  // Over the map, and in a page that is loaded again.
  await see(() => keepPlace());
  await page.reload();
  await wait(600);
  is("a page that is loaded again has the panel open again", await until(() => byId("devices-box").checkVisibility()));
  await page.click("#toggle-devices");
  is("its key puts the queue back", await until(() => byId("queue-box").checkVisibility() && !byId("devices-box").checkVisibility()));

  // What lies under a panel ends where the panel does, round corners and all, and beside the map there is one black (Joey, Dec 30, 2026).
  await page.click("#go-orbits");
  await until(() => document.querySelector("atlas-orbits"));
  if (!(await see(() => byId("page").classList.contains("map-queue")))) await page.click("#toggle-queue");
  await tells(mac, phone, pad);
  await until(() => byId("toggle-devices").checkVisibility());
  await page.click("#toggle-devices");
  await until(() => byId("devices-box").checkVisibility());
  await wait(600);
  is("beside the map the window has the map's own black", await see(() => new Set([document.body, document.querySelector("atlas-orbits")].map((one) => getComputedStyle(one).backgroundColor)).size === 1 && getComputedStyle(byId("side")).backgroundColor === "rgba(0, 0, 0, 0)"));
  await shot(page, "devices-map");
  await see(() => {
    window.FAKE_LOOK = { still: { f: "white.webp", w: 1600, h: 900, kind: "wide" }, logo: { f: "logo.webp", w: 600, h: 200 } };
    return go({ kind: "artist", id: "ar-2" });
  });
  await until(() => document.querySelector(".artist-stage.is-lit"));
  await wait(900);
  is("over an artist's picture the dark behind a panel is the panel's own", await see(() => getComputedStyle(byId("side")).backgroundColor === "rgba(0, 0, 0, 0)" && getComputedStyle(byId("devices-box")).backgroundColor !== "rgba(0, 0, 0, 0)"));
  await shot(page, "devices-artist");

  // Where the scripts take a while to be read, nothing asks one that is not there yet.
  const wrong = [];
  page.on("pageerror", (why) => wrong.push(why.message));
  await page.route("**/side.js", async (route) => {
    await wait(900);
    await route.fallback();
  });
  await page.reload();
  is("while the page is still being read nothing goes wrong", await until(() => document.readyState === "complete" && !byId("top").hidden) && !wrong.length);
  await page.close();
};
