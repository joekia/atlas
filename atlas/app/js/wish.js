'use strict';
/* The wishlist's shared pieces: a wanted item's cover, the MusicBrainz quick add (the home page's Wanted and the
   Wishlist page both use it) and the cover that flies from a result into the list. */
(function () {
  const A = window.Atlas, db = A.db, S = db.S, esc = A.esc;
  const plural = (n, one, many = one + 's') => `${A.fmtN(n)} ${n === 1 ? one : many}`;
  const SVG = {
    plus: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 5v14M5 12h14"/></svg>',
    arrow: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5 12h14M13 6l6 6-6 6"/></svg>',
  };
  const famOfArtist = (name) => { const a = S.artists.find((x) => A.fold(x.name) === A.fold(name)); return a ? a.fam : A.hash(name) % 8; };
  A.wantCover = (w) => {
    if (w.ref && db.album[w.ref]) return A.cover(db.album[w.ref]);
    if (A.live && w.owned && db.album[w.owned]) return A.cover(db.album[w.owned]);
    if (A.live && w.mbid && w.kind !== 'song') return A.cover({ mbid: w.mbid });
    return A.cover({ key: 'mb:' + A.fold(w.artist) + '|' + A.fold(w.title), fam: famOfArtist(w.artist) });
  };

  /* ---------------------------------------------------------------- the MusicBrainz quick add */
  function mbSearch(q) {
    const words = A.fold(q).split(/\s+/).filter(Boolean);
    const lib = new Set(S.albums.map((a) => A.fold(a.artist) + '|' + A.fold(a.title)));
    return S.catalog.map(([artist, title, year, type]) => {
      const fa = A.fold(artist), ft = A.fold(title), hay = fa + ' ' + ft;
      if (!words.every((w) => hay.includes(w))) return null;
      const s = (ft.startsWith(words.join(' ')) ? 4 : 0) + (fa.startsWith(words[0]) ? 2 : 0) + (ft.includes(words.join(' ')) ? 1 : 0);
      return { artist, title, year, type: type || 'Album', s, owned: lib.has(fa + '|' + ft), wanted: !!A.want.find(artist, title) };
    }).filter(Boolean).sort((a, b) => b.s - a.s || (b.year || 0) - (a.year || 0)).slice(0, 5);
  }
  A.quickAdd = function (root, { onAdded, flyTarget, onBefore } = {}) {
    const input = root.querySelector('input'), field = root.querySelector('.field'), res = root.querySelector('.wish__res');
    let timer = 0, seq = 0, results = [], sel = -1, q = '';
    // On the NAS the search also finds songs and artists; an artist opens their albums.
    let mode = 'album', disc = null, show = { singles: false, other: false };
    const HINT = { album: 'Type an album or an artist', song: 'Type a song, or Artist - Song', artist: 'Type a band or an artist' };
    if (A.live) {
      field.insertAdjacentHTML('afterend', `<div class="qmode"><div class="seg" role="group" aria-label="Search MusicBrainz for">
        <button type="button" data-mode="album" aria-pressed="true">Albums</button><button type="button" data-mode="song" aria-pressed="false">Songs</button><button type="button" data-mode="artist" aria-pressed="false">Artists</button></div></div>`);
      root.querySelector('.qmode').addEventListener('click', (e) => {
        const b = e.target.closest('[data-mode]'); if (!b || b.dataset.mode === mode) return;
        setMode(b.dataset.mode); input.focus();
      });
    }
    function setMode(m) {
      mode = m; disc = null;
      root.querySelectorAll('.qmode [data-mode]').forEach((x) => x.setAttribute('aria-pressed', String(x.dataset.mode === m)));
      input.placeholder = HINT[mode]; input.setAttribute('aria-label', { album: 'Album', song: 'Song', artist: 'Artist' }[mode] + ' to find on MusicBrainz');
      search();
    }
    // A MusicBrainz ID or a musicbrainz.org link is looked up as that one thing (Joey, Dec 8); it is never added "as typed".
    const isId = () => A.live && /^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$|musicbrainz\.org\/(release-group|release|recording|artist)\/[0-9a-f-]{36}/i.test(q);
    const rows = () => [...res.querySelectorAll('.mbrow')];
    // Nothing came back: say so, with a link to the same search on musicbrainz.org itself (Joey, Dec 8)
    const MB_TYPE = { album: 'release_group', song: 'recording', artist: 'artist' };
    const none = (msg) => (isId() ? '<div class="mb__status"><span>MusicBrainz has no album, song or artist with that ID.</span></div>' : `<div class="mb__status"><span>${msg}</span> <a class="ulink" href="https://musicbrainz.org/search?query=${encodeURIComponent(q)}&type=${MB_TYPE[mode]}&method=indexed" target="_blank" rel="noopener">Look it up on MusicBrainz</a></div>`);
    const tagOf = (r, add = `<span class="mbrow__add">${SVG.plus}Add</span>`) => (r.owned ? '<span class="pill">In your library</span>' : r.wanted ? '<span class="pill pill--ok">On the wishlist</span>' : add);
    const typedRow = () => (isId() ? '' : `<button type="button" class="mbrow mbrow--typed" role="option" id="mbT" aria-selected="false" data-typed="1"><span class="mbrow__blank">${SVG.plus}</span><span class="mbrow__t"><b>Add “${esc(q)}” as typed</b><span>${mode === 'song' ? 'Saved as a song; Atlas looks for it on MusicBrainz and suggests a match' : 'Atlas looks for it on MusicBrainz and suggests a match'}</span></span></button>`);
    function renderSongs() {
      const items = results.map((r, i) => {
        const own = r.ownedAlbum && db.album[r.ownedAlbum];
        const img = own ? A.cover(own) : r.rg ? A.cover({ mbid: r.rg, kind: 'album' }) : A.drawCover({ key: r.artist + '|' + r.album });
        return `<button type="button" class="mbrow" role="option" id="mb${i}" aria-selected="false" data-i="${i}" ${r.owned || r.wanted ? 'aria-disabled="true"' : ''}>
          <img class="cov" alt="" src="${img}"${A.liveAttr(own)} loading="lazy"><span class="mbrow__t"><b>${esc(r.title)}</b><span>${esc(r.artist)}${r.album ? ' · ' + esc(r.album) : ''}${r.year ? ' · ' + r.year : ''}</span></span>${tagOf(r)}</button>`;
      }).join('');
      res.innerHTML = `<div class="mb">${items || none('No song by that name came back.')}${typedRow()}</div>`;
      sel = -1; input.setAttribute('aria-expanded', 'true');
    }
    function renderArtists() {
      const items = results.map((r, i) => {
        const who = db.who[r.mbid], about = [r.about, r.country, r.begin ? 'since ' + r.begin : ''].filter(Boolean).join(' · ');
        return `<button type="button" class="mbrow mbrow--artist" role="option" id="mb${i}" aria-selected="false" data-i="${i}" data-artist="1">
          ${A.face(who || { name: r.name, kind: 'artist', family: 'artist' }, 'mbrow__face')}<span class="mbrow__t"><b>${esc(r.name)}</b><span>${esc(about || r.type || 'Artist')}${r.albums ? ` · ${plural(r.albums, 'album')} in your library` : ''}</span></span><span class="mbrow__add">Albums ${SVG.arrow}</span></button>`;
      }).join('');
      res.innerHTML = `<div class="mb">${items || none('No artist by that name came back.')}</div>`;
      sel = -1; input.setAttribute('aria-expanded', 'true');
    }
    const TYPE = (g) => [g.type ? g.type[0].toUpperCase() + g.type.slice(1) : 'Release', ...g.secondary].join(' · ').replace('Ep', 'EP');
    function shown() { return disc.groups.filter((g) => (show.singles || g.type !== 'single') && (show.other || !g.secondary.length)); }
    function renderDisc() {
      const gs = shown(), have = disc.groups.filter((g) => g.owned).length;
      const missing = gs.filter((g) => !g.owned && !g.wanted);
      const n = (f) => disc.groups.filter(f).length;
      res.innerHTML = `<div class="mb mbdisc">
        <div class="mbdisc__head"><button type="button" class="btn btn--ghost btn--sm" data-back>‹ Artists</button><div><b>${esc(disc.name || disc.artist)}</b><span>${plural(disc.groups.length, 'release')} on MusicBrainz${have ? ` · ${have} in your library` : ''}</span></div></div>
        <div class="mbdisc__opts"><div class="seg seg--sm" role="group" aria-label="Also show">
          <button type="button" data-show="singles" aria-pressed="${show.singles}">Singles ${n((g) => g.type === 'single')}</button><button type="button" data-show="other" aria-pressed="${show.other}">Live, compilations ${n((g) => g.secondary.length)}</button></div>
          ${missing.length > 1 ? `<button type="button" class="btn btn--soft btn--sm" data-addall>Add all ${missing.length} you don’t have</button>` : ''}</div>
        ${gs.map((g) => { const i = disc.groups.indexOf(g); return `<button type="button" class="mbrow" role="option" id="mbg${i}" aria-selected="false" data-g="${i}" ${g.owned || g.wanted ? 'aria-disabled="true"' : ''}>
          <img class="cov" alt="" src="${g.owned && db.album[g.owned] ? A.cover(db.album[g.owned]) : A.cover({ mbid: g.mbid, kind: 'album' })}"${A.liveAttr(g.owned && db.album[g.owned])} loading="lazy"><span class="mbrow__t"><b>${esc(g.title)}</b><span>${g.year ? g.year + ' · ' : ''}${esc(TYPE(g))}</span></span>${tagOf(g)}</button>`; }).join('') || '<div class="mb__status">Nothing to show with these filters.</div>'}</div>`;
      sel = -1; input.setAttribute('aria-expanded', 'true');
    }
    function openArtist(r) {
      const my = ++seq;
      res.innerHTML = `<div class="mb"><div class="mb__status"><span class="mb__spin"></span>Getting ${esc(r.name)}’s releases from MusicBrainz…</div></div>`;
      A.api.discography(r.mbid).then((d) => {
        if (my !== seq) return;
        disc = Object.assign(d, { artist: r.name });
        for (const g of disc.groups) if (!g.wanted && A.want.find(g.artist || disc.name, g.title)) g.wanted = true;
        renderDisc();
      }, (e) => { if (my === seq) res.innerHTML = `<div class="mb"><div class="mb__status">${esc(A.api.errText(e))}</div></div>`; });
    }
    const groupWant = (g) => ({ kind: 'album', artist: g.artist || disc.name || disc.artist, title: g.title, year: g.year || '', mbid: g.mbid, type: ['album', 'ep', 'single'].includes(g.type) ? g.type : '', source: 'musicbrainz', note: '' });
    function addGroup(btn) {
      const g = disc.groups[+btn.dataset.g];
      if (!g || g.owned || g.wanted) return;
      onBefore?.();
      const img = btn.querySelector('img'), from = img?.getBoundingClientRect();
      const w = A.want.add(groupWant(g));
      g.wanted = true;
      const top = res.scrollTop; renderDisc(); res.scrollTop = top;
      onAdded?.(w, from, img?.src);
      A.toast(`Added ${g.title} to the wishlist`, { label: 'Undo', run: () => { A.want.remove(w.id); g.wanted = false; if (disc) renderDisc(); } });
    }
    function addAll() {
      const gs = shown().filter((g) => !g.owned && !g.wanted);
      onBefore?.();
      const ws = gs.map((g) => { g.wanted = true; return A.want.add(groupWant(g)); });
      renderDisc();
      onAdded?.(ws[0], null, null);
      A.toast(`Added ${plural(ws.length, 'release')} to the wishlist`, { label: 'Undo', run: () => { ws.forEach((w) => A.want.remove(w.id)); gs.forEach((g) => { g.wanted = false; }); if (disc) renderDisc(); } });
    }
    res.addEventListener('click', (e) => {
      if (e.target.closest('[data-back]')) { disc = null; render(); return; }
      const sh = e.target.closest('[data-show]');
      if (sh) { show[sh.dataset.show] = !show[sh.dataset.show]; renderDisc(); return; }
      if (e.target.closest('[data-addall]')) { addAll(); }
    }, true);
    function render() {
      if (mode === 'song') return renderSongs();
      if (mode === 'artist') return renderArtists();
      const items = results.map((r, i) => {
        const tag = r.owned ? '<span class="pill">In your library</span>' : r.wanted ? '<span class="pill pill--ok">On the wishlist</span>' : `<span class="mbrow__add">${SVG.plus}Add</span>`;
        return `<button type="button" class="mbrow" role="option" id="mb${i}" aria-selected="false" data-i="${i}" ${r.owned || r.wanted ? 'aria-disabled="true"' : ''}>
          <img class="cov" alt="" src="${A.wantCover(r)}" loading="lazy"><span class="mbrow__t"><b>${esc(r.title)}</b><span>${esc(r.artist)}${r.year ? ' · ' + r.year : ''} · ${esc(r.type)}</span></span>${tag}</button>`;
      }).join('');
      res.innerHTML = `<div class="mb">${items || none(`No album came back for “${esc(q)}”.`)}
        ${isId() ? '' : `<button type="button" class="mbrow mbrow--typed" role="option" id="mbT" aria-selected="false" data-typed="1"><span class="mbrow__blank">${SVG.plus}</span><span class="mbrow__t"><b>Add “${esc(q)}” as typed</b><span>Atlas looks for it on MusicBrainz and suggests a match</span></span></button>`}</div>`;
      sel = -1; input.setAttribute('aria-expanded', 'true');
    }
    function search() {
      q = input.value.trim();
      field.classList.toggle('typing', !!q);
      clearTimeout(timer);
      if (q.length < 2) { res.innerHTML = ''; input.setAttribute('aria-expanded', 'false'); return; }
      res.innerHTML = '<div class="mb"><div class="mb__status"><span class="mb__spin"></span>Searching MusicBrainz…</div></div>';
      const my = ++seq;
      disc = null;
      if (A.live) {
        const kind = mode;
        timer = setTimeout(() => {
          A.api.search(q, kind).then((rs) => { if (my !== seq) return; if (rs.is && rs.is !== kind) { setMode(rs.is); return; } results = rs.map((r) => (kind === 'artist' ? r : Object.assign(r, { wanted: !!(r.wanted || A.want.find(r.artist, r.title)) }))); render(); },
            (e) => { if (my !== seq) return; results = []; render(); const st = res.querySelector('.mb__status span'); if (st) st.textContent = A.api.errText(e); });
        }, 450);
        return;
      }
      timer = setTimeout(() => { if (my === seq) { results = mbSearch(q); render(); } }, 360);
    }
    function choose(btn) {
      if (!btn || btn.getAttribute('aria-disabled') === 'true') return;
      if (btn.dataset.g != null) { addGroup(btn); return; }
      if (btn.dataset.artist) { openArtist(results[+btn.dataset.i]); return; }
      const typed = !!btn.dataset.typed, r = typed ? null : results[+btn.dataset.i];
      let item;
      if (typed) { const m = q.split(/\s+[-–—]\s+/); item = m.length > 1 ? { artist: m[0], title: m.slice(1).join(' - '), typed: true } : { artist: 'Unknown artist', title: q, typed: true }; }
      else item = { artist: r.artist, title: r.title, year: r.year ? String(r.year) : '', mbid: r.mbid || '', type: (r.type || '').split(' ')[0].toLowerCase(), album: r.album || '' };
      onBefore?.();
      const w = mode === 'song'
        ? A.want.add({ kind: 'song', artist: item.artist, title: item.title, album: item.album || '', year: item.year || '', mbid: item.mbid || '', source: typed ? 'manual' : 'musicbrainz', note: typed ? 'Added as typed' : '', typed: typed || '' })
        : A.want.add({ kind: 'album', artist: item.artist, title: item.title, year: item.year || '', mbid: item.mbid || '', type: ['album', 'ep', 'single'].includes(item.type) ? item.type : '', source: typed ? 'manual' : 'musicbrainz', note: typed ? 'Added as typed' : '', typed: typed || '' });
      const img = btn.querySelector('img, .mbrow__blank');
      input.value = ''; field.classList.remove('typing'); input.setAttribute('aria-expanded', 'false');
      const from = img?.getBoundingClientRect();
      res.innerHTML = '';
      onAdded?.(w, from, img?.tagName === 'IMG' ? img.src : A.wantCover(w));
      A.toast(`Added ${item.title} to the wishlist`, { label: 'Undo', run: () => A.want.remove(w.id) });
    }
    input.addEventListener('input', search);
    input.addEventListener('keydown', (e) => {
      const rs = rows();
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
        if (!rs.length) return; e.preventDefault();
        sel = (sel + (e.key === 'ArrowDown' ? 1 : -1) + rs.length) % rs.length;
        rs.forEach((r, i) => r.setAttribute('aria-selected', String(i === sel)));
        input.setAttribute('aria-activedescendant', rs[sel].id); rs[sel].scrollIntoView({ block: 'nearest' });
      } else if (e.key === 'Enter') {
        e.preventDefault();
        if (disc && sel < 0) return;
        if (results.length || rs.length) choose(rs[sel >= 0 ? sel : 0]); else search();
      } else if (e.key === 'Escape') { input.value = ''; search(); }
    });
    res.addEventListener('click', (e) => choose(e.target.closest('.mbrow')));
  };
  /* A whole list at once (listin1): pasted or from a file, one "Artist - Album" to a line, or a table with those columns.
     Atlas reads it and says what is in the library already. Nothing goes on the wishlist before Joey has looked through it. */
  A.addList = function ({ deepcrate }) {
    const said = (n, one, many = one + 's') => `${n.toLocaleString('en-US')} ${n === 1 ? one : many}`;
    const { root, close } = A.sheet('<div class="wlist"></div>', { label: 'Add a whole list' }), box = root.querySelector('.wlist');
    let words = '';
    function ask(wrong = '') {
      box.innerHTML = `<h2>Add a whole list</h2><p class="muted">One album to a line, like “Radiohead - Kid A”. A year or a price behind it is fine. So is a table (CSV) with the columns Artist and Album or Title.</p>
        <div class="field field--area"><textarea rows="12" spellcheck="false" aria-label="The list" placeholder="Artist - Album"></textarea></div>
        <p class="wlist__say" role="status">${esc(wrong)}</p>
        <div class="wlist__acts"><button class="btn" type="button" data-l="read">Look through it</button>
          <label class="btn btn--soft">Choose a file<input type="file" accept=".txt,.csv,.tsv,text/plain,text/csv" hidden></label></div>`;
      const area = box.querySelector('textarea');
      area.value = words; area.focus();
      area.addEventListener('input', () => { words = area.value; });
      box.querySelector('input[type="file"]').addEventListener('change', async (e) => {
        const f = e.target.files[0]; if (!f) return;
        if (f.size > 200000) { box.querySelector('.wlist__say').textContent = 'That file is too large for a list of albums.'; return; }
        words = area.value = await f.text(); look();
      });
    }
    function look() {
      if (!words.trim()) { box.querySelector('.wlist__say').textContent = 'There is nothing in it yet.'; return; }
      box.querySelectorAll('button').forEach((b) => { b.disabled = true; });
      A.api.wants({ action: 'read', text: words }).then(review, (e) => ask(e.message));
    }
    function review(r) {
      const free = r.rows.filter((x) => !x.owned && !x.wanted).length;
      const row = (x, i) => {
        const why = x.owned ? 'In your library' : x.wanted ? 'On the wishlist' : '';
        return `<label class="wlist__row ${why ? 'is-here' : ''}"><input type="checkbox" data-i="${i}" ${why ? 'disabled' : 'checked'}><span><b>${esc(x.title)}</b><span class="muted">${esc(x.artist)}${x.year ? ' · ' + esc(x.year) : ''}</span></span>${why ? `<span class="pill">${why}</span>` : ''}</label>`;
      };
      const notes = [r.rows.length - free ? `${said(r.rows.length - free, 'album is', 'albums are')} here already.` : '', r.twice ? `${said(r.twice, 'line')} came twice.` : '', r.over ? `Only the first 500 are shown, ${r.over.toLocaleString('en-US')} more are in the list.` : ''].filter(Boolean).join(' ');
      box.innerHTML = `<h2>${free ? said(free, 'album') + ' to get' : 'Nothing new in it'}</h2><p class="muted">${notes} ${free ? 'Untick what you don’t want. Nothing is searched for before you add it.' : ''}</p>
        <div class="wlist__rows">${r.rows.map(row).join('')}</div>
        ${r.unclear.length ? `<h3 class="label">Not read: no artist and album</h3><ul class="wlist__un">${r.unclear.map((x) => `<li>${esc(x)}</li>`).join('')}</ul>` : ''}
        <p class="wlist__say" role="status"></p>
        <div class="wlist__acts">${free ? (deepcrate ? '<button class="btn" type="button" data-l="add"></button>' : '') + `<button class="btn ${deepcrate ? 'btn--soft' : ''}" type="button" data-l="mine"></button>` : ''}<button class="btn btn--ghost" type="button" data-l="back">Back to the list</button></div>`;
      const picked = () => [...box.querySelectorAll('[data-i]:checked:not(:disabled)')].map((x) => r.rows[+x.dataset.i]);
      const count = () => {
        const n = picked().length, add = box.querySelector('[data-l="add"]'), mine = box.querySelector('[data-l="mine"]');
        if (add) { add.textContent = `Add ${n}, deepcrate looks`; add.disabled = !n; }
        if (mine) { mine.textContent = deepcrate ? 'Add, I look myself' : `Add ${said(n, 'album')}`; mine.disabled = !n; }
      };
      box.onchange = count; count();
      box.querySelectorAll('[data-l="add"], [data-l="mine"]').forEach((b) => b.addEventListener('click', () => {
        const items = picked().map(({ artist, title, year }) => ({ artist, title, year }));
        box.querySelectorAll('button').forEach((x) => { x.disabled = true; });
        A.api.wants({ action: 'list', items, hold: deepcrate && b.dataset.l === 'mine' }).then((done) => {
          close(); A.want.reload();
          A.toast(`Added ${said(done.added.length, 'album')} to the wishlist`, done.added.length ? { label: 'Undo', run: () => A.api.wants({ action: 'remove', ids: done.added }).then(A.want.reload, (e) => A.fail(e, 'They couldn’t be taken off again')) } : undefined);
        }, (e) => { box.querySelector('.wlist__say').textContent = e.message; box.querySelectorAll('button').forEach((x) => { x.disabled = false; }); count(); });
      }));
    }
    box.addEventListener('click', (e) => {
      const b = e.target.closest('[data-l]'); if (!b) return;
      if (b.dataset.l === 'read') look();
      if (b.dataset.l === 'back') { box.onchange = null; ask(); }
    });
    ask();
  };
  /* Fly a cover from the results into a row of covers (FLIP). */
  A.flyCover = function (src, from, toEl, done) {
    if (!from || !toEl || A.reduced) { done?.(); return; }
    const to = toEl.getBoundingClientRect();
    const fl = document.createElement('img');
    fl.className = 'flyer'; fl.src = src; fl.alt = '';
    Object.assign(fl.style, { left: from.left + 'px', top: from.top + 'px', width: from.width + 'px', height: from.height + 'px' });
    document.body.appendChild(fl);
    gsap.to(fl, { x: to.left - from.left, y: to.top - from.top, width: to.width, height: to.height, borderRadius: 18, duration: 1.05, ease: 'expo.inOut', onComplete: () => { fl.remove(); done?.(); } });
  };
})();
