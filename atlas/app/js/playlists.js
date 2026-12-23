'use strict';
/* Playlists, a tab of the Library (slskmerge1, Dec 19: "Playlists will just be a tab where you can see unmerged apple
   music/spotify playlists not yet dealt with"; #library-playlists, opening on the ones not imported yet): the
   playlists brought over from Apple Music (tools/apple_import.py writes them to
   atlas/playlists/) and the ones read from a Spotify link (spotplay1), each song checked against the library on
   every look: in the library, on the wishlist or missing. One button puts all of a playlist's missing songs on the
   wishlist, with an Undo. Every playlist also has Import (Spotify's since spotplay1, Apple Music's since plimport1):
   its missing songs go on the wishlist and Doctor keeps a Navidrome playlist of the songs in the library, adding each
   one as it arrives. One that isn't imported is deleted by holding its card down (plhold1). In the claude.ai prototype a few made-up playlists stand in, built from the sample library. */
(function () {
  const A = window.Atlas, db = A.db, S = db.S, esc = A.esc;
  const SVG = {
    search: '<svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="11" cy="11" r="7"/><path d="M20 20l-4-4"/></svg>',
    chev: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 9l6 6 6-6"/></svg>',
    plus: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 5v14M5 12h14"/></svg>',
    back: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M15 6l-6 6 6 6"/></svg>',
    bin: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 7h16M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3"/></svg>',
    link: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1"/><path d="M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1"/></svg>',
  };
  // A link that is plainly to a Spotify playlist (the Inbox sends these here). The server reads the ID out of any form,
  // a spotify.link short link included, and says what's wrong with a link to anything else.
  const SP_PLAYLIST = /open\.spotify\.com\/(?:intl-[\w-]+\/)?(?:embed\/)?(?:user\/[^/]+\/)?playlist\/|spotify:(?:user:[^:]+:)?playlist:/i;
  const sp = { pending: '', busy: false };
  const plural = (n, one, many = one + 's') => `${A.fmtN(n)} ${n === 1 ? one : many}`;
  const ui = { q: '', sort: 'missing', show: 'todo', songs: 'all' };
  const imported = (p) => !!(p.nd && p.nd.on);
  const HOME = '#library-playlists';
  const HOLD = 850;   // how long a card is held down to delete it, in ms (plhold1)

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
    const brief = (p) => { const c = count(p); delete c.items; return c; };
    if (!id) return Promise.resolve({ playlists: lists.filter((p) => !sampleGone.has(p.id)).map(brief), removed: lists.filter((p) => sampleGone.has(p.id)).map(brief), built: true });
    const p = lists.find((x) => x.id === id);
    return p ? Promise.resolve(count(p)) : Promise.reject(new Error('That playlist isn’t here.'));
  }
  /* Delete a playlist that isn't imported from the page, and put it back (plhold1). Atlas only hides its own copy:
     Apple Music, Spotify, Navidrome and the wishlist keep what they have. */
  const sampleGone = new Set();
  function setGone(p, gone) {
    if (A.live) return A.api.playlistAction({ action: gone ? 'remove' : 'restore', id: p.id });
    sampleGone[gone ? 'add' : 'delete'](p.id);
    return Promise.resolve({ ok: true });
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
  // Spotify and Import (spotplay1, plimport1): only Atlas on the NAS reaches Spotify, Navidrome and Doctor; the prototype says so.
  const onNas = (what, msg) => (A.live ? what() : Promise.reject(new Error(msg || 'This works on the NAS only.')));
  const spRead = (url) => onNas(() => A.api.playlistAction({ action: 'spotify', url }), 'Reading Spotify works on the NAS only.');
  const spImport = (p) => onNas(() => A.api.playlistAction({ action: 'import', id: p.id }), 'Importing works on the NAS only.');
  const spAct = (action, p) => onNas(() => A.api.playlistAction({ action, id: p.id }));
  /* Open the Playlists page and read this link there (a Spotify playlist link pasted somewhere else, like the Inbox). */
  A.spotifyPlaylist = {
    test: (s) => SP_PLAYLIST.test(String(s || '')),
    read(link) { sp.pending = String(link || '').trim(); if (location.hash === HOME) A.emit('sp-read'); else A.go(HOME); },
  };

  /* What reading from Spotify gave, in words: how many songs, and what couldn't be read and why. */
  const nSkipped = (p) => (Array.isArray(p.skipped) ? p.skipped.length : p.skipped || 0);
  const readLine = (p) => {
    const got = p.n + nSkipped(p), total = Math.max(p.total || 0, got);
    return total > got ? `Read ${A.fmtN(got)} of ${plural(total, 'song')}` : `Read all ${plural(got, 'song')}`;
  };
  /* Plain text: what couldn't be read, and why. */
  const unreadText = (p) => {
    const skipped = nSkipped(p), out = [];
    if (p.unread) out.push(`Spotify’s public page lists only the first 100 songs, so the last ${plural(p.unread, 'song')} couldn’t be read.`);
    else if (p.maybeMore) out.push('Spotify’s public page lists at most 100 songs, so there may be more after these.');
    if (skipped) {
      const why = Array.isArray(p.skipped) ? [...new Set(p.skipped.map((x) => x.why))].join(', ') : '';
      out.push(`${plural(skipped, 'entry', 'entries')} left out${why ? ` (${why})` : ''}: nothing to look for.`);
    }
    return out.join(' ');
  };
  const ndOpen = (nd) => `/app/#/playlist/${encodeURIComponent(nd.id)}/show`;
  /* The Navidrome copy, as Doctor last left it. */
  const ndLine = (nd) => {
    if (!nd || !nd.on) return '';
    if (nd.off) return 'Doctor has no Navidrome login, so it can’t make the Navidrome playlist.';
    if (nd.waiting) return 'Doctor makes the Navidrome playlist within a minute or so.';
    if (nd.gone) return 'The Navidrome playlist was deleted in Navidrome, so Atlas leaves it alone. Import again to make it afresh.';
    if (nd.error && !nd.id) return `Doctor couldn’t make the Navidrome playlist: ${nd.error}. It tries again in a few minutes.`;
    const base = `In Navidrome as “${nd.name}”: ${plural(nd.count || 0, 'song')}.`;
    const edit = nd.edited ? ' You changed it in Navidrome, so Atlas only adds new songs to the end and never takes any out.' : ' Each missing song is added once it’s in the library.';
    return base + edit + (nd.error ? ` Last try: ${nd.error}.` : '');
  };

  /* ---------------------------------------------------------------- bits */
  /* A playlist's own cover (Apple Music's, plcovers1) when Atlas has one; else a grid of its albums' covers. */
  const ownArt = (p, cls) => `<img class="cov ${cls || ''}" src="${esc(p.art)}" alt="" loading="lazy" decoding="async">`;
  const art = (p) => {
    if (p.art) return `<span class="plcard__art plcard__art--one">${ownArt(p)}</span>`;
    const cs = (p.covers || []).map((k) => db.album[k]).filter(Boolean);
    if (cs.length >= 4) return `<span class="plcard__art">${cs.slice(0, 4).map((a) => A.coverImg(a)).join('')}</span>`;
    if (cs.length) return `<span class="plcard__art plcard__art--one">${A.coverImg(cs[0])}</span>`;
    return `<span class="plcard__art plcard__art--none" style="--h:${A.hash(p.name) % 360}"><b aria-hidden="true">${esc((p.name || '?').trim().charAt(0).toUpperCase())}</b></span>`;
  };
  const bar = (p) => p.n ? `<span class="plbar" role="img" aria-label="${A.fmtN(p.have)} of ${A.fmtN(p.n)} in the library, ${A.fmtN(p.wanted)} on the wishlist">`
    + `<i class="plbar__h" style="width:${(p.have / p.n) * 100}%"></i><i class="plbar__w" style="width:${(p.wanted / p.n) * 100}%"></i></span>` : '';
  const sumLine = (p) => p.missing ? `${A.fmtN(p.have)} of ${plural(p.n, 'song')} here · ${A.fmtN(p.missing)} missing` : p.n ? (p.wanted ? `All here or on the wishlist · ${plural(p.n, 'song')}` : `All ${plural(p.n, 'song')} here`) : 'No songs';
  const card = (p) => `<a class="plcard" href="#playlist-${esc(p.id)}"${imported(p) ? '' : ` data-hold="${esc(p.id)}" draggable="false" aria-keyshortcuts="Delete"`}>${art(p)}<b>${esc(p.name)}</b><span>${esc(sumLine(p))}${p.nd && p.nd.on ? ' · in Navidrome' : ''}</span>${bar(p)}</a>`;
  const goneCard = (p) => `<div class="plcard plcard--gone">${art(p)}<b>${esc(p.name)}</b><span>${esc(plural(p.n, 'song'))}${p.source ? ' · ' + esc(p.source) : ''}</span><button class="btn btn--soft btn--sm" type="button" data-back="${esc(p.id)}" aria-label="Put back ${esc(p.name)}">Put back</button></div>`;

  /* Press and hold (plhold1): the cover fills while a card is held down, and run(card) goes off when it's full. Letting
     go early, moving or scrolling stops it. A short press still opens the playlist; one that was let go late does not. */
  function holdDown(root, sel, run) {
    let el = null, x = 0, y = 0, at = 0, timer = 0, soon = 0, eat = false;
    const stop = () => {
      clearTimeout(timer); clearTimeout(soon);
      el?.querySelector('.plhold')?.remove();
      el = null;
    };
    root.addEventListener('pointerdown', (e) => {
      stop(); eat = false;
      const c = e.target.closest(sel);
      if (!c || !e.isPrimary || e.button !== 0) return;
      el = c; x = e.clientX; y = e.clientY; at = e.timeStamp;
      // the fill waits a moment, so a tap or the start of a scroll doesn't flash it
      soon = setTimeout(() => el?.querySelector('.plcard__art')?.insertAdjacentHTML('beforeend', `<span class="plhold" style="--hold:${HOLD - 180}ms"><i></i>${SVG.bin}</span>`), 180);
      timer = setTimeout(() => { const c2 = el; stop(); eat = true; navigator.vibrate?.(12); run(c2); }, HOLD);
    });
    root.addEventListener('pointermove', (e) => { if (el && Math.hypot(e.clientX - x, e.clientY - y) > 10) { eat = true; stop(); } });
    root.addEventListener('pointerup', (e) => { if (el) { eat = e.timeStamp - at > 450; stop(); } });
    ['pointercancel', 'pointerleave'].forEach((n) => root.addEventListener(n, stop));
    // a phone's own long press menu, and dragging the link away with a mouse, would both take the press over
    root.addEventListener('contextmenu', (e) => { if (el || eat) e.preventDefault(); });
    root.addEventListener('dragstart', (e) => { if (e.target.closest(sel)) e.preventDefault(); });
    root.addEventListener('click', (e) => { if (eat) { eat = false; e.preventDefault(); e.stopPropagation(); } }, true);
    return stop;
  }
  const dateText = (d) => { const t = Date.parse(d); return Number.isFinite(t) ? new Date(t).toLocaleDateString(undefined, { year: 'numeric', month: 'long', day: 'numeric' }) : ''; };
  const dcOn = () => !!(S.dc && S.dc.on);

  /* Import (any playlist): the missing songs onto the wishlist, and a Navidrome playlist that Doctor keeps filled. */
  function askImport(btn, p, done) {
    const rect = btn.getBoundingClientRect(), miss = p.missing || 0;
    const made = p.have ? `with the ${plural(p.have, 'song')} already in your library` : '(empty for now: none of its songs are in the library yet)';
    const pop = A.pop(rect.left + rect.width / 2, rect.bottom, `<h3>Import “${esc(p.name)}”?</h3>
      <p>Doctor makes a Navidrome playlist ${made}${miss ? `, and the ${plural(miss, 'missing song')} go on the wishlist${dcOn() ? ', where deepcrate starts looking for them. Each download waits in the Inbox for you to import' : ''}` : ''}.
      Every song that reaches the library later is added to the Navidrome playlist.</p>
      <div class="pop__acts"><button class="btn" type="button" data-yes>${SVG.plus} Import</button><button class="btn btn--soft" type="button" data-no>Not now</button></div>`);
    pop.panel.onclick = (e) => {
      if (e.target.closest('[data-no]')) { pop.close('no'); return; }
      if (!e.target.closest('[data-yes]') || sp.busy) return;
      pop.close('yes'); sp.busy = true; btn.disabled = true;
      spImport(p).then((res) => {
        const more = res.full ? ` ${plural(res.full, 'song')} didn’t fit on the wishlist (it holds 5,000).` : '';
        A.toast(`Imported. ${res.added ? `${plural(res.added, 'song')} went on the wishlist. ` : ''}Doctor makes the Navidrome playlist next.${more}`);
        if (A.live) A.want.reload();
        done(res);
      }).catch((err) => { btn.disabled = false; A.fail(err, 'Couldn’t import it'); }).finally(() => { sp.busy = false; });
    };
  }

  /* ---------------------------------------------------------------- the list */
  const SORTS = [['missing', 'Most missing'], ['name', 'Name'], ['have', 'Most in the library'], ['size', 'Biggest'], ['added', 'Newest']];
  const SHOW = [['todo', 'Not imported yet'], ['all', 'All'], ['some', 'Songs to find'], ['done', 'All here']];
  const shows = (p, k) => (k === 'all' || (k === 'todo' ? !imported(p) : k === 'some' ? p.missing : p.n && !p.missing));
  // the old #playlists address leads to the Library's tab
  A.pages.playlists = {
    theme: 'paper', title: 'Library',
    render(main) { main.innerHTML = '<div class="page wrap"></div>'; setTimeout(() => location.replace(HOME), 0); },
  };
  A.playlistsTab = function (main, tabs) {
    {
      main.innerHTML = `<div class="page wrap">
        <header class="phead"><div><h1>Library</h1><p class="phead__sub" id="plSub">Checking your playlists against the library…</p></div>
          <a class="btn btn--soft" href="#wishlist">Wishlist</a></header>${tabs || ''}
        <section class="plsp" aria-label="Import a Spotify playlist">
          <form class="plsp__form" id="plSp"><label class="field field--xl">${SVG.link}<span class="sr-only">Spotify playlist link</span><input id="plSpQ" type="text" inputmode="url" autocomplete="off" spellcheck="false" placeholder="Paste a Spotify playlist link" value="${esc(sp.pending)}"></label>
            <button class="btn" type="submit" id="plSpGo">Read it</button></form>
          <p class="small muted plsp__how">Any public playlist: in Spotify, Share → Copy link to playlist. Atlas reads it, then you choose whether to import it.</p>
          <div id="plSpOut" aria-live="polite"></div></section>
        <div class="bar"><div class="field">${SVG.search}<input id="plQ" type="search" autocomplete="off" placeholder="Find a playlist" aria-label="Find a playlist" value="${esc(ui.q)}"></div>
          <label class="selwrap"><span class="sr-only">Sort playlists</span><select id="plSort">${SORTS.map(([k, l]) => `<option value="${k}" ${ui.sort === k ? 'selected' : ''}>${l}</option>`).join('')}</select>${SVG.chev}</label>
          <div class="chips" role="group" aria-label="Show" id="plShow"></div></div>
        <p class="lib__count" id="plCount" aria-live="polite"></p><div class="plgrid" id="plGrid"></div></div>`;
      const grid = main.querySelector('#plGrid'), sub = main.querySelector('#plSub'), chips = main.querySelector('#plShow'), cnt = main.querySelector('#plCount');
      let lists = null, gone = [], alive = true, last = { built: true };
      const inView = () => { const f = A.fold(ui.q.trim()); return (ui.show === 'gone' ? gone : lists.filter((p) => shows(p, ui.show))).filter((p) => !f || A.fold(p.name).includes(f)); };
      // The filters with their numbers, and the line above the cards.
      const counts = (n) => {
        chips.innerHTML = [...SHOW, ...(gone.length ? [['gone', 'Deleted']] : [])].map(([k, l]) => `<button class="chip" type="button" data-show="${k}" aria-pressed="${ui.show === k}">${l} <b>${A.fmtN(k === 'gone' ? gone.length : lists.filter((p) => shows(p, k)).length)}</b></button>`).join('');
        const can = ui.show !== 'gone' && inView().some((p) => !imported(p));
        cnt.textContent = [n && (n !== lists.length || ui.show === 'gone') ? plural(n, 'playlist') : '', can ? 'Hold one down to delete it' : ''].filter(Boolean).join(' · ');
      };
      const paint = () => {
        if (!lists) return;
        if (ui.show === 'gone' && !gone.length) ui.show = 'todo';
        const f = A.fold(ui.q.trim());
        let list = inView();
        const by = { missing: (a, b) => b.missing - a.missing, name: (a, b) => a.name.localeCompare(b.name), have: (a, b) => b.have - a.have, size: (a, b) => b.n - a.n, added: (a, b) => String(b.added || '').localeCompare(String(a.added || '')) }[ui.sort];
        list = list.sort((a, b) => by(a, b) || a.name.localeCompare(b.name));
        counts(list.length);
        A.paged(grid, list, ui.show === 'gone' ? goneCard : card, ui.show === 'todo' && !f && lists.length
          ? '<div class="empty" style="grid-column:1/-1"><b>Every playlist is imported</b><span>Each one is a Navidrome playlist that Doctor keeps filled.</span><button class="btn btn--soft" type="button" data-show="all">Show them all</button></div>'
          : `<div class="empty" style="grid-column:1/-1"><b>No playlists match</b><span>Try another word.</span></div>`, 120);
      };
      const head = (j) => {
        const songs = lists.reduce((s, p) => s + p.n, 0), have = lists.reduce((s, p) => s + p.have, 0), missing = lists.reduce((s, p) => s + p.missing, 0);
        const src = [...new Set(lists.map((p) => p.source).filter(Boolean))].join(' and ') || 'imported';
        const todo = lists.filter((p) => !imported(p)).length;
        S.plTodo = todo; main.querySelectorAll('[data-pltodo]').forEach((b) => { b.textContent = todo ? A.fmtN(todo) : ''; });
        sub.textContent = lists.length
          ? `${plural(lists.length, 'playlist')} from ${src}: ${A.fmtN(songs)} songs, ${A.fmtN(have)} of them in the library and ${A.fmtN(missing)} missing. ${todo ? `${plural(todo, 'playlist')} ${todo === 1 ? 'isn’t' : 'aren’t'} imported yet: open one to make it a Navidrome playlist or put its missing songs on the wishlist.` : 'Every one is imported into Navidrome.'}${j.built ? '' : ' The library index isn’t built yet, so nothing shows as in the library until Atlas’s next build.'}`
          : 'No playlists here yet. Paste a Spotify playlist link below, or bring your Apple Music playlists over with tools/apple_import.py.';
      };
      const fetchAll = () => load().then((j) => {
        if (!alive) return;
        lists = j.playlists || []; gone = j.removed || []; last = j;
        head(j); paint();
      }, (e) => { if (alive) { sub.textContent = ''; grid.innerHTML = `<div class="empty" style="grid-column:1/-1"><b>Couldn’t read the playlists</b><span>${esc(A.api.errText(e))}</span></div>`; } });
      fetchAll();

      /* ---- delete one that isn't imported: hold its card down, or press Delete on it. Undo is in the toast, and the
         Deleted filter keeps every one. Only the card goes, so the page stays where it is for the next one. */
      const putBack = (p) => setGone(p, false).then(() => {
        gone = gone.filter((x) => x.id !== p.id);
        if (lists && !lists.some((x) => x.id === p.id)) lists.push(p);
        if (alive) { head(last); paint(); }
      }).catch((err) => A.fail(err, 'Couldn’t put it back'));
      const drop = (el) => {
        const p = lists && lists.find((x) => x.id === el.dataset.hold);
        if (!p || imported(p)) return;
        lists = lists.filter((x) => x !== p); gone = [...gone, p];
        head(last);
        const left = inView().length, next = el.nextElementSibling || el.previousElementSibling;
        if (document.activeElement === el && next?.matches('.plcard')) next.focus({ preventScroll: true });
        el.removeAttribute('data-hold'); el.classList.add('plcard--going');
        setTimeout(() => { el.remove(); if (alive && !left) paint(); }, A.reduced ? 0 : 220);
        counts(left);
        const sent = setGone(p, true);
        A.toast(`Deleted “${p.name}”.`, { label: 'Undo', run: () => sent.then(() => putBack(p), () => {}) });
        sent.catch((err) => {
          gone = gone.filter((x) => x !== p); lists.push(p);
          if (alive) { head(last); paint(); }
          A.fail(err, 'Couldn’t delete it');
        });
      };
      const offHold = holdDown(grid, '.plcard[data-hold]', drop);
      grid.addEventListener('keydown', (e) => { const c = e.key === 'Delete' && e.target.closest('.plcard[data-hold]'); if (c) { e.preventDefault(); drop(c); } });
      grid.addEventListener('click', (e) => {
        const b = e.target.closest('[data-back]'), p = b && gone.find((x) => x.id === b.dataset.back);
        if (p) { b.disabled = true; putBack(p).then(() => A.toast(`“${p.name}” is back.`)); }
      });

      main.querySelector('#plQ').addEventListener('input', (e) => { ui.q = e.target.value; paint(); });
      main.querySelector('#plSort').addEventListener('change', (e) => { ui.sort = e.target.value; paint(); });
      chips.addEventListener('click', (e) => { const b = e.target.closest('[data-show]'); if (b) { ui.show = b.dataset.show; paint(); } });
      grid.addEventListener('click', (e) => { const b = e.target.closest('[data-show]'); if (b) { ui.show = b.dataset.show; paint(); } });

      /* ---- read a Spotify playlist from its link, say what came over, and offer Import */
      const spForm = main.querySelector('#plSp'), spQ = main.querySelector('#plSpQ'), spGo = main.querySelector('#plSpGo'), spOut = main.querySelector('#plSpOut');
      const spShow = (p) => {
        const left = unreadText(p);
        spOut.innerHTML = `<div class="plsp__got"><b>${esc(readLine(p))} from “${esc(p.name)}”${p.owner ? ` by ${esc(p.owner)}` : ''}.</b>
          ${left ? `<p>${esc(left)}</p>` : ''}
          <p>${p.n ? `${A.fmtN(p.have)} ${p.have === 1 ? 'is' : 'are'} in your library${p.wanted ? `, ${A.fmtN(p.wanted)} on the wishlist` : ''} and ${A.fmtN(p.missing)} ${p.missing === 1 ? 'isn’t' : 'aren’t'}.` : 'There are no songs to look for.'}</p>
          ${p.nd && p.nd.on ? `<p>${esc(ndLine(p.nd))}</p>` : ''}
          <div class="pl__acts">${p.n && !(p.nd && p.nd.on) ? `<button class="btn" type="button" data-import>${SVG.plus} Import</button>` : ''}<a class="btn btn--soft" href="#playlist-${esc(p.id)}">Open the playlist</a></div></div>`;
        spOut.querySelector('[data-import]')?.addEventListener('click', (e) => askImport(e.currentTarget, p, (res) => { spShow(res.playlist || p); fetchAll(); }));
      };
      const spRun = (link) => {
        if (sp.busy || !link) return;
        sp.busy = true; spGo.disabled = true; spGo.textContent = 'Reading…';
        spOut.innerHTML = '<p class="muted">Reading the playlist from Spotify…</p>';
        spRead(link).then((res) => {
          sp.pending = '';
          if (!alive) return;
          spQ.value = '';
          spShow(res.playlist);
          fetchAll();
        }, (err) => { if (alive) spOut.innerHTML = `<p class="plsp__bad">${esc(A.api.errText(err))}</p>`; })
          .finally(() => { sp.busy = false; if (alive) { spGo.disabled = false; spGo.textContent = 'Read it'; } });
      };
      spForm.addEventListener('submit', (e) => { e.preventDefault(); spRun(spQ.value.trim()); });
      const offRead = A.on('sp-read', () => { spQ.value = sp.pending; spRun(sp.pending); });
      if (sp.pending) spRun(sp.pending);

      const off = A.on('wants', () => { if (!A.live) fetchAll(); });
      return () => { alive = false; offHold(); off(); offRead(); };
    }
  };

  /* ---------------------------------------------------------------- one playlist */
  const STATES = [['all', 'All'], ['missing', 'Missing'], ['have', 'In the library'], ['wanted', 'On the wishlist']];
  A.pages.playlist = {
    theme: 'paper', title: 'Playlist',
    render(main, r) {
      const id = r.params[0];
      main.innerHTML = `<div class="page wrap"><a class="pl__back ulink" href="${HOME}">${SVG.back} All playlists</a><div id="plOne"><p class="phead__sub">Checking the songs against the library…</p></div></div>`;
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
      // What was read from Spotify (Spotify playlists only), and the Navidrome copy (any imported playlist).
      const info = () => {
        const nd = p.nd || {}, out = [];
        if (p.spotify) {
          const left = unreadText(p);
          out.push(`<p>${esc(readLine(p))} from Spotify${p.modified ? ` on ${esc(dateText(p.modified))}` : ''}.${left ? ' ' + esc(left) : ''}</p>`);
          if (Array.isArray(p.skipped) && p.skipped.length) out.push(`<details class="plsp__skip"><summary>Left out (${A.fmtN(p.skipped.length)})</summary><ul>${p.skipped.slice(0, 100).map((x) => `<li>${esc(x.title)} <span class="muted">· ${esc(x.why)}</span></li>`).join('')}</ul></details>`);
        }
        if (nd.on) out.push(`<p class="plsp__nd">${esc(ndLine(nd))}${nd.id ? ` <a class="ulink" href="${ndOpen(nd)}" target="_blank" rel="noopener">Open in Navidrome ↗</a>` : ''}</p>`);
        return out.length ? `<div class="plsp__info">${out.join('')}</div>` : '';
      };
      // Import is there for every playlist (Apple Music's too, plimport1) until it's in Navidrome; Wishlist alone stays
      // for putting the missing songs on the wishlist without a Navidrome playlist.
      const acts = () => {
        const nd = p.nd || {}, out = [], importing = p.n && (!nd.on || nd.gone);
        if (importing) out.push(`<button class="btn" type="button" id="plImport">${SVG.plus} Import</button>`);
        if (p.missing) out.push(`<button class="btn${importing || p.spotify ? ' btn--soft' : ''}" type="button" id="plWish">${SVG.plus} Wishlist ${plural(p.missing, 'missing song')}</button>`);
        if (p.spotify) {
          out.push(`<button class="btn btn--soft" type="button" id="plReread">Read again from Spotify</button>`);
          if (p.url) out.push(`<a class="btn btn--soft" href="${esc(p.url)}" target="_blank" rel="noopener">Spotify ↗</a>`);
        }
        if (nd.on && !nd.gone) out.push(`<button class="btn btn--soft" type="button" id="plNdOff">Stop updating Navidrome</button>`);
        if (!nd.on) out.push(`<button class="btn btn--soft" type="button" id="plDelete">Delete</button>`);
        else if (p.spotify) out.push(`<button class="btn btn--soft" type="button" id="plForget">Remove from Atlas</button>`);
        if (!out.length) return `<p class="muted">${p.n ? 'Nothing missing: every song is in the library or on the wishlist.' : ''}</p>`;
        return out.join('');
      };
      const paint = () => {
        document.title = `${p.name} · Atlas`;
        const added = dateText(p.added);
        box.innerHTML = `<header class="phead pl__head">${p.art ? `<div class="pl__art">${ownArt(p)}</div>` : ''}<div><h1>${esc(p.name)}</h1>
            <p class="phead__sub">${esc(p.source || 'Imported')} playlist${p.owner ? ' by ' + esc(p.owner) : ''}${added ? ' · added ' + esc(added) : ''} · ${plural(p.n, 'song')}</p>
            ${info()}
            <div class="nums"><div><b>${A.fmtN(p.have)}</b><span>in the library</span></div><div><b>${A.fmtN(p.wanted)}</b><span>on the wishlist</span></div><div><b>${A.fmtN(p.missing)}</b><span>missing</span></div></div>
            ${bar(p)}</div>
          <div class="pl__acts">${acts()}</div></header>
          <section class="sec"><div class="sec__head"><h2>Songs</h2><div class="seg seg--sm" role="group" aria-label="Show" id="plSeg"></div></div><ol class="tracks" id="plSongs"></ol></section>`;
        paintSongs();
      };
      let again = 0, tries = 0;
      const fetchOne = () => load(id).then((j) => {
        if (!alive) return;
        p = j; paint();
        // While Doctor hasn't made the Navidrome playlist yet, look again every 10 seconds (for up to 5 minutes).
        clearTimeout(again);
        if (p.nd && p.nd.waiting && tries++ < 30) again = setTimeout(fetchOne, 10000);
      }, (e) => { if (alive) box.innerHTML = `<div class="empty"><b>This playlist isn’t here</b><span>${esc(A.api.errText(e))}</span><a class="btn" href="${HOME}">All playlists</a></div>`; });
      fetchOne();
      const spButton = (btn, run, ok) => {
        if (busy) return;
        busy = true; btn.disabled = true;
        run().then((res) => { if (alive) ok(res); }).catch((err) => { btn.disabled = false; A.fail(err, 'Couldn’t do that'); }).finally(() => { busy = false; });
      };
      const askForget = (btn) => {
        const rect = btn.getBoundingClientRect();
        const pop = A.pop(rect.left + rect.width / 2, rect.bottom, `<h3>Remove “${esc(p.name)}” from Atlas?</h3>
          <p>It goes from this page.${p.nd && p.nd.on ? ' Atlas stops updating the Navidrome playlist, which stays in Navidrome as it is.' : ''} Songs it put on the wishlist stay there. You can read it again from its link at any time.</p>
          <div class="pop__acts"><button class="btn" type="button" data-yes>Remove</button><button class="btn btn--soft" type="button" data-no>Keep it</button></div>`);
        pop.panel.onclick = (e) => {
          if (e.target.closest('[data-no]')) { pop.close('no'); return; }
          if (!e.target.closest('[data-yes]')) return;
          pop.close('yes');
          spButton(btn, () => spAct('forget', p), () => { A.toast(`Removed “${p.name}” from Atlas.`); A.go(HOME); });
        };
      };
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
        const imp = e.target.closest('#plImport');
        if (imp) { askImport(imp, p, (res) => { if (alive) { tries = 0; if (res.playlist) { p = res.playlist; paint(); } fetchOne(); } }); return; }
        const rr = e.target.closest('#plReread');
        if (rr) {
          spButton(rr, () => spRead(p.url || 'https://open.spotify.com/playlist/' + p.spotify), (res) => {
            p = res.playlist; paint();
            A.toast(`${readLine(p)} from Spotify.`);
          });
          return;
        }
        const nOff = e.target.closest('#plNdOff');
        if (nOff) { spButton(nOff, () => spAct('ndoff', p), (res) => { p = res.playlist; paint(); A.toast('Atlas stopped updating the Navidrome playlist. It stays in Navidrome as it is.'); }); return; }
        const del = e.target.closest('#plDelete');
        if (del) {
          const was = p;
          spButton(del, () => setGone(was, true), () => {
            A.go(HOME);
            A.toast(`Deleted “${was.name}”.`, { label: 'Undo', run: () => setGone(was, false).then(() => A.go('#playlist-' + was.id), (err) => A.fail(err, 'Couldn’t put it back')) });
          });
          return;
        }
        const fg = e.target.closest('#plForget');
        if (fg) { askForget(fg); return; }
        const add = e.target.closest('[data-add]');
        if (!add || !p) return;
        const row = p.items[+add.dataset.add];
        const w = A.want.add(songWant(p, row));
        row.state = 'wanted'; p.missing--; p.wanted++;
        paint();
        A.toast(`Added ${row.title} to the wishlist`, { label: 'Undo', run: () => { A.want.remove(w.id); row.state = 'missing'; p.missing++; p.wanted--; paint(); } });
      });
      return () => { alive = false; clearTimeout(again); };
    },
  };
})();
