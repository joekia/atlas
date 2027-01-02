// A pretend Rust side, for drawing the app's pages on the NAS (tools/nas-show-pages.sh). It stands in for
// window.__TAURI__ and answers the commands with a made-up library, in the shapes the real ones have.
"use strict";
(() => {
  // The map's opening plays once for each start of the app, and the app keeps that in the session's store
  // (orbits.js). The checks open the page many times and act at once: for them it has been shown. Only the
  // address #map-opening leaves the store as it is, so that the opening plays there the first time.
  if (location.hash !== "#map-opening") sessionStorage.setItem("map-opened", "1");
  // The address #map-no-webgl is a web view that has no WebGL at all: the map draws its ground on plain layers then.
  if (location.hash === "#map-no-webgl") {
    const context = HTMLCanvasElement.prototype.getContext;
    HTMLCanvasElement.prototype.getContext = function (kind, ...how) {
      return /webgl/.test(kind) ? null : context.call(this, kind, ...how);
    };
  }
  const KINDS = ["House", "Synthpop", "Ambient", "Hip-Hop", "Shoegaze"];
  const NAMES = ["Northern Exit", "Paper Lanterns", "Slow Signal", "Glass Harbour", "Night Bus", "Low Orbit", "Soft Static", "Cedar & Salt", "A Very Long Album Title That Does Not Fit On One Line", "Kilo"];
  const ARTISTS = ["Mira Vale", "Tall Houses", "Oskar Lind", "The Quiet Hours", "Ines Duarte"];
  const song = (n) => ({
    id: `s-${n}`, title: ["Opening", "Undertow", "Half Light", "Carousel", "A Song With Quite A Long Name Indeed (feat. Somebody Else)"][n % 5] + (n > 4 ? ` ${n}` : ""),
    artist: ARTISTS[n % 5], album: NAMES[n % 10], album_id: `al-${n % 10}`, artist_id: `ar-${n % 5}`, cover: `c-${n % 10}`,
    seconds: 180 + (n * 37) % 140, readout: n % 3 ? "FLAC 24/44.1" : "FLAC 16/44.1", track: (n % 12) + 1, disc: 1, loved: n % 4 === 0,
    facts: { genres: `${KINDS[n % 5]}, ${KINDS[(n + 2) % 5]}`, tempo: `${90 + (n * 7) % 60} BPM`, bitrate: `${900 + n} kbps`, plays: `${(n * 3) % 17} plays`, size: `${24 + n % 9}.1 MB`, year: String(1990 + n % 30) },
  });
  const album = (n) => ({
    id: `al-${n}`, name: NAMES[n % 10], ...(window.FAKE_NAMES?.[n] || {}), artist: ARTISTS[n % 5], artist_id: `ar-${n % 5}`, year: 1994 + (n * 3) % 30, songs: 10, seconds: 2400 + n, cover: `c-${n}`,
    loved: n % 5 === 0, facts: { genres: KINDS[n % 5], plays: `${n * 4} plays`, songs: "10 songs" },
  });
  // Somebody who made songs. Every other one has a photo.
  const maker = (n) => ({ id: `p-${n}`, name: ["Kit Moran", "Jo Brandt", "Sam Oduya", "Ana Lenz-Hartmann", "Wren"][n % 5], photo: n % 2 ? null : `ph00000000000000${n}0.webp`, songs: 126 - n * 25 });
  const many = (count, make) => Array.from({ length: count }, (unused, n) => make(n));
  const marked = (page) => ({ mark: "m", page });
  // And where it counts that the same is not handed over twice.
  const toldOnce = (page, have) => (have === JSON.stringify(page) ? { same: true } : { mark: JSON.stringify(page), page: JSON.parse(JSON.stringify(page)) });
  // An album's own settings (album.js), as engine/src/album.rs tells them. A step changes any part of the answers in `FAKE_SET`, and
  // ends the job that is at work with `FAKE_SET.ends`.
  const nowhere = { says: "", found: "", looking: false, looked: null, until: null, why: null, finds: [] };
  const albumSet = (window.FAKE_SET = {
    told: {}, covers: nowhere, releases: { ...nowhere, words: null }, changes: null, jobs: { now: null, next: [], done: [] }, count: 0,
    find: (n, more = {}) => ({ key: `us-${n}`, name: ["Blue Album", "Deluxe Edition", "This release", "Green Album"][n % 4], source: "Apple Music", year: String(1994 + n * 5), songs: 10 + n, moves: false, side: 3600, still: `/album-cover/al-3/find/us-${n}/still/1`, film: null, now: false,
      from: `Apple Music · ${1994 + n * 5} · ${10 + n} songs`, facts: "Still · 3600 px", ...more }),
    finds: () => [albumSet.find(0), albumSet.find(1, { moves: true, side: 3000, film: "/album-cover/al-3/find/us-1/film/1", facts: "Moves · still one 3000 px" }), albumSet.find(2, { source: "MusicBrainz", from: "MusicBrainz · 1994 · 10 songs", side: 1500, facts: "Still · 1500 px" }), albumSet.find(3)],
    release: (n, more = {}) => ({ key: `mb-${n}`, percent: [96, 91, 68, 41][n], artist: "The Quiet Hours", title: "Glass Harbour", name: `The Quiet Hours · Glass Harbour${["", "", " (deluxe edition)", " (sampler)"][n]}`, facts: ["1994 · DGC · US · CD · 10 songs", "1995 · Geffen · Europe · CD · 10 songs", "2004 · Geffen · US · 2 CD · 24 songs", "1994 · DGC · US · CD · 4 songs"][n],
      source: "MusicBrainz", songs: 10, more: n === 2 ? 14 : 0, fewer: n === 3, no: n === 3 ? "Fewer songs than here" : null, now: false, says: ["", "", "14 songs not here", "Fewer songs than here · cannot be used"][n] || null, ...more }),
    // A press has the NAS do something: it waits when `waits` says what for, and works otherwise.
    job(kind, id, more = {}) {
      const waits = albumSet.waits, one = { job: `j-${(albumSet.count += 1)}`, kind, title: album(Number(id.slice(3))).title || album(Number(id.slice(3))).name, artist: "The Quiet Hours", cover: "c-3", state: waits ? "waits" : "works", words: waits || { cover: more.moving ? "Making the moving cover" : "Putting the cover in its place", name: "Writing the name", release: "Importing again" }[kind],
        album_id: id, before: id, when: 1782261400, undo: false, until: null, undoes: null, moving: false, ...more };
      if (waits) albumSet.jobs.next.push(one);
      else albumSet.jobs.now = one;
      return one;
    },
    ends(more = {}) {
      const { jobs } = albumSet, one = { ...(jobs.now || jobs.next.shift()), state: "done", undo: true, until: 1783471000, ...more };
      Object.assign(jobs, { now: null, done: [one, ...jobs.done] });
      if (one.kind === "name" && one.state === "done") window.FAKE_NAMES = { ...window.FAKE_NAMES, [one.album_id.slice(3)]: albumSet.named };
      window.FAKE_EMIT("album", { before: one.before, album_id: one.album_id, cover: one.cover });
      return one;
    },
  });
  const settingsOf = (n) => {
    const { title, name, disambig = null, artist, year, songs } = { disambig: null, ...album(n) };
    return {
      id: `al-${n}`, title: title || name, disambig, artist, year, songs, size: 980418560, format: "FLAC", facts: "10 songs · FLAC · 980 MB", folder: `${artist}/(${year}) ${title || name}${disambig ? ` [${disambig}]` : ""}`,
      cover: { shown: "moving", where: "In the folder", facts: "Moves · 15 s · 7.8 MB", moving: { seconds: 15, bytes: 7759462, side: 1080, facts: "Shown · 15 s · 7.8 MB", picture: `/album-cover/al-${n}/moving/1` }, still: { side: 1425, bytes: 412038, inside: false, facts: "Under it · 1425 px", picture: `/album-cover/al-${n}/still/1` } },
      release: null, imported: 1782250000, how: "files", found: { name: `${artist} · ${title || name}`, from: "As the files said · no release picked", when: "Imported Dec 23, 2026 · 10 songs", state: "Imported Dec 23, 2026 · as the files said" },
      undo: { cover: null, name: null, release: null }, job: null, ...albumSet.told,
    };
  };
  let queue = { songs: many(5, song), serials: many(5, (n) => n + 1), at: 1, repeat: "off", shuffle: false, from: { kind: "album", id: "al-1", name: "Paper Lanterns", cover: "c-1" }, sleep: null, mix: null, cleared: 0 };
  // The queue with its songs in another order, or some of them: the current one stays current.
  let regret = [];
  const lineUp = (order, more = {}) => {
    const now = queue.at === null ? null : queue.serials[queue.at];
    const at = order.findIndex(([, number]) => number === now);
    return (queue = { ...queue, songs: order.map(([one]) => one), serials: order.map(([, number]) => number), at: at < 0 ? null : at, ...more });
  };
  const inOrder = () => queue.songs.map((one, at) => [one, queue.serials[at]]);
  // Another queue for a step: some songs of the library, some with marks of their own.
  let lines = 0;
  window.FAKE_QUEUE = (count, at, how = () => ({}), more = {}) => ((lines += 1), queue = { ...queue, songs: many(count, (n) => ({ ...song(n), ...how(n) })), serials: many(count, (n) => n + 10000 * lines), at, cleared: 0, ...more });
  let auto = { on: true, strength: 70 };
  let room = { on: true, minutes: 3, shows: "both", choices: [1, 3, 5, 10] };
  // Autoplay lines up two songs by itself, and the page is told.
  window.FAKE_MORE_SONGS = () => {
    queue = { ...queue, songs: [...queue.songs, ...many(2, (n) => ({ ...song(n + 40), auto: true }))], serials: [...queue.serials, 40, 41] };
    window.FAKE_EMIT("player", answer());
  };
  const asked = [];
  const kept = (what) => JSON.parse(sessionStorage.getItem(`fake-${what}`) || "{}");
  window.FAKE_KEEP = (what, how) => sessionStorage.setItem(`fake-${what}`, JSON.stringify(how));

  // The player, as the Rust side tells of it (`Player::shown` in engine/src/player.rs). What it decides and what its words
  // are is tested there. This one only goes, stands and jumps in the pretend queue, and otherwise shows what a step set
  // with FAKE_PLAYER: any part of what is told. A step that loads the page again keeps some of it with FAKE_KEEP("player").
  let news = 0;
  let set = { goes: false, at: location.hash === "#offline" ? 25 : 0, by: null, play: 0, percent: 100, ...kept("player") };
  const record = [`queue: ${queue.songs.length} songs brought back from the last run, at "${queue.songs[queue.at].title}"`];
  const nowSerial = () => (queue.at === null ? null : queue.serials[queue.at]);
  const shown = () => {
    const now = queue.at === null ? null : queue.songs[queue.at], some = queue.songs.length > 0, { percent, ...how } = set;
    const key = (sign, words, can, on) => ({ sign, words, can, ...(on === undefined ? {} : { on }) }), again = queue.repeat || "off";
    return {
      song: now, serial: nowSerial(), moves: how.goes, opening: false, settles: false, length: now?.seconds || 0, can_jump: Boolean(now && how.by), sound: now && how.by ? now.id : "",
      signal: how.by === "engine" ? { format: "FLAC 24/44.1", mode: "Bit-perfect", tone: "exact", more: "FLAC 24/44.1 → Scarlett Solo 44.1 kHz" } : { format: now?.readout || "Audio", mode: "Source", tone: "", more: "Output details appear when playback starts." },
      keys: {
        play: how.goes ? key("pause", "Pause", some) : key("play", "Play", some), previous: key("previous", "Previous", Boolean(now)), next: key("next", "Next", some),
        love: now?.loved ? key("loved", "Loved. Press to take it back", !window.FAKE_NO_LINE) : key("love", "Love", Boolean(now) && !window.FAKE_NO_LINE),
        shuffle: key("shuffle", queue.shuffle ? "Shuffle is on" : "Shuffle is off", true, queue.shuffle === true),
        repeat: key(again === "one" ? "repeatOne" : "repeat", { off: "Repeat is off", all: "Repeat is on for the whole queue", one: "Repeat is on for this one song" }[again], true, again !== "off"),
      },
      mix: now && queue.mix ? { words: queue.mix === "joined" ? "Next on the album: no mix" : "Goes into the next near its end", tempo: "", on: false } : null,
      volume: { percent, words: percent ? `${(60 * Math.log10(percent / 100)).toFixed(1)} dB` : "Muted" },
      says: { number: 0, words: "", wrong: false, stays: null }, other: null, engine: true, upto: record.length, ...how, turn: (news += 1),
    };
  };
  // An answer, or news: how the player stands, and the queue. Another song than before begins at its start.
  let wasSerial = nowSerial(), lineNumber = 1000;
  const answer = () => {
    if (nowSerial() !== wasSerial) set = { says: { number: (lineNumber += 1), words: "", wrong: false, stays: null }, goes: set.goes, by: set.by, percent: set.percent, engine: set.engine ?? true, at: 0, play: set.play + 1 };
    if (nowSerial() !== wasSerial && nowSerial() !== null) record.push(`---- song: "${queue.songs[queue.at].title}" by ${queue.songs[queue.at].artist}, ${queue.songs[queue.at].readout}`);
    wasSerial = nowSerial();
    return { ...queue, player: shown() };
  };
  // Sets how the player stands, and with `line` how the queue does, and has the page take it at once.
  window.FAKE_PLAYER = (how = {}, line = null) => {
    if (line) queue = { ...queue, ...line };
    const told = line ? answer() : {};
    set = { ...set, ...how };
    took({ ...told, player: shown() });
  };
  // The page has its own player play the current song, as when the engine does not play it. `on` says whether.
  let others = 0;
  window.FAKE_OTHER = (from = 0, on = true) => window.FAKE_PLAYER({ by: "other", goes: on, at: from, other: { number: (others += 1), song: queue.songs[queue.at].id, from, on, jumps: 0, to: 0 } });
  const goes = (on) => {
    const now = queue.at === null ? null : queue.songs[queue.at];
    if (now) set = { ...set, goes: on, by: set.by || (on ? "engine" : null), play: set.by ? set.play : set.play + 1, ...(set.other ? { other: { ...set.other, on } } : {}) };
  };
  const jumps = (to) => {
    set = { ...set, at: Math.max(0, to), ...(set.other ? { other: { ...set.other, jumps: set.other.jumps + 1, to } } : {}) };
  };
  const goTo = (at) => {
    if (queue.songs[at]) queue = { ...queue, at };
    goes(true);
  };
  const presses = {
    play: () => goes(!set.goes), go: () => goes(true), stand: () => goes(false), next: () => goTo(queue.at + 1), previous: () => goTo(Math.max(0, queue.at - 1)),
    repeat: () => (queue = { ...queue, repeat: { off: "all", all: "one", one: "off" }[queue.repeat] }), jump: jumps, step: (by) => jumps(set.at + by), volume: (percent) => (set = { ...set, percent }),
  };

  // Timed lines as `lyrics::shown` has them: with the gaps in which nobody sings, and with when each comes forward.
  const rowsOf = (lines) => {
    const rows = [];
    let over = 0;
    for (const line of lines) {
      const end = Math.max(line.end, ...[...(line.words || []), ...(line.back || [])].map((piece) => piece.end));
      if (line.at - over >= 5000) rows.push({ at: over, end: line.at, text: "", rest: true });
      rows.push({ ...line, end, ...(line.voice === 2 ? { other: true } : {}), ...(line.back ? { spoken: `${line.text} (${line.back.map((piece) => piece.text).join("")})` } : {}) });
      over = Math.max(over, line.end);
    }
    return rows.map((row, at) => ({ ...row, from: Math.min(row.at, Math.max(row.at - 220, at ? rows[at - 1].end : 0)) }));
  };

  // The playlists, kept while the page is open.
  let turn = 0;
  let mixes = 0;
  let folders = [];
  const held = {};
  let pinned = [];
  // What is picked for artists, by their ids, and the files that were added. A pick goes over what Atlas found as
  // `picks::dress` has it.
  const picks = (window.FAKE_PICKS = {});
  const added = {};
  let fonts = [];
  const dress = (look, pick) => {
    const theirs = look || {}, own = (part) => part && { ...part, own: true };
    let { video, still } = theirs, light = null;
    if (pick.back && pick.back !== "photo") still = null;
    if (pick.back) video = null;
    if (pick.back === "cover") [still, light] = [{ cover: pick.cover, kind: "photo" }, { cover: pick.cover }];
    if (pick.back === "own") [still, light] = [{ ...own(pick.own_back), kind: pick.own_back.w >= 1.25 * pick.own_back.h ? "wide" : "photo" }, { own: pick.own_back.f }];
    const logo = pick.logo === "letters" ? null : pick.logo === "own" ? own(pick.own_logo) : theirs.logo;
    return { video: video || null, still: still || null, logo: logo || null, font: pick.font || null, caps: pick.caps === undefined ? null : pick.caps, light, theirs: { video: !!theirs.video, still: !!theirs.still, logo: !!theirs.logo }, pick };
  };
  // New music: the Inbox, what is on its way, and what a search found. `FAKE_TRAY`, `FAKE_FOUND` and `FAKE_REVIEW` change
  // them for a step. What is pressed changes them too, as it would.
  const waits = (n, state, words, more = {}) => ({ key: `k${n}`, title: NAMES[n], artist: ARTISTS[n % 5], folder: `${ARTISTS[n % 5]} - ${NAMES[n]} [FLAC]`, sleeve: `rg-${n}`, state, words, facts: "2019 · 10 songs · FLAC 24/96 · 812 MB · 12 minutes ago", percent: 98, doing: "", failed: "", ...more });
  const load = (n, state, words, percent, more = {}) => ({ user: `somebody${n}`, dir: `music\\${NAMES[n]}`, title: `${ARTISTS[n % 5]} - ${NAMES[n]}`, artist: null, sleeve: null, want: null, state, words, percent, facts: `FLAC · 11 files · 412 MB · from somebody${n}`,
    files: many(4, (at) => ({ name: `0${at + 1} Song ${at + 1}.flac`, size: "34 MB", state: at < 2 ? "done" : state, words: at < 2 ? "Here" : state === "failed" ? "Timed out" : at === 2 ? "46%" : "Number 3 in line", percent: 40 })), ...more });
  const tray = {
    waiting: [waits(1, "ready", "Ready"), waits(2, "ready", "Ready", { percent: 96 }), waits(3, "dupe", "You have this already", { percent: 99 }), waits(4, "look", "2 songs missing", { percent: 84 }), waits(8, "nomatch", "Nobody knows this release", { title: "VA_unsorted_rips-2009", folder: "VA_unsorted_rips-2009", artist: null, sleeve: null, percent: null })],
    // The first is on the wishlist, and has its name from there.
    moving: [load(9, "active", "4 of 10 here · 6 min left · 1.1 MB/s", 40, { title: NAMES[9], artist: ARTISTS[4], sleeve: "rg-9", want: "w-9" }), load(5, "active", "7 of 11 here · 2 min left · 2.4 MB/s", 64), load(6, "queued", "Number 12 in line at somebody6", 0), load(7, "partial", "9 of 11 here, 2 not: timed out", 82), load(0, "done", "All here 4 minutes ago", 100)],
    days: 14, searches: [{ id: "sr-1", words: "tall houses paper lanterns", line: "Searching · 12 people so far", running: true }, { id: "sr-2", words: "mira vale", line: "48 people · yesterday", running: false }],
    came: many(7, (n) => ({ id: `h-${n}`, title: NAMES[n], artist: ARTISTS[n % 5], album: n === 1 ? null : `al-${n}`, words: n === 2 ? "In place of the copy you had" : "", day: n ? "Yesterday" : "4 minutes ago", undo: n !== 3, doing: "", failed: "" })),
    out: [{ id: "i:1", title: "Oskar Lind - Slow Signal (MP3)", words: "Thrown out yesterday · 10 songs · 98 MB · 13 days left", doing: "", failed: "" }],
    soulseek: { on: true, words: "Signed in to Soulseek", gone: false }, inbox_why: null, busy: true, bundles: [],
  };
  // "Get all" of a playlist: `many` songs that are ready, one that needs a look and one that is here already.
  window.fakeBundle = (many, id = "pl-1", more = {}) => {
    const song = (n, words) => waits(n % NAMES.length, "look", words, { key: `${id}-${n}`, title: `Song ${n + 1}`, into: `${words === "Needs a look" ? "Best match:" : words.startsWith("In your") ? "On" : "Into"} Low Orbit · 2019`, facts: "FLAC · 34 MB · 5 minutes ago", percent: null, bundle: id });
    const songs = [...Array.from({ length: many }, (_, n) => song(n, n === 1 ? "Joins the album you have" : "Ready")), song(many, "Needs a look"), song(many + 1, "In your library already")];
    return { songs, bundle: { id, name: "Night drive", list: "p-1", words: `${many + 2} of ${many + 6} here · 4 on their way · 2 need a look`, keys: songs.slice(0, many).map((one) => one.key), folders: songs.map((one) => one.key), doing: "", failed: "", ...more } };
  };
  // What Doctor found wrong. A press changes it as it would, and `FAKE_FIXES` for a step.
  const fixKey = (words, act, more = {}) => ({ words, ...more, what: { act, ...more.what } });
  const binKey = (words, act, what, question) => ({ words, what: { act, ...what }, danger: true, sign: "bin", sure: { question, yes: "Throw it out", warning: "Throw it out?" } });
  const ill = (track, title, words, spot, ends) => ({ disc: 1, track, title, words, spot, ends, from: spot === null ? null : Math.round(spot * 200) - 12 });
  const sick = (n, wrongs, more = {}) => ({ key: `a${n}`, title: NAMES[n], artist: ARTISTS[n % 5], album: `al-${n}`, cover: `c-${n}`, facts: "2019 · FLAC 24/96 · 10 songs", wanted: false, wrongs,
    keys: [fixKey("Get a clean copy", "clean", { main: true, what: { aid: n } }), fixKey("It's fine", "fine", { what: { aid: n } })], ...more });
  const lacks = (words, more = {}) => ({ kind: "missing", words, note: "", names: [], far: 0.4, squares: null, keys: [], fine: null, ...more });
  const oneCopyGoes = { yes: "Keep this one", warning: "One copy goes" };
  const fixes = {
    albums: [
      sick(1, [{ kind: "decode", words: "2 songs skip or cut out", note: "", keys: [], fine: fixKey("Fine", "fine-songs", { what: { ids: [1, 2] }, sure: { question: "Doctor leaves these songs alone until their files change. This has no Undo.", yes: "It's fine", warning: null } }), songs: [ill(2, "Undertow", "Skips at 2:10, and 3 more times", 0.52, false), ill(5, "A Song With Quite A Long Name Indeed (feat. Somebody Else)", "Nothing in it can be played", null, false)] },
        lacks("1 of 11 songs is missing", { far: 0.9, squares: many(11, (at) => at !== 8), names: ["Half Light"], fine: fixKey("Fine", "fine-one", { what: { key: "inc:1" } }) })]),
      sick(2, [{ kind: "short", words: "1 song ends too early", note: "", keys: [], fine: null, songs: [ill(3, "Half Light", "Ends at 3:58 instead of 4:09", 0.956, true)] }]),
      sick(3, [lacks("26 of 32 songs are missing", { far: 0.19, squares: many(32, (at) => [14, 16, 21, 26, 27, 31].includes(at)), names: ["Numbers 1 to 14, 16, 18 to 21, 23 to 26, 29 to 31"] })], { keys: [fixKey("Get the whole album", "clean", { main: true, what: { aid: 3 } }), fixKey("It's fine", "fine", { what: { aid: 3 } })] }),
      sick(8, [{ kind: "report", words: "You reported it", note: "The wrong cover", quote: "It is the blue one", keys: [fixKey("It is fixed", "fixed", { what: { id: 8 } })], fine: null }, { kind: "cover", words: "It has no cover", note: "Neither in its folder nor in its files.", keys: [fixKey("Get one", "cover", { what: { aid: 8 } })], fine: fixKey("Fine", "fine-one", { what: { key: "health:8:cover" } }), songs: [] }], { album: null, cover: null }),
      sick(5, [lacks("7 of 15 songs are missing", { far: 0.53, note: "A whole disc of it is not here.", names: ["Opening", "Undertow", "Carousel", "Kon Queso", "Rapp Snitch Knishes", "Vomitspit", "Kookies"] })], { wanted: true, keys: [fixKey("Take it off the wishlist", "unclean", { what: { aid: 5 } }), fixKey("It's fine", "fine", { what: { aid: 5 } })] }),
    ],
    copies: [{ key: "album:7-8", title: NAMES[6], artist: ARTISTS[1], keys: [fixKey("Keep both", "fine-one", { what: { key: "album:7-8" } })], copies: [
      { album: "al-6", cover: "c-6", pick: true, folder: "Tall Houses/(1999) Soft Static", facts: "1999 · FLAC 16/44.1 · 9 songs · 300 MB", note: "Without 2 songs the other has", keys: [
        fixKey("Keep it, with 2 more songs", "keep", { danger: true, what: { key: "album:7-8", id: 8, merge: true }, sure: { ...oneCopyGoes, yes: "Do it", question: "2 songs move into this copy. The other copy goes to the trash, and can be put back from there for two weeks." } }),
        fixKey("Keep only this one", "keep", { danger: true, what: { key: "album:7-8", id: 8, merge: false }, sure: { ...oneCopyGoes, question: "The other copy goes to the trash, and can be put back from there for two weeks. 2 songs this copy does not have go with it: Low, High." } })] },
      { album: "al-7", cover: "c-7", pick: false, folder: "Tall Houses/(1999) Soft Static (MP3)", facts: "1999 · MP3 320 · 11 songs · 90 MB", note: "It has every song", keys: [fixKey("Keep only this one", "keep", { danger: true, what: { key: "album:7-8", id: 7, merge: false }, sure: { ...oneCopyGoes, question: "The other copy goes to the trash, and can be put back from there for two weeks." } })] },
    ] }],
    parts: [
      { name: "twice", title: "The same song twice", about: "One recording, in the library more than once.", count: 1, keys: [], rows: [{ key: "track:1-2", title: "Nanou2", words: "Mira Vale", keys: [fixKey("Keep both", "fine-one", { what: { key: "track:1-2" } })], lines: [
        { words: "FLAC · 12 MB · number 22 on Low Orbit", keys: [binKey("Throw this one out", "out", { id: 41, others: [42] }, "The FLAC of Nanou2 goes to the trash. It can be put back for two weeks.")] }, { words: "MP3 · 8 MB · number 32 on Low Orbit", keys: [binKey("Throw this one out", "out", { id: 42, others: [41] }, "The MP3 of Nanou2 goes to the trash. It can be put back for two weeks.")] }] }] },
      { name: "stuck", title: "Downloads that got stuck", about: "They came, or a part of them did, and never went on to the Inbox.", count: 1, keys: [], rows: [{ key: "sKilo (Blue)", title: "Kilo (Blue)", words: "There is no music in it · since yesterday", lines: [], keys: [binKey("Throw it out", "out-stuck", { name: "Kilo (Blue)" }, "Kilo (Blue) goes to the trash.")] }] },
      { name: "ghosts", title: "Still on Navidrome's list", about: "Their files are gone. Navidrome keeps them in its list, with their plays, until they are taken off.", count: 2, keys: [fixKey("Take them all off", "ghosts", { what: { ids: ["g0", "g1"] }, sure: { question: "2 songs go from Navidrome's list, and how often you played them goes too. No file is touched.", yes: "Take them off", warning: null } })],
        rows: many(2, (n) => ({ key: `nd${n}`, title: `Ghost ${n + 1}`, words: "Oskar Lind · Slow Signal", lines: [], keys: [fixKey("Take it off", "ghost", { what: { id: `g${n}` }, sure: { question: `Ghost ${n + 1} goes from Navidrome's list, and how often you played it goes too. No file is touched.`, yes: "Take it off", warning: null } })] })) },
    ],
    out: [{ id: "l:1", title: "Oskar Lind - Slow Signal", words: "Taken out yesterday · 10 songs · 98 MB · 13 days left", doing: "", failed: "" }],
  };
  const fixesPage = () => {
    const page = { ...fixes, ...(window.FAKE_FIXES || {}) };
    return { fixes: true, about: ["4,776 songs played through", "Last look 8 hours ago", "The next one is at 04:30"], checking: null, wrong: "", check: fixKey("Look now", "check"), busy: false, ...page, count: page.albums.filter((one) => !one.wanted).length + page.copies.length };
  };
  const mended = {};
  const trayPage = () => {
    const page = { ...tray, ...(window.FAKE_TRAY || {}) };
    // What is in a bundle stands under it, and the bundle counts as one.
    const alone = page.waiting.filter((one) => !one.bundle), bundles = page.bundles || [];
    const ready = alone.filter((one) => one.state === "ready" && !one.doing);
    if (page.inbox_why) return { ...page, waiting: [], came: [], out: [], ready: [], count: null, days: null };
    const those = alone.filter((one) => !one.doing), of = (...states) => those.filter((one) => states.includes(one.state)).length;
    const about = [[of("ready"), "ready"], [of("dupe"), "you have already"], [of("look", "nomatch", "error"), of("look", "nomatch", "error") === 1 ? "needs a look" : "need a look"], [of("waiting"), "being looked up"], [alone.filter((one) => one.state === "coming" && one.doing).length, "being checked"]];
    return { ...page, about: about.filter(([many]) => many).map((one) => one.join(" ")), ready: ready.map((one) => one.key), count: { waiting: alone.filter((one) => !one.doing && !["waiting", "empty", "coming"].includes(one.state)).length + bundles.filter((one) => one.folders.length && !one.doing).length, ready: ready.length + bundles.filter((one) => one.keys.length).length } };
  };
  const copy = (n, quality, more = {}) => ({ user: `peer${n}`, dir: `share\\Tall Houses\\${n}`, title: `Paper Lanterns${n % 3 ? "" : " (Deluxe Edition) [24-96]"}`, parent: "Tall Houses", quality, fine: quality.includes("24/"), facts: "11 songs · 42:10 · 412 MB", line: n % 4 ? "Free now · 2.1 MB/s" : "12 people in line · 640 KB/s",
    free: n % 4 > 0, state: null, songs: 11, files: 12, order: { quality: 40 - n, size: n, speed: (n * 7) % 40 }, list: many(11, (at) => ({ name: `${String(at + 1).padStart(2, "0")} Song ${at + 1}.flac`, size: "38 MB", time: "3:41" })), ...more });
  const foundPage = (id) => ({ id, words: "tall houses paper lanterns", line: "38 people answered", running: false, lossless: many(23, (n) => copy(n, n % 3 ? "FLAC 16/44.1" : "FLAC 24/96", n === 2 ? { state: "active" } : {})), lossy: many(6, (n) => copy(n + 30, n ? "MP3 320" : "M4A ~256")), ...(window.FAKE_FOUND || {}) });
  const reviewPage = (key) => {
    const track = (at, more = {}) => ({ at: String(at), title: `Song ${at}`, time: "3:41", file: `0${at} Song ${at}.flac`, id: `CD/0${at}.flac`, off: "", astray: "", ...more, gone: thrown.has(more.id || `CD/0${at}.flac`) });
    const option = (n, more = {}) => ({ id: `rel-${n}`, title: "Glass Harbour", artist: "The Quiet Hours", sleeve: `rg-${n + 2}`, percent: 91 - n * 9, facts: `20${n + 10} · Harbour Records · US · CD`, notes: [], spotify: false, tracks: many(6, (at) => track(at + 1)), others: [], have: [], dup: "skip", ...more });
    const had = { id: 460, title: "Glass Harbour", artist: "The Quiet Hours", facts: "2011 · 10 songs · MP3 320", more: false, has: "", whole: false, album: "al-4" };
    return { key, folder: "The Quiet Hours - Glass Harbour [FLAC]", facts: "7 songs · FLAC 16/44.1 · 288 MB", doing: "", failed: "", ask: [], why: null, searched: null, waits: false, busy: false,
      albums: [{ n: 0, name: "Glass Harbour", songs: 7, first: "rel-1", options: [
        option(1, { notes: ["1 song missing", "1 file not on it"], tracks: [track(1), track(2, { off: "11 s off" }), track(3, { astray: "A second copy of 1", file: "01 Song 1 (1).flac" }), track(4, { file: null, id: null }), track(5), track(6)], others: [{ file: "99 Bonus.flac", id: "CD/99.flac", time: "2:02", gone: thrown.has("CD/99.flac") }], have: [had], dup: "replace" }),
        option(2, { have: [had, { ...had, id: 461, title: "Glass Harbour (Live)", more: true, album: null }], dup: "keep" }), option(3, { spotify: true, sleeve: null }), { ...option(4), id: "asis", percent: null, sleeve: null, facts: "Keep what the files say of themselves", title: "Glass Harbour", tracks: many(7, (at) => track(at + 1)) },
      ] }], files: many(9, (n) => ({ name: n < 7 ? `CD/0${n + 1} Song ${n + 1}.flac` : `scan${n}.jpg`, size: n < 7 ? "38 MB" : "2 MB", song: n < 7 })), ...thrownOut(), ...(window.FAKE_REVIEW || {}) };
  };
  // Files thrown out of the folder one by one: Doctor looks it up again after each, for as long as a step likes.
  const thrown = new Set(), thrownOut = () => (thrown.size ? { waits: true, doing: "Being looked up" } : {});
  const unlessHad = (page, have) => (have === JSON.stringify(page) ? { same: true } : { mark: JSON.stringify(page), page: JSON.parse(JSON.stringify(page)) });
  // The wishlist, and what came out: `FAKE_WISHES` changes it for a step. What is put on it or left out stays that way.
  const release = (n, more = {}) => ({ id: `rg-${n}`, title: NAMES[n % 10], artist: ARTISTS[n % 5], artist_id: n % 5 === 4 ? null : `ar-${n % 5}`, kind: "Album", type: "album", year: "2026", day: `December ${20 - (n % 19)}`, far: "", album: null, wanted: null, ...more });
  const want = (n, line, more = {}) => ({ id: `w-${n}`, kind: "album", title: NAMES[n], artist: ARTISTS[n % 5], year: "1999", line, list: "theirs", stands: "", far: null, retry: false, sleeve: `rg-${n + 60}`, album: null, again: { kind: "album", artist: ARTISTS[n % 5], title: NAMES[n], mbid: `rg-${n + 60}` }, ...more });
  const theirs = { on: { "rg-2": "w-90", "rg-3": "w-91" }, off: new Set(), out: new Set(), looking: false, over: {}, again: new Set() };
  const wishlist = () => {
    const page = {
      coming: [release(1, { day: "Friday", far: "in 3 days", kind: "EP", type: "ep" }), release(2, { day: "January 15", far: "in 24 days" }), release(3, { day: "April 9", far: "in 108 days", album: "al-3" }), release(4, { day: "2027", year: "2027" })],
      fresh: many(30, (n) => release(n + 10, n === 1 ? { album: "al-1" } : n === 2 ? { kind: "Live album" } : {})), guests: many(5, (n) => release(n + 40)), singles: many(3, (n) => release(n + 50, { kind: "Single", type: "single" })), ignored: [],
      wants: [want(5, "Waits in your Inbox", { stands: "here" }), want(9, "Downloading 40%", { stands: "moving", far: 0.4 }), want(6, "Comes out January 15"), want(8, "Didn't download: No results after 3 search attempts", { stands: "wrong", retry: true }), want(3, "You deleted its download in the Inbox", { list: "mine" }), want(7, "A clean copy. Missing 9 of 10 songs", { list: "clean", sleeve: null, album: "al-7", again: { kind: "album", artist: ARTISTS[2], title: NAMES[7], why: "replace", ref: "a7" } })],
      arrived: many(16, (n) => ({ id: `w-${n + 20}`, kind: "album", title: NAMES[n % 10], artist: ARTISTS[n % 5], album: `al-${n % 10}`, day: n ? `December ${19 - n}` : "Today", came: 1000 - n, when: n < 5 ? "The last 7 days" : "December" })),
      hunting: true, looked: "Atlas looked 3 hours ago", looking: theirs.looking, ...(window.FAKE_WISHES || {}),
    };
    for (const list of ["coming", "fresh", "guests", "singles"]) {
      page.ignored = [...page.ignored, ...page[list].filter((one) => theirs.out.has(one.id))];
      page[list] = page[list].filter((one) => !theirs.out.has(one.id)).map((one) => ({ ...one, wanted: theirs.on[one.id] || null }));
    }
    const added = Object.entries(theirs.on).filter(([, id]) => id.startsWith("w-new")).map(([rg, id]) => want(Number(rg.slice(3)) % 10, "Added today", { id, sleeve: rg, quiet: true, again: { kind: "album", title: NAMES[Number(rg.slice(3)) % 10], mbid: rg } }));
    page.wants = [...added, ...page.wants].filter((one) => !theirs.off.has(one.id)).map((one) => ({ ...one, ...(one.id in theirs.over ? { list: theirs.over[one.id] ? "mine" : "theirs", stands: "", retry: false, quiet: true, line: "Added yesterday" } : {}), ...(theirs.again.has(one.id) ? { stands: "", retry: false, line: "Waiting for deepcrate's next run (hourly)" } : {}) }));
    page.count = { wanted: page.wants.length, releases: page.coming.length + page.fresh.length, arrived: page.arrived.length };
    return page;
  };
  // What was listened to, as the engine tells it, for a few ways to ask. It is always December 23, 2026 there. Every third
  // song and every fourth artist is not in the library. `FAKE_HEARD` changes the answer.
  // `FAKE_WANTED` has those of them that are on the wishlist, by their titles.
  window.FAKE_WANTED = { [song(5).title]: "w-heard" };
  const heard = (n, more = {}) => ({ ...(({ id, title, artist, album, album_id }) => ({ id, title, artist, album, album_id }))(song(n)), ...(n % 3 === 2 ? { id: null, album_id: null } : {}), ...more });
  const sitting = (n, hits) => {
    const day = 23 - Math.floor(n / 2), hour = n % 2 ? 9 : 10, long = n % 3 === 0 ? 14 : 4, songs = many(long, (nth) => heard(nth + n, { time: `${hour}:${String(10 + nth * 3).padStart(2, "0")} PM`, hit: hits ? nth % 5 === 1 : true }));
    return { at: 1798080000 - n * 43200, date: `dec ${day} 2026`, day: `${["Wednesday", "Tuesday", "Monday", "Sunday", "Saturday", "Friday", "Thursday"][Math.floor(n / 2) % 7]}, Dec ${day}`, name: `Dec ${day}, 2026, ${hour}:10 PM`, time: `${hour}:10 PM – ${hour}:58 PM`, listens: long, found: songs.filter((one) => one.hit).length, seconds: long * 200, songs };
  };
  const SHORT = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
  const past = ({ typed, year }) => {
    const read = [], days = [0, 365];
    let shown = 2026;
    const take = (kind, label, what, does = () => {}) => {
      const found = new RegExp(`(^| )(${what})(?= |$)`, "i").exec(typed);
      if (!found || read.some((one) => one.kind === kind)) return;
      const from = found.index + found[1].length;
      read.push({ kind, label: label(found[2]), lead: from, from, to: from + found[2].length });
      does(found[2]);
    };
    const inYear = (day) => {
      const [month, date, its] = day.split(" ");
      shown = Number(its);
      return Math.round((Date.UTC(shown, SHORT.indexOf(month), Number(date)) - Date.UTC(shown, 0, 1)) / 86400000);
    };
    take("date", () => "This year · 2026", "this year");
    take("date", () => "Last 7 days · Dec 17 – Dec 23", "last 7 days", () => days.splice(0, 2, 350, 357));
    take("date", () => "Last summer · Jun – Aug 2026", "last summer", () => days.splice(0, 2, 151, 243));
    take("date", (words) => words, "[a-z]{3} \\d+ \\d{4} to [a-z]{3} \\d+ \\d{4}", (words) => days.splice(0, 2, ...words.split(" to ").map(inYear).map((at, end) => at + end)));
    take("date", (words) => words, "[a-z]{3} \\d+ \\d{4}", (words) => days.splice(0, 2, inYear(words), inYear(words) + 1));
    take("date", (words) => words, "20\\d\\d", (words) => (shown = Number(words)));
    take("time", () => "At night · 9 PM – 5 AM", "at night");
    take("time", (words) => `${words} on the clock`, "\\d+[ap]m");
    take("weekday", (words) => `${words}s`, "(?:sun|mon|tues|wednes|thurs|fri|satur)day");
    read.sort((one, other) => one.from - other.from);
    const names = read.reduceRight((words, one) => words.slice(0, one.from) + words.slice(one.to), typed).trim(), none = names.startsWith("zz"), found = Boolean(names) && !none;
    const drawn = year || shown, each = many(365, (n) => (drawn === 2026 && n > 356 ? 0 : (n * 7) % 11 ? (n * 13) % 60 : 0));
    return {
      mark: `h${window.FAKE_NEW_LISTENS ? 1 : 0}`, read, all: 182238, since: "August 2018", is_all: !typed, listens: none ? 0 : 1801, seconds: 220370, days: 66, artists: 432, songs: 830, before: read.some((one) => one.kind === "date") ? 1204 : null,
      calendar: { year: drawn, years: [2023, 2026], first: new Date(Date.UTC(drawn, 0, 1)).getUTCDay(), days: each, shades: [12, 28, 44], from: drawn === shown ? days[0] : 0, to: drawn === shown ? days[1] : 0, today: drawn === 2026 ? 356 : null, listens: each.reduce((sum, one) => sum + one, 0), on: each.filter(Boolean).length },
      top: {
        artists: none ? [] : many(30, (n) => ({ id: n % 4 === 3 ? null : `ar-${n}`, name: n % 4 === 3 ? `Outsider ${n}` : ARTISTS[n % 5], cover: n % 4 === 3 ? null : `al-${n}`, times: 300 - n * 7 })),
        albums: none ? [] : many(14, (n) => ({ id: n % 4 === 3 ? null : `al-${n}`, title: NAMES[n % 10], artist: ARTISTS[n % 5], year: 1994 + n, times: 90 - n })),
        songs: none ? [] : many(50, (n) => heard(n, { times: 60 - n })),
      },
      new: { count: found || none ? 0 : 60, some: found || none ? [] : many(12, (n) => ({ id: n % 2 ? `ar-${n}` : null, name: `New ${n}`, cover: n % 2 ? `al-${n}` : null, times: 12 - n, first: `Dec ${n + 1}` })) },
      hours: many(24, (n) => 20 + ((n * 7) % 24)), week: [121, 154, 90, 80, 160, 170, 99],
      families: [["Rock & Alt", 900, 0.43], ["Electronic", 300, 0.18], ["Jazz & Blues", 40, 0.21], ["Folk & Country", 0, 0.004]].map(([name, listens, own]) => ({ name, colour: "#9B6CF0", listens, own })),
      sittings: { count: none ? 0 : 20, some: none ? [] : many(12, (n) => sitting(n, found)) }, ...(window.FAKE_HEARD || {}),
    };
  };
  // One song in it: heard over eight years, a quarter at a time, with a summer in which it was heard the most. A part of
  // it is changed with `FAKE_PAST`, for all songs or, as a function, by a song's id.
  const quarters = (from, count, much) => many(count, (n) => ({ told: `${["Jan – Mar", "Apr – Jun", "Jul – Sep", "Oct – Dec"][(from + n) % 4]} ${2018 + Math.floor((from + n) / 4)}`, times: much(n) }));
  const songPast = (id) => {
    const n = Number(id.slice(2)) || 0, change = window.FAKE_PAST;
    const bars = quarters(4, 32, (at) => (at === 10 ? 34 : Math.max(0, Math.round(16 * Math.exp(-((at - 10) ** 2) / 9) + 9 * Math.exp(-((at - 24) ** 2) / 14) + ((at * 7 + n) % 5) - 1))));
    return {
      mark: "h0", times: bars.reduce((sum, one) => sum + one.times, 0), first: "Mar 9, 2019", week: { times: 19, told: "Jul 4 – 10, 2021" }, bars: bars.map((one, at) => ({ ...one, best: at === 10 })),
      next: [n + 1, n + 2, n + 3].map((at, nth) => ({ ...heard(at * 3), times: 40 - nth * 13 })), lately: null, until: "Yesterday", ...(typeof change === "function" ? change(id) : change || {}),
    };
  };
  // Today's date in other years: four of them, each with another number of covers and of songs that are here. `FAKE_YEARS`
  // is another list, each `[year, listens, here, who, covers, more]`. `more` can have `missing`: so many songs are not in the library,
  // and stand behind every third of the others (`this_day_songs`).
  const thisDay = (now) => {
    const date = new Date(now * 1000), today = `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}-${String(date.getDate()).padStart(2, "0")}`;
    const [month, its] = [SHORT[date.getMonth()], date.getDate()], year = date.getFullYear();
    const years = window.FAKE_YEARS || [[year - 1, 41, 41, ["Tall Houses", "Mira Vale", "Oskar Lind"], 4, { others: 6 }], [year - 2, 182, 140, ["The Quiet Hours"], 4, { mostly: true, others: 12 }], [year - 4, 9, 9, ["Ines Duarte"], 1], [year - 7, 23, 0, ["Outsider", "Stranger 4"], 0]];
    // A song that is heard again comes round after 40 others (`this_day_songs`). Its dots are the years since the first one.
    const dots = many(year - Math.min(year - 1, ...years.map(([one]) => one)), (n) => year - n - 1).reverse().map((one) => { const nth = years.findIndex(([its_year]) => its_year === one); return { year: one, cover: nth >= 0 && years[nth][4] ? `al-${nth * 3}` : null, heard: nth >= 0 }; });
    return {
      today, behind: Boolean(window.FAKE_BEHIND), dots: years.length ? dots : [],
      years: years.map(([its_year, listens, here, who, covers, more = {}], nth) => ({ day: its_year * 1000 + nth, year: its_year, date: `${month} ${its} ${its_year}`, name: `${month[0].toUpperCase()}${month.slice(1)} ${its}, ${its_year}`, listens, here, songs: Math.min(here, 40), missing: 0, who, mostly: false, others: 0, covers: many(covers, (n) => `al-${nth * 3 + n}`), ...more })),
    };
  };
  // What is loved: `FAKE_LOVED`, or by the numbers.
  const hearts = {};
  let lists = many(7, (n) => ({ id: `pl-${n}`, name: ["Late night", "Running", "Sunday", "Focus", "Electronic 2019", "A Rather Long Playlist Name For A Card", "Smart one"][n], fixed: n === 6, changed: 20261200 + [4, 20, 11, 28, 11, 2, 29][n], tracks: many(n === 3 ? 0 : 8 + n, (at) => ({ ...song(at + n), at: at + 1 })) }));
  // `changed` is the day it was changed last: `turn` begins with it, as it does in Navidrome's.
  let day = 20261230;
  const told = (list) => ({ audiomuse: lists.indexOf(list) < (window.FAKE_AUDIOMUSE || 0), id: list.id, name: list.name, songs: list.tracks.length, counted: `${list.tracks.length} songs`, seconds: list.tracks.length * 240, cover: `pl-${list.id}`, turn: `${list.changed}T${turn}`, fixed: list.fixed, month: (window.FAKE_MONTHS || {})[list.id] || null });
  const inList = (id) => lists.find((list) => list.id === id);
  // `FAKE_ABSENT`: what the first playlist still misses, as `absent::told` has it.
  const absentIn = (id) => (window.FAKE_ABSENT && id === "pl-0" ? { absent: JSON.parse(JSON.stringify(window.FAKE_ABSENT)) } : {});
  const waiting = () => (window.FAKE_IMPORTS || []).filter((one) => !one.off && !one.made);
  const putOn = (one, id) => Object.assign(one, { wanted: id, line: id ? "On its way to deepcrate" : "", more: "", stands: "", far: null, retry: null });
  // A rule in words, about as the Rust side says it.
  const ruleSaid = (rule) => rule.words && rule.kept ? rule.words : { loved: "Loved", playcount: "Never played" }[rule.field] || (rule.field === "year" ? rule.values.join(" to ") : `${rule.field.charAt(0).toUpperCase()}${rule.field.slice(1)} ${rule.values.join(rule.values[1] === "months" ? " " : " or ")}`);
  const count = (list) => list.tracks.forEach((one, at) => (one.at = at + 1));
  const clip = (n) => ({ name: `${window.FAKE_TROUBLE ? "dead" : String(n).repeat(4)}0000000000000000.mp4`, called: `Video ${n}.mp4`, seconds: 12, width: 640, height: 360, at: window.FAKE_BESIDE === undefined ? [] : [[0, window.FAKE_BESIDE]] });
  // What the editor of smart playlists offers, a copy of `rules::offered`. The numbers name the ways a rule can go.
  const WAYS = [
    [["is", "is", "some"], ["isnot", "isn't", "some"], ["contains", "contains", "some"], ["notcontains", "doesn't contain", "some"]],
    [["contains", "contains", "some"], ["notcontains", "doesn't contain", "some"], ["startswith", "starts with", "some"], ["endswith", "ends with", "some"]],
    [["intherange", "from", "two"], ["is", "is", "one"], ["gt", "after", "one"], ["lt", "before", "one"]],
    [["intherange", "from", "two"], ["gt", "over", "one"], ["lt", "under", "one"]],
    [["is", "is", "some"], ["isnot", "isn't", "some"]],
    [["lt", "shorter than", "one"], ["gt", "longer than", "one"], ["intherange", "from", "two"]],
    [["yes", "yes", ""], ["no", "no", ""]],
    [["gt", "more than", "one"], ["lt", "fewer than", "one"], ["is", "exactly", "one"], ["intherange", "from", "two"]],
    [["inthelast", "in the last", "ago"], ["notinthelast", "not in the last", "ago"], ["after", "since", "day"], ["before", "before", "day"]],
    [["inplaylist", "is in", "some"], ["notinplaylist", "isn't in", "some"]],
  ];
  const FIELDS = [
    ["The song", [["genre", "Genre", 1, 0], ["artist", "Artist", 1, 0], ["album", "Album", 1, 0], ["title", "Title", 0, 1], ["year", "Year", 0, 2], ["bpm", "BPM", 0, 3], ["key", "Key", 1, 4], ["duration", "Length", 0, 5]]],
    ["Your listening", [["loved", "Loved", 0, 6], ["playcount", "Plays", 0, 7], ["lastplayed", "Last played", 0, 8], ["dateloved", "Loved on", 0, 8], ["albumloved", "Its album is loved", 0, 6], ["artistloved", "Its artist is loved", 0, 6]]],
    ["The library", [["dateadded", "Added", 0, 8], ["playlist", "Playlist", 1, 9], ["releasetype", "Release", 1, 4]]],
    ["The file", [["samplerate", "Sample rate", 1, 4], ["bitdepth", "Bit depth", 1, 4], ["filetype", "File type", 1, 4]]],
  ];
  const ORDERS = [["random", "Shuffled"], ["-dateadded", "Newest in the library first"], ["-playcount", "Most played first"], ["playcount", "Least played first"], ["-lastplayed", "Heard last first"], ["lastplayed", "Not heard for longest first"], ["-dateloved", "Loved last first"], ["sortartist,year,album,discnumber,tracknumber", "By artist"], ["album,discnumber,tracknumber", "By album"], ["title", "By title"], ["-year,album,discnumber,tracknumber", "Newest year first"], ["year,album,discnumber,tracknumber", "Oldest year first"], ["bpm", "Slow to fast"], ["-bpm", "Fast to slow"]];
  window.FAKE_OFFERED = {
    groups: FIELDS.map(([words, fields]) => ({ words, fields: fields.map(([id, words, listed, ways]) => ({ id, words, from_list: Boolean(listed), ways: WAYS[ways].map(([id, words, takes]) => ({ id, words, takes })) })) })),
    orders: ORDERS.map(([id, words]) => ({ id, words })),
  };
  // The first answer has none of them yet, and says that they are looked for.
  let speakersAsked = 0;
  const withSpeakers = (told) => {
    if (!window.FAKE_SPEAKERS) return told;
    const looks = !speakersAsked++, chosen = window.FAKE_CHOSEN ?? null;
    if (!looks) told.devices.push(...window.FAKE_SPEAKERS.map((name) => ({ name, said: `${name}. Play is heard there two seconds after the press.`, chosen: false })));
    for (const one of told.devices) one.chosen = one.name === chosen;
    if (chosen) told.said = `The engine would play to ${chosen}: it is the one chosen here. Play is heard there two seconds after the press.`;
    return { ...told, looks, chosen, ...(chosen?.endsWith("(AirPlay)") && { speaker: { volume: 35 } }) };
  };
  const answers = {
    about: () => ({ name: "Atlas", version: "0.1.0", system: "macos" }),
    session: () => (location.hash === "#signed-out" || window.FAKE_REFUSED
      ? { signed_in: false, address: "https://music.example.ts.net", user: "someone", why: window.FAKE_REFUSED ? "Navidrome no longer accepts the saved password. Type it again." : null, can_retry: false }
      : { signed_in: true, offline: location.hash.startsWith("#offline"), note: null }),
    albums: ({ from }) => marked({ albums: many(60, (n) => album(n + from)), next: from + 60 }),
    // A whole list as it was (lists-steps.js has one that changes).
    list_again: ({ list, order, have }) => (have.every(Boolean) ? { same: true } : { parts: have.map((unused, at) => answers[list]({ order, from: at * (list === "songs" ? 100 : 60) })) }),
    library: ({ have }) => unlessHad({ albums: { count: 385, newest: many(14, album) }, artists: { count: 120, often: many(14, (n) => ({ id: `ar-${n}`, name: ARTISTS[n % 5], albums: 13 - n || 1 })) }, songs: { count: 4819, most: many(8, song) }, ...(window.FAKE_LIBRARY || {}) }, have),
    // `FAKE_ALBUM` is what else is told of an album, and `FAKE_RELEASE` which songs of its release are not here (`absent::on_album`).
    album: ({ id, have }) => {
      const page = { ...album(Number(id.slice(3))), discs: 1, tracks: many(10, song) };
      return window.FAKE_ALBUM ? toldOnce({ ...page, ...window.FAKE_ALBUM(id, song) }, have) : marked(page);
    },
    album_songs: async ({ id, songs, have }) => {
      if (window.FAKE_RELEASE_WAIT) await new Promise((done) => setTimeout(done, window.FAKE_RELEASE_WAIT));
      const nobody = { state: "unsure", count: null, line: "", stands: "", all: null, off: null, retry: null, missing: 0, discs: 1, more: null, again_in: null, anew: false, rows: [] };
      return toldOnce({ ...nobody, ...(window.FAKE_RELEASE ? window.FAKE_RELEASE(id, songs) : {}) }, have);
    },
    // A sleeve: a square of one colour on another, by its id, or as a step wants all of them (`FAKE_SLEEVE`).
    cover_bytes: async ({ path }) => {
      const id = decodeURIComponent(path.split("/")[2]);
      if (window.FAKE_NO_COVERS) throw "Navidrome can't be reached.";
      // One that is called slow takes its time.
      if (id.startsWith("slow")) await new Promise((done) => setTimeout(done, 1500));
      const [ground, mark] = window.FAKE_SLEEVE || ["#f4f2ec", ["#d8231f", "#1f5fd0", "#12a07c"][Number(id.replace(/\D/g, "")) % 3]];
      const sleeve = document.createElement("canvas");
      sleeve.width = sleeve.height = 100;
      const pen = sleeve.getContext("2d");
      pen.fillStyle = ground;
      pen.fillRect(0, 0, 100, 100);
      pen.fillStyle = mark;
      pen.fillRect(20, 20, 45, 45);
      return (await new Promise((done) => sleeve.toBlob(done))).arrayBuffer();
    },
    album_set: async ({ id }) => {
      if (albumSet.fails) throw albumSet.fails;
      return settingsOf(Number(id.slice(3)));
    },
    album_set_folder: ({ id, title, disambig }) => {
      const { artist, year } = album(Number(id.slice(3))), name = `(${year}) ${title}${disambig ? ` [${disambig}]` : ""}`;
      return { folder: `${artist}/${name}`, name, moves: true };
    },
    album_set_covers: ({ again }) => {
      if (again) Object.assign(albumSet, { covers: { ...albumSet.covers, looking: true, found: "none so far", says: "", finds: [], ...albumSet.looks } });
      return albumSet.covers;
    },
    album_set_releases: ({ again, words = null }) => {
      if (again) Object.assign(albumSet, { releases: { ...albumSet.releases, words, looking: true, found: "", finds: [] } });
      return albumSet.releases;
    },
    album_set_changes: () => albumSet.changes || { found: "5 things", small: null, more: 0, changes: [
      { what: "Release", song: null, old: null, new: "MusicBrainz · 1994 · DGC · US" }, { what: "Label", song: null, old: null, new: "DGC" }, { what: "Song 5", song: 5, old: "Undone (The Sweater Song)", new: "Undone – The Sweater Song" },
      { what: "Song 7", song: 7, old: "Say It Ain't So", new: "Say It Ain’t So" }, { what: "Genre", song: null, old: "Rock", new: "Alternative Rock; Power Pop" }],
      stays: ["Hearts, ratings, plays, playlists, the date added", "Your cover", "The folder's name", "Lyrics", "The sound: only names are written"] },
    album_set_name: ({ id, title, disambig }) => {
      if (albumSet.refuses) throw albumSet.refuses;
      albumSet.named = { title, disambig: disambig || null, name: disambig ? `${title} (${disambig})` : title };
      return albumSet.job("name", id);
    },
    album_set_cover: ({ id, moving }) => albumSet.job("cover", id, { moving }),
    album_set_release: ({ id }) => albumSet.job("release", id),
    album_set_undo: ({ job }) => {
      const was = albumSet.jobs.done.find((one) => one.job === job);
      was.undo = false;
      return albumSet.job(was.kind, was.album_id, { undoes: job });
    },
    album_set_jobs: () => albumSet.jobs,
    artists: () => marked(["A", "B", "C"].map((letter) => ({ letter, artists: many(9, (n) => ({ id: `ar-${n}`, name: `${letter} ${ARTISTS[n % 5]}`, albums: n + 1, cover: `ar-${n}` })) }))),
    // Who has a photo (`FAKE_PHOTOS`): two photos, a cover, and nothing for the others. What was asked is counted.
    artist_photos: () => {
      window.ASKED_PHOTOS = (window.ASKED_PHOTOS || 0) + 1;
      if (window.FAKE_PHOTOS === "none") throw "Atlas can't be reached.";
      return { "ar-0": { f: "aabbccddeeff00112233.jpg" }, "ar-1": { f: "aabbccddeeff44556677.jpg" }, "ar-2": { cover: "al-2" }, ...(window.FAKE_PHOTOS || {}) };
    },
    artist_look: ({ id }) => dress(window.FAKE_LOOK, picks[id] || {}),
    artist_pick: ({ id, pick }) => {
      if (window.FAKE_NO_PICKS) throw "Your picks could not be read: their file is damaged.";
      picks[id] = JSON.parse(JSON.stringify(pick));
      return null;
    },
    pick_fonts: () => fonts,
    pick_font_drop: ({ file }) => ((fonts = fonts.filter((font) => font.f !== file)), null),
    pick_file: (bytes, { headers }) => {
      const font = headers.part === "font", f = `${String(Object.keys(added).length).padStart(20, "0")}.${font ? "ttf" : "png"}`;
      added[f] = bytes.slice().buffer;
      if (!font) return { f };
      fonts = [...fonts, { f, name: decodeURIComponent(headers.name).replace(/\.\w+$/, "") }];
      return fonts.at(-1);
    },
    pick_bytes: ({ file }) => added[file],
    look_bring: () => null,
    // Music videos (`FAKE_VIDEOS`, songs by number): none, unless a step says so. What was asked is counted. One that is
    // said to be wrong leaves another in its place when `FAKE_OTHER_VIDEO` says so.
    video_songs: () => (window.FAKE_VIDEOS || []).map((n) => `s-${n}`),
    video_of: ({ id }) => ((window.FAKE_VIDEOS || []).includes(Number(id.slice(2))) ? clip(Number(id.slice(2))) : null),
    // `FAKE_BESIDE`: so many seconds the video has before its song begins. Without it the two were not found in each other.
    video_beside: ({ seconds, back }) => (window.FAKE_BESIDE === undefined || (!back && seconds + window.FAKE_BESIDE > 11) ? null : Math.max(0, seconds + (back ? -1 : 1) * window.FAKE_BESIDE)),
    artist_videos: () => (window.FAKE_VIDEOS || []).map((n) => ({ song: song(n), video: clip(n) })),
    video_wrong: ({ id, name, wrong }) => {
      (window.ASKED_WRONG ||= []).push([id, name, wrong]);
      return wrong ? (window.FAKE_OTHER_VIDEO ? clip(9) : null) : clip(Number(id.slice(2)));
    },
    // Each time one comes or goes, and whether it goes on now.
    video_shown: ({ on, goes }) => {
      window.FILM_GOES = goes;
      if ((window.ASKED_SHOWN ||= []).at(-1) !== on) window.ASKED_SHOWN.push(on);
    },
    video_trouble: () => window.FAKE_TROUBLE || null,
    // The albums whose cover moves (`FAKE_MOVING`): none, unless a step says so. What was asked is counted.
    // `FAKE_MOVING_WAIT`: how long one takes to come, in ms. `FAKE_MOVING_BREAKS`: how many times it does not come.
    moving_cover: async ({ id }) => {
      (window.ASKED_MOVING ||= []).push(id);
      if (window.FAKE_MOVING_BREAKS > 0 && window.FAKE_MOVING_BREAKS--) throw "Atlas's answer could not be read.";
      if (window.FAKE_MOVING_WAIT) await new Promise((done) => setTimeout(done, window.FAKE_MOVING_WAIT));
      return (window.FAKE_MOVING || []).includes(id) ? `${id}.1-1.mp4` : null;
    },
    moving_far: () => [12e6, 71e6],
    // One that could not be played, fetched again: once, as in the app.
    moving_anew: ({ file }) => {
      const first = !(window.ASKED_ANEW ||= []).includes(file);
      window.ASKED_ANEW.push(file);
      return first ? file : null;
    },
    // The small ones, for everywhere else (`FAKE_SMALLS`).
    moving_albums: () => window.FAKE_SMALLS || [],
    moving_small: ({ id }) => {
      (window.ASKED_SMALLS ||= []).push(id);
      return (window.FAKE_SMALLS || []).includes(id) ? `small/${id}.1-1.mp4` : null;
    },
    // What there is to read (`FAKE_STORY`): nothing, unless a step says otherwise.
    // Who made a song: five people, or what `FAKE_PEOPLE` says. Everything of one of them, and two artists who are
    // connected with everyone's.
    who_made: ({ id }) => {
      if (window.FAKE_PEOPLE) return window.FAKE_PEOPLE(id);
      const n = Number(id.slice(2));
      return { people: 5, parts: [
        { name: "Performed by", people: [{ ...maker(0), did: "Lead vocals, guitar, writer" }, { ...maker(1), did: "Drums, background vocals" }, { ...maker(4), name: `Guest ${n}`, did: "Guest", songs: 1 }] },
        { name: "Produced by", people: [{ ...maker(2), did: "Producer, string arranger" }] },
        { name: "Recorded and mixed by", people: [{ ...maker(3), did: "Engineer, mixing" }] },
      ] };
    },
    person: ({ id }) => {
      if (window.FAKE_NO_PERSON) throw "Nobody by that name is in Atlas's credits any more.";
      const n = Number(id.slice(2));
      const albums = [3, 1].map((at) => ({ ...album(at), tracks: many(at + 2, (nth) => ({ ...song(at * 10 + nth), album_id: `al-${at}`, did: nth % 2 ? "Drums" : "Lead vocals, electric guitar, percussion, writer, producer" })) }));
      return marked({ ...maker(n), did: "Lead vocals, guitar, writer", songs: 8, artist: n ? null : "ar-1", by: ["Tall Houses", "Mira Vale"], albums, with: [maker(1), maker(2), maker(3)].map((one, at) => ({ ...one, songs: 9 - at * 4 })) });
    },
    connected: () => {
      if (window.FAKE_CONNECTED) return window.FAKE_CONNECTED();
      return [
        { id: "ar-0", name: "Mira Vale", more: 2, through: [{ ...maker(0), here: 14, there: 25 }, { ...maker(1), here: 1, there: 3 }] },
        { id: "ar-3", name: "The Quiet Hours", more: 0, through: [{ ...maker(2), here: 0, there: 1 }, { ...maker(3), here: 1, there: 0 }] },
      ];
    },
    // How two are connected: over three people, one of them an artist too, and the other way over two. Nothing links
    // anyone with ar-4. `FAKE_CHAIN` answers in its place.
    chain: async ({ from, to, seen, whole }) => {
      if (window.FAKE_CHAIN) return window.FAKE_CHAIN({ from, to, seen, whole });
      if (window.FAKE_CHAIN_SLOW) await new Promise((then) => setTimeout(then, 700));
      const one = (id) => ({ id, name: ARTISTS[Number(id.slice(3)) % 5], albums: 2 }), ends = { from: one(from || "ar-1"), to: one(to || "ar-3") };
      const none = { ...ends, between: null, people: [], links: [], through: [], more: false };
      if ([from, to].includes("ar-4")) return none;
      const other = seen.length === 1, end = (it) => ({ id: `m-${it.id}`, name: it.name, photo: null, songs: 30, artist: it.id });
      const middle = other ? [maker(1), maker(2)] : [maker(0), { ...maker(4), name: "Oskar Lind", artist: "ar-2" }, maker(1)];
      if (!whole) return { ...none, between: middle.length };
      const did = ["Lead vocals, electric guitar, writer", "Guest", "Drums", "Mixing"];
      const links = [...middle, 0].map((unused, n) => ({ song: { ...song(n * 7 + 1), id: `ch-${n}` }, who: n % 2 ? 0 : 1, did: did[n], desk: other && n === 2 }));
      return { ...ends, between: middle.length, people: [end(ends.from), ...middle.map((it) => ({ artist: null, ...it })), end(ends.to)], links, through: middle.map((it) => it.id), more: !other };
    },
    chain_ends: ({ other }) => {
      if (window.FAKE_NO_ENDS) throw "Atlas can't be reached.";
      return many(40, (n) => ({ id: `ar-${n}`, name: n < 5 ? ARTISTS[n] : n === 5 ? "Beyoncé" : `Somebody ${n}`, between: `ar-${n}` === other || n === 4 || n > 24 ? null : n % 5 }));
    },
    inbox: ({ have }) => {
      if (window.FAKE_NO_TRAY) throw window.FAKE_NO_TRAY;
      return unlessHad(trayPage(), have);
    },
    // What came in and what is new. `FAKE_NOTICES` answers in its place, with what the page said.
    notices: (asked) => ({ new: 0, waits: [], days: [], notes: [], waiting: trayPage().count?.waiting ?? null, ...(window.FAKE_NOTICES?.(asked) || {}) }),
    notices_tell: () => null,
    inbox_review: ({ key, have }) => unlessHad(window.FAKE_REVIEW === null ? { gone: true } : reviewPage(key), have),
    inbox_tell: async ({ what }) => {
      if (window.FAKE_NO_TELL) throw window.FAKE_NO_TELL;
      if (window.FAKE_HOLD) await window.FAKE_HOLD;
      if (what.act === "out-file") thrown.add(what.file);
      if (what.act === "bundle") {
        const page = trayPage();
        for (const one of page.waiting) if (what.keys.includes(one.key)) one.doing = "Importing";
        for (const one of page.bundles) if (one.keys.some((key) => what.keys.includes(key))) [one.keys, one.doing, one.failed] = [one.keys.filter((key) => !what.keys.includes(key)), `Importing ${what.keys.length}`, ""];
        return { said: `Importing ${what.keys.length}…${what.keys.length > 1 ? " · Left: 1 needs a look, 1 is in your library already" : ""}` };
      }
      if (what.act === "ready") for (const one of tray.waiting) if (what.keys.includes(one.key)) one.doing = "Importing";
      if (what.act === "out") tray.waiting = tray.waiting.filter((one) => !what.keys.includes(one.key));
      if (what.act === "undo") Object.assign(tray.came.find((one) => one.id === what.id), { undo: false, doing: "Putting it back in the Inbox" });
      if (what.act === "restore") tray.out = tray.out.filter((one) => one.id !== what.id);
      return { said: { ready: "Importing 1…", look: "Looking it up with that search…" }[what.act] || "" };
    },
    // Song Radio: the song, and 25 others after it. The one that plays keeps its number.
    song_radio: async ({ id, from }) => {
      if (window.FAKE_SLOW_RADIO) await new Promise((done) => setTimeout(done, window.FAKE_SLOW_RADIO));
      if (window.FAKE_NO_RADIO) throw window.FAKE_NO_RADIO;
      const same = queue.songs[queue.at] && queue.songs[queue.at].id === id ? [queue.songs[queue.at], queue.serials[queue.at]] : null;
      lineUp([same || [{ ...song(7), id }, 900], ...many(25, (n) => [{ ...song(40 + n), id: `r-${n}` }, 901 + n])], { at: 0, from });
      return answer();
    },
    // Nothing is added unless a step wants to see it there.
    queue_add: ({ songs, next }) => {
      if (!window.FAKE_ADDS) return answer();
      const order = inOrder(), more = songs.map((one, nth) => [one, Math.max(0, ...queue.serials) + 1 + nth]);
      order.splice(next ? queue.at + 1 : order.length, 0, ...more);
      lineUp(order);
      return answer();
    },
    fixes: async ({ have }) => {
      if (window.FAKE_NO_FIXES) throw window.FAKE_NO_FIXES;
      return unlessHad(fixesPage(), have);
    },
    fixes_count: () => ({ count: fixesPage().count }),
    fixes_song: ({ song: { track, title, album } }) => {
      if (album === "al-1") throw "Navidrome does not have this song.";
      return { ...song(33), id: "s-ill", title, track, album_id: album };
    },
    fixes_tell: ({ what }) => {
      if (window.FAKE_NO_TELL) throw window.FAKE_NO_TELL;
      const at = (aid) => fixes.albums.findIndex((one) => one.key === `a${aid}`);
      if (what.act === "fine") {
        mended[what.aid] = [at(what.aid), fixes.albums[at(what.aid)]];
        fixes.albums = fixes.albums.filter((one) => one.key !== `a${what.aid}`);
        return { said: "Marked as fine. If a file changes, Doctor checks it again.", undo: { act: "unfine", keys: [`inc:${what.aid}`] } };
      }
      if (what.act === "unfine") {
        const aid = what.keys[0].split(":")[1];
        if (mended[aid]) fixes.albums = [...fixes.albums, mended[aid][1]];
        return { said: "Put back 1 thing to fix.", undo: null };
      }
      if (what.act === "clean") fixes.albums = fixes.albums.map((one) => (one.key === `a${what.aid}` ? { ...one, wanted: true, keys: [fixKey("Take it off the wishlist", "unclean", { what: { aid: what.aid } }), one.keys[1]] } : one));
      if (what.act === "clean") return { said: "", undo: null };
      if (what.act === "fine-one" && what.key === "inc:1") {
        fixes.albums = fixes.albums.map((one) => (one.key === "a1" ? { ...one, wrongs: one.wrongs.slice(0, 1).map((wrong) => ({ ...wrong, fine: null })) } : one));
        return { said: "Marked as fine — it won't be flagged again.", undo: { act: "unfine", keys: [what.key] } };
      }
      if (what.act.startsWith("repair-")) return what.act === "repair-put" ? window.FAKE_SAID : { said: "", undo: null };
      if (what.act === "keep") fixes.copies = [];
      if (what.act === "out") fixes.parts = fixes.parts.filter((one) => one.name !== "twice");
      if (what.act === "check") window.FAKE_FIXES = { checking: "Playing through file 3 of 10", busy: true };
      return { said: { keep: "Kept Tall Houses/(1999) Soft Static, merged in 2 songs, trashed 1 other copy.", out: "Moved Mira Vale – Nanou2 to trash." }[what.act] || "Done.", undo: null };
    },
    soulseek_search: ({ what }) => {
      if (window.FAKE_NO_SEEK) throw window.FAKE_NO_SEEK;
      return { id: "sr-9", words: what.words || `${what.artist} ${what.title}` };
    },
    soulseek_found: ({ id, have }) => unlessHad(foundPage(id), have),
    soulseek_folder: () => ({ songs: 11, files: 14, facts: "11 songs · 431 MB", list: many(11, (n) => ({ name: `Song ${n}.flac`, size: "38 MB", time: "3:41" })), others: many(3, (n) => ({ name: `scan${n}.jpg`, size: "4 MB", time: "" })) }),
    soulseek_take: ({ user }) => {
      if (user === "peer1") throw "peer1 didn't send the folder.";
      return { said: "Asked for Paper Lanterns: 12 files." };
    },
    soulseek_change: ({ act, user }) => {
      tray.moving = act === "off" ? tray.moving.filter((one) => one.user !== user) : tray.moving.map((one) => (one.user !== user ? one : { ...one, state: act === "stop" ? "failed" : "queued", words: act === "stop" ? "Nothing came: cancelled" : "Waiting for somebody" }));
      return { said: act === "stop" ? "Stopped it." : "" };
    },
    soulseek_clear: ({ what }) => {
      if (what === "done") Object.assign(tray, { moving: tray.moving.filter((one) => one.state !== "done") });
      else tray.searches = tray.searches.filter((one) => what !== "searches" && one.id !== what);
      return { said: "" };
    },
    badge: () => null,
    wishes: ({ have }) => {
      const page = wishlist(), mark = JSON.stringify(page);
      return have === mark ? { same: true } : { mark, page };
    },
    wanted_songs: ({ songs }) => songs.map(({ title }) => window.FAKE_WANTED[title] || null),
    want_add: ({ what }) => {
      if (window.FAKE_NO_WANT) throw window.FAKE_NO_WANT;
      const rg = what.id || what.mbid, id = `w-new-${rg || what.title}`;
      if (rg) theirs.on[rg] = id;
      else if (what.source === "stats") window.FAKE_WANTED[what.title] = id;
      theirs.off.delete(id);
      if (what.source === "playlists") putOn(window.FAKE_ABSENT.songs.find((one) => one.title === what.title), id);
      return { id };
    },
    want_remove: ({ id }) => {
      for (const [rg, wanted] of Object.entries(theirs.on)) {
        if (wanted === id) delete theirs.on[rg];
      }
      for (const title of Object.keys(window.FAKE_WANTED)) if (window.FAKE_WANTED[title] === id) delete window.FAKE_WANTED[title];
      theirs.off.add(id);
      const away = window.FAKE_ABSENT && window.FAKE_ABSENT.songs.find((one) => one.wanted === id);
      if (away) putOn(away, null);
      return null;
    },
    want_all: ({ list }) => {
      if (window.FAKE_NO_WANT) throw window.FAKE_NO_WANT;
      const all = window.FAKE_ABSENT.songs.filter((one) => !one.line);
      all.forEach((one) => putOn(one, `w-${one.title}`));
      return { list, ids: all.map((one) => one.wanted) };
    },
    want_none: ({ ids }) => (window.FAKE_ABSENT.songs.filter((one) => ids.includes(one.wanted)).forEach((one) => putOn(one, null)), null),
    want_hand_over: ({ id, mine }) => ((theirs.over[id] = mine), null),
    want_again: ({ id }) => (theirs.again.add(id), { said: "deepcrate will try Northern Exit again on its next run." }),
    release_ignore: ({ what, on }) => (theirs.out[on ? "add" : "delete"](what.id), null),
    releases_look: () => ((theirs.looking = true), setTimeout(() => (theirs.looking = false), 1500), null),
    artist_missing: async () => {
      if (window.FAKE_MISSING) return window.FAKE_MISSING();
      const at = (n, more) => release(n + 70, { artist: "Tall Houses", artist_id: null, day: String(2024 - n), ...more });
      return { albums: many(14, (n) => at(n, {})), singles: many(3, (n) => at(n + 20, { kind: "Single", type: "single" })), others: [] };
    },
    album_story: () => (window.FAKE_STORY ? window.FAKE_STORY() : null),
    artist_story: () => (window.FAKE_STORY ? window.FAKE_STORY() : null),
    // The songs an artist is best known for (`FAKE_TOP`, after `FAKE_TOP_WAIT` ms), and the ones played most here (`FAKE_MOST`): none,
    // unless a step says otherwise. `FAKE_ARTIST` is what else is told of the artist.
    artist_top: async () => {
      if (window.FAKE_TOP_WAIT) await new Promise((done) => setTimeout(done, window.FAKE_TOP_WAIT));
      return window.FAKE_TOP ? { songs: window.FAKE_TOP({ many, song }) } : null;
    },
    artist_most: () => ({ songs: window.FAKE_MOST ? window.FAKE_MOST({ many, song }) : [] }),
    artist: ({ id }) => marked({ id, name: "Tall Houses", ...window.FAKE_ARTIST, albums: many(8, album), groups: [{ kind: "album", label: "Albums", at: [0, 1, 2, 3, 4], newest: [4, 3, 2, 1, 0], oldest: [0, 1, 2, 3, 4], name: [0, 1, 2, 3, 4] }, { kind: "single", label: "Singles", at: [5, 6, 7], newest: [5, 6, 7], oldest: [5, 6, 7], name: [5, 6, 7] }] }),
    // With `FAKE_FORM`, `{songs, albums, names}`, the words say something of files too: so many songs and albums are so. Without `names`
    // nothing has the words in its name.
    search: ({ words, more }) => {
      const of = window.FAKE_FORM, says = "24 bit, 96 kHz", others = words.replace("24/96", "").trim();
      const part = (list, from, most) => {
        const all = of[list], make = list === "songs" ? (n) => ({ ...song(n + from), readout: "FLAC 24/96" }) : (n) => ({ ...album(n + from), some: (n + from) % 4 === 1 ? "3 of 10 songs" : null });
        return { [list]: many(Math.min(most, all - from), make), next: from + most < all ? from + most : null, total: all };
      };
      if (more) return marked(part(more.list, more.from || 0, more.all ? of[more.list] : more.list === "songs" ? 100 : 60));
      const none = of && !of.names, page = { words, artists: none ? [] : [{ id: "ar-1", name: "Tall Houses", albums: 3 }], albums: none ? [] : many(4, album), songs: none ? [] : many(8, song), more: { artists: false, albums: false, songs: false } };
      if (of) {
        const line = of.songs ? `${says}: ${of.songs} songs, ${of.albums} albums` : `${says}: ${of.waits ? "your library is still being read. Try again in a minute." : "no songs"}`;
        page.form = { says, words: others, name: [others, says].filter(Boolean).join(" · "), line, artists: others && of.songs ? [{ id: "ar-2", name: "Mira Vale", albums: 2 }] : [], albums: part("albums", 0, 24), songs: part("songs", 0, 50) };
      }
      return marked(page);
    },
    // What is found in the lyrics (`FAKE_LINES`, how many songs): nothing, unless a step says so. `FAKE_LINES_WAIT` in ms.
    search_lines: async ({ words, all }) => {
      if (window.FAKE_LINES_WAIT) await new Promise((done) => setTimeout(done, window.FAKE_LINES_WAIT));
      const none = { total: 0, more: false, songs: [] };
      if (window.FAKE_NO_LINES) return { words, why: window.FAKE_NO_LINES, sung: none, english: none };
      // `FAKE_LINES`: how many songs have the words, `FAKE_ENGLISH`: how many mean them in another language.
      const list = (which, count, of) => {
        if (all && all !== which) return null;
        const shown = all ? count : Math.min(6, count);
        return { total: count, more: shown < count, songs: many(shown, of) };
      };
      const mean = [["雨が降る夜に", "On a night when "], ["Дождь идёт весь день, а я всё жду", "All day long I wait while "], ["La lluvia cae sobre la ciudad", "Over the city "]];
      const line = (n) => (n === 1 ? { line: [["君の目に映るものが", false]], english: null, sound: [["kimi no me ni ", false], [words, true], [" mono ga", false]] } : { line: [["Oh, ", false], [words, true], [n === 2 ? " of mine, and a line that somebody made far longer than there is room for beside anything else on a page, so that it goes on under itself" : " of mine", false]], sound: null, english: null });
      return {
        words, why: "",
        sung: list("sung", window.FAKE_LINES || 0, (n) => ({ song: song(n + 40), ...line(n), from: n === 3 ? null : 50.69 + n })),
        english: list("english", window.FAKE_ENGLISH || 0, (n) => ({ song: song(n + 70), line: [[mean[n % 3][0], false]], sound: null, english: [[mean[n % 3][1], false], [words, true], [" falls", false]], from: 12 + n })),
      };
    },
    songs: ({ from }) => marked({ songs: many(100, (n) => song(n + from)), next: from < 200 ? from + 100 : null, total: 4287 }),
    orbit_library: async ({ have, saved }) => {
      // "#map-saved": this computer has the map, from before the last songs were played, and Navidrome is slow: it answers
      // when a check says so (`FAKE_TELL`, with a word to make it fail). "#map-saved-new": and a hundred songs came since.
      // `FAKE_CAME`: how many came in while ATLAS was open.
      const kept = location.hash.startsWith("#map-saved");
      if (saved && !kept) return null;
      if (kept && !saved) {
        const why = await new Promise((tell) => { window.FAKE_TELL = tell; });
        if (why) throw why;
      }
      if (location.hash === "#offline") throw "No saved copy";
      const came = window.FAKE_CAME || 0, mark = saved ? "saved" : `m${came || ""}`;
      if (have === mark) return { same: true };
      if (location.hash === "#no-songs") return marked([]);
      const size = location.hash === "#large-map" ? 12000 : saved && location.hash === "#map-saved-new" ? 4248 : 4348 + came;
      // Two albums in three have a main colour that ATLAS worked out from the cover. The songs of the others
      // have none, and wear their genre's.
      const colour = album => album % 3 ? "#" + [41, 97, 173].map(by => (56 + album * by % 190).toString(16).padStart(2, "0")).join("") : null;
      const songs = many(size, n => ({
        song: { ...song(n), album_id: `al-${Math.floor(n / 12)}`, artist_id: `ar-${n % 310}` },
        plays: (n * 7) % 59 + (kept && !saved ? 1000 : 0), family: n % 9, year: n % 100 ? 1960 + n % 67 : null,
        g: n % 4 ? [Math.sin(n * 23) * .6, Math.sin(n) * .25, Math.cos(n * 9) * .6] : null,
        colour: colour(Math.floor(n / 12)),
      }));
      return { ...marked(songs), mark, ...(saved ? {} : { took: { songs: 1830, asks: 3, atlas: 40, kept: false } }) };
    },
    song_keys: () => Object.fromEntries(many(400, (n) => [`s-${n}`, ["F#m 11A", "C 8B", "Am 8A"][n % 3]])),
    // Navidrome is asked three times for it, so it takes a little longer than what is on this computer (`saved`).
    explore: async ({ day, again, have, saved }) => {
      if (!saved && !window.FAKE_FAST_EXPLORE) await new Promise((done) => setTimeout(done, 15));
      if (window.FAKE_NO_EXPLORE) throw window.FAKE_NO_EXPLORE;
      mixes += again ? 1 : 0;
      const page = { day, mix: many(30, (n) => song(n * 3 + mixes)), dots: many(11, (n) => ({ cover: `c-${n + mixes}`, album: `al-${n + mixes}` })), albums: many(8, (n) => album(n + 40)), rows: [{ label: "Played last", albums: many(8, (n) => album(n + 3)) }, { label: "Added last", albums: many(8, album) }] };
      return have === `${day} m${mixes}` ? { same: true } : { mark: `${day} m${mixes}`, page };
    },
    // `FAKE_AUDIOMUSE`: how many of the first playlists AudioMuse made.
    playlists: ({ audiomuse }) => {
      const seen = lists.filter((list, at) => audiomuse || at >= (window.FAKE_AUDIOMUSE || 0));
      const within = (id, folder) => Boolean(id) && (id === folder || within((folders.find((one) => one.id === id) || {}).parent, folder));
      const rows = [];
      const walk = (parent, depth) => folders.filter((one) => one.parent === parent).forEach((one) => {
        const holds = seen.filter((list) => within(held[list.id], one.id)).map((list) => list.id);
        rows.push({ ...one, depth, holds: holds.slice(0, 4), counted: `${holds.length} playlists` });
        walk(one.id, depth + 1);
      });
      walk(null, 0);
      const page = { lists: seen.map((list) => ({ ...told(list), folder: held[list.id] || null })), pinned: pinned.filter((id) => seen.some((list) => list.id === id)), folders: window.FAKE_NO_ATLAS ? [] : rows, why: window.FAKE_NO_ATLAS ? "The folders are not here. Atlas can't be reached: it took too long to answer." : null, imports: window.FAKE_IMPORTS ? waiting().length : null };
      return { mark: JSON.stringify(page), page };
    },
    // `FAKE_IMPORTS`: what waits to be imported from Apple Music, as `imports::waiting` lists it. `off`: deleted, `made`: in
    // Navidrome by now.
    imports: ({ have }) => {
      const all = JSON.parse(JSON.stringify(waiting())), mark = JSON.stringify(all), open = all.filter((one) => !one.stands);
      return have === mark ? { same: true } : { mark, page: { lists: all, left: open.length, copies: open.filter((one) => one.copy).map((one) => one.id) } };
    },
    imports_one: ({ id }) => ({ ...window.FAKE_IMPORTS.find((one) => one.id === id), copy: false, songs: many(12, (n) => ({ title: song(n).title, artist: song(n).artist, album: song(n).album, here: n % 3 !== 1 })) }),
    imports_bring: ({ ids }) => {
      if (window.FAKE_NO_IMPORT) throw window.FAKE_NO_IMPORT;
      window.FAKE_IMPORTS.filter((one) => ids.includes(one.id)).forEach((one) => Object.assign(one, { stands: "moving", said: "On its way to your playlists" }));
      return { ids };
    },
    imports_delete: ({ ids }) => (window.FAKE_IMPORTS.filter((one) => ids.includes(one.id)).forEach((one) => (one.off = true)), { ids }),
    imports_back: ({ ids }) => (window.FAKE_IMPORTS.filter((one) => ids.includes(one.id)).forEach((one) => (one.off = false)), null),
    // `FAKE_MONTHS`: which playlist is for which month. What was played most is there unless `FAKE_NO_PLAYED`.
    month_played: ({ month, since }) => {
      (window.ASKED_PLAYED ||= []).push([month, since]);
      if (window.FAKE_NO_PLAYED) throw "Atlas can't be reached.";
      return marked(many(24, (n) => ({ ...song(n * 3 + 2), heard: n ? `${Math.ceil(30 / (n + 1))} plays` : "31 plays" })));
    },
    // Talk a vibe: each stretch of the words is a part. 60 songs fit. `FAKE_VIBE` answers in its place.
    vibe_ready: () => window.FAKE_VIBE_READY || { ready: true, why: "" },
    vibe: async ({ words, off, seen }) => {
      await new Promise((done) => setTimeout(done, window.FAKE_VIBE_TAKES || 120));
      if (window.FAKE_VIBE) return window.FAKE_VIBE({ words, off, seen });
      const parts = words.split(/[.,]\s*/).filter(Boolean).map((label) => ({ id: `:mood:${label.toLowerCase()}`, label: label.charAt(0).toUpperCase() + label.slice(1), off: off.includes(`:mood:${label.toLowerCase()}`) }));
      const on = parts.filter((part) => !part.off).map((part) => part.label), had = new Set(seen);
      const all = many(60, (n) => song(n * 7 + 1 + off.length * 100)).filter((one) => !had.has(one.id));
      return { parts, said: /smiths/i.test(words) ? ["The Smiths isn't in your library, so there is no telling what it sounds like."] : [], songs: all.slice(0, 25).map((one, at) => ({ ...one, fits: on.filter((label, nth) => (at + nth) % 2 === 0) })), left: Math.max(0, all.length - 25) };
    },
    month_make: ({ month, songs }) => {
      const made = answers.playlist_make({ name: "DECEMBER", songs });
      (window.FAKE_MONTHS ||= {})[made.id] = month;
      return made;
    },
    playlist_pin: ({ id, on }) => ((pinned = [...pinned.filter((one) => one !== id), ...(on ? [id] : [])]), null),
    favorites: ({ have }) => {
      const page = window.FAKE_LOVED || { songs: many(24, (n) => ({ ...song(n * 4), loved: true })), seconds: 17738, albums: many(7, (n) => ({ ...album(n * 5), id: `al-${n}`, loved: true })), artists: many(3, (n) => ({ id: `ar-${n}`, name: ARTISTS[n], albums: n * 4 + 1 })) };
      const mark = JSON.stringify([page, hearts]);
      return have === mark ? { same: true } : { mark, page };
    },
    love_song: ({ id, on }) => {
      if (window.FAKE_LOVE_FAILS) throw "Navidrome can't be reached right now.";
      queue = { ...queue, songs: queue.songs.map((one) => (one.id === id ? { ...one, loved: on } : one)) };
      return answer();
    },
    love_mark: ({ kind, id, on }) => ((hearts[`${kind} ${id}`] = on), { loved: on }),
    history: async (what) => {
      if (window.FAKE_SLOW_HISTORY) await new Promise((done) => setTimeout(done, window.FAKE_SLOW_HISTORY(what)));
      return past(what);
    },
    history_more: ({ typed, before }) => {
      if (window.FAKE_NO_MORE) throw window.FAKE_NO_MORE;
      const from = (1798080000 - before) / 43200 + 1;
      return { count: window.FAKE_HEARD?.sittings?.count || 20, some: many(Math.min(8, 20 - from), (n) => sitting(from + n, /^[a-y]/.test(typed) && !/^(this|last|at) /.test(typed))) };
    },
    // `FAKE_SLOW_LOOK`: how long Atlas takes over it, `FAKE_LOOKS_ON`: that it is not done then. What it brings is what the
    // other answers say from there on: `FAKE_BROUGHT` is set as it ends.
    history_look: async () => {
      if (window.FAKE_SLOW_LOOK) await new Promise((done) => setTimeout(done, window.FAKE_SLOW_LOOK));
      Object.assign(window, window.FAKE_BROUGHT);
      return { new: Boolean(window.FAKE_NEW_LISTENS), running: Boolean(window.FAKE_LOOKS_ON), why: null };
    },
    song_past: async ({ id }) => {
      const told = songPast(id);
      if (window.FAKE_SLOW_PAST) await new Promise((done) => setTimeout(done, window.FAKE_SLOW_PAST));
      return told;
    },
    // `FAKE_SLOW_DAY` and `FAKE_SLOW_SONGS` are how long they take, and `FAKE_NO_DAY` is why there is none.
    this_day: async ({ now }) => {
      const told = thisDay(now);
      if (window.FAKE_SLOW_DAY) await new Promise((done) => setTimeout(done, window.FAKE_SLOW_DAY));
      // Held back until a step lets it go, however busy the machine is.
      while (window.FAKE_DAY_HELD) await new Promise((done) => setTimeout(done, 20));
      if (window.FAKE_NO_DAY) throw window.FAKE_NO_DAY;
      return told;
    },
    this_day_songs: async ({ day, once, missing }) => {
      if (window.FAKE_SLOW_SONGS) await new Promise((done) => setTimeout(done, window.FAKE_SLOW_SONGS(day)));
      if (window.FAKE_NO_DAY) throw window.FAKE_NO_DAY;
      const { year, here, songs, missing: gone } = thisDay(Date.now() / 1000).years.find((one) => one.day === day);
      const ours = many(window.FAKE_SOME_SONGS ?? (once ? songs : here), (n) => ({ ...song(n % 40) }));
      if (missing) for (let n = 0; n < gone; n += 1) ours.splice(Math.min(3 + n * 4, ours.length), 0, { id: null, title: `Missing ${n + 1} of ${year}`, artist: n === 2 ? "" : "Outsider", album: n % 2 ? "" : "Elsewhere" });
      return ours.map((one, nth) => ({ ...one, nth }));
    },
    history_songs: ({ at, ids }) => (window.FAKE_NO_HEARD ? [] : ids ? ids.map((id) => song(Number(id.slice(2)))) : many(9, (n) => ({ ...song(n), nth: n + Math.floor(n / 2) }))),
    // Smart playlists. How many songs fit goes by how many rules there are, not by what they say. `FAKE_TRIED` changes
    // the answer, and `FAKE_SAVE_FAILS` is why nothing is saved.
    rules_open: ({ id }) => {
      if (!id) return { id: null, name: "", draft: { any: false, rules: [], sort: "random", limit: "", percent: false, rest: {} }, was: null, offered: window.FAKE_OFFERED };
      const list = inList(id);
      if (!list.ruled) throw "That one is an ordinary playlist. It has no rules.";
      return JSON.parse(JSON.stringify({ id, name: list.name, draft: list.ruled, was: { made: list.ruled }, offered: window.FAKE_OFFERED }));
    },
    rules_try: async ({ draft }) => {
      await new Promise((done) => setTimeout(done, 60));
      const open = draft.rules.flatMap((rule, at) => (rule.kept || /yes|no$/.test(rule.way) || (rule.values.length && rule.values.every(Boolean)) ? [] : [at])), done = draft.rules.length - open.length;
      const wrong = draft.rules.flatMap((rule, at) => (rule.field === "year" && rule.values.some((value) => /\D/.test(value)) ? [{ at, why: "That isn't a number it can go by." }] : []));
      const all = done ? (draft.rules.some((rule) => rule.field === "title") ? 0 : Math.max(40, 300 - 80 * done - (draft.any ? -160 : 0))) : null, most = Number(draft.limit) || Infinity;
      const got = { count: all === null ? null : Math.min(all, most), seconds: 0, songs: [], open, wrong, why: "", name: done ? draft.rules.filter((unused, at) => !open.includes(at)).map(ruleSaid).join(draft.any ? " or " : ", ") : "" };
      got.songs = many(Math.min(100, got.count || 0), (n) => song(n * 3 + done * 7));
      got.seconds = (got.count || 0) * 231;
      return { ...got, ...(window.FAKE_TRIED ? window.FAKE_TRIED(draft) : {}) };
    },
    rules_offer: ({ about, typed }) => {
      const all = { genre: [...KINDS, "Dream Pop", "Indie Rock", "Post-Punk", "Trip Hop"], artist: ARTISTS, album: NAMES, key: ["Am", "C", "F#m"], releasetype: ["Album", "EP", "Single"], filetype: ["FLAC", "MP3"], samplerate: ["44.1 kHz", "96 kHz"], bitdepth: ["16-bit", "24-bit"], playlist: lists.map((list) => list.name) }[about];
      return all.filter((words) => words.toLowerCase().includes(typed.trim().toLowerCase())).map((words, at) => ({ value: words, words, count: 214 - at * 23 > 0 ? 214 - at * 23 : 1 }));
    },
    rules_save: ({ id, name, draft, folder }) => {
      if (window.FAKE_SAVE_FAILS) throw window.FAKE_SAVE_FAILS;
      const open = draft.rules.findIndex((rule) => !rule.kept && !/yes|no$/.test(rule.way) && !(rule.values.length && rule.values.every(Boolean)));
      if (!draft.rules.length) throw "Add a rule first.";
      if (open >= 0) throw `Rule ${open + 1} isn't finished. Fill it in or take it out.`;
      let list = id && inList(id);
      if (!list) lists.push((list = { id: `pl-new-${lists.length}`, fixed: true }));
      Object.assign(list, { name, ruled: draft, tracks: many(Math.min(40, Number(draft.limit) || 40), (n) => ({ ...song(n * 3), at: n + 1 })) });
      if (folder) held[list.id] = folder;
      return { id: list.id, name };
    },
    playlist_put: ({ id, folder }) => ((held[id] = folder), null),
    folder_make: ({ name, parent }) => (folders.push({ id: `f-${folders.length}`, name, parent }), { id: `f-${folders.length - 1}` }),
    folder_rename: ({ id, name }) => ((folders.find((one) => one.id === id).name = name), null),
    folder_move: ({ id, parent }) => ((folders.find((one) => one.id === id).parent = parent), null),
    folder_delete: ({ id }) => {
      const gone = folders.find((one) => one.id === id);
      folders = folders.filter((one) => one !== gone);
      folders.filter((one) => one.parent === id).forEach((one) => (one.parent = gone.parent));
      Object.keys(held).filter((list) => held[list] === id).forEach((list) => (held[list] = gone.parent));
      return null;
    },
    playlist: ({ id }) => ({ mark: JSON.stringify([inList(id), absentIn(id)]) + turn + pinned, page: { ...told(inList(id)), ...absentIn(id), pinned: pinned.includes(id), tracks: inList(id).tracks.map((one) => ({ ...one })), ...(inList(id).ruled ? { rules: { any: inList(id).ruled.any, parts: inList(id).ruled.rules.map(ruleSaid), order: `Shuffled${inList(id).ruled.limit ? `, at most ${inList(id).ruled.limit} songs` : ""}` } } : {}) } }),
    playlist_make: ({ name, songs, folder }) => {
      const id = `pl-new-${lists.length}`;
      lists.push({ id, name, fixed: false, changed: (day += 1), tracks: songs.map((id, at) => ({ ...song(Number(id.slice(2))), at: at + 1 })) });
      if (folder && window.FAKE_NO_ATLAS) return { id, name, why: "It is made, but it is not in the folder. Atlas can't be reached: it took too long to answer." };
      if (folder) held[id] = folder;
      return { id, name };
    },
    playlist_rename: ({ id, name }) => ((inList(id).name = name), null),
    playlist_delete: ({ id }) => ((lists = lists.filter((list) => list.id !== id)), null),
    playlist_add: ({ id, songs }) => {
      const list = inList(id);
      const fresh = songs.filter((one) => !list.tracks.some((had) => had.id === one));
      list.tracks.push(...fresh.map((one) => song(Number(one.slice(2)))));
      count(list);
      if (fresh.length) list.changed = day += 1;
      return { added: fresh.length, had: songs.length - fresh.length };
    },
    playlist_take: ({ id, songs }) => {
      const list = inList(id), out = songs.map(({ at, song }) => list.tracks.find((one) => one.at === at && one.id === song));
      if (window.FAKE_CHANGED || out.includes(undefined)) throw "The playlist was changed from somewhere else meanwhile. Nothing was done. Try again.";
      list.tracks = list.tracks.filter((one) => !out.includes(one));
      count(list);
      return { left: list.tracks.length };
    },
    playlist_back: ({ id, songs }) => {
      const list = inList(id);
      for (const { at, song: one } of [...songs].sort((a, b) => a.at - b.at)) list.tracks.splice(at - 1, 0, { ...song(Number(one.slice(2))) });
      count(list);
      return null;
    },
    playlist_places: ({ id, songs }) => {
      const list = inList(id), moved = [...songs].sort((a, b) => a.to - b.to).map(({ at, to }) => [to, list.tracks[at - 1]]), rest = list.tracks.filter((one) => !moved.some(([, song]) => song === one));
      for (const [to, song] of moved) rest.splice(to - 1, 0, song);
      list.tracks = rest;
      count(list);
      return null;
    },
    playlist_cover: () => ((turn += 1), null),
    song: ({ id }) => song(Number(id.slice(2))),
    // `FAKE_REFUSED`: the password was changed somewhere else.
    line: () => ({ up: !window.FAKE_NO_LINE && !location.hash.startsWith("#offline"), why: null, seconds: 10, ...(window.FAKE_REFUSED && { refused: true }) }),
    available: ({ ids }) => ids.filter(id => id === "s-1" || id === "s-3" || id === "s-24"),
    queue: () => answer(),
    player_press: ({ what, to }) => (presses[what](to), answer()),
    player_shuffle: ({ on }) => ((queue = { ...queue, shuffle: on ?? !queue.shuffle }), answer()),
    player_switch: ({ engine }) => ((set = { ...set, engine, by: set.by && (engine ? "engine" : "other") }), answer()),
    // What the page's own player says of itself is written down for the steps.
    player_other: ({ said }) => {
      (window.FAKE_SAID ||= []).push(said);
      if (set.other && said.number === set.other.number) set = { ...set, at: said.at };
      return { player: shown() };
    },
    player_lines: ({ since }) => ({ lines: record.slice(since), upto: record.length }),
    love: () => answers.love_song({ id: queue.songs[queue.at].id, on: !queue.songs[queue.at].loved }),
    // Lyrics: timed for most songs, plain for the song numbered 3, none for the one numbered 4. Those numbered 60
    // and up are timed by the word: a word in two pieces, one that is held, a voice behind, a second singer, and
    // twenty seconds in which nobody sings.
    lyrics: ({ id }) => {
      const n = Number(id.slice(2));
      const lines = ["Paper boats on the tide", "Hold on, hold on", "The harbour lights are low", "And nobody is home", "Carry me over", "Carry me home"];
      if (n === 4) {
        return { timing: "none", lang: "", lines: [], says: "Navidrome has no lyrics for this song." };
      }
      if (n >= 60) {
        const put = (at, words, long = 400) => words.map((text, nth) => ({ at: at + nth * long, end: at + (nth + 1) * long, text }));
        // How a line in another script sounds: its pieces, and how many of the line's each one is as long as.
        const reads = (at, parts) => ({ sound: parts.map(([text]) => text).join("").trim(), sounds: parts.map(([text, long], nth) => { const from = at + 400 * parts.slice(0, nth).reduce((all, one) => all + one[1], 0); return { at: from, end: from + 400 * long, text }; }) });
        const line = (at, words, more = {}) => ({ at, end: at + words.length * 400 + (more.held || 0), text: words.join("").trim(), words: put(at, words).map((one, nth) => (more.held && nth === words.length - 1 ? { ...one, end: one.end + more.held } : one)), ...more });
        return { timing: "lines", lang: "en", says: "", sound: true, lines: rowsOf([
          line(7000, ["Pa", "per ", "boats ", "on ", "the ", "tide"]),
          line(10000, ["Hold ", "on, ", "hold ", "on"], { held: 1800, back: put(11000, ["hold ", "on ", "to ", "me"], 300) }),
          line(14000, ["The ", "har", "bour ", "lights ", "are ", "low, ", "and ", "nobody ", "I ", "know ", "is ", "home"]),
          line(20000, ["Carry ", "me ", "over"], { voice: 2 }),
          line(22000, ["Carry ", "me ", "home"]),
          line(43000, ["Paper ", "boats ", "on ", "the ", "tide"]),
          line(46000, ["수면 ", "위로"], reads(46000, [["sumyeon ", 1], ["wiro", 1]])),
          line(48000, ["夜", "の", "海", "を", "渡", "る", "紙", "の", "舟"], reads(48000, [["yoru ", 1], ["no ", 1], ["umi ", 1], ["o ", 1], ["wataru ", 2], ["kami ", 1], ["no ", 1], ["fune", 1]])),
          ...many(12, (nth) => line(53000 + nth * 3000, ["And ", "another ", "line ", "after ", "that"])),
        ]) };
      }
      return n === 3
        ? { timing: "plain", lang: "en", says: "These lyrics have no times, so they do not follow the song.", lines: lines.map((text) => ({ at: null, end: null, text })) }
        : { timing: "lines", lang: "en", says: "", lines: rowsOf(lines.map((text, at) => ({ at: at * 10000, end: at * 10000 + 9000, text }))) };
    },
    // A waveform: quiet for its first fifth, then loud, with a hole at three fifths. The song numbered 4
    // stops arriving at window.FAKE_WAVE (0 to 1 of it), and the one numbered 3 can't be measured.
    waveform: ({ id }) => {
      const n = Number(id.slice(2));
      if (n === 3) return { state: "none", why: "can't decode this" };
      const loud = many(1200, (at) => (at < 240 ? 40 : at >= 720 && at < 760 ? 0 : 200 + Math.round(55 * Math.sin(at * 1.7 + n))));
      const here = n === 4 ? window.FAKE_WAVE || 0 : 1;
      if (here === 0) return { state: "waiting" };
      return here < 1 ? { state: "arriving", loud: loud.slice(0, 1200 * here), seconds: 188 * here } : { state: "here", loud };
    },
    // The picture for the whole screen: what the rule says is `FAKE_ROOM`, and what it was told is kept.
    room: () => room,
    room_set: ({ on, minutes, shows }) => (room = { ...room, on, minutes, shows }),
    room_ask: ({ told }) => {
      window.ROOM_TOLD = told;
      return window.FAKE_ROOM || "stay";
    },
    // The Mac's buttons stand in the top row. With `FAKE_PC` it is a window on Windows, where the page draws keys of its own:
    // it is how that window stands.
    window_row: () => !window.FAKE_PC,
    // Whether it is the first run since the computer was started.
    first_run: () => !window.FAKE_RAN_BEFORE,
    window_drag: () => null,
    window_twice: () => null,
    window_keys: () => window.FAKE_PC || null,
    window_key: () => null,
    window_snaps: () => null,
    room_whole: ({ on }) => {
      (window.ROOM_WHOLE ||= []).push(on);
      return null;
    },
    autoplay: () => auto,
    autoplay_set: ({ on, strength }) => (auto = { on, strength: Math.min(strength, 100) }),
    sound_alone: ({ on }) => ({ ...answers.sound_out(), alone: (window.FAKE_ALONE = on) }),
    sound_out: () => withSpeakers({ alone: window.FAKE_PC ? window.FAKE_ALONE ?? true : null, said: `The engine plays to the ${window.FAKE_OUT || "Scarlett Solo USB"}.`, wrong: false, chosen: null, devices: [{ name: "Scarlett Solo USB", said: "Scarlett Solo USB. At 44.1 kHz now. Offers 44.1, 48, 88.2, 96, 176.4 and 192.", chosen: false }, { name: "MacBook Pro Speakers", said: "MacBook Pro Speakers, the system's default. At 48 kHz now.", chosen: false }], lines: ["sound out: 2 devices"] }),
    queue_jump: ({ at }) => (goTo(at), answer()),
    queue_ended: () => (goTo(queue.at + 1), answer()),
    // The song from a place in it: the current one jumps there, another one is lined up and played.
    queue_hear: ({ song: one, seconds }) => {
      if (queue.songs[queue.at]?.id !== one.id) {
        lineUp([...inOrder().slice(0, queue.at + 1), [one, Math.max(0, ...queue.serials) + 1], ...inOrder().slice(queue.at + 1)]);
        goTo(queue.at + 1);
      }
      answer();
      goes(true);
      set = { ...set, at: seconds };
      return answer();
    },
    queue_move: ({ at, to }) => {
      const order = inOrder();
      order.splice(to, 0, ...order.splice(at, 1));
      lineUp(order);
      return answer();
    },
    queue_put_back: ({ song: one, serial, at }) => {
      const order = inOrder();
      order.splice(Math.max(at, (queue.at ?? -1) + 1), 0, [one, serial]);
      lineUp(order);
      return answer();
    },
    queue_remove: ({ at }) => (lineUp(inOrder().filter((unused, nth) => nth !== at)), answer()),
    queue_clear_rest: () => {
      const order = inOrder(), first = (queue.at ?? -1) + 1;
      regret = order.splice(first);
      lineUp(order, { cleared: regret.length });
      return answer();
    },
    queue_undo_clear: () => {
      const order = inOrder();
      order.splice((queue.at ?? -1) + 1, 0, ...regret);
      lineUp(order, { cleared: 0 });
      return answer();
    },
    queue_sleep: ({ minutes }) => ((queue = { ...queue, sleep: minutes === null ? null : minutes === 0 ? "song" : Math.floor(Date.now() / 1000) + minutes * 60 }), answer()),
    queue_mix: ({ on }) => {
      queue = { ...queue, mix: on ? "next" : null };
      delete set.mix;
      return answer();
    },
    // What a page that is loaded again finds: how the updates stand is kept over a reload, as the player is.
    update: () => ({ version: "0.3.0", state: "current", why: null, on_show: null, newest: { number: 16, title: "The waveform grows as the song arrives", made: "2026-12-21T20:15:00-05:00" }, looked: 3, ...kept("update") }),
    update_show: () => {
      const { sheets } = kept("update");
      window.FAKE_KEEP("update", { ...kept("update"), state: "current", on_show: kept("update").newest });
      return { reload: !sheets, sheets: sheets || [] };
    },
    update_alive: () => null,
    mini: () => Boolean(sessionStorage.getItem("fake-mini")),
    mini_toggle: () => null,
    mini_turn: () => null,
    mini_pinned: () => Boolean(window.FAKE_PINNED),
    mini_pin: ({ pinned }) => { if (window.FAKE_NO_PIN) throw "no"; window.FAKE_PINNED = pinned; return null; },
    mini_back: () => null,
    update_check: () => null,
    update_key: ({ key }) => {
      if (key.includes(" ")) throw "That is not a GitHub key. It starts with github_pat_ and has no spaces.";
      window.FAKE_KEEP("update", { state: "current" });
      return answers.update();
    },
    update_restart: () => null,
    // The outputs again, with the speakers of the house: `FAKE_SPEAKERS`, which are there from the second time on.
    sound_pick: ({ name }) => {
      if (window.FAKE_UNREACHED) throw window.FAKE_UNREACHED;
      window.FAKE_CHOSEN = name;
      return answers.sound_out();
    },
    airplay_volume: () => null,
    // The headphones whose sound can be corrected, and which are chosen for the output it goes to: `FAKE_OUT`.
    headphones: () => {
      const on = window.FAKE_CORRECTED || null, can = [["airpods-max", "AirPods Max"], ["dt-770-pro-x", "DT 770 Pro X"]].map(([id, name]) => ({ id, name, fits: false }));
      const output = window.FAKE_OUT || "Scarlett Solo";
      return { output, on, can, said: on ? `${output} is corrected for the ${can.find((one) => one.id === on).name}. That is not bit-perfect.` : `Off. Choose the headphones that are plugged into ${output}.` };
    },
    headphones_pick: ({ output, to }) => {
      const now = answers.headphones().output;
      if (output !== now) throw `The sound goes to ${now} now, so nothing was changed. Choose again.`;
      window.FAKE_CORRECTED = to;
      return answers.headphones();
    },
    // The backup: `FAKE_BACKUP` is laid over one that has no folder yet. `FAKE_BACKUP_REFUSES` is why a press comes to nothing.
    backup: () => ({ folder: null, last: null, parts: [], runs: null, wrong: null, videos: false, remind: true, due: false, ...window.FAKE_BACKUP }),
    ...Object.fromEntries([
      ["pick", () => ({ folder: { path: "E:\\", place: "E:\\ATLAS Backup", name: "Samsung T7 (E:)", here: true, free_bytes: 12e11 } })],
      ["start", ({ checks }) => ({ due: false, runs: { what: checks ? "checks" : "looks", name: "", done: 0, of: 0, bytes_done: 0, bytes_of: 0, seconds_left: null } })],
      ["stop", () => ({ runs: null })],
      ["later", () => ({ due: false })],
      ["videos", ({ on }) => ({ videos: on })],
      ["remind", ({ on }) => ({ remind: on })],
    ].map(([name, does]) => [`backup_${name}`, (given) => {
      if (window.FAKE_BACKUP_REFUSES) throw window.FAKE_BACKUP_REFUSES;
      window.FAKE_BACKUP = { ...window.FAKE_BACKUP, ...does(given || {}) };
      return answers.backup();
    }])),
    // Your devices: `FAKE_FAR_LIST`, or Atlas was never reached. A press is refused with the words in `FAKE_FAR_REFUSES`, and
    // answered once `FAKE_FAR_WAITS` is over.
    connect: () => window.FAKE_FAR_LIST || { me: "pc", name: "Gaming PC", on: false, devices: [{ device: "pc", here: true, name: "Gaming PC", kind: "windows" }] },
    connect_send: async () => {
      await window.FAKE_FAR_WAITS;
      if (window.FAKE_FAR_REFUSES) throw window.FAKE_FAR_REFUSES;
      return null;
    },
    connect_again: () => null,
    // A device keeps its name, and an empty one is the one it came with.
    connect_name: async ({ device, name }) => {
      await window.FAKE_FAR_WAITS;
      if (window.FAKE_FAR_REFUSES) throw window.FAKE_FAR_REFUSES;
      const list = (window.FAKE_FAR_LIST = JSON.parse(JSON.stringify(answers.connect()))), id = device || list.me, called = name || { pc: "Gaming PC", mac: "MacBook Pro", phone: "iPhone", pad: "iPad" }[id];
      for (const one of list.devices) if (one.device === id) one.name = called;
      if (id === list.me) list.name = called;
      return list;
    },
    // Another one plays what was picked here. What comes of it there, the list says.
    connect_play: async ({ device, songs, at }) => {
      await window.FAKE_FAR_WAITS;
      if (window.FAKE_FAR_REFUSES) throw window.FAKE_FAR_REFUSES;
      const list = JSON.parse(JSON.stringify(answers.connect())), one = list.devices.find((other) => other.device === device);
      Object.assign(one, { playing: true, at: 0, song: { id: songs[at], title: `Song ${songs[at]}`, artist: "Tall Houses", album: "Low Rooms", albumId: "al-1", cover: "al-1", length: 200 }, queue: { stamp: "p", index: at, of: songs.length } });
      window.FAKE_EMIT("connect", (window.FAKE_FAR_LIST = list));
      return null;
    },
    connect_here: async () => {
      await window.FAKE_FAR_WAITS;
      if (window.FAKE_FAR_REFUSES) throw window.FAKE_FAR_REFUSES;
      return answer();
    },
    ...(window.FAKE_MORE ? window.FAKE_MORE({ many, marked, song, album }) : {}),
  };
  const sent = (window.FAKE_SENT = []);
  window.FAKE_ASKED = asked;
  const listeners = {};
  window.FAKE_EMIT = (name, payload) => (listeners[name] || []).forEach((hear) => hear({ payload }));
  window.__TAURI__ = {
    core: {
      invoke: async (name, args, options) => {
        asked.push([name, name.startsWith("rules_") ? JSON.parse(JSON.stringify(args)) : args]);
        if (!answers[name]) {
          if (/^queue_/.test(name)) {
            return answer();
          }
          throw `The pretend Rust side has no "${name}".`;
        }
        // What this computer has of a page: nothing, or with `FAKE_AT_HAND` what there is, from before. The map has its own.
        const kept = args && args.saved && name !== "orbit_library";
        if (kept && !window.FAKE_AT_HAND) return null;
        // `FAKE_FAR`: Navidrome and Atlas take so many ms for the pages of the tabs.
        if (!kept && window.FAKE_FAR && ["explore", "library", "playlists", "favorites", "inbox", "history"].includes(name)) await new Promise((done) => setTimeout(done, window.FAKE_FAR));
        const got = await answers[name](args || {}, options);
        return kept ? { ...got, mark: "from before" } : got;
      },
    },
    event: {
      listen: async (name, hear) => (listeners[name] = listeners[name] || []).push(hear),
      // What this window says to the other one. A step that has both open passes it on (mini-steps.js).
      emitTo: async (window_, name, payload) => {
        sent.push([window_, name, JSON.parse(JSON.stringify(payload))]);
        window.FAKE_WIRE?.(...sent.at(-1));
      },
    },
  };
})();
