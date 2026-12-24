'use strict';
/* Atlas on the NAS: reads the real library and Doctor's findings, puts them in the shapes the app uses
   (the same shapes sample.js makes for the claude.ai copy), then loads the rest of the app.

   GET api/lib columns (server/atlas.py, lib_rows and build_lib):
     albums  [key, title, artist, artistId, year, fam, added (unix), format, cover file, release mbid,
              credits [[name, role, personId]], accent, type, navidrome id, last played (unix, 0 = never),
              disambiguation, English title, animated cover (1 or 0)]
     tracks  [key, title, albumKey, artistId (null = the album's), artist (null = the album's), n, seconds, plays, bpm,
              disc, [x, y, z] or null (no spot on the sound map yet), English title]
     artists [id, name, fam, songs, plays, picture, own album keys, English name]
     people  [id, name, {role: songs}, album keys, songs, {artistId: songs}, artistId (same person), top role, family, photo]
     topMissing [rank, artist, title, album, artistId]
     listensN how many listens GET api/listens has
   GET api/listens: {dt[] (gaps between timestamps: add them up), ti[] (index into tracks or -1), to[] (index into
     outside or -1), outside [[title, artist, album]]}. It is most of the weight, so the first page doesn't wait for
     it: only Home, Stats and History do (A.pages.*.needs = 'listens'); window.ATLAS_LISTENS (asked for on first read) says
     when it's in. Other pages fetch it once their covers are in.
   GET /doctor/api/state is turned into S.doctor by toDoctor() below. */
