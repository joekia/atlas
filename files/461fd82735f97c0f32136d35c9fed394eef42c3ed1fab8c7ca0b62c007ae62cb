// ATLAS Backup, a part of the Settings: a copy of everything on this PC or on a drive. The copying is the Rust side's
// (engine/src/backup.rs says what is told, and the rules): here it is chosen, started, and shown how far it is. The drawing is
// hub/backup-draft/. A line in the Inbox says when the last one is a month old. Read before settings.js and inbox-page.js.
"use strict";

let backup = null, backupWrong = "", backupTimer = 0, backupDrawn = "";
// How often it is asked for: while it runs and is on show, while it runs, while somebody may be plugging its drive in, and else.
const BACKUP_SHOWN = 1000, BACKUP_RUNS = 5000, BACKUP_LOOKS = 3000, BACKUP_IDLE = 3600e3;
const backupIsShown = () => !byId("settings").hidden || [...document.querySelectorAll(".backup-due")].some((line) => line.offsetParent);

const sizeSaid = (bytes) => (bytes >= 9995e8 ? `${(bytes / 1e12).toFixed(1)} TB` : bytes >= 1e10 ? `${Math.round(bytes / 1e9)} GB` : bytes >= 1e9 ? `${(bytes / 1e9).toFixed(1)} GB` : `${bytes ? Math.max(1, Math.round(bytes / 1e6)) : 0} MB`);
const manySaid = (count) => Number(count).toLocaleString("en-US");

// Has it do something, and draws how it stands then. What it refuses is said in its place, until the next press.
async function backupDoes(what = "backup", given = {}) {
  clearTimeout(backupTimer);
  try {
    backup = await tauri.core.invoke(what, given);
    if (what !== "backup") backupWrong = "";
  } catch (why) {
    if (what !== "backup") backupWrong = String(why);
    note(`backup: ${what} was refused. ${why}`);
  }
  const now = JSON.stringify([backup, backupWrong]);
  if (now !== backupDrawn) {
    backupDrawn = now;
    drawBackupTable();
    drawSettings();
    document.querySelectorAll(".backup-due").forEach(drawBackupDue);
  }
  clearTimeout(backupTimer);
  backupTimer = setTimeout(backupDoes, backup?.runs ? (byId("settings").hidden ? BACKUP_RUNS : BACKUP_SHOWN) : backupIsShown() ? BACKUP_LOOKS : BACKUP_IDLE);
}

// ---- What it says

function backupPlace() {
  const folder = backup?.folder;
  if (!folder) return "A folder on this PC or on a drive. Everything in ATLAS is copied there: the music, your playlists, hearts and play history, and what Atlas keeps.";
  return folder.here ? `${folder.name}${folder.free_bytes === null ? "" : ` · ${sizeSaid(folder.free_bytes)} free`}\n${folder.place}` : `${folder.name} is not connected, or the backup is not there any more.\n${folder.place}`;
}

const backupDay = (at) => new Date(at * 1000).toLocaleString("en-US", { month: "long", day: "numeric", hour: "numeric", minute: "2-digit" }).replace(/\u202f/g, " ").replace(" at ", ", ");

function backupHow() {
  if (backupWrong) return backupWrong;
  if (!backup?.folder) return "Choose a folder first.";
  const { runs, last, wrong } = backup;
  if (runs) return wrong ? `${wrong} It is tried again by itself.` : "You can go on listening. If you stop, the next one goes on from there.";
  if (!last) return wrong || "Nothing is backed up yet. The first one takes a while. After that only what is new is copied.";
  const came = last.new || last.changed ? `${manySaid(last.new)} new, ${manySaid(last.changed)} changed.` : "Nothing was new.";
  return `${backupDay(last.at)}. ${wrong ? `${wrong} The next one tries again.` : `${came} Every copy was checked.`}`;
}

function backupLeft({ done, of, bytes_done, bytes_of, seconds_left, what }) {
  if (what === "looks") return "Looking at what is new";
  if (what === "data") return "Playlists, hearts and plays";
  const minutes = Math.ceil(seconds_left / 60);
  return [`${manySaid(done)} of ${manySaid(of)} files${what === "checks" ? " read again" : ""}`, bytes_of && `${sizeSaid(bytes_done)} of ${sizeSaid(bytes_of)}`,
    seconds_left !== null && (minutes < 2 ? "about a minute" : minutes < 100 ? `about ${minutes} minutes` : `about ${Math.round(minutes / 60)} hours`)].filter(Boolean).join(" · ");
}

