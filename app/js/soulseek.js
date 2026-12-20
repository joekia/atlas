'use strict';
/* Soulseek in the Inbox (soulseek1, Dec 14; slskmerge1, Dec 19: "merge Soulseek and Inbox"): slskd in Atlas, on
   slskd's own API. The Inbox page (inbox.js) hosts it: its Downloads and Search tabs come from A.slsk.mount, and the
   "Soulseek stats" panel under its tabs from A.slsk.stats.
   Downloads: slskd's downloads, compact like slskd's own list, every folder's files shown (Fold all folds them), with
   Stop, Try again and Remove from the list. Search: slskd's searches, the running ones first, each one opening in
   place and following its answers live, so several can be open at once (Joey: "update in real time current searches
   instead of focusing on one"). Answers sort by best match, bit depth and sample rate, bitrate, size or speed. A
   folder can be looked in for the files the search didn't show (slskd's "Search for Additional Files in This
   Directory"), and "Get whole folders" makes Get ask for everything in it. Clear all forgets slskd's searches.
   Everything still lands in slskd's complete folder, so Doctor checks it and it waits in the Inbox. Atlas's server
   holds the key (atlas/slskd.json); this page only talks to Atlas (GET api/slskd, api/slskd/searches,
   api/slskd/search/<id>, api/slskd/stats, POST api/slskd).
   Routes: #inbox-downloads, #inbox-search (the old #soulseek and #soulseek-search lead there). A.slsk.find(words)
   opens the search with those words: the Wishlist and Doctor's "Stuck in slskd" list use it. In the claude.ai
   prototype it shows made-up downloads and changes nothing. */
