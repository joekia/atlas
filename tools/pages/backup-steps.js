// ATLAS Backup and the headphone correction (app/ui/backup.js, app.js): their rows in the Settings, a run as it goes on, and the
// line in the Inbox. Called at the end of steps.js. What a backup does is tried in engine/tests/backup.rs.
"use strict";
module.exports = async ({ part, open, is, shot }) => {
  if (!part("backup")) return;
  const page = await open({ width: 1280, height: 720 }, "");
  const see = (what, given) => page.evaluate(what, given);
  const until = (what, given) => page.waitForFunction(what, given, { timeout: 5000 }).then(() => true, () => false);
  const row = (id) => see((id) => [".set-name", ".set-what", ".ma-btn"].map((part) => byId(`set-${id}`).querySelector(part)?.textContent).filter(Boolean).join(" | ").replace(/\n/g, " | "), id);
  const off = (id) => see((id) => byId(id).disabled, id);
  const asked = (what) => see((what) => window.FAKE_ASKED.filter(([name]) => name === what).map(([, given]) => given), what);
  const tells = (backup) => see((backup) => { window.FAKE_BACKUP = { ...window.FAKE_BACKUP, ...backup }; return backupDoes(); }, backup);
  const there = (id) => see((id) => byId(`set-${id}`).scrollIntoView({ block: "center" }), id);

  await page.click("#go-settings");
  is("before a folder is chosen it says what a backup is, and nothing can be started", await until(() => !byId("backup-folder").disabled) &&
    (await row("backup-folder")).startsWith("Where it goes | A folder on this PC or on a drive.") && (await row("backup-folder")).endsWith("Choose a folder") &&
    (await row("backup-now")) === "Back up now | Choose a folder first. | Back up now" && (await off("backup-now")) && (await off("backup-check")));
  await there("backup-now");
  await shot(page, "backup-first");
  await page.click("#backup-folder");
  is("a folder that was chosen is there with its drive and what is free on it", await until(() => !byId("backup-now").disabled) &&
    (await row("backup-folder")) === "Where it goes | Samsung T7 (E:) · 1.2 TB free | E:\\ATLAS Backup | Change");
  await page.click("#backup-now");
  is("a press starts it, and the same key stops it", await until(() => byId("backup-now").textContent === "Stop") && (await asked("backup_start")).length === 1 && (await off("backup-folder")) && !(await off("backup-now")));
  const parts = (files, data) => [{ id: "music", count: 4849, bytes: 162e9, stands: files }, { id: "playlists", count: 38, stands: data }, { id: "hearts", count: 412, albums: 57, artists: 9, stands: data },
    { id: "history", count: 21304, stands: data }, { id: "atlas", bytes: 48e6, stands: data }];
  await tells({ parts: parts("copying", "checked"), runs: { what: "copies", name: "Tall Houses/Low Rooms/01 Lanterns.flac", done: 1204, of: 5429, bytes_done: 41e9, bytes_of: 162e9, seconds_left: 2050 } });
  is("it says how far it is, and how each thing stands", (await see(() => document.querySelector(".backup-far").textContent)) === "1,204 of 5,429 files · 41 GB of 162 GB · about 35 minutes" &&
    (await see(() => [...document.querySelectorAll(".backup-part")].map((row) => [...row.children].map((one) => one.textContent).join(" / ")).join("\n"))) ===
    "Music / 4,849 songs · 162 GB / copying\nPlaylists / 38 / checked\nHearts / 412 songs · 57 albums / checked\nPlay history / 21,304 plays / checked\nAtlas's own data / 48 MB / checked" &&
    await until(() => Math.abs(document.querySelector(".backup-line span").offsetWidth / document.querySelector(".backup-line").offsetWidth - 41 / 162) < 0.02));
  await there("backup-now");
  await shot(page, "backup-runs");
  await see(() => (window.FAKE_BACKUP.runs.done = 1300));
  is("it goes on by itself while it is on show", await until(() => document.querySelector(".backup-far").textContent.startsWith("1,300 of")));
  await tells({ wrong: "Atlas can't be reached: no answer." });
  is("without a line it says so, and goes on by itself", (await row("backup-now")).includes("Atlas can't be reached: no answer. It is tried again by itself."));

  const at = Math.floor(new Date(2026, 11, 28, 21, 14).getTime() / 1000), last = { at, new: 214, changed: 3, files: 5429, bytes: 162e9, older: 0, older_bytes: 0, checked: 0, missing: 0, failed: [] };
  await tells({ runs: null, wrong: null, last, parts: parts("checked", "checked") });
  is("when it is through it says when, and what came", (await row("backup-now")).startsWith("Last backup | December 28, 9:14 PM. 214 new, 3 changed. Every copy was checked. | Back up now") && !(await see(() => document.querySelector(".backup-far").checkVisibility())));
  await there("backup-now");
  await shot(page, "backup-done");
  await page.click("#backup-check");
  is("every copy can be read again", await until(() => byId("backup-now").textContent === "Stop") && JSON.stringify((await asked("backup_start")).at(-1)) === '{"checks":true}');
  await tells({ runs: null, last: { ...last, missing: 1, failed: [{ what: "a.flac", why: "The drive takes no file this large." }] }, wrong: "a.flac did not come. The drive takes no file this large.", folder: { path: "E:\\", place: "E:\\ATLAS Backup", name: "Samsung T7 (E:)", here: false, free_bytes: null } });
  is("what did not come is said in red, and so is a drive that is away", (await see(() => [...document.querySelectorAll("#set-backup-folder .is-wrong, #set-backup-now .set-what.is-wrong")].length)) === 2 &&
    (await row("backup-folder")).includes("Samsung T7 (E:) is not connected") && (await off("backup-now")) && !(await off("backup-folder")));
  await there("backup-now");
  await shot(page, "backup-wrong");
  await see(() => (window.FAKE_BACKUP_REFUSES = "That is the music library itself. Choose a folder on another drive."));
  await page.click("#backup-folder");
  is("a folder that is refused says why", await until(() => byId("set-backup-now").textContent.includes("music library itself")));
  await see(() => delete window.FAKE_BACKUP_REFUSES);
  await page.fill("#settings-search", "damaged");
  is("the search finds it", (await see(() => [...document.querySelectorAll("#settings-groups .set-row")].filter((row) => row.offsetParent).map((row) => row.id).join())) === "set-backup-check");
  await page.fill("#settings-search", "");

  // The headphones.
  await there("headphones");
  is("the headphones are off until they are chosen", (await see(() => byId("headphones").value)) === "" && (await row("headphones")).includes("Choose the headphones that are plugged into Scarlett Solo."));
  await page.selectOption("#headphones", "dt-770-pro-x");
  is("a choice is for the output it plays to, and says that it is not bit-perfect", await until(() => byId("set-headphones").textContent.includes("corrected for the DT 770 Pro X. That is not bit-perfect.")) &&
    JSON.stringify((await asked("headphones_pick"))[0]) === '{"output":"Scarlett Solo","to":"dt-770-pro-x"}');
  await shot(page, "headphones");
  await page.selectOption("#headphones", "");
  is("and Off is none", await until(() => byId("set-headphones").textContent.includes("Off. Choose")) && (await asked("headphones_pick"))[1].to === null);

  // The Inbox.
  await tells({ due: true, wrong: null, folder: { path: "E:\\", place: "E:\\ATLAS Backup", name: "Samsung T7 (E:)", here: true, free_bytes: 12e11 } });
  await page.click("#go-settings");
  await page.click("#go-inbox");
  is("a month later a line stands in the Inbox", await until(() => document.querySelector(".backup-due")?.checkVisibility()) && (await see(() => document.querySelector(".backup-due .small").textContent)) === "The last one is from December 28, 9:14 PM.");
  await shot(page, "backup-due");
  await page.click(".backup-due button >> nth=0");
  is("Later sends it away", await until(() => !document.querySelector(".backup-due").checkVisibility()) && (await asked("backup_later")).length === 1);
  await page.close();
};