const ofThem = (count, one) => `${manySaid(count)} ${one}${count === 1 ? "" : "s"}`;
const BACKUP_PARTS = {
  music: ["Music", ({ count, bytes }) => count !== null && `${ofThem(count, "song")} · ${sizeSaid(bytes)}`],
  videos: ["Music videos", ({ count, bytes }) => count !== null && `${ofThem(count, "video")} · ${sizeSaid(bytes)}`],
  playlists: ["Playlists", ({ count }) => count !== null && manySaid(count)],
  hearts: ["Hearts", ({ count, albums, artists }) => count !== null && [ofThem(count, "song"), ofThem(albums, "album"), ofThem(artists, "artist")].join(" · ")],
  history: ["Play history", ({ count }) => count !== null && ofThem(count, "play")],
  atlas: ["Atlas's own data", ({ bytes }) => bytes !== null && sizeSaid(bytes)],
};

// ---- What stands under its row: how far it is, and what is in it

let backupMore = null;
function backupTable() {
  backupMore = el("div", "backup-more");
  const line = el("div", "backup-line"), far = el("p", "ma-data backup-far"), rows = el("div", "backup-parts");
  line.append(el("span"));
  backupMore.append(line, far, rows);
  drawBackupTable();
  return backupMore;
}

function drawBackupTable() {
  if (!backupMore) return;
  const [line, far, rows] = backupMore.children, runs = backup?.runs, shows = Boolean(backup?.folder && (runs || backup.last));
  backupMore.hidden = !shows;
  line.hidden = far.hidden = !runs;
  if (!shows) return;
  if (runs) {
    line.firstChild.style.width = `${100 * (runs.bytes_of ? runs.bytes_done / runs.bytes_of : runs.of ? runs.done / runs.of : 0)}%`;
    far.textContent = backupLeft(runs);
  }
  rows.replaceChildren(...backup.parts.map((part) => {
    const [name, much] = BACKUP_PARTS[part.id] || [part.id, () => ""], row = el("div", "backup-part");
    row.append(el("span", "", name), el("span", "ma-data", much(part) || ""), el("span", `ma-data${part.stands === "failed" ? " is-wrong" : ""}`, part.stands === "none" ? "" : part.stands));
    return row;
  }));
}

// ---- Its settings

const backupIsHere = () => Boolean(backup?.folder?.here);
const backupSettings = () => ({
  name: "Backup", note: "A backup only adds and updates. A song you delete from your library stays in the backup.", rows: [
    { id: "backup-folder", name: "Where it goes", what: backupPlace, wrong: () => Boolean(backup?.folder) && !backupIsHere(), words: "backup folder drive disk copy save external usb",
      press: { words: () => (backup?.folder ? "Change" : "Choose a folder"), press: () => backupDoes("backup_pick") }, off: () => !backup || Boolean(backup.runs) },
    { id: "backup-now", name: () => (backup?.runs ? "Backing up" : backup?.last ? "Last backup" : "Back up now"), what: backupHow, wrong: () => Boolean(backupWrong || backup?.wrong), words: "backup copy music playlists hearts history export safety",
      press: { words: () => (backup?.runs ? "Stop" : "Back up now"), press: () => backupDoes(backup?.runs ? "backup_stop" : "backup_start") }, off: () => !backup?.runs && !backupIsHere(), more: backupTable },
    { id: "backup-check", name: "Read every copy again", what: "Finds a copy that went bad on the drive, and brings it anew. It takes as long as reading all of it.", words: "backup verify check compare damaged",
      press: { words: "Check", press: () => backupDoes("backup_start", { checks: true }) }, off: () => Boolean(backup?.runs) || !backup?.last || !backupIsHere() },
    { id: "backup-videos", name: "Music videos too", what: "They are large, and can be fetched again.", words: "backup clips",
      on: () => Boolean(backup?.videos), set: (on) => backupDoes("backup_videos", { on }), off: () => !backup || Boolean(backup.runs) },
    { id: "backup-remind", name: "Remind me each month", what: "A line in the Inbox when the last backup is a month old. It never starts by itself.", words: "backup reminder notification",
      on: () => backup?.remind !== false, set: (on) => backupDoes("backup_remind", { on }), off: () => !backup },
  ],
});

// ---- The line in the Inbox

function backupDue() {
  const line = el("div", "backup-due"), words = el("div");
  const later = press("ma-btn", () => backupDoes("backup_later")), now = press("ma-btn", () => backupDoes("backup_start"));
  words.append(el("p", "set-name", "A backup is due"), el("p", "small"));
  [later.textContent, now.textContent] = ["Later", "Back up now"];
  line.append(words, later, now);
  drawBackupDue(line);
  // Its drive may be plugged in while the line is on show.
  if (!line.hidden && !backup.runs) setTimeout(backupDoes);
  return line;
}

function drawBackupDue(line) {
  line.hidden = !backup?.due;
  if (line.hidden) return;
  const { folder, last } = backup;
  line.querySelector(".small").textContent = `${last ? `The last one is from ${backupDay(last.at)}.` : "There is none yet."}${folder.here ? "" : ` ${folder.name} is not connected.`}`;
  line.lastChild.disabled = !folder.here;
}

// It is asked for once ATLAS is open, for that line. Later the Settings ask, and it asks by itself.
document.addEventListener("DOMContentLoaded", () => setTimeout(backupDoes, 4000));