(function () {
  const A = window.Atlas, S = A.db.S, esc = A.esc;
  const ICON = {
    search: '<svg viewBox="0 0 24 24"><circle cx="11" cy="11" r="7"/><path d="M20 20l-4-4"/></svg>',
    get: '<svg viewBox="0 0 24 24"><path d="M12 4v11M7 10l5 5 5-5"/><path d="M4 16v4h16v-4"/></svg>',
    chev: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 9l6 6 6-6"/></svg>',
    x: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18"/></svg>',
    folder: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3 6h7l2 2h9v11H3z"/></svg>',
  };
  const human = (n) => { n = Math.max(0, +n || 0); for (const u of ['B', 'KB', 'MB', 'GB', 'TB']) { if (n < 1024 || u === 'TB') return (u === 'B' || u === 'KB' ? Math.round(n) : n.toFixed(1)) + ' ' + u; n /= 1024; } return ''; };
  const speed = (b) => (b > 0 ? human(b) + '/s' : '');
  const plural = (n, w) => `${A.fmtN(n)} ${w}${n === 1 ? '' : 's'}`;
  const people = (n) => (n === 1 ? '1 person' : `${A.fmtN(n)} people`);
  const store = (k, v) => { try { if (v === undefined) return localStorage.getItem(k); localStorage.setItem(k, v); } catch { /* private mode: it lasts this visit */ } return null; };
  const OPEN = 'atlas-slsk-open';      // the searches you have open (this tab only)
  const SORT = 'atlas-slsk-sort', WHOLE = 'atlas-slsk-whole', FOLD = 'atlas-slsk-fold', STATS = 'atlas-slsk-stats', RANGE = 'atlas-slsk-range';

  /* Words for a Soulseek search from a title or a folder name: brackets, years in them and punctuation go. A word that
     starts with "-" leaves results out on Soulseek, so a dash never starts one here. */
  const clean = (s) => String(s || '').replace(/[([{][^)\]}]*[)\]}]/g, ' ').replace(/[^\p{L}\p{N}'’]+/gu, ' ').replace(/\s+/g, ' ').trim();

  /* ---------------------------------------------------------------- talking to Atlas (or the prototype's pretend slskd) */
  const P = A.live ? null : makeSample();
  async function ask(method, path, body) {
    if (!A.live) return P.ask(method, path, body);
    const r = await fetch(path, method === 'GET' ? { credentials: 'same-origin', cache: 'no-store' }
      : { method, credentials: 'same-origin', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });
    let j = {};
    try { j = await r.json(); } catch { /* not JSON: the message below says so */ }
    if (!r.ok || j.ok === false) { const e = new Error(j.error || `Atlas answered ${r.status}`); e.nokey = !!j.nokey; throw e; }
    return j;
  }
  const act = (body) => ask('POST', 'api/slskd', body);

  const st = {
    view: null, err: null, list: null, res: {}, asked: new Set(), pending: '', allS: false, browse: {}, songs: new Set(),
    open: [], sort: store(SORT) || 'best', whole: store(WHOLE) === '1', foldAll: store(FOLD) === '1', flip: new Set(),
    stats: null, statsErr: null, range: store(RANGE) || '30d', arm: 0,
  };
  try { st.open = JSON.parse(sessionStorage.getItem(OPEN) || '[]').filter((x) => typeof x === 'string').slice(0, 12); } catch { st.open = []; }
  const keepOpen = () => { try { sessionStorage.setItem(OPEN, JSON.stringify(st.open)); } catch { /* it lasts until the page goes */ } };
  const listeners = new Set();
  const changed = () => listeners.forEach((f) => f());

  A.slsk = {
    clean,
    /* Open the search with these words and start it (a press on Find on Soulseek, so a search is what was asked for). */
    find(words) { st.pending = clean(words); if (location.hash === '#inbox-search') A.emit('slsk-find'); else A.go('#inbox-search'); },
    /* how many folders slskd is busy with, for the Downloads tab */
    busy: () => (st.view ? st.view.downloads.filter((g) => g.state === 'active' || g.state === 'queued').length : 0),
    onChange(f) { listeners.add(f); return () => listeners.delete(f); },
    /* one look at slskd for the Inbox's other tabs (the Downloads count, the stats line), at most every 30 seconds */
    peek() {
      if (st.peeked && Date.now() - st.peeked < 30000) return;
      st.peeked = Date.now();
      ask('GET', 'api/slskd').then((v) => { st.view = v; st.err = null; changed(); }, () => {});
    },
  };

  function errHTML(e) {
    const nokey = e.nokey;
    return `<div class="status"><div class="status__row"><span class="dot" style="--c:var(--bad)"></span><div><b>${esc(e.message)}</b><span>${nokey
      ? 'Atlas reaches slskd with a key of its own, kept on the NAS in Atlas’s folder (slskd.json). The one-off slskdkey1 put it there and into slskd.yml; without it Atlas can’t see slskd.'
      : 'slskd runs as its own app on the NAS. When it’s back, this page picks it up again.'}</span></div><button class="btn btn--soft btn--sm" type="button" data-s="reload">Try again</button></div></div>`;
  }

  /* ---------------------------------------------------------------- downloads: compact, every folder's files shown */
  const STATE = {
    active: ['Downloading', 'accent'], queued: ['Waiting', ''], done: ['Downloaded', 'ok'], partial: ['Some files failed', 'warn'], failed: ['Failed', 'bad'],
  };
  const FSTATE = { active: 'Downloading', queued: 'Waiting', done: 'Done', failed: 'Failed' };
  const gkey = (g) => g.user + '\n' + g.dir;
  const folded = (g) => st.foldAll !== st.flip.has(gkey(g));
  function fileRow(f) {
    const pct = f.state === 'done' ? 100 : Math.round((100 * f.got) / (f.size || 1));
    const what = f.state === 'active' ? `${pct}%${f.speed ? ' · ' + speed(f.speed) : ''}`
      : f.state === 'queued' ? (f.place ? `waiting, number ${f.place}` : 'waiting')
        : f.state === 'failed' ? f.why || 'failed' : 'done';
    return `<li data-state="${f.state}"><span class="sdl__fn" title="${esc(f.name)}">${esc(f.name)}</span><span class="sdl__fs">${human(f.size)}</span>
      <span class="sdl__fp" aria-hidden="true"><i style="width:${f.state === 'queued' ? 0 : Math.max(f.state === 'failed' ? 0 : 2, pct)}%"></i></span><span class="sdl__ft">${esc(what)}</span></li>`;
  }
  function dlGroup(g) {
    const [label, tone] = STATE[g.state] || ['', ''];
    const c = g.count || {}, bad = c.failed || 0, shut = folded(g);
    const acts = (g.state === 'active' || g.state === 'queued' ? '<button class="btn btn--soft btn--xs" type="button" data-s="cancel">Stop</button>' : '')
      + (bad ? '<button class="btn btn--xs" type="button" data-s="retry">Try again</button>' : '')
      + (g.state === 'done' ? '<a class="btn btn--soft btn--xs" href="#inbox">Inbox</a>' : '')
      + (g.state !== 'active' && g.state !== 'queued' ? `<button class="btn btn--ghost btn--xs" type="button" data-s="forget" aria-label="Remove ${esc(g.folder)} from the list">Remove</button>` : '');
    const pill = `<span class="pill pill--sm ${tone ? 'pill--' + tone : ''}">${g.state === 'active' ? '<span class="ibx__spin" aria-hidden="true"></span>' : ''}${label}${g.state === 'active' ? ` ${Math.round(g.pct)}%` : ''}${bad && g.state !== 'failed' ? ` · ${bad} failed` : ''}</span>`;
    return `<section class="sdl__g" data-user="${esc(g.user)}" data-dir="${esc(g.dir)}" data-state="${g.state}" ${shut ? 'data-shut' : ''}>
      <div class="sdl__h"><button class="sdl__tog" type="button" data-s="fold" aria-expanded="${!shut}" aria-label="${shut ? 'Show' : 'Hide'} the files of ${esc(g.folder)}">${ICON.chev}</button>
        <div class="sdl__name"><b title="${esc(g.dir)}">${esc(g.folder)}</b><span>${plural(g.files.length, 'file')} · ${human(g.size)} · from ${esc(g.user)}${g.at ? ' · ' + A.when(g.at) : ''}${g.speed ? ' · ' + speed(g.speed) : ''}</span></div>
        <div class="sdl__st">${pill}${g.state === 'active' ? `<span class="dlbar" aria-hidden="true"><i style="width:${Math.max(3, g.pct)}%"></i></span>` : ''}</div>
        <div class="sdl__acts">${acts}</div></div>
      ${shut ? '' : `<ul class="sdl__files">${g.files.map(fileRow).join('')}</ul>`}</section>`;
  }
  function downloadsHTML() {
    if (st.err) return errHTML(st.err);
    const v = st.view;
    if (!v) return '<div class="empty"><b>Asking slskd…</b></div>';
    const L = v.downloads, n = (s) => L.filter((g) => g.state === s).length;
    if (!L.length) return `<div class="empty"><b>No downloads</b><span>Search Soulseek and get a folder, or let deepcrate work through the wishlist.</span><a class="btn btn--sm" href="#inbox-search">${ICON.search} Search</a></div>`;
    const done = L.filter((g) => g.state !== 'active' && g.state !== 'queued').length;
    const allShut = L.every(folded);
    return `<div class="ibx__bar sdl__bar"><p class="muted">${[n('active') && `${n('active')} downloading`, n('queued') && `${n('queued')} waiting`, n('done') && `${n('done')} downloaded`, (n('partial') + n('failed')) && `${n('partial') + n('failed')} with failed files`].filter(Boolean).join(' · ')}</p>
      <div class="row"><button class="btn btn--quiet btn--sm" type="button" data-s="foldall" aria-pressed="${allShut}">${allShut ? 'Unfold all' : 'Fold all'}</button>
      ${done ? '<button class="btn btn--quiet btn--sm" type="button" data-s="clear">Clear finished from the list</button>' : ''}</div></div>
      <p class="small muted slk__note">Each finished folder goes from slskd to Doctor’s check, then waits in the <a class="link" href="#inbox">Inbox</a>. A folder with a failed file stays in slskd until you send it on from <a class="link" href="#doctor-intake">Doctor</a>.</p>
      <div class="sdl">${L.map(dlGroup).join('')}</div>`;
  }

  /* ---------------------------------------------------------------- search */
  const SORTS = [['best', 'Best match'], ['quality', 'Bit depth and sample rate'], ['kbps', 'Bitrate'], ['size', 'Size'], ['speed', 'Upload speed']];
  const lossless = (x) => (x.rank >= 4 ? 1 : 0);
  const BY = {
    quality: (a, b) => lossless(b) - lossless(a) || (b.depth || 0) - (a.depth || 0) || (b.rate || 0) - (a.rate || 0) || (b.kbps || 0) - (a.kbps || 0),
    kbps: (a, b) => (b.kbps || 0) - (a.kbps || 0) || lossless(b) - lossless(a),
    size: (a, b) => b.size - a.size,
    speed: (a, b) => (b.free ? 1 : 0) - (a.free ? 1 : 0) || b.speed - a.speed,
  };
  const sorted = (L) => (BY[st.sort] ? [...L].sort((a, b) => BY[st.sort](a, b) || 0) : L);
  const rkey = (sid, x) => sid + '\n' + x.user + '\n' + x.dir;
  function browseHTML(sid, x) {
    const b = st.browse[x.user + '\n' + x.dir];
    if (!b) return '';
    if (b.busy) return '<p class="small muted slk__bnote"><span class="ibx__spin" aria-hidden="true"></span>Asking them for the whole folder…</p>';
    if (b.err) return `<p class="small slk__bnote" data-tone="bad">${esc(b.err)}</p>`;
    const more = b.songs - x.songs;
    return `<div class="slk__browse"><p class="small"><b>${more > 0 ? `${plural(more, 'more song')} in the folder` : 'Nothing more in the folder'}</b> · ${plural(b.songs, 'song')}${b.files > b.songs ? ` and ${plural(b.files - b.songs, 'other file')}` : ''} · ${human(b.size)}</p>
      <ul class="files">${b.list.map((s) => `<li><b>${esc(s.name)}</b><span>${s.length ? A.dur(s.length) + ' · ' : ''}${human(s.size)}</span></li>`).join('')}${b.other.map((s) => `<li class="muted"><b>${esc(s.name)}</b><span>${human(s.size)}</span></li>`).join('')}</ul>
      ${st.asked.has(rkey(sid, x)) ? '' : `<button class="btn btn--sm" type="button" data-s="get-whole">${ICON.get} Get all ${plural(b.files, 'file')}</button>`}</div>`;
  }
  function resultRow(sid, x) {
    const k = rkey(sid, x), asked = st.asked.has(k), fk = x.user + '\n' + x.dir;
    const looked = st.browse[fk] && !st.browse[fk].err && !st.browse[fk].busy;
    return `<article class="drow drow--plain slk__row" data-sid="${esc(sid)}" data-user="${esc(x.user)}" data-dir="${esc(x.dir)}">
      <div class="drow__t"><b>${esc(x.folder)}</b><span>${x.parent ? `<span class="ibx__folder" title="${esc(x.dir)}">${esc(x.parent)}</span>` : ''}from ${esc(x.user)}</span>
        <div class="drow__pills">${x.quality ? `<span class="pill ${lossless(x) ? 'pill--ok' : ''}">${esc(x.quality)}</span>` : ''}${x.kbps && lossless(x) ? `<span class="pill">${A.fmtN(x.kbps)} kbps</span>` : ''}<span class="pill">${plural(x.songs, 'song')}${x.length ? ' · ' + A.dur(x.length) : ''}</span><span class="pill">${human(x.size)}</span>
          ${x.free ? '<span class="pill pill--ok">Free slot</span>' : `<span class="pill pill--warn" title="People ahead of you in their queue">Queue ${A.fmtN(x.queue)}</span>`}${x.speed ? `<span class="pill">${speed(x.speed)}</span>` : ''}${x.files > x.songs ? `<span class="pill">+${x.files - x.songs} other file${x.files - x.songs === 1 ? '' : 's'}</span>` : ''}</div>
        <details class="slk__files" data-k="${esc(k)}" ${st.songs.has(k) ? 'open' : ''}><summary>Songs</summary><ul class="files">${x.list.map((s) => `<li><b>${esc(s.name)}</b><span>${s.length ? A.dur(s.length) + ' · ' : ''}${human(s.size)}</span></li>`).join('')}${x.songs > x.list.length ? `<li><span>and ${x.songs - x.list.length} more</span></li>` : ''}</ul></details>
        ${looked || st.browse[fk] ? '' : `<button class="slk__look" type="button" data-s="browse">${ICON.folder} Search for more files in this folder</button>`}
        ${browseHTML(sid, x)}</div>
      <div class="drow__acts">${asked ? '<a class="btn btn--soft btn--sm" href="#inbox-downloads">Asked · Downloads</a>' : `<button class="btn btn--sm" type="button" data-s="get">${ICON.get} Get${st.whole ? ' all' : ''}</button>`}</div></article>`;
  }
  function resultsHTML(id) {
    const s = st.res[id];
    if (!s) return '<p class="small muted slk__rnote"><span class="ibx__spin" aria-hidden="true"></span>Opening…</p>';
    if (s.err) return `<p class="small slk__rnote" data-tone="bad">${esc(s.err)}</p>`;
    const running = !s.done;
    const head = `<p class="small muted slk__rnote">${running ? '<span class="ibx__spin" aria-hidden="true"></span>' : ''}${people(s.people)} answered, ${plural(s.results.length, 'folder')} with songs${running ? ' so far' : ''}.</p>`;
    return head + (s.results.length ? `<div class="dlist">${sorted(s.results).map((x) => resultRow(id, x)).join('')}</div>`
      : running ? '' : '<div class="empty empty--sm"><b>Nothing with songs</b><span>Try fewer words, or the album’s name alone.</span></div>');
  }
  const SHOWN = 8;
  function searchesHTML() {
    const L = st.list;
    if (st.err && !L) return errHTML(st.err);
    if (!L) return '<div class="empty"><b>Asking slskd…</b></div>';
    const local = st.starting ? [{ id: '', q: st.starting, done: false, people: 0, files: 0, started: Date.now() / 1000 }] : [];
    const all = [...local, ...L.searches];
    if (!all.length) return '<div class="empty"><b>No searches</b><span>Type an artist and an album above.</span></div>';
    const row = (x) => {
      const on = !!x.id && st.open.includes(x.id);
      const what = !x.done ? `<span class="ibx__spin" aria-hidden="true"></span>Searching${x.people ? ': ' + people(x.people) + ' so far' : ''}`
        : x.people ? `${people(x.people)} · ${plural(x.files, 'file')}` : 'Nobody answered';
      return `<section class="slk__s" data-id="${esc(x.id)}" ${on ? 'data-open' : ''} ${x.done ? '' : 'data-run'}>
        <div class="slk__shead"><button type="button" class="slk__srow" data-s="open" aria-expanded="${on}" ${x.id ? '' : 'disabled'}>
          <span class="slk__chev">${ICON.chev}</span><b>${esc(x.q)}</b><span>${what}</span><small>${x.started ? A.when(x.started) : ''}</small></button>
          ${x.id ? `<button type="button" class="slk__sx" data-s="forget-search" aria-label="Clear the search for ${esc(x.q)}" title="Clear this search">${ICON.x}</button>` : ''}</div>
        ${on ? `<div class="slk__res">${resultsHTML(x.id)}</div>` : ''}</section>`;
    };
    const rows = st.allS ? all : all.slice(0, SHOWN);
    const more = all.length > SHOWN ? `<button type="button" class="btn btn--quiet btn--sm slk__more" data-s="all">${st.allS ? 'Fewer' : `All ${all.length}`}</button>` : '';
    const armed = st.arm > Date.now();
    return `<section class="slk__searches" aria-label="Searches"><div class="slk__hrow"><h2 class="slk__h">Searches${L.running ? ` <span class="pill pill--accent">${L.running} running</span>` : ''}</h2>
        ${L.total ? `<button class="btn ${armed ? 'btn--bad' : 'btn--quiet'} btn--sm" type="button" data-s="clear-searches">${armed ? `Press again to clear all ${L.total}` : `Clear all ${L.total}`}</button>` : ''}</div>
      <div class="slk__slist">${rows.map(row).join('')}</div>${more}</section>`;
  }
  function searchTop(q) {
    return `<form class="slk__form" data-s="form" role="search"><div class="field field--xl">${ICON.search}<input name="q" type="search" autocomplete="off" spellcheck="false" enterkeyhint="search" maxlength="200" placeholder="Artist and album" aria-label="Search Soulseek: artist and album" value="${esc(q)}"></div>
      <button class="btn" type="submit">Search</button></form>
      <div class="slk__opts"><label class="slk__opt"><input type="checkbox" data-s="whole" ${st.whole ? 'checked' : ''}> Get whole folders <small>Get also asks for the rest of the album: everything in the folder, not only what the search showed</small></label>
        <label class="slk__opt slk__sort">Sort answers by <select data-s="sort">${SORTS.map(([k, l]) => `<option value="${k}" ${st.sort === k ? 'selected' : ''}>${l}</option>`).join('')}</select></label></div>
      <p class="small muted slk__note">Soulseek looks for every word in people’s folder and file names. A word starting with a dash leaves out what has it. Get asks for the whole folder the search found.</p>`;
  }

  /* ---------------------------------------------------------------- Downloads and Search, inside the Inbox page */
  A.slsk.mount = function (el, view) {
    let alive = true, poll = 0, lPoll = 0;
    const rPoll = {};
    const isSearch = view === 'search';
    el.innerHTML = isSearch ? `<div class="slk__top">${searchTop(st.pending || '')}</div><div class="slk__live"></div>` : '<div class="slk__live"></div>';
    const live = el.querySelector('.slk__live');
    const paint = () => { if (alive) live.innerHTML = isSearch ? searchesHTML() : downloadsHTML(); };
    const refresh = async () => {
      try { st.view = await ask('GET', 'api/slskd'); st.err = null; } catch (e) { st.err = e; }
      changed(); if (!isSearch) paint();
    };
    const schedule = () => {
      clearTimeout(poll);
      const busy = A.slsk.busy();
      poll = setTimeout(async () => { if (!alive) return; if (!document.hidden) await refresh(); schedule(); }, busy ? 3000 : 15000);
    };
    // each open search follows its answers while it runs, then once more when it's done
    const follow = async (id) => {
      clearTimeout(rPoll[id]);
      if (!alive || !st.open.includes(id)) return;
      try { st.res[id] = await ask('GET', 'api/slskd/search/' + encodeURIComponent(id)); }
      catch (e) { st.res[id] = Object.assign({ results: [], people: 0, done: true }, st.res[id], { err: e.message }); }
      paint();
      if (alive && st.res[id] && !st.res[id].done && !st.res[id].err) rPoll[id] = setTimeout(() => follow(id), document.hidden ? 6000 : 1800);
    };
    const loadList = async () => {
      try { st.list = await ask('GET', 'api/slskd/searches'); st.err = null; } catch (e) { st.err = e; }
      const known = new Set((st.list?.searches || []).map((x) => x.id));
      if (st.list) { st.open = st.open.filter((id) => known.has(id)); keepOpen(); }
      // a search that finished since the last look gets its last answers
      (st.list?.searches || []).forEach((x) => { if (st.open.includes(x.id) && x.done && st.res[x.id] && !st.res[x.id].done) follow(x.id); });
    };
    const listLoop = async () => {
      clearTimeout(lPoll);
      if (!alive) return;
      if (!document.hidden) { await loadList(); paint(); }
      if (alive) lPoll = setTimeout(listLoop, st.list?.running ? 2500 : 15000);
    };
    const openS = (id, on) => {
      st.open = st.open.filter((x) => x !== id);
      if (on) { st.open.unshift(id); st.open = st.open.slice(0, 12); }
      keepOpen(); paint();
      if (on) follow(id);
    };
    const start = async (q) => {
      q = String(q || '').trim(); st.pending = '';
      if (!q || st.starting) return;   // a second press while the first is on its way (dupsearch1)
      st.starting = q; paint();
      try {
        const j = await act({ action: 'search', q });
        if (j.again) A.toast('Already searching for that: following it');
        st.starting = '';
        await loadList(); openS(j.id, true);
      } catch (e) { st.starting = ''; paint(); A.fail(e, 'The search didn’t go'); }
      listLoop();
    };
    const offFind = A.on('slsk-find', () => { const i = el.querySelector('input[name="q"]'); if (i) i.value = st.pending; start(st.pending); });
    paint();
    refresh().then(schedule);
    if (isSearch) {
      listLoop().then(() => st.open.forEach(follow));
      if (st.pending) start(st.pending);
      else setTimeout(() => { if (!st.open.length) el.querySelector('input[name="q"]')?.focus(); }, 60);
    }
    el.addEventListener('submit', (e) => {
      const f = e.target.closest('[data-s="form"]'); if (!f) return;
      e.preventDefault();
      const q = f.q.value.trim();
      if (q.replace(/\s/g, '').length < 3) { A.toast('Type at least three letters to search'); return; }
      f.q.blur(); start(q);
    });
    el.addEventListener('change', (e) => {
      const t = e.target;
      if (t.dataset.s === 'sort') { st.sort = t.value; store(SORT, t.value); paint(); }
      if (t.dataset.s === 'whole') { st.whole = t.checked; store(WHOLE, t.checked ? '1' : '0'); paint(); }
    });
    el.addEventListener('toggle', (e) => { const k = e.target.dataset?.k; if (k) { if (e.target.open) st.songs.add(k); else st.songs.delete(k); } }, true);
    el.addEventListener('click', (e) => {
      const b = e.target.closest('[data-s]'); if (!b || b.tagName === 'FORM' || b.tagName === 'INPUT' || b.tagName === 'SELECT' || !el.contains(b)) return;
      const a = b.dataset.s, row = b.closest('[data-dir]'), sec = b.closest('[data-id]');
      const who = row ? { user: row.dataset.user, dir: row.dataset.dir } : {};
      const after = (p) => { b.disabled = true; return p.then((j) => { A.toast(j.msg || 'Done'); return refresh(); }, (err) => { b.disabled = false; A.fail(err, 'slskd didn’t do it'); }); };
      if (a === 'reload') { refresh().then(schedule); if (isSearch) listLoop(); return; }
      if (a === 'open' && sec?.dataset.id) { openS(sec.dataset.id, !st.open.includes(sec.dataset.id)); return; }
      if (a === 'all') { st.allS = !st.allS; paint(); return; }
      if (a === 'fold' && row) { const k = row.dataset.user + '\n' + row.dataset.dir; if (st.flip.has(k)) st.flip.delete(k); else st.flip.add(k); paint(); return; }
      if (a === 'foldall') { st.foldAll = b.getAttribute('aria-pressed') !== 'true'; st.flip.clear(); store(FOLD, st.foldAll ? '1' : '0'); paint(); return; }
      if (a === 'clear') { after(act({ action: 'clear' })); return; }
      if (a === 'cancel' || a === 'retry' || a === 'forget') { after(act(Object.assign({ action: a }, who))).then(schedule); return; }
      if (a === 'clear-searches') {
        if (st.arm < Date.now()) { st.arm = Date.now() + 5000; paint(); setTimeout(paint, 5100); return; }
        st.arm = 0; b.disabled = true;
        act({ action: 'clear-searches' }).then((j) => { A.toast(j.msg); st.open = []; keepOpen(); st.res = {}; return listLoop(); }, (err) => { b.disabled = false; A.fail(err, 'slskd didn’t clear them'); });
        return;
      }
      if (a === 'forget-search' && sec?.dataset.id) {
        const id = sec.dataset.id; b.disabled = true;
        act({ action: 'forget-search', id }).then(() => { st.open = st.open.filter((x) => x !== id); keepOpen(); delete st.res[id]; return listLoop(); }, (err) => { b.disabled = false; A.fail(err, 'slskd didn’t clear it'); });
        return;
      }
      if (a === 'browse' && row) {
        const fk = who.user + '\n' + who.dir;
        st.browse[fk] = { busy: true }; paint();
        act(Object.assign({ action: 'browse' }, who)).then((j) => { st.browse[fk] = j; paint(); }, (err) => { st.browse[fk] = { err: `${who.user} didn’t send the folder: ${err.message}` }; paint(); });
        return;
      }
      if ((a === 'get' || a === 'get-whole') && row?.dataset.sid) {
        const sid = row.dataset.sid;
        b.disabled = true;
        act(Object.assign({ action: 'get', search: sid, whole: a === 'get-whole' || st.whole }, who)).then((j) => {
          st.asked.add(sid + '\n' + who.user + '\n' + who.dir);
          A.toast(j.msg || 'Asked for it', { label: 'Downloads', run: () => A.go('#inbox-downloads') });
          paint(); refresh().then(schedule);
        }, (err) => { b.disabled = false; A.fail(err, 'slskd didn’t take it'); });
      }
    });
    return () => { alive = false; clearTimeout(poll); clearTimeout(lPoll); Object.values(rPoll).forEach(clearTimeout); offFind(); };
  };

  /* ---------------------------------------------------------------- Soulseek stats: slskd's History, under the Inbox's tabs */
  const RANGES = [['24h', '24h'], ['7d', '7d'], ['30d', '30d'], ['90d', '90d'], ['180d', '180d'], ['1y', '1y'], ['all', 'All']];
  const bucketName = (t, every) => {
    const d = new Date(t * 1000), day = `${A.MONTHS[d.getMonth()]} ${d.getDate()}`;
    return every < 43200 ? `${day}, ${d.toLocaleTimeString('en-US', { hour: 'numeric' })}` : day;   // hours only when points are hours apart (24h, 7d)
  };
  function chartHTML(s) {
    const B = s.buckets;
    if (!B.length) return '<p class="small muted">Nothing went up or down in this time.</p>';
    const top = Math.max(1, ...B.map((b) => Math.max(b.up, b.down)));
    const W = 1000, H = 220, x = (i) => (B.length === 1 ? W / 2 : (i * W) / (B.length - 1)), y = (v) => H - (v / top) * (H - 8);
    const path = (k) => B.map((b, i) => `${i ? 'L' : 'M'}${x(i).toFixed(1)} ${y(b[k]).toFixed(1)}`).join('');
    const area = (k) => `${path(k)}L${W} ${H}L0 ${H}Z`;
    const ticks = [0, 0.25, 0.5, 0.75, 1].map((f) => Math.round(f * (B.length - 1))).filter((v, i, a) => a.indexOf(v) === i);
    return `<div class="sst__chart"><span class="sst__top">${human(top)}</span>
      <svg viewBox="0 0 ${W} ${H}" preserveAspectRatio="none" role="img" aria-label="Uploaded and downloaded, ${esc(bucketName(B[0].t, s.every))} to ${esc(bucketName(B[B.length - 1].t, s.every))}">
        ${[0.25, 0.5, 0.75].map((f) => `<line class="sst__grid" x1="0" x2="${W}" y1="${(H * f).toFixed(0)}" y2="${(H * f).toFixed(0)}" vector-effect="non-scaling-stroke"/>`).join('')}
        <path class="sst__a sst__a--up" d="${area('up')}"/><path class="sst__a sst__a--down" d="${area('down')}"/>
        <path class="sst__l sst__l--up" d="${path('up')}" vector-effect="non-scaling-stroke"/><path class="sst__l sst__l--down" d="${path('down')}" vector-effect="non-scaling-stroke"/>
        <line class="sst__cur" x1="0" x2="0" y1="0" y2="${H}" vector-effect="non-scaling-stroke" hidden/></svg>
      <div class="sst__x">${ticks.map((i) => `<span style="left:${((100 * i) / Math.max(1, B.length - 1)).toFixed(2)}%">${esc(bucketName(B[i].t, s.every))}</span>`).join('')}</div></div>
      <p class="small sst__read" aria-live="polite"><span class="sst__key sst__key--up"></span>Uploaded <span class="sst__key sst__key--down"></span>Downloaded <span class="muted">· point at the chart for a day</span></p>`;
  }
  function statsBody() {
    if (st.statsErr) return errHTML(st.statsErr);
    const s = st.stats;
    if (!s) return '<p class="small muted"><span class="ibx__spin" aria-hidden="true"></span>Asking slskd…</p>';
    const t = s.status, up = s.uploads, on = t.connected && t.loggedIn;
    return `<div class="sst__status">
        <p><span class="dot" style="--c:${on ? 'var(--ok)' : 'var(--warn)'}"></span><b>${on ? 'Signed in to Soulseek' : 'Not signed in to Soulseek'}</b> <span class="muted">${on ? `slskd ${esc(t.version)}` : `slskd says: ${esc(t.state || 'disconnected')}`}</span></p>
        <p><span class="dot" style="--c:var(--ok)"></span><b>Sharing ${plural(t.files, 'file')}</b> <span class="muted">${t.scanning ? 'scanning again now' : `in ${plural(t.folders, 'folder')}`}</span></p>
        <p><span class="dot" style="--c:${up.active ? 'var(--accent)' : 'var(--muted)'}"></span><b>${up.active ? `${plural(up.active, 'upload')} going` : 'No uploads right now'}</b> <span class="muted">${up.queued ? `${A.fmtN(up.queued)} waiting for a slot` : 'nobody waiting'}</span></p></div>
      <div class="sst__head"><h3 class="sst__h">History</h3><div class="seg seg--sm" role="group" aria-label="How far back">${RANGES.map(([k, l]) => `<button type="button" data-range="${k}" aria-pressed="${st.range === k}">${l}</button>`).join('')}</div></div>
      <dl class="sst__nums">
        <div><dt>Downloaded</dt><dd><b>${human(s.down.bytes)}</b><span>${plural(s.down.files, 'file')}${s.down.okFiles != null && s.down.okFiles !== s.down.files ? `, ${A.fmtN(s.down.okFiles)} finished` : ''}</span></dd></div>
        <div><dt>Uploaded</dt><dd><b>${human(s.up.bytes)}</b><span>${plural(s.up.files, 'file')}${s.up.okFiles != null && s.up.okFiles !== s.up.files ? `, ${A.fmtN(s.up.okFiles)} finished` : ''}</span></dd></div>
        <div><dt>Share ratio</dt><dd><b>${s.ratio == null ? '—' : s.ratio.toFixed(2)}</b><span>up for each one down</span></dd></div>
        <div><dt>Distinct peers</dt><dd><b>${A.fmtN(s.peers)}</b><span>people, up and down</span></dd></div></dl>
      ${chartHTML(s)}<p class="small muted sst__how">As slskd counts them: every transfer asked for, finished or not (refused, cancelled, failed). Distinct peers are the people a transfer finished with.</p>`;
  }
  A.slsk.stats = function (el) {
    let alive = true, timer = 0;
    const open = store(STATS) === '1';
    el.innerHTML = `<details class="sst" ${open ? 'open' : ''}><summary><span class="sst__chev">${ICON.chev}</span>Soulseek stats<span class="sst__glance"></span></summary><div class="sst__body"></div></details>`;
    const det = el.querySelector('details'), body = el.querySelector('.sst__body'), glance = el.querySelector('.sst__glance');
    const paintGlance = () => {
      const s = st.stats, t = s?.status || st.view?.status;
      glance.textContent = t ? [t.connected && t.loggedIn ? 'signed in' : 'not signed in', s && s.ratio != null ? `ratio ${s.ratio.toFixed(2)}` : '', s ? `${human(s.up.bytes)} up in ${RANGES.find((r) => r[0] === s.range)?.[1] || s.range}` : ''].filter(Boolean).join(' · ') : '';
    };
    const paint = () => { if (!alive) return; paintGlance(); if (det.open) body.innerHTML = statsBody(); };
    const load = async () => {
      clearTimeout(timer);
      if (!alive) return;
      if (det.open && !document.hidden) {
        try { st.stats = await ask('GET', 'api/slskd/stats?range=' + encodeURIComponent(st.range)); st.statsErr = null; } catch (e) { st.statsErr = e; }
        paint();
      }
      if (alive && det.open) timer = setTimeout(load, 60000);
    };
    const offChange = A.slsk.onChange(paintGlance);
    det.addEventListener('toggle', () => { store(STATS, det.open ? '1' : '0'); if (det.open) { paint(); load(); } else clearTimeout(timer); });
    body.addEventListener('click', (e) => {
      const r = e.target.closest('[data-range]');
      if (r) { st.range = r.dataset.range; store(RANGE, st.range); st.stats = st.stats && Object.assign({}, st.stats); body.querySelectorAll('[data-range]').forEach((x) => x.setAttribute('aria-pressed', x === r)); load(); return; }
      if (e.target.closest('[data-s="reload"]')) load();
    });
    // pointing at (or tapping) the chart reads out that day
    const readout = (e) => {
      const svg = e.target.closest?.('.sst__chart svg'), s = st.stats; if (!svg || !s?.buckets.length) return;
      const r = svg.getBoundingClientRect(), f = Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)), i = Math.round(f * (s.buckets.length - 1)), b = s.buckets[i];
      const cur = svg.querySelector('.sst__cur'), xx = s.buckets.length === 1 ? 500 : (i * 1000) / (s.buckets.length - 1);
      cur.setAttribute('x1', xx); cur.setAttribute('x2', xx); cur.hidden = false;
      body.querySelector('.sst__read').innerHTML = `<b>${esc(bucketName(b.t, s.every))}</b> <span class="sst__key sst__key--up"></span>${human(b.up)} up (${plural(b.upN, 'file')}) <span class="sst__key sst__key--down"></span>${human(b.down)} down (${plural(b.downN, 'file')})`;
    };
    body.addEventListener('pointermove', readout);
    body.addEventListener('pointerdown', readout);
    paint();
    if (det.open) load();
    return () => { alive = false; clearTimeout(timer); offChange(); };
  };

  /* the old Soulseek page's addresses lead to the Inbox's tabs */
  A.pages.soulseek = {
    theme: 'paper', title: 'Inbox',
    render(main, r) {
      main.innerHTML = '<div class="page wrap"></div>';
      setTimeout(() => location.replace(r.params[0] === 'search' ? '#inbox-search' : '#inbox-downloads'), 0);
    },
  };

  /* ---------------------------------------------------------------- the prototype's pretend slskd */
  function makeSample() {
    const now = Date.now() / 1000, al = S.albums.slice(0, 12);
    const songsOf = (a, n) => Array.from({ length: n }, (_, i) => ({ name: `${String(i + 1).padStart(2, '0')} ${(S.tracks.find((t) => t.album === a.key) || { title: 'Song' }).title} ${i + 1}.flac`, size: 31e6 + i * 1e6, length: 200 + i * 7 }));
    const dl = (a, user, state, pct, n) => {
      const files = songsOf(a, n).map((s, i) => {
        const f = state === 'partial' && i === n - 1 ? 'failed' : state === 'partial' ? 'done' : state;
        return { id: user + i, name: s.name, size: s.size, got: f === 'done' ? s.size : f === 'active' ? Math.round((s.size * pct) / 100) : 0, state: f, why: f === 'failed' ? 'refused' : '', speed: f === 'active' ? 2.4e6 : 0, place: f === 'queued' ? 3 : null, at: now - 600 };
      });
      const count = {}; files.forEach((f) => { count[f.state] = (count[f.state] || 0) + 1; });
      const size = files.reduce((t, f) => t + f.size, 0), got = files.reduce((t, f) => t + f.got, 0);
      return { user, dir: `@@${user}\\Music\\${a.artist}\\${a.title}`, folder: `${a.artist} - ${a.title} (${a.year || ''}) [FLAC]`, state, count, size, got, pct: (100 * got) / size, speed: state === 'active' ? 2.4e6 : 0, at: now - 600, files };
    };
    const status = { connected: true, loggedIn: true, state: 'Connected, LoggedIn', version: '0.26.2.0', files: 4752, folders: 447, scanning: false };
    const view = () => ({ ok: true, status, uploads: { active: 1, queued: 2 },
      downloads: al.length > 3 ? [dl(al[0], 'vinylfan', 'active', 46, 10), dl(al[1], 'quietroom', 'queued', 0, 8), dl(al[2], 'mp3hoarder', 'partial', 0, 12), dl(al[3], 'lossless_only', 'done', 100, 9)] : [] });
    const results = () => al.slice(4, 10).map((a, i) => {
      const list = songsOf(a, 8 + i);
      return { user: ['blue_hour', 'tapehiss', 'nightbus', 'oldcrates', 'foghorn', 'kettle'][i], dir: `@@x\\Music\\${a.artist}\\${a.title}`, folder: `${a.title} (${a.year || ''})`, parent: a.artist, songs: list.length, files: list.length + (i % 2), size: list.reduce((t, s) => t + s.size, 0),
        length: list.reduce((t, s) => t + s.length, 0), quality: ['FLAC 24/96', 'FLAC 16/44.1', 'FLAC 16/44.1', 'MP3 320', 'MP3 ~245', 'MP3 192'][i], rank: [5, 4, 4, 3, 2.5, 2][i],
        depth: [24, 16, 16, 0, 0, 0][i], rate: [96000, 44100, 44100, 0, 0, 0][i], kbps: [4600, 1000, 950, 320, 245, 192][i], free: i !== 2, queue: i === 2 ? 14 : 0, speed: 3e6 - i * 3e5, list };
    });
    let searches = al.slice(4, 8).map((a, i) => ({ id: 'proto' + i, q: a.artist + ' ' + a.title, state: 'Completed, TimedOut', done: true, people: 40 + i * 13, files: 400 + i * 90, locked: 0, started: now - 300 - i * 900, ended: now - 240 - i * 900 }));
    const day = 86400, hist = Array.from({ length: 30 }, (_, i) => ({ t: Math.floor(now / day) * day - (29 - i) * day, down: (A.hash('d' + i) % 9) * 6e8, up: (A.hash('u' + i) % 9) * 1.4e9, downN: A.hash('d' + i) % 40, upN: A.hash('u' + i) % 90 }));
    return {
      ask(method, path, body) {
        if (method === 'GET' && path === 'api/slskd') return Promise.resolve(view());
        if (method === 'GET' && path === 'api/slskd/searches') return Promise.resolve({ ok: true, running: 0, total: searches.length, searches });
        if (method === 'GET' && path.startsWith('api/slskd/stats')) {
          const down = hist.reduce((t, b) => t + b.down, 0), up = hist.reduce((t, b) => t + b.up, 0);
          return Promise.resolve({ ok: true, range: st.range, every: day, down: { bytes: down, files: 700 }, up: { bytes: up, files: 1600 }, ratio: up / down, peers: 214, buckets: hist, status, uploads: { active: 1, queued: 2 } });
        }
        if (method === 'GET' && path.startsWith('api/slskd/search/')) return Promise.resolve({ ok: true, id: decodeURIComponent(path.split('/').pop()), q: '', done: true, people: 6, results: results() });
        if (body?.action === 'search') { const id = 'proto' + Date.now(); searches = [{ id, q: body.q, state: 'Completed', done: true, people: 6, files: 60, started: Date.now() / 1000 }, ...searches]; return Promise.resolve({ ok: true, id, q: body.q }); }
        if (body?.action === 'clear-searches') { const n = searches.length; searches = []; return Promise.resolve({ ok: true, cleared: n, msg: `Prototype: cleared ${n} made-up searches.` }); }
        if (body?.action === 'forget-search') { searches = searches.filter((x) => x.id !== body.id); return Promise.resolve({ ok: true, msg: 'Cleared that search.' }); }
        if (body?.action === 'browse') {
          const list = songsOf(al[5], 12);
          return Promise.resolve({ ok: true, user: body.user, dir: body.dir, songs: list.length, files: list.length + 1, size: list.reduce((t, s) => t + s.size, 0), list, other: [{ name: 'cover.jpg', size: 400000, length: 0 }] });
        }
        return Promise.resolve({ ok: true, msg: 'Prototype: on the NAS this asks slskd.' });
      },
    };
  }
})();
