// The names of your devices, and "Play there" (app/ui/connect.js, there.js, edit.js and notices.js), by the drawing in hub/devices-draft.
// Called at the end of steps.js, and cut into parts as it is. What a press does on the other device is tried in engine/tests/connect.rs.
"use strict";
module.exports = async ({ part, open, is, shot }) => {
  let page;
  const see = (what, given) => page.evaluate(what, given);
  const until = (what, given) => page.waitForFunction(what, given, { timeout: 5000 }).then(() => true, () => false);
  const wait = (long) => page.waitForTimeout(long);
  const asked = (name) => see((name) => window.FAKE_ASKED.filter(([one]) => one === name).map(([, what]) => what), name);
  const ALL = ["play", "pause", "next", "previous", "seek", "repeat", "shuffle", "jump", "load", "name"];
  const song = (n, title, artist = "Tall Houses", album = "Low Rooms") => ({ id: `s-${n}`, title, artist, album, albumId: `al-${n}`, cover: `al-${n}`, length: 260 });
  const pad = { device: "pad", here: true, name: "Kitchen", kind: "ipad", takes: ALL, playing: false, at: 130, repeat: "off", shuffle: false, song: song(31, "Let It Happen", "Tame Impala", "Currents"), sound: "", queue: { stamp: "a", index: 2, of: 12 } };
  const mac = { device: "mac", here: true, name: "MacBook Pro", kind: "mac", takes: ALL, playing: true, at: 52, repeat: "all", shuffle: false, song: song(47, "Myth", "Beach House", "Bloom"), sound: "FLAC 24/96", queue: { stamp: "b", index: 0, of: 3 } };
  const phone = { device: "phone", here: false, name: "iPhone", kind: "iphone", away: 2 * 3600e3 + 5000 };
  const tells = (...others) => see((others) => FAKE_EMIT("connect", (window.FAKE_FAR_LIST = { me: "pc", name: window.FAKE_FAR_LIST?.name || "Gaming PC", on: true, devices: [{ device: "pc", here: true, name: "Gaming PC", kind: "windows" }, ...others] })), others);
  const holds = () => see(() => { window.FAKE_FAR_WAITS = new Promise((go) => (window.FAKE_FAR_GO = go)); });
  const goes = () => see(() => { window.FAKE_FAR_GO(); window.FAKE_FAR_WAITS = null; });
  const refuses = (why) => see((why) => void (window.FAKE_FAR_REFUSES = why), why);
  const menu = () => see(() => (editMenu.hidden ? "" : [...editMenu.querySelectorAll(".edit-row, .ma-label, .to-row")].map((row) => [...(row.matches(".to-row") ? row.querySelectorAll(".to-name, .to-line") : [row])].map((one) => one.textContent.trim()).join(": ")).join(" | ")));
  const row = (words) => page.locator(".edit-menu .edit-row", { hasText: words });
  const device = (name) => page.locator(".edit-menu .to-row", { hasText: name });
  const notes = () => see(() => notesOpen.map(({ node }) => node.querySelector(".note-title").textContent));
  const noteSays = (words) => until((words) => notesOpen.some(({ node }) => node.querySelector(".note-title").textContent === words), words);
  const turned = () => until(() => !editMenu.hidden && editMenu.querySelector(".to-row") && !editMenu.matches(".is-turning"));
  // Where the one that is `looks` stands, `nth` of them, at the start, halfway and at the end of what moves a node that is `moves`. A
  // slow machine shows none of the pictures between, so that is asked of the movement itself.
  const watch = (moves, looks, nth, side) => see(([moves, looks, nth, side]) => {
    const { animate } = Element.prototype;
    window.WATCHED = [];
    Element.prototype.animate = function (...how) {
      const one = animate.apply(this, how);
      if (!this.matches(moves)) return one;
      Element.prototype.animate = animate;
      const { duration } = one.effect.getTiming(), stands = () => window.WATCHED.push(document.querySelectorAll(looks)[nth].getBoundingClientRect()[side]);
      one.pause();
      for (const at of [0, duration / 2, duration - .1]) {
        one.currentTime = at;
        stands();
      }
      one.currentTime = 0;
      one.play();
      return one;
    };
  }, [moves, looks, nth, side]);
  // It starts at `from`, ends at `to`, and is between them halfway.
  const eased = async (from, to) => {
    const [first, half, last] = await see(() => window.WATCHED);
    return Math.abs(first - from) < 3 && Math.abs(last - to) < 1 && half > from + 3 && half < to - 1;
  };
  const start = async (size = { width: 1400, height: 860 }) => {
    page = await open(size);
    page.setDefaultTimeout(15000);
    await until(() => typeof byId === "function" && !byId("top").hidden && Boolean(here) && shown);
  };
  const to = async (place) => {
    await see((place) => void go(place), place);
    await until((place) => shown && here.kind === place.kind && here.id === place.id, place);
  };

  if (part("device-names")) {
    await start({ width: 1280, height: 760 });
    const card = (nth) => page.locator(".device-card").nth(nth);
    const heads = () => see(() => [...document.querySelectorAll(".device-card")].map((card) => [...card.querySelectorAll("h3, .device-pen, .device-own, .device-top .ma-data, .device-field")].map((one) => (one.matches(".device-pen") ? "pen" : one.matches(".device-field") ? `[${one.value}]` : one.textContent)).join(" ")));
    const field = page.locator(".device-field");
    await tells(pad, mac, phone);
    await until(() => byId("toggle-devices").checkVisibility());
    await page.click("#toggle-devices");
    await until(() => document.querySelectorAll(".device-card").length === 4);
    await wait(500);
    const all = await heads();
    is("each device has its name, this PC too, and a pencil beside it", /^Gaming PC pen this PC \d+:\d\d \/ \d+:\d\d$/.test(all[0]) && all[1] === "Kitchen pen 2:10 / 4:20" && /^MacBook Pro pen 0:5\d \/ 4:20$/.test(all[2]));
    is("one that is away has none", all[3] === "iPhone 2 h ago");
    if (!/this PC/.test(all[0])) console.log(JSON.stringify(all));
    is("the pencil stands right behind the name, and the time at the end", await see(() => [...document.querySelectorAll(".device-card")].slice(0, 3).every((card) => {
      const [name, pen, time, box] = ["h3", ".device-pen", ".ma-data", ".device-top"].map((one) => card.querySelector(one).getBoundingClientRect());
      return pen.left >= name.right && pen.left - name.right < 12 && Math.abs(time.right - box.right) < 1 && Math.abs(pen.top + pen.height / 2 - name.top - name.height / 2) < 1.5;
    })));
    await card(1).locator(".device-pen").hover();
    await shot(page, "names");
    await tells({ ...pad, takes: ALL.slice(0, -1) }, mac, phone);
    is("nor one whose ATLAS is too old for it", await until(() => !document.querySelectorAll(".device-card")[1].querySelector(".device-pen") && document.querySelectorAll(".device-pen").length === 2));
    await tells(pad, mac, phone);

    // Another one's.
    const low = () => see(() => document.querySelectorAll(".device-card")[2].getBoundingClientRect().top), high = await low();
    await watch(".device-card", ".device-card", 2, "top");
    await card(1).locator(".device-pen").click();
    is("the pencil makes a field of the name, where it stands, with the name picked", await until(() => document.activeElement.matches(".device-field") && document.activeElement.value === "Kitchen" && document.activeElement.selectionEnd === 7) && (await asked("connect_send")).length === 0 && await see(() => !farHeld()));
    await wait(350);
    await until(() => window.WATCHED.length && !document.querySelector(".device-field").closest(".device-card").getAnimations().length);
    is("the cards under it make room by and by", (await low()) - high > 40 && await eased(high, await low()));
    await page.keyboard.type("Living room");
    await shot(page, "names-field");
    is("letters that the player's keys have are letters here", (await field.inputValue()) === "Living room" && await see(() => !window.FAKE_ASKED.some(([name]) => name === "player_press")));
    await page.keyboard.press("Home");
    await page.keyboard.press("ArrowRight");
    await tells({ ...pad, playing: true }, { ...mac, song: song(48, "Wild") }, phone);
    is("what is typed stays while the cards are drawn anew, and the cursor with it", await until(() => byId("devices").textContent.includes("Wild")) && await see(() => document.activeElement.matches(".device-field") && document.activeElement.value === "Living room" && document.activeElement.selectionStart === 1));
    await see(() => void (window.ESC = 0, document.addEventListener("keydown", (event) => event.key === "Escape" && (window.ESC += 1))));
    await page.keyboard.press("Escape");
    is("Esc leaves it as it was, and is for nothing else", (await heads())[1].startsWith("Kitchen pen") && (await asked("connect_name")).length === 0 && await see(() => devicesOnShow() && window.ESC === 0));
    is("and the keyboard is at the pencil", await see(() => document.activeElement.dataset.at === "pen pad"));
    await page.keyboard.press("Enter");
    await until(() => document.activeElement.matches(".device-field"));
    await holds();
    await page.keyboard.type("  Living   room ");
    await page.keyboard.press("Enter");
    is("Enter keeps it: that device is told, and the field waits", await until(() => /One moment/i.test(document.querySelector(".device-give").textContent) && document.querySelector(".device-field").readOnly) && JSON.stringify(await asked("connect_name")) === '[{"name":"Living room","device":"pad"}]');
    await page.keyboard.press("Enter");
    await page.keyboard.press("Escape");
    is("once", (await asked("connect_name")).length === 1 && await field.isVisible());
    await goes();
    is("then it is called that", await until(() => document.querySelectorAll(".device-card h3")[1].textContent === "Living room") && (await field.count()) === 0);
    await card(1).locator(".device-pen").click();
    await page.keyboard.press("Enter");
    is("the same name again asks for nothing", (await field.count()) === 0 && (await asked("connect_name")).length === 1);
    await card(1).locator(".device-pen").click();
    await page.keyboard.press("Delete");
    await card(1).getByText("Save").click();
    is("an empty one gives it the name back that it came with", await until(() => document.querySelectorAll(".device-card h3")[1].textContent === "iPad") && (await asked("connect_name")).at(-1).name === "");

    // It says no, or goes away.
    await card(2).locator(".device-pen").click();
    await page.keyboard.type("Desk");
    await refuses("MacBook Pro doesn't answer.");
    await page.keyboard.press("Enter");
    is("when it does not work the field says why, and what was typed is still there", await until(() => document.querySelector(".device-card .small.is-wrong")?.textContent === "MacBook Pro doesn't answer.") && (await field.inputValue()) === "Desk" && await see(() => document.activeElement.matches(".device-field") && !document.activeElement.readOnly));
    await shot(page, "names-refused");
    await refuses(null);
    await card(2).getByText("Cancel").click();
    is("Cancel leaves it", (await field.count()) === 0 && (await heads())[2].startsWith("MacBook Pro pen"));
    await card(2).locator(".device-pen").click();
    await tells(pad, { device: "mac", here: false, name: "MacBook Pro", kind: "mac", away: 100 }, phone);
    is("one that goes away meanwhile has no field any more", await until(() => !document.querySelector(".device-field")) && (await heads())[2] === "MacBook Pro Just now");
    await tells(pad, mac, phone);

    // This PC's own.
    await card(0).locator(".device-pen").click();
    await page.keyboard.type("Studio");
    await page.keyboard.press("Enter");
    is("this PC's own name needs no other device", await until(() => document.querySelector(".device-card h3").textContent === "Studio") && JSON.stringify((await asked("connect_name")).at(-1)) === '{"name":"Studio"}' && (await heads())[0].startsWith("Studio pen this PC"));
    await card(0).locator(".device-pen").click();
    await page.click("#toggle-devices");
    await wait(300);
    await page.click("#toggle-devices");
    await until(() => devicesOnShow() && document.querySelector(".device-card"));
    is("a field that was left open is a name again when the panel comes back", (await field.count()) === 0);
    await page.locator("[data-at='take mac']").click();
    await until(() => farHeld());
    is("the one that the bar controls has its pencil too, and so has this PC under it", (await heads())[0] === "MacBook Pro pen you control it" && (await heads())[1].startsWith("Studio pen this PC"));
    await wait(300);
    await shot(page, "names-control");
    await see(() => farBack());

    // The longest names in every window.
    const LONG = "Somebody's Very Long Studio Computer Name In The Upstairs Room";
    await see((name) => { window.FAKE_FAR_LIST.name = name; }, LONG);
    await tells({ ...pad, name: LONG }, mac, phone);
    for (const [width, height] of [[1280, 760], [900, 600], [800, 700]]) {
      await page.setViewportSize({ width, height });
      await wait(350);
      for (const open of [false, true]) {
        if (open) await card(1).locator(".device-pen").click();
        is(`at ${width} by ${height} the longest name ${open ? "being written " : ""}stays in its card, and the pencil in sight`, await see(() => [...document.querySelectorAll(".device-card")].every((card) => {
          const box = card.getBoundingClientRect(), its = [...card.querySelectorAll(".device-top > *, .device-give > *")].map((one) => one.getBoundingClientRect());
          return its.every((one) => one.right <= box.right - 8 && one.left >= box.left + 8) && its.every((one, at) => !at || one.left >= its[at - 1].right - 4 || one.top >= its[at - 1].bottom - 6) && card.querySelector("h3, .device-field").getBoundingClientRect().width > 40;
        })));
        await shot(page, `names-${width}${open ? "-field" : ""}`);
        if (open) await page.keyboard.press("Escape");
      }
    }
    await page.close();
  }

  if (part("there")) {
    await start();
    await to({ kind: "playlist", id: "pl-0" });
    await until(() => document.querySelectorAll("#view .track").length > 5);
    const first = () => page.locator("#view .track").nth(1), name = await see(() => view.querySelectorAll(".track")[1].several.song.title), id = await see(() => view.querySelectorAll(".track")[1].dataset.song);
    const other = (of = first()) => of.click({ button: "right", position: { x: 300, y: 20 } });
    await other();
    is("alone, the menu of a song has no Play there", (await menu()).startsWith("Play | Play next | Add to queue | Add to playlist"));
    await page.keyboard.press("Escape");
    await tells(phone, { ...pad, takes: ["play", "pause"] });
    await other();
    is("nor while the others are away or can't be given music", !(await menu()).includes("Play there"));
    await page.keyboard.press("Escape");
    await tells(pad, mac, phone);
    const playing = await see(() => current()?.id);
    await other();
    is("with another device it comes after Add to queue", (await menu()).startsWith("Play | Play next | Add to queue | Play there | Add to playlist | Take out of the playlist"));
    await row("Play there").hover();
    await wait(250);
    await shot(page, "there-menu");
    const box = () => see(() => { const { left, top, right, bottom } = editMenu.getBoundingClientRect(); return [left, top, right, bottom]; });
    const [left, top, , bottom] = await box();
    // How high it is, picture by picture.
    await see(() => { window.HIGHS = []; const look = () => { window.HIGHS.push(Math.round(editMenu.getBoundingClientRect().height)); if (window.HIGHS.length < 40) requestAnimationFrame(look); }; look(); });
    await row("Play there").click();
    await turned();
    is("a press turns the same menu into the devices, with what each plays now", (await menu()) === "Play there | Kitchen: Let It Happen· Paused | MacBook Pro: Myth · Beach House");
    const now = await box();
    is("where it stood, and as high as they need", Math.abs(now[0] - left) < 1 && Math.abs(now[1] - top) < 1 && now[3] < bottom - 60);
    await wait(300);
    const highs = await see(() => window.HIGHS), between = highs.filter((high) => high < highs[0] - 4 && high > highs.at(-1) + 4);
    is(`it gets there by and by (${new Set(between).size} steps between)`, between.length > 1 && highs.every((high, at) => !at || high <= highs[at - 1] + 1));
    is("only one that is away is missing, and the red bars are at the one that plays", await see(() => [...editMenu.querySelectorAll(".to-row")].map((row) => Boolean(row.querySelector(".plays-mark"))).join()) === "false,true");
    await device("Kitchen").hover();
    await shot(page, "there-devices");
    await page.locator(".menu-back").click();
    await wait(300);
    is("the arrow goes back", (await menu()).startsWith("Play | Play next | Add to queue | Play there") && Math.abs((await box())[3] - bottom) < 1 && (await asked("connect_play")).length === 0);
    await page.keyboard.press("Escape");

    // With the keyboard.
    await other();
    for (let n = 0; n < 3; n++) await page.keyboard.press("ArrowDown");
    await page.keyboard.press("ArrowRight");
    await turned();
    is("the right arrow opens it, at the first device", await see(() => document.activeElement.dataset.device) === "pad");
    await page.keyboard.press("ArrowLeft");
    is("the left one goes back to its row", await until(() => document.activeElement.textContent === "Play there"));
    await page.keyboard.press("Enter");
    await turned();
    await page.keyboard.press("ArrowDown");
    is("the arrows go through the devices", await see(() => document.activeElement.dataset.device) === "mac");
    await page.keyboard.press("Escape");
    is("Esc shuts it all", await see(() => editMenu.hidden));

    // A double click on the row is one press.
    await other();
    await row("Play there").dblclick();
    await turned();
    await wait(300);
    is("a double click on it plays nothing", (await asked("connect_play")).length === 0 && (await menu()).startsWith("Play there | Kitchen"));

    // While it is open one goes away, and the other plays something else.
    await tells({ device: "pad", here: false, name: "Kitchen", kind: "ipad", away: 100 }, { ...mac, song: song(49, "Wild") });
    is("one that goes while the list is open can't be pressed any more", await until(() => editMenu.querySelector("[data-device=pad]").disabled && editMenu.querySelector("[data-device=mac]").textContent.includes("Wild")));
    await page.keyboard.press("Escape");
    await tells(pad, mac, phone);

    // It plays there.
    await holds();
    await other();
    await row("Play there").click();
    await turned();
    await device("Kitchen").click();
    is("and ATLAS does not load its pages anew meanwhile", await see(() => { touchedAt = -1e6; return !isQuiet(); }));
    is("until the first sound is heard a note says that it starts", await noteSays("Starting on Kitchen") && await see(() => editMenu.hidden && notesOpen.length === 1 && !notesOpen[0].clock && !notesOpen[0].node.querySelector("button")));
    is("the device is told that song, and nothing of where it is from", JSON.stringify(await asked("connect_play")) === JSON.stringify([{ device: "pad", songs: [id], at: 0, from: null }]));
    await wait(350);
    await shot(page, "there-starts");
    await goes();
    is("then the same note says what plays where", await noteSays(`${name} plays on Kitchen`) && (await notes()).length === 1 && await see(() => Boolean(notesOpen[0].clock) && /Control it/i.test(notesOpen[0].node.querySelector(".ma-btn").textContent)));
    await wait(350);
    is("with none of its words cut", await see(() => [...notesOpen[0].node.querySelectorAll(".note-title > *")].every((one) => one.scrollWidth <= one.clientWidth)));
    await shot(page, "there-plays");
    is("nothing changes here", await see((was) => current()?.id === was && !farHeld() && !window.FAKE_ASKED.some(([name]) => ["queue_play", "player_press", "connect_there", "connect_send"].includes(name)), playing));
    await page.locator("#notes .ma-btn", { hasText: "Control it" }).click();
    is("Control it gives the bar to that device", await until(() => farHeld()?.device === "pad" && !notesOpen.length));
    await other();
    await row("Play there").click();
    await turned();
    await device("Kitchen").click();
    is("while the bar has it, the note has no such key", await noteSays(`${name} plays on Kitchen`) && await see(() => !notesOpen[0].node.querySelector("button")) && await see(() => far.held === "pad"));
    is("and it leaves by itself", await until(() => !notesOpen.length || notesOpen[0].clock.currentTime > 0) && await page.waitForFunction(() => !notesOpen.length, null, { timeout: 9000 }).then(() => true, () => false));

    // The player bar: this PC's song, and the one of the device it controls.
    await page.locator("#title").click({ button: "right", force: true });
    is("the song of the device that the bar controls plays on any other", (await menu()).startsWith("Play there | Add to playlist"));
    await row("Play there").click();
    await turned();
    is("not on that one", (await menu()) === "Play there | MacBook Pro: Myth · Beach House");
    await page.keyboard.press("Escape");
    await see(() => farBack());
    await page.locator("#title").click({ button: "right", force: true });
    is("the song on the player bar has it", /^(Play next \| )?Play there \| Add to playlist/.test(await menu()));
    await row("Play there").click();
    await turned();
    is("and its list stays clear of the bar", (await box())[3] <= await see(() => byId("bar").getBoundingClientRect().top));
    await shot(page, "there-bar");
    await device("MacBook Pro").click();
    is("it is that song", await until((id) => window.FAKE_ASKED.some(([name, what]) => name === "connect_play" && what.device === "mac" && what.songs.join() === id), playing));
    await page.locator('#queue-box .queue-row[data-at="3"]').click({ button: "right" });
    is("a song in the queue has it", (await menu()).includes("Play next | Play there | Add to playlist"));
    await page.keyboard.press("Escape");

    // It does not.
    await refuses("Kitchen doesn't answer.");
    await other();
    await row("Play there").click();
    await turned();
    await device("Kitchen").click();
    is("when it does not work the note says why, and leaves by itself", await noteSays("Kitchen doesn't answer.") && await see(() => { const one = notesOpen.find(({ node }) => node.querySelector(".is-wrong")); return Boolean(one.clock) && !one.node.querySelector("button"); }));
    await wait(400);
    await shot(page, "there-refused");
    await refuses("Atlas can't be reached: the connection was closed before the answer was there, and nobody knows why.");
    await other();
    await row("Play there").click();
    await turned();
    await device("Kitchen").click();
    await wait(600);
    is("a long reason is there whole", await see(() => { const line = notesOpen.at(-1).node.querySelector(".is-wrong"); return line.textContent.length > 90 && line.scrollWidth <= line.clientWidth && line.clientHeight >= 20 && line.getBoundingClientRect().right < innerWidth / 2 + 60; }));
    await refuses(null);

    // Two for the same device: the last one counts.
    await holds();
    await see(() => void playThere("mac", "MacBook Pro", thereSong({ id: "s-1", title: "One" })));
    await see(() => void playThere("mac", "MacBook Pro", thereSong({ id: "s-2", title: "Two" })));
    await goes();
    is("of two for one device the last is told of, once", await noteSays("Two plays on MacBook Pro") && !(await notes()).some((one) => one.startsWith("One plays") || one.startsWith("Starting")));

    // Several.
    await page.locator("#view .track").nth(1).locator(".track-artist").click({ modifiers: ["Control"] });
    await page.locator("#view .track").nth(3).locator(".track-artist").click({ modifiers: ["Shift"] });
    await wait(400);
    const bar = () => see(() => document.querySelector(".several-bar")?.innerText.trim().replace(/\s*\n\s*/g, " | "));
    is("the bar for several songs has it", (await bar()) === "3 songs | Play next | Add to queue | Play there | Add to playlist | Take out of the playlist");
    await page.locator(".several-key", { hasText: "Play there" }).click();
    await until(() => !editMenu.hidden);
    await wait(250);
    is("its key opens the list over it, without an arrow", (await menu()).startsWith("Play there | Kitchen") && await see(() => !editMenu.querySelector(".menu-back") && editMenu.getBoundingClientRect().bottom <= document.querySelector(".several-bar").getBoundingClientRect().top));
    await shot(page, "there-several");
    await page.locator(".several-key", { hasText: "Play there" }).click();
    is("the key again shuts it", await see(() => editMenu.hidden));
    await refuses("MacBook Pro doesn't answer.");
    await page.locator(".several-key", { hasText: "Play there" }).click();
    await device("MacBook Pro").click();
    is("when it fails they stay picked", await noteSays("MacBook Pro doesn't answer.") && (await see(() => several.rows.size)) === 3);
    await refuses(null);
    await other();
    is("their menu has it too", (await menu()).startsWith("Play | Play next | Add to queue | Play there | Add to playlist"));
    await row("Play there").click();
    await turned();
    await device("MacBook Pro").click();
    is("they play in their order, and are let go", await noteSays("3 songs play on MacBook Pro") && (await asked("connect_play")).at(-1).songs.length === 3 && await until(() => several.rows.size === 0));
    await tells(phone);
    await page.locator("#view .track").nth(1).locator(".track-artist").click({ modifiers: ["Control"] });
    is("with no other device the bar is as ever", !(await bar()).includes("Play there"));
    await tells(pad);
    is("and has it once one comes", await until(() => document.querySelector(".several-bar").textContent.includes("Play there")));
    await page.locator(".several-key", { hasText: "Play there" }).click();
    await until(() => !editMenu.hidden);
    await tells(phone);
    is("its list goes with the last device", await until(() => editMenu.hidden && !document.querySelector(".several-bar").textContent.includes("Play there")));
    await tells(pad);
    await page.keyboard.press("Escape");

    // Songs of the past, and without a connection.
    await to({ kind: "history" });
    await until(() => document.querySelector("#view .past-row[data-song]"));
    await page.locator("#view .past-row[data-song]").first().scrollIntoViewIfNeeded();
    await wait(300);
    await page.locator("#view .past-row[data-song]").first().click({ button: "right" });
    is("a song of the past has none", (await menu()).startsWith("Play | Play next | Add to queue | Add to playlist"));
    await page.keyboard.press("Escape");
    await page.close();

    // The smallest windows, with the longest words.
    await start({ width: 900, height: 600 });
    await to({ kind: "playlist", id: "pl-0" });
    await until(() => document.querySelectorAll("#view .track").length > 5);
    const LONG = "Somebody's Very Long Studio Computer Name In The Upstairs Room";
    await tells({ ...pad, name: LONG, song: song(31, "A Title That Goes On For Much Longer Than Any Menu Is Wide") }, mac, ...[1, 2, 3, 4, 5, 6, 7, 8].map((n) => ({ ...mac, device: `mac-${n}`, name: `Mac ${n}` })));
    for (const [width, height] of [[900, 600], [800, 700]]) {
      await page.setViewportSize({ width, height });
      await wait(300);
      await other();
      const fits = () => see(() => { const box = editMenu.getBoundingClientRect(); return box.top >= 7 && box.bottom <= byId("bar").getBoundingClientRect().top && box.right <= innerWidth && box.left >= 7 && editMenu.scrollWidth <= editMenu.clientWidth && [...editMenu.querySelectorAll(".to-row > *, .edit-row > *")].every((one) => one.getBoundingClientRect().right <= box.right - 8); });
      is(`at ${width} by ${height} the menu of a song has room`, await fits() && await see(() => editMenu.scrollHeight <= editMenu.clientHeight + 1));
      await wait(250);
      await shot(page, `there-${width}-menu`);
      await row("Play there").click();
      await turned();
      await wait(100);
      is("and ten devices are in reach", await fits() && await see(() => { editMenu.lastElementChild.scrollIntoView({ block: "nearest" }); const last = editMenu.lastElementChild.getBoundingClientRect(), box = editMenu.getBoundingClientRect(); return last.bottom <= box.bottom && last.top >= box.top && !editMenu.hidden; }));
      await see(() => (editMenu.scrollTop = 0));
      await shot(page, `there-${width}`);
      await device(LONG).click();
      await until((words) => notesOpen.some(({ node }) => node.textContent.includes(words)), "plays on");
      await wait(350);
      is("the longest words are cut in the note, and its key is whole", await see(() => { const one = notesOpen.at(-1).node, box = one.getBoundingClientRect(), key = one.querySelector(".ma-btn").getBoundingClientRect(); return box.right <= innerWidth / 2 + 40 && key.right <= box.right && key.width > 60 && one.querySelector(".ma-btn").scrollWidth <= Math.ceil(key.width) && one.querySelector("b").getBoundingClientRect().width > 30; }));
      await shot(page, `there-${width}-note`);
      await page.locator("#view .track").nth(1).locator(".track-artist").click({ modifiers: ["Control"] });
      await page.locator("#view .track").nth(3).locator(".track-artist").click({ modifiers: ["Shift"] });
      await wait(250);
      is("the bar for several songs stays in the page", await see(() => { const bar = document.querySelector(".several-bar"), box = bar.getBoundingClientRect(), its = byId("several").getBoundingClientRect(); return box.left >= its.left - 1 && box.right <= its.right + 1 && bar.scrollWidth <= bar.clientWidth + 1; }));
      await shot(page, `there-${width}-several`);
      await page.keyboard.press("Escape");
    }
    await page.setViewportSize({ width: 1280, height: 800 });
    await page.locator("#view .track").nth(1).locator(".track-artist").click({ modifiers: ["Control"] });
    for (const width of [1100, 1180, 1280, 1400, 1600]) {
      await page.setViewportSize({ width, height: 800 });
      await wait(150);
      is(`at ${width} wide too`, await see(() => { const bar = document.querySelector(".several-bar"); return bar.scrollWidth <= bar.clientWidth + 1 && bar.getBoundingClientRect().right <= byId("several").getBoundingClientRect().right + 1; }));
    }
    await page.close();
  }

  if (part("there-lists")) {
    await start();
    const keys = () => see(() => [...view.querySelectorAll(":is(.release-actions, .artist-keys) button")].map((key) => key.getAttribute("aria-label").split(" · ")[0]).join(" | "));
    const there = page.locator("#view .there-key");
    const lastPlayed = async () => (await asked("connect_play")).at(-1), own = async () => (await asked("queue_play")).at(-1);
    await to({ kind: "album", id: "al-1" });
    await until(() => view.querySelector(".release-actions"));
    is("alone, an album has no key for it", (await there.count()) === 0);
    // (the page slides in, in the new look)
    await wait(900);
    const spots = () => see(() => [...view.querySelectorAll(".release-actions [data-sign]")].map((key) => [key.dataset.sign, Math.round(key.getBoundingClientRect().left)]));
    const were = await spots();
    await watch(".there-key", ".release-actions [data-sign=listAdd]", 0, "left");
    await tells(pad, mac, phone);
    await until(() => view.querySelector(".there-key"));
    await wait(600);
    const come = await spots(), behind = (all) => all.find(([sign]) => sign === "listAdd")[1];
    is("once another device is there it has one, after Add to queue", come.map(([sign]) => sign).join().startsWith("play,") && come[come.findIndex(([sign]) => sign === "playLast") + 1][0] === "devices" && come.length === were.length + 1);
    is("the keys behind it make room by and by", behind(come) - behind(were) > 40 && await eased(behind(were), behind(come)));
    is("all of them as large, and as far from each other", await see(() => { const row = [...view.querySelectorAll(".release-actions .ma-icon")].map((key) => key.getBoundingClientRect()), at = row.findIndex((_, nth) => view.querySelectorAll(".release-actions .ma-icon")[nth].matches(".there-key")); return row[at].width === row[at - 1].width && row[at].top === row[at - 1].top && Math.abs(row[at].left - row[at - 1].right - (row[at + 1].left - row[at].right)) < 1; }));
    await there.hover();
    await there.click();
    await wait(300);
    is("it opens the same list, under it and without an arrow", (await menu()).startsWith("Play there | Kitchen: Let It Happen") && await see(() => { const key = view.querySelector(".there-key").getBoundingClientRect(), box = editMenu.getBoundingClientRect(); return !editMenu.querySelector(".menu-back") && Math.abs(box.left - key.left) < 1 && box.top - key.bottom < 10 && box.top > key.bottom; }));
    await device("Kitchen").hover();
    await shot(page, "there-album");
    await device("Kitchen").click();
    const album = await see(() => view.querySelector("h2").textContent);
    is("the whole album plays there", await noteSays(`${album} plays on Kitchen`));
    await wait(350);
    await shot(page, "there-album-plays");
    await page.locator("#view .release-actions [data-sign=play]").click();
    await until(() => window.FAKE_ASKED.some(([name]) => name === "queue_play"));
    const same = async () => { const [far, here] = [await lastPlayed(), await own()]; return far.at === 0 && here.at === 0 && far.songs.join() === here.songs.map((song) => song.id).join() && JSON.stringify(far.from) === JSON.stringify(here.from); };
    is("with the same songs and the same place as its own Play key", await same());

    // The others, and the pages that are kept for Back.
    for (const [place, called] of [[{ kind: "playlist", id: "pl-0" }], [{ kind: "mix" }, "Daily mix"], [{ kind: "artist", id: "ar-2" }], [{ kind: "favorites" }, "Favorites"], [{ kind: "thisday" }, "On this day"]]) {
      await to(place);
      await until(() => view.querySelector(".there-key"));
      await wait(400);
      const all = await keys();
      is(`${place.kind} has it after the key that adds to the queue: ${all}`, /Play Last \| Play there/.test(all) && (await there.count()) === 1);
      await there.click();
      await device("MacBook Pro").click();
      const before = (await asked("queue_play")).length;
      is("and a note says what plays", await until((called) => notesOpen.some(({ node }) => node.textContent.includes(`${called || ""} plays on MacBook Pro`)), called));
      is("in whole", await until(() => notesOpen.filter(({ node }) => node.textContent.includes("plays on MacBook Pro")).every(({ node }) => !node.getAnimations().length && [...node.querySelectorAll(".note-title > *")].every((one) => one.scrollWidth <= one.clientWidth))));
      await shot(page, `there-${place.kind}`);
      await page.locator("#view :is(.release-actions, .artist-keys) .is-main").first().click();
      await until((before) => window.FAKE_ASKED.filter(([name]) => name === "queue_play").length > before, before);
      is("the same as its Play key plays", await same());
    }
    await to({ kind: "explore" });
    await until(() => view.querySelector(".there-key"));
    is("the Daily mix has it on Explore too", (await keys()).includes("Play Last | Play there | Get a new one"));
    await wait(300);
    await shot(page, "there-explore");
    await there.first().click();
    await wait(200);
    await tells(phone);
    is("when the last device goes, the list and the key go", await until(() => editMenu.hidden && !view.querySelector(".there-key")));
    await page.click("#back");
    await until(() => here.kind === "thisday" && shown);
    is("also on the pages that are kept for Back", (await there.count()) === 0);
    await see(() => (window.FAKE_NO_LINE = true));
    await until(() => !lineUp);
    await tells(mac);
    is("without a connection it is not to be seen", await see(() => ![...document.querySelectorAll(".there-key")].some((key) => key.checkVisibility())));
    await page.close();
  }
};
