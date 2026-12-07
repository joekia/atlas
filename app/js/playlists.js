'use strict';
/* Playlists (night): the playlists brought over from Apple Music (tools/apple_import.py writes them to
   atlas/playlists/), each song checked against the library on every look: in the library, on the wishlist or
   missing. One button puts all of a playlist's missing songs on the wishlist, with an Undo. In the claude.ai
   prototype a few made-up playlists stand in, built from the sample library. */
(function () {
  const A = window.Atlas, db = A.db, S = db.S, esc = A.esc;
  const SVG = {
    search: '<svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="11" cy="11" r="7"/><path d="M20 20l-4-4"/></svg>',
    chev: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 9l6 6 6-6"/></svg>',
    plus: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 5v14M5 12h14"/></svg>',
    back: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M15 6l-6 6 6 6"/></svg>',
  };
  const plural = (n, one, many = one + 's') => `${A.fmtN(n)} ${n === 1 ? one : many}`;
  const ui = { q: '', sort: 'missing', show: 'all', songs: 'all' };

  /* ---------------------------------------------------------------- data */
  let sampleLists = null;
  function sample() {
    if (sampleLists) return sampleLists;
    const tr = (k) => { const t = db.track[k]; return { artist: t.artist, title: t.title, album: db.album[t.album].title, year: String(t.year || ''), length: t.len, state: 'have', track: k, albumKey: t.album }; };
    const miss = (artist, title, album, year) => ({ artist, title, album, year, length: 200 + (A.hash(title) % 120), state: 'missing', track: null, albumKey: null });
    const ks = db.tracks.map((t) => t.key);
    const pick = (from, n, step) => Array.from({ length: n }, (_, i) => ks[(from + i * step) % ks.length]).map(tr);
    sampleLists = [
      { id: 'am-s1', name: 'Late Night Drive', items: [...pick(3, 9, 7), miss('Molchat Doma', 'Sudno', 'Etazhi', '2018'), miss('Tame Impala', 'Let It Happen', 'Currents', '2015'), miss('Men I Trust', 'Show Me How', 'Oncle Jazz', '2019')] },
      { id: 'am-s2', name: 'Sunday Records', items: pick(11, 14, 5) },
      { id: 'am-s3', name: 'Workout 2019', items: [...pick(29, 3, 13), miss('Run the Jewels', 'Legend Has It', 'Run the Jewels 3', '2016'), miss('Death Grips', 'Get Got', 'The Money Store', '2012'), miss('JPEGMAFIA', 'Baby I’m Bleeding', 'All My Heroes Are Cornballs', '2019'), miss('Danny Brown', 'Ain’t It Funny', 'Atrocity Exhibition', '2016')] },
    ].map((p, i) => Object.assign(p, { source: 'Apple Music', kind: 'Playlist', added: `20${19 + i}-0${3 + i}-1${i}` }));
    return sampleLists;
  }
  const count = (p) => {
    const items = p.items || [];
    const c = (s) => items.filter((r) => r.state === s).length;
    return Object.assign({}, p, { n: items.length, have: c('have'), wanted: c('wanted'), missing: c('missing'),
      covers: [...new Set(items.map((r) => r.albumKey).filter(Boolean))].slice(0, 4) });
  };
  // Sample songs follow the wishlist in memory, as the server's do on the NAS.
  const sampleState = (r) => (r.state === 'have' ? 'have' : A.want.find(r.artist, r.title) ? 'wanted' : 'missing');
  function load(id) {
    if (A.live) return A.api.playlists(id);
    const lists = sample().map((p) => Object.assign({}, p, { items: p.items.map((r) => Object.assign({}, r, { state: sampleState(r) })) }));
    if (!id) return Promise.resolve({ playlists: lists.map((p) => { const c = count(p); delete c.items; return c; }), built: true });
    const p = lists.find((x) => x.id === id);
    return p ? Promise.resolve(count(p)) : Promise.reject(new Error('That playlist isn’t here.'));
  }
  const noteOf = (p) => `From your ${p.source || 'imported'} playlist “${p.name}”`;
  const songWant = (p, r) => ({ kind: 'song', artist: r.artist, title: r.title, album: r.album, year: r.year, source: 'playlists', note: noteOf(p) });
  // Put a playlist's missing songs on the wishlist: Atlas does it in one go on the NAS; the prototype adds them in memory.
  function wishAll(p) {
    if (A.live) return A.api.playlistAction({ action: 'wish', id: p.id });
    const ws = p.items.filter((r) => r.state === 'missing' && r.artist && r.title).map((r) => A.want.add(songWant(p, r)));
    return Promise.resolve({ ok: true, added: ws.length, ids: ws.map((w) => w.id), already: 0, full: 0 });
  }
  function unwish(ids) {
    if (A.live) return A.api.playlistAction({ action: 'unwish', ids }).then((r) => { A.want.reload(); return r; });
    ids.forEach((id) => A.want.remove(id));
    return Promise.resolve({ ok: true, removed: ids.length });
  }

  /* ---------------------------------------------------------------- bits */
  const art = (p) => {
    const cs = (p.covers || []).map((k) => db.album[k]).filter(Boolean);
    if (cs.length >= 4) return `<span class="plcard__art">${cs.slice(0, 4).map((a) => A.coverImg(a)).join('')}</span>`;
    if (cs.length) return `<span class="plcard__art plcard__art--one">${A.coverImg(cs[0])}</span>`;
    return `<span class="plcard__art plcard__art--none" style="--h:${A.hash(p.name) % 360}"><b aria-hidden="true">${esc((p.name || '?').trim().charAt(0).toUpperCase())}</b></span>`;
  };
  const bar = (p) => p.n ? `<span class="plbar" role="img" aria-label="${A.fmtN(p.have)} of ${A.fmtN(p.n)} in the library, ${A.fmtN(p.wanted)} on the wishlist">`
    + `<i class="plbar__h" style="width:${(p.have / p.n) * 100}%"></i><i class="plbar__w" style="width:${(p.wanted / p.n) * 100}%"></i></span>` : '';
  const sumLine = (p) => p.missing ? `${A.fmtN(p.have)} of ${plural(p.n, 'song')} here · ${A.fmtN(p.missing)} missing` : p.n ? (p.wanted ? `All here or on the wishlist · ${plural(p.n, 'song')}` : `All ${plural(p.n, 'song')} here`) : 'No songs';
  const card = (p) => `<a class="plcard" href="#playlist-${esc(p.id)}">${art(p)}<b>${esc(p.name)}</b><span>${esc(sumLine(p))}</span>${bar(p)}</a>`;
  const dateText = (d) => { const t = Date.parse(d); return Number.isFinite(t) ? new Date(t).toLocaleDateString(undefined, { year: 'numeric', month: 'long', day: 'numeric' }) : ''; };
  const dcOn = () => !!(S.dc && S.dc.on);

  /* ---------------------------------------------------------------- the list */
  const SORTS = [['missing', 'Most missing'], ['name', 'Name'], ['have', 'Most in the library'], ['size', 'Biggest'], ['added', 'Newest']];
  const SHOW = [['all', 'All'], ['some', 'Songs to find'], ['done', 'All here']];
  A.pages.playlists = {
    theme: 'small', title: 'Playlists',
    render(main) {
      main.innerHTML = `<div class="page wrap">
        <header class="phead"><div>${A.hour()}<h1>Playlists</h1><p class="phead__sub" id="plSub">Checking your playlists against the library…</p></div>
          <a class="btn btn--soft" href="#wishlist">Wishlist</a></header>
        <div class="bar"><div class="field">${SVG.search}<input id="plQ" type="search" autocomplete="off" placeholder="Find a playlist" aria-label="Find a playlist" value="${esc(ui.q)}"></div>
          <label class="selwrap"><span class="sr-only">Sort playlists</span><select id="plSort">${SORTS.map(([k, l]) => `<option value="${k}" ${ui.sort === k ? 'selected' : ''}>${l}</option>`).join('')}</select>${SVG.chev}</label>
          <div class="chips" role="group" aria-label="Show" id="plShow"></div></div>
        <p class="lib__count" id="plCount" aria-live="polite"></p><div class="plgrid" id="plGrid"></div></div>`;
      const grid = main.querySelector('#plGrid'), sub = main.querySelector('#plSub'), chips = main.querySelector('#plShow'), cnt = main.querySelector('#plCount');
      let lists = null, alive = true;
      const paint = () => {
        if (!lists) return;
        const f = A.fold(ui.q.trim());
        const nIn = { all: lists.length, some: lists.filter((p) => p.missing).length, done: lists.filter((p) => p.n && !p.missing).length };
        chips.innerHTML = SHOW.map(([k, l]) => `<button class="chip" type="button" data-show="${k}" aria-pressed="${ui.show === k}">${l} <b>${A.fmtN(nIn[k])}</b></button>`).join('');
        let list = lists.filter((p) => (ui.show === 'all' || (ui.show === 'some' ? p.missing : p.n && !p.missing)) && (!f || A.fold(p.name).includes(f)));
        const by = { missing: (a, b) => b.missing - a.missing, name: (a, b) => a.name.localeCompare(b.name), have: (a, b) => b.have - a.have, size: (a, b) => b.n - a.n, added: (a, b) => String(b.added || '').localeCompare(String(a.added || '')) }[ui.sort];
        list = list.sort((a, b) => by(a, b) || a.name.localeCompare(b.name));
        cnt.textContent = list.length === lists.length ? '' : list.length ? plural(list.length, 'playlist') : '';
        A.paged(grid, list, card, `<div class="empty" style="grid-column:1/-1"><b>No playlists match</b><span>Try another word.</span></div>`, 120);
      };
      const head = (j) => {
        const songs = lists.reduce((s, p) => s + p.n, 0), have = lists.reduce((s, p) => s + p.have, 0), missing = lists.reduce((s, p) => s + p.missing, 0);
        const src = [...new Set(lists.map((p) => p.source).filter(Boolean))].join(' and ') || 'imported';
        sub.textContent = lists.length
          ? `${plural(lists.length, 'playlist')} from ${src}: ${A.fmtN(songs)} songs, ${A.fmtN(have)} of them in the library and ${A.fmtN(missing)} missing. Open one to put its missing songs on the wishlist.${j.built ? '' : ' The library index isn’t built yet, so nothing shows as in the library until Atlas’s next build.'}`
          : 'No playlists here yet. tools/apple_import.py brings your Apple Music playlists over.';
      };
      const fetchAll = () => load().then((j) => {
        if (!alive) return;
        lists = j.playlists || [];
        head(j); paint();
      }, (e) => { if (alive) { sub.textContent = ''; grid.innerHTML = `<div class="empty" style="grid-column:1/-1"><b>Couldn’t read the playlists</b><span>${esc(A.api.errText(e))}</span></div>`; } });
      fetchAll();
      main.querySelector('#plQ').addEventListener('input', (e) => { ui.q = e.target.value; paint(); });
      main.querySelector('#plSort').addEventListener('change', (e) => { ui.sort = e.target.value; paint(); });
      chips.addEventListener('click', (e) => { const b = e.target.closest('[data-show]'); if (b) { ui.show = b.dataset.show; paint(); } });
      const off = A.on('wants', () => { if (!A.live) fetchAll(); });
      return () => { alive = false; off(); };
    },
  };

  /* ---------------------------------------------------------------- one playlist */
  const STATES = [['all', 'All'], ['missing', 'Missing'], ['have', 'In the library'], ['wanted', 'On the wishlist']];
  A.pages.playlist = {
    theme: 'small', title: 'Playlist',
    render(main, r) {
      const id = r.params[0];
      main.innerHTML = `<div class="page wrap"><a class="pl__back ulink" href="#playlists">${SVG.back} All playlists</a><div id="plOne"><p class="phead__sub">Checking the songs against the library…</p></div></div>`;
      const box = main.querySelector('#plOne');
      let p = null, alive = true, busy = false;
      const stateCell = (row, i) => {
        if (row.state === 'have') return row.albumKey && db.album[row.albumKey] ? `<a class="pill pill--ok" href="#album-${esc(row.albumKey)}">In the library</a>` : '<span class="pill pill--ok">In the library</span>';
        if (row.state === 'wanted') return '<span class="pill pill--accent">On the wishlist</span>';
        return row.artist && row.title ? `<button class="btn btn--soft btn--sm" type="button" data-add="${i}">${SVG.plus} Wishlist</button>` : '<span class="pill">No artist</span>';
      };
      const songRow = ([row, i]) => `<li class="trk pltrk" data-state="${row.state}"><span class="trk__n">${i + 1}</span>
        <span class="trk__t">${row.state === 'have' && row.albumKey && db.album[row.albumKey] ? `<a class="ulink" href="#album-${esc(row.albumKey)}"><b>${esc(row.title)}</b></a>` : `<b>${esc(row.title)}</b>`}
          <span class="pltrk__by">${esc(row.artist || 'Unknown artist')}${row.album ? ' · ' + esc(row.album) : ''}${row.year ? ' · ' + esc(row.year) : ''}</span></span>
        <span class="pltrk__s">${stateCell(row, i)}</span><span class="trk__l">${row.length ? A.dur(row.length) : ''}</span></li>`;
      const paintSongs = () => {
        const nIn = { all: p.n, missing: p.missing, have: p.have, wanted: p.wanted };
        main.querySelector('#plSeg').innerHTML = STATES.map(([k, l]) => `<button type="button" data-songs="${k}" aria-pressed="${ui.songs === k}">${l} ${A.fmtN(nIn[k])}</button>`).join('');
        const rows = p.items.map((row, i) => [row, i]).filter(([row]) => ui.songs === 'all' || row.state === ui.songs);
        A.paged(main.querySelector('#plSongs'), rows, songRow, `<li class="empty" style="list-style:none;margin-top:24px"><b>None here</b><span>${ui.songs === 'missing' ? 'Every song is in the library or on the wishlist.' : 'Try another filter.'}</span></li>`, 300);
      };
      const paint = () => {
        document.title = `${p.name} · Atlas`;
        const added = dateText(p.added);
        box.innerHTML = `<header class="phead pl__head"><div>${A.hour()}<h1>${esc(p.name)}</h1>
            <p class="phead__sub">${esc(p.source || 'Imported')} playlist${added ? ' · added ' + esc(added) : ''} · ${plural(p.n, 'song')}</p>
            <div class="nums"><div><b>${A.fmtN(p.have)}</b><span>in the library</span></div><div><b>${A.fmtN(p.wanted)}</b><span>on the wishlist</span></div><div><b>${A.fmtN(p.missing)}</b><span>missing</span></div></div>
            ${bar(p)}</div>
          <div class="pl__acts">${p.missing ? `<button class="btn" type="button" id="plWish">${SVG.plus} Wishlist ${plural(p.missing, 'missing song')}</button>` : `<p class="muted">${p.n ? 'Nothing missing: every song is in the library or on the wishlist.' : ''}</p>`}</div></header>
          <section class="sec"><div class="sec__head"><h2>Songs</h2><div class="seg seg--sm" role="group" aria-label="Show" id="plSeg"></div></div><ol class="tracks" id="plSongs"></ol></section>`;
        paintSongs();
      };
      const fetchOne = () => load(id).then((j) => { if (!alive) return; p = j; paint(); },
        (e) => { if (alive) box.innerHTML = `<div class="empty"><b>This playlist isn’t here</b><span>${esc(A.api.errText(e))}</span><a class="btn" href="#playlists">All playlists</a></div>`; });
      fetchOne();
      const askWish = (btn) => {
        const rect = btn.getBoundingClientRect(), n = p.missing;
        const pop = A.pop(rect.left + rect.width / 2, rect.bottom, `<h3>Put ${plural(n, 'song')} on the wishlist?</h3>
          <p>Each goes on as a song, noted “${esc(noteOf(p))}”.${dcOn() ? ' deepcrate starts downloading them on its own, and each one waits in the Inbox for you to import.' : ''} Undo takes them all back off.</p>
          <div class="pop__acts"><button class="btn" type="button" data-yes>${SVG.plus} Add ${plural(n, 'song')}</button><button class="btn btn--soft" type="button" data-no>Not now</button></div>`);
        pop.panel.onclick = (e) => {
          if (e.target.closest('[data-no]')) { pop.close('no'); return; }
          if (!e.target.closest('[data-yes]') || busy) return;
          pop.close('yes'); busy = true; btn.disabled = true;
          wishAll(p).then((res) => {
            const ids = res.ids || [];
            const more = res.full ? ` ${plural(res.full, 'song')} didn’t fit: the wishlist holds 5,000.` : '';
            A.toast(res.added ? `Added ${plural(res.added, 'song')} to the wishlist.${more}` : res.full ? `The wishlist is full (5,000).` : 'They’re all on the wishlist already.',
              ids.length ? { label: 'Undo', run: () => unwish(ids).then(fetchOne, (err) => A.fail(err, 'Couldn’t take them back off')) } : undefined);
            if (A.live) A.want.reload();
            return fetchOne();
          }).catch((err) => { btn.disabled = false; A.fail(err, 'Couldn’t add them'); }).finally(() => { busy = false; });
        };
      };
      main.addEventListener('click', (e) => {
        const seg = e.target.closest('[data-songs]');
        if (seg) { ui.songs = seg.dataset.songs; paintSongs(); return; }
        if (e.target.closest('#plWish')) { askWish(e.target.closest('#plWish')); return; }
        const add = e.target.closest('[data-add]');
        if (!add || !p) return;
        const row = p.items[+add.dataset.add];
        const w = A.want.add(songWant(p, row));
        row.state = 'wanted'; p.missing--; p.wanted++;
        paint();
        A.toast(`Added ${row.title} to the wishlist`, { label: 'Undo', run: () => { A.want.remove(w.id); row.state = 'missing'; p.missing++; p.wanted--; paint(); } });
      });
      return () => { alive = false; };
    },
  };
})();