(function () {
  window.ATLAS_LIVE = true;
  const DOC = '/doctor';
  const ROLE_FAMILY = { Producer: 'production', 'Executive producer': 'production', Arranger: 'production', Programming: 'production',
    Mixer: 'engineering', Engineer: 'engineering', Mastering: 'engineering', Recording: 'engineering',
    Performer: 'performance', Vocals: 'performance', Composer: 'writing', Lyricist: 'writing', Writer: 'writing' };

  const hash = (s) => { let h = 2166136261; for (const c of String(s)) { h ^= c.codePointAt(0); h = Math.imul(h, 16777619); } return h >>> 0; };
  const unit = (h) => (h % 100000) / 100000;
  const gaussOf = (h) => { const u = Math.max(1e-6, unit(h)), v = unit(Math.imul(h, 2654435761) >>> 0); return Math.sqrt(-2 * Math.log(u)) * Math.cos(2 * Math.PI * v); };
  // "Hip-Hop & Rap" -> "Hip-hop & rap"; R&B stays R&B
  const sentence = (s) => String(s).split(' ').map((w, i) => (/^[A-Z&]{2,}$/.test(w) ? w : i === 0 ? w.charAt(0) + w.slice(1).toLowerCase() : w.toLowerCase())).join(' ');
  const mb = (n) => (n >= 1e9 ? (n / 1e9).toFixed(1) + ' GB' : n >= 1e6 ? Math.round(n / 1e6) + ' MB' : n >= 1e3 ? Math.round(n / 1e3) + ' KB' : (n || 0) + ' B');

  /* ---------------------------------------------------------------- the library */
  function expandLib(lib, wants) {
    const FAMILIES = (lib.families || []).map(([n, c]) => [sentence(n), c]);
    while (FAMILIES.length < 9) FAMILIES.push(['Other', '#8A929C']);
    const albums = [], tracks = [], byAlbum = {};
    lib.albums.forEach((r, i) => {
      const a = { key: r[0], n: i + 1, title: r[1], artist: r[2], artistId: r[3] || 'ar-' + hash(r[2]).toString(36), year: r[4] || 0, fam: r[5] ?? 8,
        added: r[6] || 0, format: r[7] || '', cover: r[8] || null, mb: r[9] || '', credits: r[10] || [], accent: r[11] || '', type: r[12] || '',
        nd: r[13] || '', last: r[14] || 0, dis: r[15] || '', en: r[16] || '', live: r[17] || 0, tracks: [], plays: 0, len: 0 };
      albums.push(a); byAlbum[a.key] = a;
    });
    // songs without a spot on the sound map sit near their album, or near their genre's region of the sky
    const famCenter = FAMILIES.map((_, i) => {
      const ang = (i / FAMILIES.length) * Math.PI * 2 + 0.4, r = 0.48 + (i % 3) * 0.12;
      return [Math.cos(ang) * r, (i % 2 ? 0.18 : -0.12), Math.sin(ang) * r];
    });
    const placed = {};
    for (const r of lib.tracks) if (r[10]) { const p = placed[r[2]] || (placed[r[2]] = [0, 0, 0, 0]); p[0] += r[10][0]; p[1] += r[10][1]; p[2] += r[10][2]; p[3]++; }
    for (const r of lib.tracks) {
      const a = byAlbum[r[2]]; if (!a) continue;
      let g = r[10];
      if (!g) {
        const p = placed[a.key], h = hash(r[0]);
        if (p) g = [p[0] / p[3] + gaussOf(h) * 0.03, p[1] / p[3] + gaussOf(h ^ 7) * 0.03, p[2] / p[3] + gaussOf(h ^ 13) * 0.03];
        else {
          const c = famCenter[a.fam] || famCenter[8], ha = hash(a.key);
          g = [c[0] + gaussOf(ha) * 0.16 + gaussOf(h) * 0.07, c[1] + gaussOf(ha ^ 3) * 0.14 + gaussOf(h ^ 5) * 0.06, c[2] + gaussOf(ha ^ 9) * 0.16 + gaussOf(h ^ 11) * 0.07];
        }
      }
      const t = { key: r[0], title: r[1], album: a.key, artistId: r[3] || a.artistId, artist: r[4] || a.artist, n: r[5] || a.tracks.length + 1,
        len: r[6] || 0, fam: a.fam, plays: r[7] || 0, bpm: r[8] || 0, year: a.year, disc: r[9] || 1, g, en: r[11] || '' };
      tracks.push(t); a.tracks.push(t.key); a.plays += t.plays; a.len += t.len;
    }
    const artists = lib.artists.map((r) => ({ id: r[0], name: r[1], fam: r[2] ?? 8, tracks: r[3] || 0, plays: r[4] || 0, picture: r[5], albums: (r[6] || []).filter((k) => byAlbum[k]), en: r[7] || '' }));
    const haveArtist = new Set(artists.map((a) => a.id));
    for (const a of albums) if (!haveArtist.has(a.artistId)) { haveArtist.add(a.artistId); artists.push({ id: a.artistId, name: a.artist, fam: a.fam, tracks: a.tracks.length, plays: a.plays, albums: [a.key] }); }
    const people = lib.people.map((r) => {
      const roles = r[2] || {}, top = r[7] || Object.entries(roles).sort((x, y) => y[1] - x[1])[0]?.[0] || 'Credit';
      return { id: r[0], name: r[1], roles, albums: (r[3] || []).filter((k) => byAlbum[k]), tracks: r[4] || 0, artists: r[5] || {},
        artistId: r[6] && haveArtist.has(r[6]) ? r[6] : undefined, topRole: top, family: r[8] || ROLE_FAMILY[top] || 'production', photo: r[9] };
    });
    const listens = { ts: [], ti: [], to: [], outside: [], user: lib.user || '', n: lib.listensN || 0, ready: false };
    const topMissing = (lib.topMissing || []).map(([rank, artist, title, album, artistId]) => ({ rank, artist, title, album, artistId: artistId || null }));
    let seed = 20261201;
    const rng = () => { seed |= 0; seed = seed + 0x6D2B79F5 | 0; let t = Math.imul(seed ^ seed >>> 15, 1 | seed); t = t + Math.imul(t ^ t >>> 7, 61 | t) ^ t; return ((t ^ t >>> 14) >>> 0) / 4294967296; };
    return { FAMILIES, ROLE_FAMILY, albums, tracks, artists, people, listens, wants: (wants || []).map(wantIn), topMissing,
      catalog: [], now: lib.now || Math.floor(Date.now() / 1000), rng, live: true, counts: lib.counts, generated: lib.generated, hasMap: lib.map };
  }
  const wantIn = (w) => Object.assign({}, w, { status: w.have ? 'got' : 'wanted' });

  /* ---------------------------------------------------------------- Doctor */
  function quality(x) {
    if (!x) return '';
    const f = (x.formats || [])[0] || '';
    return x.bitdepth && x.samplerate ? `${f} ${x.bitdepth}/${Math.round(x.samplerate / 100) / 10}` : f;
  }
  // An album Doctor knows but Atlas's last build hasn't seen yet still gets an entry, so nothing is hidden.
  // (It is kept apart from the Library: it is either newer than Atlas's last build or no longer in beets.)
  function stubAlbum(S, key, x, gone) {
    const a = { key, n: 0, title: x?.title || (gone ? 'An album no longer in beets' : 'Unknown album'), artist: x?.artist || '', year: x?.year || 0,
      artistId: null, fam: 8, added: x?.added || 0, format: quality(x), cover: null, credits: [],
      tracks: [], plays: 0, len: x?.length || 0, stub: true, gone: !!gone };
    (S.extraAlbums || (S.extraAlbums = [])).push(a);
    return a;
  }
  function toDoctor(st, S, byKey) {
    const albumKey = (id, fallback) => {
      if (id == null) return null;
      const k = 'a' + id;
      if (!byKey[k]) {
        const x = st.albums?.[id] || st.albums?.[String(id)];
        byKey[k] = stubAlbum(S, k, x || fallback, !x);
      }
      return k;
    };
    const info = (id) => st.albums?.[id] || st.albums?.[String(id)] || {};
    const run = st.run || {};
    const D = {
      version: st.version, live: true, generated: st.generated,
      run: { finished: run.finished || 0, took: run.took || 0, files: run.files || 0, checked: run.checked || 0, next: run.next || '', nd: run.nd || '',
        running: !!run.running, progress: run.progress || '', error: run.error || '' },
      damaged: [], dupes: [], trackDupes: [], incomplete: [], missing: [], nocover: [], orphans: [], leftovers: [], other: [],
      navidrome: { status: '', last: '', pending: 0, ghosts: [] }, trash: [], backlog: [], fixed: [],
      intake: { status: '', files: 0, held: [], passed: [], stuck: [] },
    };
    for (const f of st.findings || []) {
      const k = albumKey(f.album);
      for (const x of f.found || []) {
        if (x.kind === 'decode' || x.kind === 'short') {
          for (const it of x.items || []) D.damaged.push({ album: k, track: it.track || 0, id: it.id, title: it.title || 'Track ' + (it.track || '?'),
            kind: it.check === 'short' || x.kind === 'short' ? 'short' : 'bad', detail: it.detail || x.label });
        } else if (x.kind === 'cover') D.nocover.push(k);
        else D.other.push({ album: k, kind: x.kind, label: x.label, items: x.items || [] });
      }
    }
    for (const g of st.dupes || []) {
      D.dupes.push({ key: g.key, why: g.why || [], fill: g.fill || 0, lost: g.lost || [], albums: (g.albums || []).map((id) => {
        const x = info(id);
        return { album: albumKey(id), id, folder: x.folder || '', tracks: x.tracks || 0, quality: quality(x), size: mb(x.size), keep: id === g.keep,
          gain: g.fills ? g.fills[id] ?? g.fills[String(id)] ?? 0 : id === g.keep ? g.fill || 0 : 0,
          lack: (g.lack && (g.lack[id] || g.lack[String(id)])) || [] };
      }) });
    }
    for (const g of st.trackDupes || []) {
      const it = g.items || [];
      D.trackDupes.push({ key: g.key, title: it[0]?.title || '', artist: it[0]?.artist || '', sameFile: g.sameFile,
        items: it.map((i) => [info(i.album).title || (byKey['a' + i.album]?.title) || 'Single', mb(i.size), i.id, i.path]) });
    }
    for (const x of st.incomplete || []) {
      const titles = x.titles && x.titles.length ? x.titles : (x.missing || []).map((n) => 'Track ' + n);
      D.incomplete.push({ album: albumKey(x.album), have: x.have || 0, of: x.of || 0, missing: titles });
    }
    D.missing = (st.missing || []).map((i) => ({ id: i.id, title: i.title || i.path, artist: i.artist || '', album: info(i.album).title || '', path: i.path || '' }));
    D.orphans = (st.orphans || []).map((o) => ({ path: o.path, files: o.files || 0, size: mb(o.size), kind: 'folder' }))
      .concat((st.stray || []).map((o) => ({ path: o.path, size: mb(o.size), kind: 'stray' })));
    D.leftovers = (st.leftovers || []).map((l) => ({ path: l.path, files: l.files || [] }));
    const nd = st.navidrome || {};
    D.navidrome = { on: nd.on, status: nd.status || '', last: nd.last || '', pending: nd.pending || 0, busy: !!nd.busy,
      ghosts: (nd.missing || []).map((m) => ({ id: m.id, artist: m.artist || '', title: m.title || '', album: m.album || '', path: m.path || '', since: m.updated || '' })) };
    D.trash = ((st.trash || {}).batches || []).map((b) => ({ name: b.name, size: mb(b.size) }));
    for (const r of st.reports || []) {
      const k = albumKey(r.album, { title: r.title, artist: r.artist });
      if (r.status === 'open') D.backlog.push({ id: r.id, album: k, kinds: r.kinds || [], note: r.note || '', created: r.created || 0, from: r.from || 'doctor' });
      else if (r.status === 'fixed') D.fixed.push({ album: k, kinds: r.kinds || [], fixed: r.fixed || r.updated || 0, fine: !!r.fine });
    }
    const ik = st.intake || {};
    D.intake = { status: ik.busy ? 'Checking a download now.' : ik.waiting ? `${ik.waiting} waiting to settle.` : 'Watching for new downloads from slskd.',
      files: ik.checked || 0, held: (ik.held || []).map((h) => Object.assign({}, h, { id: String(h.id) })), passed: ik.passed || [],
      stuck: (ik.stuck || []).map((x) => Object.assign({}, x, { size: mb(x.size) })) };
    D.problemFiles = D.damaged.map((d) => Object.assign({ fid: 'f' + d.id }, d));
    // English names Doctor found (Doctor 2.18), as suggestions: [name, source] for the album and per song key
    const en = st.english || {};
    D.english = { running: !!en.running, run: en.run || 0,
      albums: (en.albums || []).map((x) => ({ album: albumKey(x.album), name: x.name || null, tracks: x.tracks || {} })) };
    D.atlasReachable = st.atlasReachable;
    return D;
  }
  const emptyDoctor = (why) => ({ version: '', live: true, offline: why, run: { finished: 0, took: 0, files: 0, checked: 0, next: '', nd: '' },
    damaged: [], dupes: [], trackDupes: [], incomplete: [], missing: [], nocover: [], orphans: [], leftovers: [], other: [],
    navidrome: { status: '', last: '', pending: 0, ghosts: [] }, trash: [], backlog: [], fixed: [], intake: { status: '', files: 0, held: [], passed: [], stuck: [] }, problemFiles: [] });

  /* ---------------------------------------------------------------- start */
  // cache: 'no-cache' keeps a copy and asks again with its ETag: Atlas answers 304 when nothing changed (the library
  // and the listens only change with a build or a ListenBrainz sync).
  const getJSON = (url, cache = 'no-store') => fetch(url, { credentials: 'same-origin', cache }).then((r) => {
    if (!r.ok) return r.json().catch(() => ({})).then((j) => { throw Object.assign(new Error(j.error || 'HTTP ' + r.status), { status: r.status }); });
    return r.json();
  });
  window.AtlasReal = { toDoctor, emptyDoctor, getJSON, DOC, mb };

  function fail(msg) {
    const el = document.querySelector('.boot__msg');
    if (el) el.textContent = msg;
  }
  const V = document.currentScript?.src.split('?')[1] || '';
  const SCRIPTS = ['core', 'api', 'doctor', 'sky', 'wish', 'lab', 'pages', 'stats', 'history', 'connections', 'inbox', 'soulseek', 'playlists', 'lyrics', 'videos', 'main'];
  // fetch the scripts while the library comes in (they run once it's here)
  for (const n of SCRIPTS) {
    const l = document.createElement('link');
    l.rel = 'preload'; l.as = 'script'; l.href = `js/${n}.js${V ? '?' + V : ''}`;
    document.head.appendChild(l);
  }
  function loadScripts() {
    for (const n of SCRIPTS) {
      const s = document.createElement('script');
      s.src = `js/${n}.js${V ? '?' + V : ''}`; s.async = false;
      document.body.appendChild(s);
    }
  }
  // The listening history: Home, Stats and History need it to draw, so a link to them asks for it now, beside the library.
  // Any other page asks once its own covers are in: on a slow phone the 1.3 MB would otherwise share the line with them.
  let rawListens = null;
  const askListens = () => rawListens || (rawListens = getJSON('api/listens', 'no-cache').catch((e) => ({ _error: e })));
  const firstPage = decodeURIComponent(location.hash.replace(/^#/, '')).split('-')[0] || 'home';
  if (['home', 'lab', 'stats', 'history'].includes(firstPage)) askListens();
  function askWhenSettled() {
    const t0 = Date.now();
    const tick = () => {
      if (rawListens) return;
      const seen = [...document.querySelectorAll('#main img')].filter((i) => { const r = i.getBoundingClientRect(); return r.bottom > 0 && r.top < innerHeight; });
      if (Date.now() - t0 > 8000 || (document.querySelector('#main .page:not(.boot)') && seen.every((i) => i.complete))) {
        (window.requestIdleCallback || setTimeout)(() => void window.ATLAS_LISTENS, { timeout: 1500 });
      } else setTimeout(tick, 400);
    };
    setTimeout(tick, 600);
  }
  function addListens(L, got) {
    if (got && !got._error) {
      const ts = new Array(got.dt.length);
      let t = 0;
      for (let i = 0; i < ts.length; i++) { t += got.dt[i]; ts[i] = t; }
      Object.assign(L, { ts, ti: got.ti || [], to: got.to || [], outside: (got.outside || []).map(([title, artist, album]) => ({ title, artist, album })) });
    } else L.error = String(got?._error?.message || 'no answer');
    L.ready = true;
    return L;
  }
  const started = Date.now();
  Promise.all([
    getJSON('api/lib', 'no-cache'),
    getJSON(DOC + '/api/state').catch((e) => ({ _error: e })),
    getJSON('api/wants').catch(() => ({ items: [] })),
  ]).then(([lib, st, wants]) => {
    const S = expandLib(lib, wants.items);
    S.dc = wants.deepcrate || null;
    const byKey = Object.fromEntries(S.albums.map((a) => [a.key, a]));
    S.doctor = st._error ? emptyDoctor(st._error.message) : toDoctor(st, S, byKey);
    window.ATLAS_TOKEN = st._error ? '' : st.token;
    S.inboxCount = st.inbox ? st.inbox.count : null;
    window.SAMPLE = S;
    let listensReady = null;   // asked for on first use: core.js reads it when a page needs the listens
    Object.defineProperty(window, 'ATLAS_LISTENS', { configurable: true, get: () => listensReady || (listensReady = askListens().then((got) => addListens(S.listens, got))) });
    window.ATLAS_LOAD_MS = Date.now() - started;
    loadScripts();
    askWhenSettled();
  }).catch((e) => {
    fail(e.status === 503 ? 'Atlas hasn’t built your library yet. It appears after the first build; this page checks again in a minute.'
      : 'Atlas couldn’t load your library (' + String(e.message || e) + '). It tries again in a minute.');
    setTimeout(() => location.reload(), 60000);
  });
})();
