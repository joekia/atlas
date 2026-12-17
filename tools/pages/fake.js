// A pretend Rust side, for drawing the app's pages on the NAS (tools/nas-show-pages.sh). It stands in for
// window.__TAURI__ and answers the commands with a made-up library, in the shapes the real ones have.
"use strict";
(() => {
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
    id: `al-${n}`, name: NAMES[n % 10], artist: ARTISTS[n % 5], artist_id: `ar-${n % 5}`, year: 1994 + (n * 3) % 30, songs: 10, seconds: 2400 + n, cover: `c-${n}`,
    loved: n % 5 === 0, facts: { genres: KINDS[n % 5], plays: `${n * 4} plays`, songs: "10 songs", released: `Mar 1${n % 10}, ${1994 + (n * 3) % 30}` },
  });
  const many = (count, make) => Array.from({ length: count }, (unused, n) => make(n));
  const marked = (page) => ({ mark: "m", page });
  let queue = { songs: many(5, song), at: 1, repeat: "off", shuffle: false, then: "stay" };
  const asked = [];
  const answers = {
    about: () => ({ name: "Atlas", version: "0.1.0", system: "macos" }),
    session: () => (location.hash === "#signed-out" ? { signed_in: false, address: "https://music.example.ts.net", user: "someone", why: null, can_retry: false } : { signed_in: true, note: null }),
    albums: ({ from }) => marked({ albums: many(60, (n) => album(n + from)), next: from + 60 }),
    albums_again: () => ({ same: true }),
    album: ({ id }) => marked({ ...album(Number(id.slice(3))), discs: 1, tracks: many(10, song) }),
    artists: () => marked(["A", "B", "C"].map((letter) => ({ letter, artists: many(9, (n) => ({ id: `ar-${n}`, name: `${letter} ${ARTISTS[n % 5]}`, albums: n + 1, cover: `ar-${n}` })) }))),
    artist: () => marked({ id: "ar-1", name: "Tall Houses", albums: many(8, album), groups: [{ kind: "album", label: "Albums", at: [0, 1, 2, 3, 4], newest: [4, 3, 2, 1, 0], oldest: [0, 1, 2, 3, 4], name: [0, 1, 2, 3, 4] }, { kind: "single", label: "Singles", at: [5, 6, 7], newest: [5, 6, 7], oldest: [5, 6, 7], name: [5, 6, 7] }] }),
    search: ({ words }) => marked({ words, artists: [{ id: "ar-1", name: "Tall Houses", albums: 3 }], albums: many(4, album), songs: many(8, song), more: { artists: false, albums: false, songs: false } }),
    songs: ({ from }) => marked({ songs: many(100, (n) => song(n + from)), next: from < 200 ? from + 100 : null, total: 4287 }),
    song_keys: () => Object.fromEntries(many(400, (n) => [`s-${n}`, ["F#m 11A", "C 8B", "Am 8A"][n % 3]])),
    song: ({ id }) => song(Number(id.slice(2))),
    line: () => ({ up: true, why: null, seconds: 10 }),
    queue: () => queue,
    sound_out: () => ({ said: "The engine plays to the Scarlett Solo USB.", wrong: false, chosen: null, devices: [{ name: "Scarlett Solo USB", said: "Scarlett Solo USB. At 44.1 kHz now. Offers 44.1, 48, 88.2, 96, 176.4 and 192.", chosen: false }, { name: "MacBook Pro Speakers", said: "MacBook Pro Speakers, the system's default. At 48 kHz now.", chosen: false }], lines: ["sound out: 2 devices"] }),
    engine_state: () => ({ state: "idle", upto: 0, lines: [] }),
    ...(window.FAKE_MORE ? window.FAKE_MORE({ many, marked, song, album }) : {}),
  };
  window.FAKE_ASKED = asked;
  const listeners = {};
  window.FAKE_EMIT = (name, payload) => (listeners[name] || []).forEach((hear) => hear({ payload }));
  window.__TAURI__ = {
    core: {
      invoke: async (name, args) => {
        asked.push([name, args]);
        if (!answers[name]) {
          if (/^(queue_|engine_|love)/.test(name)) {
            return queue;
          }
          throw `The pretend Rust side has no "${name}".`;
        }
        return answers[name](args || {});
      },
    },
    event: { listen: async (name, hear) => (listeners[name] = listeners[name] || []).push(hear) },
  };
})();
