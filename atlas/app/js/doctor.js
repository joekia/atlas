'use strict';
/* Doctor inside Atlas: the problem model (shared with the home page and the menu) and every
   Doctor page. In the prototype the buttons change the sample library in memory; on the NAS each
   one calls Doctor's API, which does the real work from its own container. */
(function () {
  const A = window.Atlas, db = A.db, S = db.S, D = S.doctor, esc = A.esc;

  /* ---------------------------------------------------------------- a tiny event bus */
  const subs = {};
  A.on = (ev, fn) => { (subs[ev] || (subs[ev] = new Set())).add(fn); return () => subs[ev].delete(fn); };
  A.emit = (ev, data) => subs[ev]?.forEach((fn) => { try { fn(data); } catch (e) { console.error(e); } });

  /* ---------------------------------------------------------------- the wishlist */
  let wseq = 100;
  // On the NAS every change goes to Atlas's wishlist file at once; the page changes first and puts itself back if Atlas says no.
  const WANT_FIELDS = ['kind', 'artist', 'title', 'album', 'type', 'why', 'year', 'mbid', 'note', 'ref', 'source', 'hold', 'typed', 'link'];
  const saveWant = (item) => {
    const body = { action: 'add' };
    for (const k of WANT_FIELDS) if (item[k] != null && item[k] !== '') body[k] = String(item[k]);
    if (body.type) body.type = body.type.toLowerCase().split(' ')[0];
    return A.api.wants(body).then((r) => {
      if (r.already && S.wants.some((x) => x !== item && x.id === r.item?.id)) { const i = S.wants.indexOf(item); if (i >= 0) S.wants.splice(i, 1); A.emit('wants'); }
      else if (r.item) { Object.assign(item, r.item, { status: item.status }); A.emit('wants'); }
      return item;
    });
  };
  A.want = {
    all: () => S.wants,
    open: () => S.wants.filter((w) => w.status === 'wanted'),
    find: (artist, title) => S.wants.find((w) => w.status === 'wanted' && A.fold(w.artist) === A.fold(artist) && A.fold(w.title) === A.fold(title)),
    add(w) {
      const item = Object.assign({ id: 'w' + ++wseq, kind: 'album', source: 'manual', added: new Date().toISOString(), status: 'wanted' }, w);
      S.wants.unshift(item); A.emit('wants');
      if (A.live) item._p = saveWant(item).catch((e) => { const i = S.wants.indexOf(item); if (i >= 0) S.wants.splice(i, 1); A.emit('wants'); A.fail(e, 'Couldn’t add it to the wishlist'); });
      return item;
    },
    remove(id) {
      const i = S.wants.findIndex((w) => w.id === id); if (i < 0) return () => {};
      const [w] = S.wants.splice(i, 1); A.emit('wants');
      if (A.live) (w._p || Promise.resolve()).then(() => A.api.wants({ action: 'remove', id: w.id })).catch((e) => { S.wants.splice(i, 0, w); A.emit('wants'); A.fail(e, 'Couldn’t take it off the wishlist'); });
      return () => { S.wants.splice(i, 0, w); A.emit('wants'); if (A.live) w._p = saveWant(w).catch((e) => A.fail(e)); };
    },
    reload() {
      if (!A.live) return Promise.resolve();
      return window.AtlasReal.getJSON('api/wants').then((j) => {
        S.dc = j.deepcrate || S.dc || null;
        const mine = S.wants.filter((w) => w.status === 'got' || String(w.id).startsWith('w'));
        S.wants.splice(0, S.wants.length, ...(j.items || []).map((w) => Object.assign({}, w, { status: w.have ? 'got' : 'wanted' })),
          ...mine.filter((m) => !(j.items || []).some((w) => w.id === m.id)));
        A.emit('wants');
      }).catch(() => {});
    },
    retry(id) {
      if (!A.live) return Promise.resolve();
      return A.api.wants({ action: 'retry', id }).then((r) => { A.toast(r.msg || 'Asked deepcrate to try again'); return A.want.reload(); });
    },
    // Keep one item from deepcrate (yours to find) or let it go there again.
    hold(id, on = true) {
      const w = S.wants.find((x) => x.id === id); if (!w) return;
      w.hold = on; if (on && !(w.dl && w.dl.finished)) delete w.dl;
      A.emit('wants');
      if (A.live) w._p = (w._p || Promise.resolve()).then(() => A.api.wants({ action: 'hold', id: w.id, on })).then(() => A.want.reload()).catch((e) => { w.hold = !on; A.emit('wants'); A.fail(e, 'Couldn’t change it'); });
    },
    // The switch at the top of the Wishlist page: off, nothing goes to deepcrate and what it hasn't finished comes back.
    pause(off) {
      S.dc = Object.assign({}, S.dc, { paused: off }); A.emit('wants');
      if (A.live) A.api.wants({ action: 'deepcrate', on: !off }).then(() => A.want.reload()).catch((e) => { S.dc.paused = !off; A.emit('wants'); A.fail(e, 'Couldn’t switch deepcrate'); });
    },
    // Added as typed: Atlas looks for it on MusicBrainz and keeps up to three matches on the item (w.match.options,
    // server typed_loop). Use one: the item takes its ID, title, artist and album (Undo puts the typed words back).
    typed: (w) => !w.mbid && w.why !== 'replace' && !!(w.typed || w.note === 'Added as typed'),
    match(id, mbid) {
      const w = S.wants.find((x) => x.id === id); if (!w) return Promise.resolve();
      const o = (w.match?.options || []).find((x) => x.mbid === mbid); if (!o) return Promise.resolve();
      const was = { artist: w.artist, title: w.title };
      if (!A.live) { Object.assign(w, { artist: o.artist, title: o.title, album: o.album || '', year: o.year || '', mbid: o.mbid, note: 'Matched on MusicBrainz', typed: false, was }); w.match.chosen = mbid; A.emit('wants'); return Promise.resolve(w); }
      return A.api.wants({ action: 'match', id, mbid }).then((r) => A.want.reload().then(() => r), (e) => { A.fail(e, 'Couldn’t use that match'); throw e; });
    },
    unmatch(id) {
      const w = S.wants.find((x) => x.id === id); if (!w) return Promise.resolve();
      if (!A.live) { Object.assign(w, w.was || {}, { mbid: '', album: '', year: '', note: 'Added as typed', typed: true }); delete w.was; delete w.match.chosen; A.emit('wants'); return Promise.resolve(); }
      return A.api.wants({ action: 'unmatch', id }).then(() => A.want.reload(), (e) => A.fail(e, 'Couldn’t undo it'));
    },
    nomatch(id) {
      const w = S.wants.find((x) => x.id === id); if (!w) return;
      const m = w.match; w.match = { no: true }; A.emit('wants');
      if (A.live) A.api.wants({ action: 'nomatch', id }).then(() => A.want.reload()).catch((e) => { w.match = m; A.emit('wants'); A.fail(e, 'Couldn’t change it'); });
    },
    got(id, on = true) {
      const w = S.wants.find((x) => x.id === id); if (!w) return;
      w.status = on ? 'got' : 'wanted'; A.emit('wants');
      if (A.live) w._p = (w._p || Promise.resolve()).then(() => (on ? A.api.wants({ action: 'remove', id: w.id }) : saveWant(w))).catch((e) => A.fail(e));
    },
  };
  // Where a wishlist item's download stands (Atlas's wishlist sends the words; {when} is filled in here).
  A.dlText = (d) => String(d.label || '').replace('{when}', d.at ? A.when(d.at) : '').trim();
  A.wantLabel = (w) => ({ manual: 'Added by you', discography: 'From the discography', stats: 'From your listening', 'top-songs': 'From top songs', doctor: 'Clean copy from Doctor', musicbrainz: 'From MusicBrainz', playlists: 'From a playlist', releases: 'From new releases', quickadd: 'From quick add' }[w.source] || 'Added by you');

  /* ---------------------------------------------------------------- the problem model */
  const done = new Set();         // resolved issue ids
  const fine = new Set();         // albums marked as fine
  const fixedLog = D.fixed.map((f) => ({ album: f.album, what: !A.live ? 'Cover replaced' : f.fine ? 'Marked as fine' : 'Report fixed', when: f.fixed }));
  const KINDS = A.live ? {
    decode: 'Skips or cuts out', short: 'Shorter than it should be', missing: 'Missing songs', cover: 'No cover', badcover: 'Wrong cover',
    order: 'Wrong track order', titles: 'Wrong titles or tags', split: 'Shows as two albums', other: 'Something else',
  } : {
    decode: 'Skips or cuts out', badcover: 'Wrong cover', cover: 'No cover', missing: 'Missing songs',
    titles: 'Wrong titles or tags', split: 'Shows as two albums', dupe: 'Duplicate', other: 'Something else',
  };
  const OTHER = { order: 'Track numbers are off', ndorder: 'Navidrome plays it in a different order', split: 'Shows as more than one album',
    ndmissing: 'Not in Navidrome yet' };

  function albumIssues() {
    const out = [];
    D.damaged.forEach((d) => out.push({ id: `dmg:${d.album}:${d.track}`, kind: 'damaged', album: d.album, d }));
    D.dupes.forEach((g) => { const keep = g.albums.find((a) => a.keep && a.album) || g.albums.find((a) => a.album); if (keep) out.push({ id: 'dupe:' + g.key, kind: 'dupe', album: keep.album, g }); });
    (D.other || []).forEach((o) => out.push({ id: `oth:${o.album}:${o.kind}`, kind: 'other', album: o.album, o }));
    D.incomplete.forEach((x) => out.push({ id: 'inc:' + x.album, kind: 'incomplete', album: x.album, x }));
    D.nocover.forEach((k) => out.push({ id: 'cov:' + k, kind: 'nocover', album: k }));
    D.backlog.forEach((b) => out.push({ id: 'rep:' + b.id, kind: 'report', album: b.album, b }));
    return out.filter((i) => !done.has(i.id) && !fine.has(i.album));
  }
  const trackTitle = (albumKey, n, d) => d?.title || db.track[db.album[albumKey]?.tracks[n - 1]]?.title || 'Track ' + n;
  function summaryParts(key) {
    const is = albumIssues().filter((i) => i.album === key), parts = [];
    const dmg = is.filter((i) => i.kind === 'damaged');
    if (dmg.length === 1) parts.push(`Track ${dmg[0].d.track} ${dmg[0].d.detail.charAt(0).toLowerCase() + dmg[0].d.detail.slice(1)}`);
    else if (dmg.length > 1) parts.push(`${dmg.length} songs skip or cut out`);
    const dupe = is.find((i) => i.kind === 'dupe');
    if (dupe) { const o = dupe.g.albums.find((a) => !a.keep); parts.push(`A second copy is in the library (${(o && (o.title || o.folder.split('/').pop())) || 'another edition'})`); }
    const inc = is.find((i) => i.kind === 'incomplete');
    if (inc) parts.push(`Missing ${inc.x.of - inc.x.have} of ${inc.x.of} songs`);
    if (is.some((i) => i.kind === 'nocover')) parts.push('No cover art');
    is.filter((i) => i.kind === 'other').forEach((i) => parts.push(OTHER[i.o.kind] || i.o.label));
    is.filter((i) => i.kind === 'report').forEach((i) => parts.push(`Your report: “${i.b.note || i.b.kinds.map((k) => KINDS[k] || k).join(', ')}”`));
    return parts;
  }
  function pillsFor(key) {
    const is = albumIssues().filter((i) => i.album === key), out = [];
    const dmg = is.filter((i) => i.kind === 'damaged').length;
    if (dmg) out.push(['bad', dmg === 1 ? '1 song skips' : `${dmg} songs skip`]);
    if (is.some((i) => i.kind === 'dupe')) out.push(['warn', 'Duplicate']);
    const inc = is.find((i) => i.kind === 'incomplete'); if (inc) out.push(['warn', `${inc.x.of - inc.x.have} missing`]);
    if (is.some((i) => i.kind === 'nocover')) out.push(['warn', 'No cover']);
    if (is.some((i) => i.kind === 'other')) out.push(['warn', is.filter((i) => i.kind === 'other').length === 1 ? OTHER[is.find((i) => i.kind === 'other').o.kind] || 'Check' : 'Checks']);
    if (is.some((i) => i.kind === 'report')) out.push(['accent', 'Your report']);
    return out;
  }
  const isOpen = (id) => !done.has(id);

  /* English names Doctor found for titles in another alphabet (Doctor 2.18): MusicBrainz, Apple's catalogue, or how
     the title is read. Suggestions only. One counts while the name it is for is still empty, so a name that was
     saved or typed by hand drops out by itself; Skip is Doctor's ignore key english:<album id>. */
  const FROM = { musicbrainz: 'from MusicBrainz', apple: 'from Apple', reading: 'a reading, not a translation' };
  function englishFor(key) {
    const x = (D.english?.albums || []).find((e) => e.album === key), a = db.album[key];
    if (!x || !a || a.gone || !isOpen('en:' + key)) return null;
    const name = !a.en && x.name ? { name: x.name[0], src: x.name[1] } : null;
    const songs = (a.tracks || []).map((k) => db.track[k]).filter((t) => t && !t.en && x.tracks[t.key])
      .map((t) => ({ t, name: x.tracks[t.key][0], src: x.tracks[t.key][1] }));
    return name || songs.length ? { album: a, name, songs } : null;
  }

  // Doctor calls still running: their issues stay hidden while a fresh copy of Doctor's state comes in.
  const pend = new Set();
  const aidOf = (key) => +String(key).replace(/^a/, '');
  function serverCall(tag, call, onFail) {
    pend.add(tag);
    return call().then((r) => { pend.delete(tag); return r; }, (e) => { pend.delete(tag); onFail?.(); A.fail(e); throw e; });
  }
  A.doc = {
    open: albumIssues,
    english: englishFor, from: (src) => FROM[src] || src,
    englishOpen: () => (D.english?.albums || []).map((e) => englishFor(e.album)).filter(Boolean),
    _settle() {
      for (const id of [...done]) if (![].concat(id).some((x) => pend.has(x))) done.delete(id);
      for (const k of [...fine]) if (!pend.has('fine:' + k)) fine.delete(k);
    },
    issuesFor: (key) => albumIssues().filter((i) => i.album === key),
    byAlbum() {
      const m = new Map();
      for (const i of albumIssues()) { if (!m.has(i.album)) m.set(i.album, { album: db.album[i.album], issues: [] }); m.get(i.album).issues.push(i); }
      return m;
    },
    albumCount: () => new Set(albumIssues().map((i) => i.album)).size,
    summary: (key) => summaryParts(key).join(' · '),
    summaryParts, pillsFor,
    counts() {
      const open = albumIssues(), n = (k) => open.filter((i) => i.kind === k).length;
      return {
        damaged: n('damaged'), dupes: n('dupe'), incomplete: n('incomplete'), covers: n('nocover'), reports: n('report'),
        held: D.intake.held.filter((h) => isOpen('held:' + h.id)).length,
        stuck: A.doc.stuck().filter((x) => x.settled).length,
        missing: D.missing.filter((m, i) => isOpen('miss:' + i)).length,
        orphans: D.orphans.filter((o, i) => isOpen('orph:' + i)).length + D.leftovers.filter((l, i) => isOpen('left:' + i)).length,
        navidrome: D.navidrome.ghosts.filter((g) => isOpen('ghost:' + g.id)).length,
        tracks: D.trackDupes.filter((t, i) => isOpen('tdupe:' + i)).length,
        trash: D.trash.length, english: A.doc.englishOpen().length,
      };
    },
    tiles(all) {
      const c = A.doc.counts();
      const t = [
        ['damaged', c.damaged, 'Damaged songs'], ['dupes', c.dupes, 'Duplicate albums'], ['incomplete', c.incomplete, 'Incomplete albums'],
        ['covers', c.covers, 'No cover'], ['reports', c.reports, 'Your reports'], ['intake', c.held + c.stuck, 'Downloads to sort'],
        ['missing', c.missing, 'Missing files'], ['orphans', c.orphans, 'Not in beets'], ['english', c.english, 'English names to check'],
      ];
      if (all) t.push(['navidrome', c.navidrome, 'Navidrome cleanup'], ['tracks', c.tracks, 'Duplicate songs']);
      return t;
    },
    // Folders slskd never handed on (a file in them was refused or failed), still open here.
    stuck: () => (D.intake.stuck || []).filter((x) => isOpen('stuck:' + x.name)),
    hasCover: (key) => !(D.nocover.includes(key) && isOpen('cov:' + key) && !fine.has(key)),
    cleanWant: (key) => S.wants.find((w) => w.why === 'replace' && w.ref === key && w.status === 'wanted'),
    hasClean: (key) => !!A.doc.cleanWant(key),
    // The clean copy you asked for and where its download is, linking to the wishlist; '' when there isn't one.
    cleanPill(key) {
      const w = A.doc.cleanWant(key); if (!w) return '';
      const warn = w.dl && ['failed', 'gone', 'held', 'lost', 'dropped', 'partial', 'stuck'].includes(w.dl.state);
      return `<a class="pill pill--wrap pill--link ${warn ? 'pill--warn' : 'pill--ok'}" href="#wishlist">Clean copy: ${esc(w.dl ? A.dlText(w.dl) : 'on the wishlist')}</a>`;
    },
    /* Hide an issue now. On the NAS, srv.call() does it for real; srv.undo(result) takes it back.
       Returns the undo for the toast, or null when Doctor can't undo it. */
    resolve(id, what, albumKey, srv) {
      const ids = [].concat(id);
      ids.forEach((x) => done.add(x));
      const log = what && albumKey ? { album: albumKey, what, when: Date.now() / 1000 } : null;
      if (log) fixedLog.unshift(log);
      A.emit('doctor');
      const local = () => { ids.forEach((x) => done.delete(x)); if (log) { const i = fixedLog.indexOf(log); if (i >= 0) fixedLog.splice(i, 1); } A.emit('doctor'); };
      if (!A.live) return local;
      if (!srv) { local(); return null; }
      let res = null;
      const p = serverCall(ids[0], srv.call, local).then((r) => { res = r; if (srv.ok) srv.ok(r); }, () => {});
      return srv.undo ? () => { local(); p.then(() => res && srv.undo(res)).catch((e) => A.fail(e)); } : null;
    },
    /* "It's fine" for the whole album. Doctor also closes your report and takes a clean copy off the wishlist (Atlas
       then tells deepcrate to stop), so the clean copy leaves the list here at once too. */
    markFine(key) {
      const clean = A.doc.cleanWant(key);
      fine.add(key);
      if (clean) { S.wants.splice(S.wants.indexOf(clean), 1); A.emit('wants'); }
      A.emit('doctor');
      const local = () => {
        fine.delete(key);
        if (clean && !S.wants.includes(clean)) { S.wants.unshift(clean); A.emit('wants'); }
        A.emit('doctor');
      };
      if (!A.live) return local;
      let res = null;
      const p = serverCall('fine:' + key, () => A.api.doctor('album_fine', { aid: aidOf(key) }), local).then((r) => { res = r; if (clean) A.want.reload(); }, () => {});
      return () => {
        local();
        p.then(() => res?.undo && A.api.doctor(res.undo.op, { keys: res.undo.keys })).then(() => clean && A.want.reload()).catch((e) => A.fail(e));
      };
    },
    fine(key) {
      const title = db.album[key]?.title || 'the album', clean = A.doc.hasClean(key);
      const undo = A.doc.markFine(key);
      A.toast(clean ? `Marked ${title} as fine and took its clean copy off the wishlist` : `Marked ${title} as fine`, { label: 'Undo', run: undo });
    },
    // A fresh copy of an album that is already in the library (damaged, or with songs missing). hold: his to find, not deepcrate's.
    wantClean(key, hold) {
      const a = db.album[key];
      const ex = S.wants.find((w) => w.why === 'replace' && w.ref === key && w.status === 'wanted');
      if (ex) return { item: ex, existed: true, undo: () => {} };
      const item = A.want.add(Object.assign({ kind: 'album', artist: a.artist, title: a.title, year: a.year ? String(a.year) : '', why: 'replace', ref: key, source: 'doctor', note: 'Clean copy: ' + (summaryParts(key)[0] || 'replace this copy') }, hold ? { hold: true } : null));
      A.emit('doctor');
      return { item, undo: () => { A.want.remove(item.id); A.emit('doctor'); } };
    },
    report({ album, kinds, note }) {
      if (A.live) {
        const had = D.backlog.find((b) => b.album === album);
        const tmp = { id: -Date.now(), album, kinds, note: note || kinds.map((k) => KINDS[k]).join(', '), created: Date.now() / 1000, from: 'atlas' };
        if (!had) D.backlog.unshift(tmp);
        A.emit('doctor');
        const p = A.api.doctor('report_save', { aid: aidOf(album), kind: kinds, note, from: 'atlas' })
          .catch((e) => { const i = D.backlog.indexOf(tmp); if (i >= 0) D.backlog.splice(i, 1); A.emit('doctor'); A.fail(e, 'Doctor didn’t take the report'); });
        if (had) return null;
        return () => p.then(() => A.api.refreshDoctor()).then(() => {
          const b = D.backlog.find((x) => x.album === album);
          return b && A.api.doctor('report_delete', { id: b.id });
        }).catch((e) => A.fail(e));
      }
      const id = Math.max(0, ...D.backlog.map((b) => b.id)) + 1;
      D.backlog.unshift({ id, album, kinds, note: note || kinds.map((k) => KINDS[k]).join(', '), created: Date.now() / 1000, from: 'atlas' });
      A.emit('doctor');
      return () => { const i = D.backlog.findIndex((b) => b.id === id); if (i >= 0) D.backlog.splice(i, 1); A.emit('doctor'); };
    },
    fixed: () => fixedLog,
  };
  A.issueCount = () => A.doc.albumCount();

  /* covers: albums Doctor says have no cover show an empty frame everywhere */
  const NOTE = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M9 18V5l11-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="17" cy="16" r="3"/></svg>';
  A.art = (album, cls = '') => (A.doc.hasCover(album.key) ? A.coverImg(album, cls) : `<span class="blank-cov ${cls}" role="img" aria-label="No cover">${NOTE}</span>`);

  /* ---------------------------------------------------------------- report a problem (sheet) */
  A.openReport = function (albumKey) {
    let album = albumKey ? db.album[albumKey] : null;
    const kinds = new Set();
    const s = A.sheet(`<div class="form" id="rep">
        <div><h2>Report a problem</h2><p class="muted">Doctor looks at it on the next check and tells you what it found.</p></div>
        <div id="repAlbum"></div>
        <fieldset style="border:0;padding:0;margin:0"><legend class="label" style="margin-bottom:10px">What’s wrong?</legend>
          <div class="form__kinds">${Object.entries(KINDS).map(([k, v]) => `<button type="button" class="chip" aria-pressed="false" data-kind="${k}">${v}</button>`).join('')}</div></fieldset>
        <div><label class="label" for="repNote">Anything Doctor should know</label>
          <div class="field field--area"><textarea id="repNote" rows="3" placeholder="For example: track 4 skips at 2:10"></textarea></div></div>
        <div class="row"><button class="btn btn--accent btn--lg" type="button" id="repSend" disabled>Send to Doctor</button><button class="btn btn--quiet" type="button" data-close>Cancel</button></div>
      </div>`, { theme: 'paper', label: 'Report a problem' });
    const root = s.root, slot = root.querySelector('#repAlbum'), send = root.querySelector('#repSend');
    const check = () => { send.disabled = !(album && kinds.size); };
    function showAlbum() {
      if (album) {
        slot.innerHTML = `<div class="drow drow--pick" style="box-shadow:none">${A.art(album, 'cov')}<div class="drow__t"><b>${esc(album.title)}</b><span>${esc(album.artist)}${A.yr(album.year)}</span></div>
          <div class="drow__acts"><button class="btn btn--soft btn--sm" type="button" id="repChange">Change album</button></div></div>`;
        slot.querySelector('#repChange').onclick = () => { album = null; showAlbum(); check(); };
      } else {
        slot.innerHTML = `<label class="label" for="repFind">Album</label><div class="field"><svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="11" cy="11" r="7"/><path d="M20 20l-4-4"/></svg><input id="repFind" type="search" autocomplete="off" placeholder="Find the album"></div><div class="search__res" id="repRes"></div>`;
        const inp = slot.querySelector('#repFind'), res = slot.querySelector('#repRes');
        const list = () => {
          const q = A.fold(inp.value.trim());
          const hits = (q ? db.albums.filter((a) => A.fold(a.title + ' ' + a.artist + ' ' + (a.en || '')).includes(q)) : db.albums.slice().sort((a, b) => b.added - a.added)).slice(0, 6);
          res.innerHTML = hits.map((a) => `<button type="button" class="mbrow" data-k="${a.key}">${A.art(a)}<span class="mbrow__t"><b>${esc(a.title)}</b><span>${esc(a.artist)}${A.yr(a.year)}</span></span></button>`).join('');
        };
        inp.oninput = list; list();
        res.onclick = (e) => { const b = e.target.closest('[data-k]'); if (b) { album = db.album[b.dataset.k]; showAlbum(); check(); } };
        setTimeout(() => inp.focus(), 150);
      }
    }
    showAlbum();
    root.querySelector('.form__kinds').onclick = (e) => {
      const b = e.target.closest('[data-kind]'); if (!b) return;
      const on = b.getAttribute('aria-pressed') !== 'true';
      b.setAttribute('aria-pressed', String(on)); on ? kinds.add(b.dataset.kind) : kinds.delete(b.dataset.kind); check();
    };
    send.onclick = () => {
      const undo = A.doc.report({ album: album.key, kinds: [...kinds], note: root.querySelector('#repNote').value.trim() });
      s.close();
      A.toast(undo ? `Sent to Doctor. ${album.title} is in your reports.` : `Updated your report on ${album.title}.`, undo ? { label: 'Undo', run: undo } : null);
    };
  };

  /* ---------------------------------------------------------------- Doctor pages */
  const TABS = [
    ['', 'Overview'], ['list', 'Everything to fix'], ['reports', 'Your reports'], ['intake', 'Downloads'], ['dupes', 'Duplicates'],
    ['tracks', 'Duplicate songs'], ['incomplete', 'Incomplete'], ['covers', 'No cover'], ['english', 'English names'], ['damaged', 'Damaged audio'],
    ['missing', 'Missing files'], ['orphans', 'Not in beets'], ['navidrome', 'Navidrome'], ['trash', 'Trash'],
  ];
  const tabCount = (id, c) => ({ list: A.doc.albumCount() + c.held + c.stuck + c.missing + c.orphans + c.navidrome + c.tracks, reports: c.reports, intake: c.held + c.stuck, dupes: c.dupes, tracks: c.tracks, incomplete: c.incomplete, covers: c.covers, english: c.english, damaged: c.damaged, missing: c.missing, orphans: c.orphans, navidrome: c.navidrome, trash: c.trash })[id];
  const ICON = {
    check: '<svg viewBox="0 0 24 24"><path d="M5 12.5l4.5 4.5L19 7.5"/></svg>',
    arrow: '<svg viewBox="0 0 24 24"><path d="M5 12h14M13 6l6 6-6 6"/></svg>',
    flag: '<svg viewBox="0 0 24 24"><path d="M5 21V4M5 4h11l-2 4 2 4H5"/></svg>',
    refresh: '<svg viewBox="0 0 24 24"><path d="M20 11a8 8 0 10-2.3 5.7M20 4v7h-7"/></svg>',
  };
  const mins = (s) => (s < 60 ? 'under a minute' : s < 5400 ? `${Math.round(s / 60)} min` : `${Math.round(s / 360) / 10} hours`);
  const pills = (key) => pillsFor(key).map(([c, t]) => `<span class="pill pill--${c}">${esc(t)}</span>`).join('');
  function albumRow(key, { sub, acts, extra = '' } = {}) {
    const a = db.album[key];
    if (a.gone) {
      const b = D.backlog.find((x) => x.album === key);
      return `<article class="drow" data-album="${key}">${A.art(a, 'cov')}
      <div class="drow__t"><b>${esc(a.title)}</b><span>${esc(a.artist)}</span><p class="small muted" style="margin-top:8px">No longer in beets: it was deleted, or imported again as a new album.${b?.note ? ` Your report said “${esc(b.note)}”.` : ''}</p>
        <div class="drow__pills"><span class="pill pill--warn">Not in beets</span></div></div>
      <div class="drow__acts">${b ? `<button class="btn btn--sm" type="button" data-act="rep-done" data-id="${b.id}">It was replaced</button><button class="btn btn--soft btn--sm" type="button" data-act="rep-del" data-id="${b.id}">Delete the report</button>` : ''}</div></article>`;
    }
    return `<article class="drow" data-album="${key}">
      <a href="#doctor-album-${key}" aria-label="Open the fixes for ${esc(a.title)}">${A.art(a, 'cov')}</a>
      <div class="drow__t"><b><a href="#doctor-album-${key}">${esc(a.title)}</a></b><span>${esc(a.artist)}${A.yr(a.year)}</span>
        ${sub ? `<p class="small muted" style="margin-top:8px">${sub}</p>` : ''}<div class="drow__pills">${pills(key)}</div>${extra}</div>
      <div class="drow__acts">${acts ?? defaultActs(key)}</div></article>`;
  }
  const defaultActs = (key) => `<a class="btn btn--sm" href="#doctor-album-${key}">Fix it</a>
    <button class="btn btn--soft btn--sm" type="button" data-act="fine" data-album="${key}">It’s fine</button>
    ${A.doc.cleanPill(key) || `<button class="btn btn--ghost btn--sm" type="button" data-act="clean" data-album="${key}">Get a clean copy</button>`}`;
  const plainRow = (title, sub, acts, pill = '') => `<article class="drow drow--plain"><div class="drow__t"><b>${title}</b><span>${sub}</span>${pill ? `<div class="drow__pills">${pill}</div>` : ''}</div><div class="drow__acts">${acts}</div></article>`;
  const group = (title, sub, body) => `<section class="dgroup"><div class="dgroup__head"><h2>${title}</h2>${sub ? `<p>${sub}</p>` : ''}</div>${body}</section>`;
  const allClear = (what) => `<div class="empty"><b>All clear</b><span>${what}</span></div>`;

  function overview() {
    const n = A.doc.albumCount(), c = A.doc.counts(), r = D.run;
    const tiles = A.doc.tiles(true).map(([tab, v, label]) => `<a class="ctile" href="#doctor-${tab}" ${v ? (tab === 'damaged' || tab === 'intake' ? 'data-hot' : '') : 'data-zero'}><b>${v}</b><span>${label}</span></a>`).join('');
    const fixed = A.doc.fixed().slice(0, 5);
    return `<div class="dhero">
        <div><span class="dhero__n ${n ? '' : 'ok'}">${n}</span><h2>${n === 1 ? 'album needs a fix' : n ? 'albums need a fix' : 'Nothing needs a fix'}</h2>
          <p class="lede" style="margin-top:16px">${D.offline ? `Atlas couldn’t reach Doctor (${esc(D.offline)}). The old Doctor pages are at <a class="link" href="/doctor/">/doctor/</a>.` : r.finished ? `Doctor’s last nightly check was ${A.when(r.finished)}${r.files ? `, across ${A.fmtN(r.files)} songs` : ''}. Every fix below is one tap, and the plain list has all of them.` : 'Doctor hasn’t finished a nightly check yet. Every fix below is one tap.'}</p>
          <div class="acts"><a class="btn btn--lg" href="#doctor-list">Open the full list</a><button class="btn btn--soft btn--lg" type="button" data-act="report">${ICON.flag} Report a problem</button></div></div>
        <div class="status">
          <div class="status__row"><span class="dot" style="--c:${r.error ? 'var(--bad)' : r.running ? 'var(--warn)' : 'var(--ok)'}"></span><div><b>Nightly check</b><span>${r.running ? `Running now${r.progress ? ` (${esc(r.progress)})` : ''}.` : r.finished ? `Finished ${A.when(r.finished)} after ${mins(r.took)}.` : 'Not run yet.'}${r.error ? ` It stopped with an error: ${esc(r.error)}.` : ''} Next one at ${esc(r.next)}.</span></div><button class="btn btn--soft btn--sm" type="button" data-act="checknow" ${r.running ? 'disabled' : ''}>Check now</button></div>
          <div class="status__row"><span class="dot" style="--c:${c.held || c.stuck ? 'var(--warn)' : 'var(--ok)'}"></span><div><b>Downloads</b><span>${esc(D.intake.status)} ${c.held ? `${c.held} held for a look.` : 'Nothing held.'}${c.stuck ? ` ${c.stuck} stuck in slskd.` : ''}</span></div><a class="btn btn--soft btn--sm" href="#doctor-intake">Review</a></div>
          <div class="status__row"><span class="dot" style="--c:${c.navidrome ? 'var(--warn)' : 'var(--ok)'}"></span><div><b>Navidrome</b><span>${c.navidrome ? `${c.navidrome} songs listed that aren’t on disk.` : 'In sync with the library.'}</span></div><a class="btn btn--soft btn--sm" href="#doctor-navidrome">Open</a></div>
          <div class="status__row"><span class="dot"></span><div><b>Trash</b><span>${c.trash ? `${c.trash} items. Only you empty it.` : 'Empty.'}</span></div><a class="btn btn--soft btn--sm" href="#doctor-trash">Open</a></div>
        </div></div>
      <section class="sec"><div class="sec__head"><h2>By problem</h2></div><div class="ctiles ctiles--doc">${tiles}</div></section>
      <section class="sec"><div class="sec__head"><h2>Fixed lately</h2></div>${fixed.length ? `<div class="dlist">${fixed.map((f) => plainRow(esc(db.album[f.album]?.title || 'Album'), `${esc(f.what)} · ${A.when(f.when)}`, `<a class="btn btn--ghost btn--sm" href="#album-${f.album}">Open album</a>`, '<span class="pill pill--ok">Fixed</span>')).join('')}</div>` : allClear('Nothing fixed yet.')}</section>`;
  }

  function list() {
    const m = A.doc.byAlbum(), c = A.doc.counts();
    const albums = [...m.keys()].map((k) => albumRow(k, { sub: esc(A.doc.summary(k)) })).join('');
    const other = [];
    D.intake.held.forEach((h) => isOpen('held:' + h.id) && other.push(plainRow(esc(h.name), `Held from ${h.from}: ${h.bad} of ${h.total} files failed the check`, `<a class="btn btn--sm" href="#doctor-intake">Review</a>`, '<span class="pill pill--warn">Held download</span>')));
    A.doc.stuck().forEach((x) => x.settled && other.push(plainRow(esc(stuckTitle(x)), `Stuck in slskd: ${stuckGot(x)}`, `<a class="btn btn--sm" href="#doctor-intake">Review</a>`, '<span class="pill pill--warn">Stuck download</span>')));
    D.missing.forEach((x, i) => isOpen('miss:' + i) && other.push(plainRow(esc(`${x.title} · ${x.artist}`), `<span class="mono">${esc(x.path)}</span>`, `<button class="btn btn--soft btn--sm" type="button" data-act="miss-remove" data-i="${i}">Remove from library</button>`, '<span class="pill pill--bad">Missing file</span>')));
    D.orphans.forEach((o, i) => isOpen('orph:' + i) && other.push(plainRow(esc(o.path.split('/').pop()), `<span class="mono">${esc(o.path)}</span> · ${o.files ? o.files + ' files, ' : ''}${o.size}`, A.live ? `<a class="btn btn--sm" href="#doctor-orphans">Review</a>` : `<button class="btn btn--sm" type="button" data-act="orph-import" data-i="${i}">Import with beets</button>`, '<span class="pill pill--warn">Not in beets</span>')));
    if (c.navidrome) other.push(plainRow('Navidrome lists songs that aren’t on disk', `${c.navidrome} songs${D.navidrome.ghosts.length ? `, the oldest since ${esc(D.navidrome.ghosts[D.navidrome.ghosts.length - 1].since)}` : ''}`, `<a class="btn btn--sm" href="#doctor-navidrome">Clean up</a>`, '<span class="pill pill--warn">Navidrome</span>'));
    if (c.tracks) other.push(plainRow('The same song is in two places', `${c.tracks} songs, usually a single and its album`, `<a class="btn btn--sm" href="#doctor-tracks">Review</a>`, '<span class="pill pill--warn">Duplicate songs</span>'));
    return group('Albums', `${m.size} albums. Fix, call it fine, or ask for a clean copy.`, m.size ? `<div class="dlist">${albums}</div>` : allClear('No album needs a fix.'))
      + group('Files and downloads', 'Everything that isn’t one album.', other.length ? `<div class="dlist">${other.join('')}</div>` : allClear('Nothing here.'));
  }

  function reports() {
    const open = D.backlog.filter((b) => isOpen('rep:' + b.id) && !fine.has(b.album));
    const rows = open.map((b) => albumRow(b.album, {
      sub: `“${esc(b.note)}” · ${b.from === 'atlas' ? 'From Atlas' : 'From Doctor'} · ${A.when(b.created)}`,
      extra: `<div class="drow__pills">${b.kinds.map((k) => `<span class="pill">${esc(KINDS[k] || k)}</span>`).join('')}</div>`,
      acts: `<a class="btn btn--sm" href="#doctor-album-${b.album}">Fix it</a><button class="btn btn--soft btn--sm" type="button" data-act="rep-done" data-id="${b.id}">Mark as fixed</button><button class="btn btn--ghost btn--sm" type="button" data-act="rep-del" data-id="${b.id}">Delete</button>`,
    }));
    return group('Your reports', 'Problems you told Doctor about, from here or from an album page.', `<div class="row" style="margin-bottom:18px"><button class="btn btn--accent" type="button" data-act="report">${ICON.flag} Report a problem</button></div>` + (rows.length ? `<div class="dlist">${rows.join('')}</div>` : allClear('No open reports.')));
  }

  const stuckTitle = (x) => (x.artist && x.album ? `${x.album} · ${x.artist}` : x.name);
  const stuckGot = (x) => (x.of > x.songs ? `only ${x.songs} of ${x.of} songs came through` : `${x.songs} ${x.songs === 1 ? 'song' : 'songs'}`);
  function intake() {
    const held = D.intake.held.filter((h) => isOpen('held:' + h.id));
    const stuck = A.doc.stuck().map((x) => plainRow(esc(stuckTitle(x)),
      `${stuckGot(x)} · ${esc(x.size)} · ${x.settled ? 'last file' : 'still arriving, last file'} ${A.when(x.changed)} · <span class="mono">${esc(x.name)}</span>`,
      x.settled ? `<button class="btn btn--soft btn--sm" type="button" data-act="stuck-find" data-q="${esc(x.artist && x.album ? x.artist + ' ' + x.album : x.name)}">Find another copy</button><button class="btn btn--sm" type="button" data-act="stuck-send" data-name="${esc(x.name)}">Send on</button><button class="btn btn--bad btn--sm" type="button" data-act="stuck-trash" data-name="${esc(x.name)}">Move to trash</button>` : '',
      x.settled ? '<span class="pill pill--warn">Stuck</span>' : '<span class="pill">Arriving</span>')).join('');
    const h = held.map((x) => `<article class="card card--flat" style="padding:24px"><div class="spread"><div><b style="font-size:1.125rem;font-weight:500">${esc(x.name)}</b><p class="small muted">From ${x.from} ${A.when(x.when)} · ${x.bad} of ${x.total} files failed</p></div><span class="pill pill--warn">Held</span></div>
      <ul class="files" style="margin-top:16px">${x.files.map(([f, why]) => `<li><b>${esc(f)}</b><span>${esc(why)}</span></li>`).join('')}</ul>
      <div class="acts" style="margin-top:18px"><button class="btn btn--sm" type="button" data-act="held-clean" data-id="${x.id}">Get a clean copy</button><button class="btn btn--soft btn--sm" type="button" data-act="held-keep" data-id="${x.id}">Keep anyway</button><button class="btn btn--bad btn--sm" type="button" data-act="held-trash" data-id="${x.id}">Move to trash</button></div></article>`).join('');
    // Doctor's records name the folder (Review); the app calls it the Inbox.
    const went = (to) => (/let it through/.test(to) ? 'you let it into the Inbox' : /^stayed/.test(to) ? 'stayed in the Inbox' : 'went to the Inbox');
    const passed = D.intake.passed.map((p) => plainRow(esc(p.name), `${p.total} files passed · ${went(p.to || '')} ${A.when(p.when)}`, '', '<span class="pill pill--ok">Passed</span>')).join('');
    return group('Held for a look', `${esc(D.intake.status)} Downloads that fail the check wait here instead of reaching the library.`, held.length ? `<div class="dlist">${h}</div>` : allClear('No downloads held.'))
      + group('Stuck in slskd', 'slskd only hands an album on once every file in it downloaded. These had a file refused, fail, or still queued. Send one on and Doctor checks the songs that came through, then it goes to the Inbox with the rest missing. Or move it to the trash and get another copy from the wishlist.', stuck ? `<div class="dlist">${stuck}</div>` : allClear('Nothing stuck. Every download slskd finished was handed on.'))
      + group('Passed lately', 'These went on to beets.', `<div class="dlist">${passed}</div>`);
  }

  const songList = (t) => esc(t.slice(0, 5).join(', ') + (t.length > 5 ? ` and ${t.length - 5} more` : ''));
  const lacks = (x) => x.lack || [];
  const risky = (g) => (g.lost || []).length > 0;
  function dupeCard(g, i) {
    return `<div class="dupe">${g.albums.map((x, j) => `<div class="dupe__side ${x.keep ? 'keep' : ''}">
        <div class="row">${x.album ? A.art(db.album[x.album], 'cov--64') : `<img class="cov cov--64" alt="" src="${A.cover({ key: g.key + j, fam: 6 })}">`}
          <div style="flex:1;min-width:0"><b style="font-weight:500">${esc(x.album ? db.album[x.album].title : x.title)}</b><p class="small muted">${x.keep ? `The copy Doctor would keep${g.fill ? `, with ${g.fill} missing ${g.fill === 1 ? 'song' : 'songs'} moved in from the other` : ''}` : g.albums.length > 2 ? 'Another copy' : 'The other copy'}</p></div></div>
        <dl class="kv"><dt>Folder</dt><dd class="mono">${esc(x.folder)}</dd><dt>Songs</dt><dd>${x.tracks}</dd><dt>Quality</dt><dd>${esc(x.quality)}</dd><dt>Size</dt><dd>${esc(x.size)}</dd></dl>
        ${lacks(x).length ? `<p class="small" style="color:var(--warn);margin-top:8px">Doesn’t have ${lacks(x).length} ${lacks(x).length === 1 ? 'song' : 'songs'} the other copy has: ${songList(lacks(x))}</p>` : ''}
        ${A.live ? `<div class="dupe__acts">${x.gain ? `<button class="btn ${x.keep ? '' : 'btn--soft'} btn--sm" type="button" data-act="dupe-merge" data-g="${g.key}" data-side="${j}">Merge into this one (+${x.gain} ${x.gain === 1 ? 'song' : 'songs'})</button><button class="btn btn--ghost btn--sm" type="button" data-act="dupe-keep" data-g="${g.key}" data-side="${j}">Keep only this one</button>`
          : `<button class="btn ${x.keep ? '' : 'btn--soft'} btn--sm" type="button" data-act="dupe-keep" data-g="${g.key}" data-side="${j}">Keep this one</button>`}</div>`
          : `<button class="btn ${x.keep ? '' : 'btn--soft'} btn--sm" type="button" data-act="dupe-keep" data-g="${g.key}" data-side="${j}">Keep this one</button>`}</div>`).join('')}</div>
      <div class="dupe__foot"><p class="small muted">Why Doctor matched them: ${g.why.join(', ').toLowerCase()}. ${A.live ? (risky(g) ? `Each copy has songs the other doesn’t, so these are different editions. Keeping ${g.albums.length > 2 ? 'all' : 'both'} is usually right; Doctor won’t do this one in “Do all”. ` : g.albums.some((x) => x.gain) ? 'Merge moves the songs only the other copy has into the one you keep. ' : g.albums.every((x) => !lacks(x).length) ? `${g.albums.length > 2 ? 'Every copy has' : 'Both copies have'} the same songs, so there’s nothing to merge. Keep the one you’d rather have. ` : `These are different editions (${g.albums.map((x) => x.tracks).join(' and ')} songs), so their tracks don’t line up one for one and Doctor won’t merge them. Keep one or keep ${g.albums.length > 2 ? 'all' : 'both'}. `) : ''}${g.albums.length > 2 ? 'The other copies go' : 'The other copy goes'} to the trash, not away for good.</p>
        ${A.live ? `<button class="btn btn--ghost btn--sm" type="button" data-act="dupe-both" data-g="${g.key}">They’re different, keep ${g.albums.length > 2 ? 'all' : 'both'}</button>` : ''}</div>`;
  }
  function dupes() {
    const open = D.dupes.filter((g) => isOpen('dupe:' + g.key) && !fine.has((g.albums.find((a) => a.keep && a.album) || g.albums.find((a) => a.album))?.album));
    return group('Duplicate albums', A.live ? 'Two copies of the same album. Keep one or keep both. When they’re the same edition, Doctor can also merge them into one.' : 'Two copies of the same album. Keep one; the other goes to the trash.',
      (A.live && open.filter((g) => !risky(g)).length > 1 ? `<div class="row" style="margin-bottom:16px"><button class="btn btn--soft btn--sm" type="button" data-act="dupe-all">Do all ${open.filter((g) => !risky(g)).length} of Doctor’s suggestions</button><span class="small muted">Keeps the copy marked as Doctor’s pick in each, merging in what it’s missing.${open.some(risky) ? ' Skips the ones where the other copy has songs Doctor’s pick doesn’t.' : ''}</span></div>` : '')
      + (open.length ? open.map((g, i) => `<div class="card card--flat" style="margin-bottom:16px">${dupeCard(g, i)}</div>`).join('') : allClear('No duplicate albums.')));
  }
  function tracks() {
    const rows = D.trackDupes.map((t, i) => isOpen('tdupe:' + i) ? plainRow(esc(`${t.title} · ${t.artist}`), t.items.map(([a, s]) => `${esc(a)} (${s})`).join(' and '),
      A.live ? t.items.map(([a, , id], j) => `<button class="btn btn--soft btn--sm" type="button" data-act="tdupe-trash" data-i="${i}" data-j="${j}">Trash the copy on ${esc(a)}</button>`).join('') + `<button class="btn btn--ghost btn--sm" type="button" data-act="tdupe-both" data-i="${i}">Keep both</button>`
        : `<button class="btn btn--sm" type="button" data-act="tdupe-album" data-i="${i}">Keep the album version</button><button class="btn btn--soft btn--sm" type="button" data-act="tdupe-both" data-i="${i}">Keep both</button>`) : '').join('');
    return group('Duplicate songs', 'The same song in two places, usually a single and the album it’s on.', rows ? `<div class="dlist">${rows}</div>` : allClear('No duplicate songs.'));
  }
  // The songs that are missing can't be asked for one by one (Doctor knows a few of their names at most), so the
  // way to complete an album is a fresh copy of all of it: the same wishlist item as a clean copy.
  const incWant = (k, cls) => (A.doc.hasClean(k) ? A.doc.cleanPill(k) : `<button class="${cls}" type="button" data-act="inc-want" data-album="${k}">Get the whole album</button>`);
  function incomplete() {
    const open = D.incomplete.filter((x) => isOpen('inc:' + x.album) && !fine.has(x.album));
    return group('Incomplete albums', 'Songs MusicBrainz lists that aren’t on disk.', open.length ? `<div class="dlist">${open.map((x) => albumRow(x.album, {
      sub: `Have ${x.have} of ${x.of}. Missing: ${x.missing.map(esc).join(', ')}`,
      acts: `${incWant(x.album, 'btn btn--sm')}<button class="btn btn--soft btn--sm" type="button" data-act="inc-ok" data-album="${x.album}">It’s complete</button>`,
    })).join('')}</div>` : allClear('Every album is complete.'));
  }
  function covers() {
    const open = D.nocover.filter((k) => isOpen('cov:' + k) && !fine.has(k));
    return group('No cover', 'Albums without front art. Pick one from the Cover Art Archive.', open.length ? `<div class="dlist">${open.map((k) => albumRow(k, { acts: `<a class="btn btn--sm" href="#doctor-album-${k}">Find a cover</a><button class="btn btn--soft btn--sm" type="button" data-act="fine" data-album="${k}">It’s fine</button>` })).join('')}</div>` : allClear('Every album has a cover.'));
  }
  function english() {
    const open = A.doc.englishOpen(), e = D.english || {};
    const line = (title, s) => `<li><b>${esc(title)}</b><span>${esc(s.name)} · ${esc(A.doc.from(s.src))}</span></li>`;
    const look = A.live ? `<div class="acts" style="margin:0 0 16px"><button class="btn btn--soft btn--sm" type="button" data-act="en-find"${e.running ? ' disabled' : ''}>${ICON.refresh} ${e.running ? 'Looking now…' : 'Look again'}</button></div>` : '';
    return group('English names', 'For titles in another alphabet. Doctor looks each night on MusicBrainz and in Apple’s catalogue; for Russian, Greek and Korean it falls back to how the title is read. Nothing is written until you use a suggestion; Narjo and Feishin then show it in brackets after the title.',
      look + (open.length ? `<div class="dlist">${open.map((x) => albumRow(x.album.key, {
        extra: `<ul class="files" style="margin-top:12px">${x.name ? line('Album: ' + x.album.title, x.name) : ''}${x.songs.map((s) => line(`${s.t.n}. ${s.t.title}`, s)).join('')}</ul>`,
        acts: `<button class="btn btn--sm" type="button" data-act="en-use" data-album="${x.album.key}">Use ${x.songs.length + (x.name ? 1 : 0) === 1 ? 'it' : 'them'}</button><button class="btn btn--soft btn--sm" type="button" data-act="en-review" data-album="${x.album.key}">Change first</button><button class="btn btn--ghost btn--sm" type="button" data-act="en-skip" data-album="${x.album.key}">Skip</button>`,
      })).join('')}</div>` : allClear(e.running ? 'Doctor is looking now. Names show up here as they come in.' : e.run ? 'No names are waiting for you.' : 'Doctor hasn’t looked yet. It does after tonight’s check.')));
  }
  function damaged() {
    const m = new Map();
    for (const i of albumIssues().filter((x) => x.kind === 'damaged')) { if (!m.has(i.album)) m.set(i.album, []); m.get(i.album).push(i.d); }
    return group('Damaged audio', 'Songs that skip, cut out early or won’t decode. A clean copy is the real fix.', m.size ? `<div class="dlist">${[...m].map(([k, ds]) => albumRow(k, {
      extra: `<ul class="files" style="margin-top:12px">${ds.map((d) => `<li><b>${d.track}. ${esc(trackTitle(k, d.track, d))}</b><span>${esc(d.detail)}</span></li>`).join('')}</ul>`,
      acts: `${A.doc.cleanPill(k) || `<button class="btn btn--sm" type="button" data-act="clean" data-album="${k}">Get a clean copy</button>`}<button class="btn btn--soft btn--sm" type="button" data-act="recheck" data-album="${k}">${ICON.refresh} Check again</button><button class="btn btn--ghost btn--sm" type="button" data-act="fine" data-album="${k}">It’s fine</button>`,
    })).join('')}</div>` : allClear('Every song plays all the way through.'));
  }
  function missing() {
    const rows = D.missing.map((x, i) => isOpen('miss:' + i) ? plainRow(esc(`${x.title} · ${x.artist}`), `${esc(x.album)} · <span class="mono">${esc(x.path)}</span>`,
      `<button class="btn btn--sm" type="button" data-act="miss-want" data-i="${i}">Add to the wishlist</button><button class="btn btn--soft btn--sm" type="button" data-act="miss-remove" data-i="${i}">Remove from library</button>`) : '').join('');
    return group('Missing files', 'beets lists these, but the file is gone from disk.', rows ? `<div class="dlist">${rows}</div>` : allClear('No missing files.'));
  }
  function orphans() {
    const rows = D.orphans.map((o, i) => isOpen('orph:' + i) ? plainRow(esc(o.path.split('/').pop()), `<span class="mono">${esc(o.path)}</span> · ${o.files ? o.files + ' files, ' : ''}${esc(o.size)}`,
      `${A.live ? `<button class="btn btn--soft btn--sm" type="button" data-copy="${esc(o.path)}">Copy the path</button>` : `<button class="btn btn--sm" type="button" data-act="orph-import" data-i="${i}">Import with beets</button>`}<button class="btn btn--bad btn--sm" type="button" data-act="orph-trash" data-i="${i}">Move to trash</button>`) : '').join('');
    const left = D.leftovers.map((l, i) => isOpen('left:' + i) ? plainRow(esc(l.path.split('/').pop()), `<span class="mono">${esc(l.path)}</span> · only ${l.files.join(', ')} left`,
      `<button class="btn btn--bad btn--sm" type="button" data-act="left-trash" data-i="${i}">Move to trash</button>`, '<span class="pill">Leftover folder</span>') : '').join('');
    return group('Not in beets', A.live ? 'Music on disk that beets doesn’t know about, so Atlas and Navidrome can’t see it properly. To keep it, move it to the Inbox and import it there.' : 'Music on disk that beets doesn’t know about, so Atlas and Navidrome can’t see it properly.', (rows || left) ? `<div class="dlist">${rows}${left}</div>` : allClear('Everything on disk is in beets.'));
  }
  function navidrome() {
    const g = D.navidrome.ghosts.filter((x) => isOpen('ghost:' + x.id));
    return `<div class="status" style="margin-bottom:32px"><div class="status__row"><span class="dot" style="--c:${g.length ? 'var(--warn)' : 'var(--ok)'}"></span><div><b>${g.length ? 'Navidrome is out of step' : 'Navidrome is in sync'}</b><span>${D.navidrome.last ? `Last checked ${esc(String(D.navidrome.last))}.` : ''} ${A.live && D.navidrome.status ? esc(D.navidrome.status) : ''} ${g.length ? `${g.length} songs are still listed after their files moved or were replaced.` : ''}</span></div><button class="btn btn--soft btn--sm" type="button" data-act="nd-scan">${ICON.refresh} Scan now</button></div></div>`
      + group('Listed but not on disk', 'Removing them only touches Navidrome’s list. Play counts move to the new copy when there is one.', g.length ? `<div class="row" style="margin-bottom:16px"><button class="btn" type="button" data-act="nd-all">Remove all ${g.length}</button></div><div class="dlist">${g.map((x) => plainRow(esc(`${x.title} · ${x.artist}`), `${esc(x.album)} · since ${x.since} · <span class="mono">${esc(x.path)}</span>`, `<button class="btn btn--soft btn--sm" type="button" data-act="nd-one" data-id="${x.id}">Remove</button>`)).join('')}</div>` : allClear('Nothing to clean up.'));
  }
  function trash() {
    return group('Trash', 'Everything Doctor removes lands here first and stays 14 days. Restore it from the <a class="link" href="#inbox-trash">Inbox → Trash</a>.', D.trash.length ? `<div class="row" style="margin-bottom:16px"><button class="btn btn--bad" type="button" data-act="trash-empty">Empty the trash</button></div><div class="dlist">${D.trash.map((t, i) => plainRow(esc(t.name), esc(t.size), A.live ? '' : `<button class="btn btn--soft btn--sm" type="button" data-act="trash-restore" data-i="${i}">Put back</button>`)).join('')}</div>` : allClear('The trash is empty.'));
  }

  /* the album fix page: every problem on one album, each with its fix */
  function albumPage(key) {
    const a = db.album[key];
    if (!a) return allClear('That album isn’t in the library.');
    if (a.stub) return `<div class="sec">${albumRow(key)}</div>`;
    const is = A.doc.issuesFor(key);
    const hero = `<div class="ahero" style="align-items:center"><div class="ahero__art" style="max-width:320px">${A.art(a, 'cov')}</div>
      <div><a class="ahero__by link" href="#person-${a.artistId}">${esc(a.artist)}</a><h1>${esc(a.title)}</h1>
      <div class="meta">${a.year ? `<span>${a.year}</span>` : ''}<span>${a.tracks.length} songs</span><span>${esc(a.format)}</span></div>
      <div class="acts"><a class="btn btn--soft" href="#album-${key}">Open in the library</a><button class="btn btn--ghost" type="button" data-act="report" data-album="${key}">${ICON.flag} Report something else</button></div></div></div>`;
    if (!is.length) return hero + `<div class="sec">${allClear(`Nothing left to fix on ${esc(a.title)}.`)}<div class="row" style="justify-content:center;margin-top:20px"><a class="btn" href="#doctor-list">Back to the list</a></div></div>`;
    const parts = [];
    const dmg = is.filter((i) => i.kind === 'damaged');
    if (dmg.length) parts.push(group(dmg.length === 1 ? 'One song is damaged' : `${dmg.length} songs are damaged`, 'Doctor decoded every file. A clean copy replaces the album and keeps your play counts.',
      `<ul class="files">${dmg.map((i) => `<li><b>${i.d.track}. ${esc(trackTitle(key, i.d.track, i.d))}</b><span>${esc(i.d.detail)}</span></li>`).join('')}</ul>
       <div class="acts">${A.doc.cleanPill(key) || `<button class="btn" type="button" data-act="clean" data-album="${key}">Get a clean copy</button>`}<button class="btn btn--soft" type="button" data-act="recheck" data-album="${key}">${ICON.refresh} Check again</button><button class="btn btn--ghost" type="button" data-act="dmg-fine" data-album="${key}">It plays fine</button></div>`));
    const du = is.find((i) => i.kind === 'dupe');
    if (du) parts.push(group('There’s a second copy', 'Pick the one to keep.', dupeCard(du.g)));
    const inc = is.find((i) => i.kind === 'incomplete');
    if (inc) parts.push(group(`Missing ${inc.x.of - inc.x.have} of ${inc.x.of} songs`, esc(inc.x.missing.join(', ')),
      `<div class="acts" style="margin-top:0">${incWant(key, 'btn')}<button class="btn btn--soft" type="button" data-act="inc-ok" data-album="${key}">It’s complete</button></div>`));
    is.filter((i) => i.kind === 'other').forEach((i) => parts.push(group(esc(OTHER[i.o.kind] || i.o.label), esc(i.o.label),
      `${i.o.items.length ? `<ul class="files">${i.o.items.slice(0, 12).map((t) => `<li><b>${t.track || '?'}. ${esc(t.title || '')}</b><span class="mono">${esc((t.path || '').split('/').pop())}</span></li>`).join('')}</ul>` : ''}
       <div class="acts"><button class="btn btn--ghost" type="button" data-act="fine" data-album="${key}">It’s fine</button></div>`)));
    if (A.live && is.some((i) => i.kind === 'nocover')) parts.push(group('No cover art', 'Doctor fetches the front cover from the Cover Art Archive and saves it with the album.',
      `<div class="coverpick"><button type="button" aria-pressed="true"><img class="cov" alt="The Cover Art Archive’s front cover" src="${A.cover({ key: key + ':caa', fam: a.fam, mbid: a.rg || '' })}"><small>Cover Art Archive</small></button></div>
       <div class="acts"><button class="btn" type="button" data-act="cover-use" data-album="${key}">Use this cover</button><button class="btn btn--ghost" type="button" data-act="fine" data-album="${key}">Leave it without</button></div>`));
    else if (is.some((i) => i.kind === 'nocover')) parts.push(group('No cover art', 'Three fronts from the Cover Art Archive for this release.',
      `<div class="coverpick" id="cpick">${[1, 2, 3].map((n) => `<button type="button" aria-pressed="${n === 1}" data-c="${n}"><img class="cov" alt="Cover option ${n}" src="${A.cover({ key: key + ':c' + n, fam: a.fam })}"><small>Front · ${[1200, 1000, 600][n - 1]} px</small></button>`).join('')}</div>
       <div class="acts"><button class="btn" type="button" data-act="cover-use" data-album="${key}">Use this cover</button><button class="btn btn--ghost" type="button" data-act="fine" data-album="${key}">Leave it without</button></div>`));
    is.filter((i) => i.kind === 'report').forEach((i) => parts.push(group('Your report', `${A.when(i.b.created)} · ${i.b.kinds.map((k) => KINDS[k] || k).join(', ')}`,
      `<blockquote class="card card--flat" style="font-size:1.125rem">“${esc(i.b.note)}”</blockquote><div class="acts"><button class="btn" type="button" data-act="rep-done" data-id="${i.b.id}">Mark as fixed</button><button class="btn btn--ghost" type="button" data-act="rep-del" data-id="${i.b.id}">Delete the report</button></div>`)));
    return hero + `<div class="sec">${parts.join('')}</div>`;
  }

  /* ---------------------------------------------------------------- actions */
  const undoToast = (msg, undo) => A.toast(msg, undo ? { label: 'Undo', run: undo } : null);
  const ACTIONS = {
    report: (el) => A.openReport(el.dataset.album),
    fine(el) { A.doc.fine(el.dataset.album); },
    // English names: use what Doctor found as it is, open the Rename sheet with it filled in, or never ask again
    'en-use'(el) {
      const x = A.doc.english(el.dataset.album); if (!x) return;
      const songs = Object.fromEntries(x.songs.map((s) => [s.t.key, s.name])), back = Object.fromEntries(x.songs.map((s) => [s.t.key, '']));
      const undo = () => A.setEnglish(x.album, x.name ? '' : null, back).then(() => A.toast('English names taken off again.'), (e) => A.fail(e, 'Couldn’t undo that'));
      A.setEnglish(x.album, x.name ? x.name.name : null, songs).then((msg) => { A.toast(msg || 'English names saved.', { label: 'Undo', run: undo }); }, (e) => A.fail(e, 'Couldn’t save the English names'));
    },
    'en-review'(el) { A.renameAlbum(db.album[el.dataset.album]); },
    'en-skip'(el) {
      const k = el.dataset.album, key = 'english:' + aidOf(k);
      undoToast(`Skipped ${db.album[k].title}. Doctor won’t suggest names for it again.`, A.doc.resolve('en:' + k, null, null, { call: call('ignore', { key }), undo: () => A.api.doctor('unignore', { keys: [key] }) }));
    },
    'en-find'() { A.toast('Doctor looks for English names on the NAS.'); },
    clean(el) { const k = el.dataset.album, r = A.doc.wantClean(k); undoToast(r.existed ? 'A clean copy is already on the wishlist' : `Added a clean copy of ${db.album[k].title} to the wishlist`, r.existed ? null : r.undo); },
    recheck(el) { A.toast(`Checked ${db.album[el.dataset.album].title} again. Same result.`); },
    'dmg-fine'(el) { const k = el.dataset.album; const undos = A.doc.issuesFor(k).filter((i) => i.kind === 'damaged').map((i) => A.doc.resolve(i.id, 'Marked as playing fine', k)); undoToast('Marked the songs as playing fine', () => undos.forEach((u) => u())); },
    checknow() { A.toast(`Doctor started a check. It takes about ${mins(D.run.took)}.`); },
    'rep-done'(el) { const b = D.backlog.find((x) => x.id === +el.dataset.id); undoToast('Report marked as fixed', A.doc.resolve('rep:' + b.id, 'Report fixed', b.album)); },
    'rep-del'(el) { undoToast('Report deleted', A.doc.resolve('rep:' + el.dataset.id)); },
    'held-clean'(el) { const h = D.intake.held.find((x) => x.id === el.dataset.id); A.want.add({ kind: 'album', artist: h.artist, title: h.album, source: 'doctor', note: 'Clean copy: the held download failed the check' }); undoToast(`Asked for a clean copy of ${h.album}`, A.doc.resolve('held:' + h.id)); },
    'held-keep'(el) { undoToast('Kept. It goes on to beets.', A.doc.resolve('held:' + el.dataset.id)); },
    'stuck-find'(el) { A.slsk.find(el.dataset.q); },
    'stuck-send'(el) { undoToast('Sent on. Doctor checks it, then it’s in the Inbox.', A.doc.resolve('stuck:' + el.dataset.name)); },
    'stuck-trash'(el) { const x = D.intake.stuck.find((s) => s.name === el.dataset.name); D.trash.unshift({ name: 'download ' + x.name, size: x.size }); const u = A.doc.resolve('stuck:' + x.name); undoToast('Moved to the trash', () => { D.trash.shift(); u(); }); },
    'held-trash'(el) { const h = D.intake.held.find((x) => x.id === el.dataset.id); D.trash.unshift({ name: 'download ' + h.name, size: '402 MB' }); const u = A.doc.resolve('held:' + h.id); undoToast('Moved to the trash', () => { D.trash.shift(); u(); }); },
    'dupe-keep'(el) {
      const g = D.dupes.find((x) => x.key === el.dataset.g), side = +el.dataset.side, other = g.albums[1 - side];
      D.trash.unshift({ name: 'duplicate ' + other.folder, size: other.size });
      const k = g.albums.find((a) => a.album)?.album;
      const u = A.doc.resolve('dupe:' + g.key, 'Duplicate removed', k);
      undoToast(`Kept ${side === 0 ? 'the first' : 'the second'} copy. The other is in the trash.`, () => { D.trash.shift(); u(); });
    },
    'tdupe-album'(el) { undoToast('Kept the album version', A.doc.resolve('tdupe:' + el.dataset.i)); },
    'tdupe-both'(el) { undoToast('Kept both', A.doc.resolve('tdupe:' + el.dataset.i)); },
    'inc-want'(el) { const k = el.dataset.album, r = A.doc.wantClean(k); undoToast(`Added ${db.album[k].title} to the wishlist`, r.undo); },
    'inc-ok'(el) { const k = el.dataset.album; undoToast(`Marked ${db.album[k].title} as complete`, A.doc.resolve('inc:' + k, 'Marked complete', k)); },
    'cover-use'(el) { const k = el.dataset.album; undoToast(`Saved the cover to ${db.album[k].title}`, A.doc.resolve('cov:' + k, 'Cover added', k)); },
    'miss-remove'(el) { undoToast('Removed from the library', A.doc.resolve('miss:' + el.dataset.i)); },
    'miss-want'(el) { const x = D.missing[+el.dataset.i]; const w = A.want.add({ kind: 'song', artist: x.artist, title: x.title, album: x.album, source: 'doctor' }); undoToast(`Added ${x.title} to the wishlist`, () => A.want.remove(w.id)); },
    'orph-import'(el) { undoToast('Sent to beets. It shows up after the next import.', A.doc.resolve('orph:' + el.dataset.i)); },
    'orph-trash'(el) { const o = D.orphans[+el.dataset.i]; D.trash.unshift({ name: 'not in beets ' + o.path, size: o.size }); const u = A.doc.resolve('orph:' + el.dataset.i); undoToast('Moved to the trash', () => { D.trash.shift(); u(); }); },
    'left-trash'(el) { const l = D.leftovers[+el.dataset.i]; D.trash.unshift({ name: 'leftovers ' + l.path, size: '1 MB' }); const u = A.doc.resolve('left:' + el.dataset.i); undoToast('Moved to the trash', () => { D.trash.shift(); u(); }); },
    'nd-scan'() { A.toast('Navidrome is scanning. It takes a minute or two.'); },
    'nd-one'(el) { undoToast('Removed from Navidrome’s list', A.doc.resolve('ghost:' + el.dataset.id)); },
    'nd-all'() { const us = D.navidrome.ghosts.filter((g) => isOpen('ghost:' + g.id)).map((g) => A.doc.resolve('ghost:' + g.id)); undoToast(`Removed ${us.length} songs from Navidrome’s list`, () => us.forEach((u) => u())); },
    'trash-restore'(el) { const [t] = D.trash.splice(+el.dataset.i, 1); A.emit('doctor'); undoToast(`Put back ${t.name}`, () => { D.trash.splice(+el.dataset.i, 0, t); A.emit('doctor'); }); },
    'trash-empty'(el) {
      const r = el.getBoundingClientRect();
      const p = A.pop(r.left + r.width / 2, r.bottom, `<h3>Empty the trash?</h3><p>${D.trash.length} items are deleted for good. This can’t be undone.</p>
        <div class="pop__acts"><button class="btn btn--bad" type="button" data-yes>Delete ${D.trash.length} items for good</button><button class="btn btn--soft" type="button" data-no>Keep them</button></div>`);
      p.panel.onclick = (e) => { if (e.target.closest('[data-yes]')) { D.trash.length = 0; A.emit('doctor'); p.close(); A.toast('The trash is empty'); } else if (e.target.closest('[data-no]')) p.close(); };
    },
  };
  /* On the NAS: the same buttons, each one a Doctor action. Anything that moves files asks first and has no Undo
     (Doctor puts them in its trash, which only you empty). */
  const call = (op, fields) => () => A.api.doctor(op, fields);
  const ask = (el, title, text, yes) => new Promise((done) => {
    const r = el.getBoundingClientRect();
    const p = A.pop(r.left + r.width / 2, r.bottom, `<h3>${title}</h3><p>${text}</p>
      <div class="pop__acts"><button class="btn btn--bad" type="button" data-yes>${yes}</button><button class="btn btn--soft" type="button" data-no>Cancel</button></div>`, () => done(false));
    p.panel.onclick = (e) => { if (e.target.closest('[data-yes]')) { done(true); p.close('yes'); } else if (e.target.closest('[data-no]')) { done(false); p.close('no'); } };
  });
  const said = (r) => r && r.msg && A.toast(r.msg);
  const inc = (k) => ({ call: call('ignore', { key: 'inc:' + aidOf(k) }), undo: () => A.api.doctor('unignore', { keys: ['inc:' + aidOf(k)] }) });
  const LIVE = {
    'en-find'() { A.api.doctor('english_find').then(said, (e) => A.fail(e)); },
    recheck() { A.api.doctor('health_run').then(said, (e) => A.fail(e)); },
    checknow() { A.api.doctor('health_run').then(said, (e) => A.fail(e)); },
    'dmg-fine'(el) {
      const k = el.dataset.album, is = A.doc.issuesFor(k).filter((i) => i.kind === 'damaged');
      const ids = is.map((i) => i.d.id).filter(Boolean);
      A.doc.resolve(is.map((i) => i.id), 'Marked as playing fine', k, { call: call('file_ok', { ids }) });
      A.toast('Marked the songs as playing fine. If a file changes, Doctor checks it again.');
    },
    'rep-done'(el) { const b = D.backlog.find((x) => x.id === +el.dataset.id); undoToast('Report marked as fixed', A.doc.resolve('rep:' + b.id, 'Report fixed', b.album, { call: call('report_fixed', { id: b.id }), undo: () => A.api.doctor('report_reopen', { id: b.id }) })); },
    async 'rep-del'(el) { if (!(await ask(el, 'Delete this report?', 'It’s removed for good.', 'Delete it'))) return; A.doc.resolve('rep:' + el.dataset.id, null, null, { call: call('report_delete', { id: +el.dataset.id }) }); A.toast('Report deleted'); },
    'held-clean'(el) { A.api.doctor('want_held', { id: el.dataset.id }).then((r) => { said(r); A.want.reload(); }, (e) => A.fail(e)); },
    'held-keep'(el) { A.doc.resolve('held:' + el.dataset.id, null, null, { call: call('intake_release', { id: el.dataset.id }), ok: said }); },
    async 'held-trash'(el) { const h = D.intake.held.find((x) => x.id === el.dataset.id); if (!(await ask(el, 'Move this download to the trash?', esc(h.name) + ' goes to Doctor’s trash.', 'Move to trash'))) return; A.doc.resolve('held:' + h.id, null, null, { call: call('intake_trash', { id: h.id }), ok: said }); },
    'stuck-find'(el) { A.slsk.find(el.dataset.q); },
    'stuck-send'(el) { const n = el.dataset.name; A.doc.resolve('stuck:' + n, null, null, { call: call('intake_stuck_send', { name: n }), ok: said }); },
    async 'stuck-trash'(el) { const n = el.dataset.name; if (!(await ask(el, 'Move this folder to the trash?', esc(n) + ' goes to Doctor’s trash.', 'Move to trash'))) return; A.doc.resolve('stuck:' + n, null, null, { call: call('intake_stuck_trash', { name: n }), ok: said }); },
    async 'dupe-keep'(el) {
      const g = D.dupes.find((x) => x.key === el.dataset.g), x = g.albums[+el.dataset.side];
      const n = g.albums.length - 1;
      const lost = lacks(x);
      if (!(await ask(el, x.gain || lost.length ? 'Keep only this copy?' : 'Keep this copy?', `${n === 1 ? 'The other copy goes' : `The other ${n} copies go`} to Doctor’s trash as ${n === 1 ? 'it is' : 'they are'}.${lost.length ? ` ${lost.length === 1 ? 'One song' : `${lost.length} songs`} this copy doesn’t have ${lost.length === 1 ? 'goes' : 'go'} with ${n === 1 ? 'it' : 'them'}: ${songList(lost)}.` : x.gain ? ` The ${x.gain} ${x.gain === 1 ? 'song' : 'songs'} only ${n === 1 ? 'it has go' : 'they have go'} with ${n === 1 ? 'it' : 'them'}.` : ''}`, 'Keep this one'))) return;
      A.doc.resolve('dupe:' + g.key, 'Duplicate removed', x.album, { call: call('keep_album', { key: g.key, id: x.id, merge: false }), ok: said });
    },
    async 'dupe-merge'(el) {
      const g = D.dupes.find((x) => x.key === el.dataset.g), x = g.albums[+el.dataset.side];
      const n = g.albums.length - 1;
      if (!(await ask(el, 'Merge into this copy?', `${x.gain} ${x.gain === 1 ? 'song moves' : 'songs move'} into <span class="mono">${esc(x.folder)}</span>, then ${n === 1 ? 'the other copy goes' : `the other ${n} copies go`} to Doctor’s trash.`, 'Merge'))) return;
      A.doc.resolve('dupe:' + g.key, 'Duplicates merged', x.album, { call: call('keep_album', { key: g.key, id: x.id, merge: true }), ok: said });
    },
    'dupe-both'(el) {
      const g = D.dupes.find((x) => x.key === el.dataset.g);
      undoToast('Kept them all. Doctor won’t list them again.', A.doc.resolve('dupe:' + g.key, null, null, { call: call('ignore', { key: g.key }), undo: () => A.api.doctor('unignore', { keys: [g.key] }) }));
    },
    async 'dupe-all'(el) {
      const open = D.dupes.filter((g) => isOpen('dupe:' + g.key) && !risky(g));
      if (!(await ask(el, `Do all ${open.length} suggestions?`, 'In each group Doctor keeps its pick, merges in the songs it’s missing, and moves the other copies to its trash. Groups where the other copy has songs Doctor’s pick doesn’t are left for you.', 'Do all of them'))) return;
      A.doc.resolve(open.map((g) => 'dupe:' + g.key), 'Duplicates merged', null, { call: call('apply_all'), ok: said });
    },
    'tdupe-both'(el) { const t = D.trackDupes[+el.dataset.i]; undoToast('Kept both', A.doc.resolve('tdupe:' + el.dataset.i, null, null, { call: call('ignore', { key: t.key }), undo: () => A.api.doctor('unignore', { keys: [t.key] }) })); },
    async 'tdupe-trash'(el) {
      const t = D.trackDupes[+el.dataset.i], it = t.items[+el.dataset.j];
      if (!(await ask(el, 'Trash this copy?', `${esc(t.title)} on ${esc(it[0])} goes to Doctor’s trash.`, 'Move to trash'))) return;
      A.doc.resolve('tdupe:' + el.dataset.i, null, null, { call: call('trash_item', { id: it[2] }), ok: said });
    },
    'inc-want'(el) { const k = el.dataset.album, r = A.doc.wantClean(k); undoToast(`Added ${db.album[k].title} to the wishlist`, r.undo); },
    'inc-ok'(el) { const k = el.dataset.album; undoToast(`Marked ${db.album[k].title} as complete`, A.doc.resolve('inc:' + k, 'Marked complete', k, inc(k))); },
    'cover-use'(el) { const k = el.dataset.album; A.doc.resolve('cov:' + k, 'Cover added', k, { call: call('cover_add', { aid: aidOf(k) }), ok: said }); },
    async 'miss-remove'(el) { const x = D.missing[+el.dataset.i]; if (!(await ask(el, 'Remove it from beets?', `${esc(x.title)} is listed but the file is gone. This only removes the listing.`, 'Remove'))) return; A.doc.resolve('miss:' + el.dataset.i, null, null, { call: call('forget_item', { id: x.id }), ok: said }); },
    async 'orph-trash'(el) { const o = D.orphans[+el.dataset.i]; if (!(await ask(el, 'Move to the trash?', `<span class="mono">${esc(o.path)}</span> goes to Doctor’s trash.`, 'Move to trash'))) return; A.doc.resolve('orph:' + el.dataset.i, null, null, { call: call('trash_path', { path: o.path }), ok: said }); },
    async 'left-trash'(el) { const l = D.leftovers[+el.dataset.i]; if (!(await ask(el, 'Move to the trash?', `<span class="mono">${esc(l.path)}</span> goes to Doctor’s trash.`, 'Move to trash'))) return; A.doc.resolve('left:' + el.dataset.i, null, null, { call: call('trash_path', { path: l.path }), ok: said }); },
    'nd-scan'() { A.api.doctor('nd_rescan').then(said, (e) => A.fail(e)); },
    'nd-one'(el) { A.doc.resolve('ghost:' + el.dataset.id, null, null, { call: call('nd_remove', { id: el.dataset.id }), ok: said }); },
    async 'nd-all'(el) { const g = D.navidrome.ghosts.filter((x) => isOpen('ghost:' + x.id)); if (!(await ask(el, `Remove ${g.length} songs from Navidrome’s list?`, 'Only Navidrome’s list changes. The files are already gone.', 'Remove them'))) return; A.doc.resolve(g.map((x) => 'ghost:' + x.id), null, null, { call: call('nd_remove_all'), ok: said }); },
    'trash-empty'(el) {
      const r = el.getBoundingClientRect();
      const p = A.pop(r.left + r.width / 2, r.bottom, `<h3>Empty the trash?</h3><p>${D.trash.length} items are deleted for good. This can’t be undone.</p>
        <div class="pop__acts"><button class="btn btn--bad" type="button" data-yes>Delete ${D.trash.length} items for good</button><button class="btn btn--soft" type="button" data-no>Keep them</button></div>`);
      p.panel.onclick = (e) => { if (e.target.closest('[data-yes]')) { p.close(); A.api.doctor('empty_trash').then(said, (e2) => A.fail(e2)); } else if (e.target.closest('[data-no]')) p.close(); };
    },
  };
  A.doctorAct = (el) => { const f = (A.live && LIVE[el.dataset.act]) || ACTIONS[el.dataset.act]; if (f) f(el); return !!f; };

  /* ---------------------------------------------------------------- the page */
  A.pages.doctor = {
    theme: 'paper',
    title: (r) => (r.params[0] === 'album' ? `${db.album[r.params[1]]?.title || 'Album'} · Doctor` : 'Doctor'),
    render(main, r) {
      const tab = r.params[0] || '', key = r.params[1];
      main.innerHTML = `<div class="page wrap doctor">
        <header class="phead"><div><div class="row" style="align-items:center;gap:16px;flex-wrap:wrap"><h1>Doctor</h1>${A.live ? '<a class="btn btn--soft btn--sm phead__legacy" href="/doctor/">Legacy Library Doctor ↗</a>' : ''}</div><p class="phead__sub">Checks every album each night, holds bad downloads, and keeps Navidrome in step with the files. Everything it finds can be fixed from here.</p></div>
          <div class="row"><button class="btn btn--soft" type="button" data-act="report">${ICON.flag} Report a problem</button></div></header>
        <nav class="dtabs" aria-label="Doctor pages" id="dtabs"></nav>
        ${A.live ? '' : '<p class="proto-note">Prototype: these buttons change the sample library only. On the NAS each one asks Doctor.</p>'}
        <div id="dbody"></div></div>`;
      const tabsEl = main.querySelector('#dtabs'), body = main.querySelector('#dbody');
      const paint = () => {
        const c = A.doc.counts();
        tabsEl.innerHTML = TABS.map(([id, label]) => {
          const n = tabCount(id, c), cur = tab === id || (tab === 'album' && id === 'list');
          return `<a class="dtab" href="#doctor${id ? '-' + id : ''}" ${cur ? 'aria-current="page"' : ''} ${n && ['list', 'damaged', 'intake', 'reports'].includes(id) ? 'data-hot' : ''}>${label}${n != null ? ` <b>${n}</b>` : ''}</a>`;
        }).join('');
        const view = { '': overview, list, reports, intake, dupes, tracks, incomplete, covers, english, damaged, missing, orphans, navidrome, trash }[tab];
        body.innerHTML = tab === 'album' ? albumPage(key) : view ? view() : overview();
        const cur = tabsEl.querySelector('[aria-current]');
        if (cur) tabsEl.scrollLeft = Math.max(0, cur.offsetLeft - tabsEl.clientWidth / 2 + cur.offsetWidth / 2);
        // while Doctor is looking for English names, read its state again so the names show up as they come in
        clearTimeout(poll);
        if (A.live && tab === 'english' && D.english?.running) poll = setTimeout(() => A.api.refreshDoctor(), 8000);
      };
      let poll = 0;
      paint();
      main.onclick = (e) => {
        const cp = e.target.closest('[data-copy]');
        if (cp) { A.copyText ? A.copyText(cp.dataset.copy) : navigator.clipboard?.writeText(cp.dataset.copy); A.toast('Copied the path'); return; }
        const el = e.target.closest('[data-act]');
        if (el && main.contains(el)) { A.doctorAct(el); return; }
        const c = e.target.closest('#cpick button');
        if (c) c.parentElement.querySelectorAll('button').forEach((b) => b.setAttribute('aria-pressed', String(b === c)));
      };
      const off = A.on('doctor', paint), off2 = A.on('wants', paint), off3 = A.on('album', paint);   // album: an English name was saved
      return () => { off(); off2(); off3(); clearTimeout(poll); };
    },
  };
})();
