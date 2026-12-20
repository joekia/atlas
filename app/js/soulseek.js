'use strict';
/* Soulseek (soulseek1; Joey, Dec 14: "Can I put slskd into ATLAS?", then "1."): slskd in Atlas, on slskd's own API.
   Downloads: what slskd is getting and what it got, with Stop, Try again and Remove from the list. Search: Soulseek's
   answers as folders, best first, and Get asks slskd for the whole folder. Everything still lands in slskd's complete
   folder, so Doctor checks it and it waits in the Inbox. Atlas's server holds the key (atlas/slskd.json); this page
   only talks to Atlas (GET api/slskd, GET api/slskd/searches, GET api/slskd/search/<id>, POST api/slskd).
   Under the search box, slskd's searches (searches1; Joey, Dec 18: "show current searches, not just the latest one
   pushed"): the running ones first, then the newest. Each opens its results, so a search slskd ran while it said it
   was busy isn't lost, and a new search doesn't hide the one before it.
   Routes: #soulseek (downloads), #soulseek-search. A.slsk.find(words) opens the search with those words: the Wishlist
   and Doctor's "Stuck in slskd" list use it. In the claude.ai prototype it shows made-up downloads and changes nothing. */
(function () {
  const A = window.Atlas, S = A.db.S, esc = A.esc;
  const ICON = {
    search: '<svg viewBox="0 0 24 24"><circle cx="11" cy="11" r="7"/><path d="M20 20l-4-4"/></svg>',
    get: '<svg viewBox="0 0 24 24"><path d="M12 4v11M7 10l5 5 5-5"/><path d="M4 16v4h16v-4"/></svg>',
  };
  const human = (n) => { n = Math.max(0, +n || 0); for (const u of ['B', 'KB', 'MB', 'GB', 'TB']) { if (n < 1024 || u === 'TB') return (u === 'B' || u === 'KB' ? Math.round(n) : n.toFixed(1)) + ' ' + u; n /= 1024; } return ''; };
  const speed = (b) => (b > 0 ? human(b) + '/s' : '');
  const plural = (n, w) => `${A.fmtN(n)} ${w}${n === 1 ? '' : 's'}`;
  const people = (n) => (n === 1 ? '1 person' : `${A.fmtN(n)} people`);
  const LAST = 'atlas-slsk-search';   // the last search ({id, q}), so coming back to the page shows it again (this tab only)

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

  const st = { view: null, err: null, search: null, sErr: null, asked: new Set(), poll: null, sPoll: null, pending: '', list: null, allS: false, lPoll: null };
  try { st.last = JSON.parse(sessionStorage.getItem(LAST) || 'null'); } catch { st.last = null; }

  A.slsk = {
    clean,
    /* Open the search with these words and start it (a press on Find on Soulseek, so a search is what was asked for). */
    find(words) { st.pending = clean(words); if (location.hash === '#soulseek-search') A.emit('slsk-find'); else A.go('#soulseek-search'); },
  };

  /* ---------------------------------------------------------------- shared bits */
  const tabs = (cur) => {
    const busy = st.view ? st.view.downloads.filter((g) => g.state === 'active' || g.state === 'queued').length : 0;
    return `<nav class="dtabs" aria-label="Soulseek pages">${[['', 'Downloads', busy], ['search', 'Search', null]].map(([id, label, n]) =>
      `<a class="dtab" href="#soulseek${id ? '-' + id : ''}" ${cur === id ? 'aria-current="page"' : ''}>${label}${n ? ` <b>${n}</b>` : ''}</a>`).join('')}</nav>`;
  };
  function statusHTML() {
    if (st.err) {
      const nokey = st.err.nokey;
      return `<div class="status"><div class="status__row"><span class="dot" style="--c:var(--bad)"></span><div><b>${esc(st.err.message)}</b><span>${nokey
        ? 'Atlas reaches slskd with a key of its own, kept on the NAS in Atlas’s folder (slskd.json). The one-off slskdkey1 put it there and into slskd.yml; without it this page can’t see slskd.'
        : 'slskd runs as its own app on the NAS. When it’s back, this page picks it up again.'}</span></div><button class="btn btn--soft btn--sm" type="button" data-s="reload">Try again</button></div></div>`;
    }
    const v = st.view;
    if (!v) return '<div class="status"><div class="status__row"><span class="dot"></span><div><b>Asking slskd…</b></div></div></div>';
    const s = v.status, up = v.uploads;
    const on = s.connected && s.loggedIn;
    return `<div class="status slk__status">
      <div class="status__row"><span class="dot" style="--c:${on ? 'var(--ok)' : 'var(--warn)'}"></span><div><b>${on ? 'Signed in to Soulseek' : 'Not signed in to Soulseek'}</b><span>${on ? `slskd ${esc(s.version)}` : `slskd says: ${esc(s.state || 'disconnected')}. Searching and new downloads wait until it’s back.`}</span></div></div>
      <div class="status__row"><span class="dot" style="--c:var(--ok)"></span><div><b>Sharing ${plural(s.files, 'file')}</b><span>${s.scanning ? 'Scanning the library again now.' : `In ${plural(s.folders, 'folder')}. slskd scans again once a day.`}</span></div></div>
      <div class="status__row"><span class="dot" style="--c:${up.active ? 'var(--accent)' : 'var(--muted)'}"></span><div><b>${up.active ? `${plural(up.active, 'upload')} going` : 'No uploads right now'}</b><span>${up.queued ? `${plural(up.queued, 'more')} waiting for a slot.` : 'Nobody is waiting for a file from you.'}</span></div></div></div>`;
  }

  /* ---------------------------------------------------------------- downloads */
  const STATE = {
    active: ['Downloading', 'accent'], queued: ['Waiting', ''], done: ['Downloaded', 'ok'], partial: ['Some files failed', 'warn'], failed: ['Failed', 'bad'],
  };
  function fileLine(f) {
    const what = f.state === 'active' ? `${Math.round((100 * f.got) / (f.size || 1))}%${f.speed ? ' · ' + speed(f.speed) : ''}`
      : f.state === 'queued' ? (f.place ? `waiting, number ${f.place} in their queue` : 'waiting')
        : f.state === 'failed' ? f.why : '';
    return `<li${f.state === 'failed' ? ' data-bad' : ''}><b>${esc(f.name)}</b><span>${human(f.size)}${what ? ' · ' + esc(what) : ''}</span></li>`;
  }
  function dlRow(g) {
    const [label, tone] = STATE[g.state] || ['', ''];
    const c = g.count || {}, bad = c.failed || 0;
    const why = [...new Set(g.files.filter((f) => f.state === 'failed').map((f) => f.why))].join(', ');
    const pills = [`<span class="pill ${tone ? 'pill--' + tone : ''}">${g.state === 'active' ? '<span class="ibx__spin" aria-hidden="true"></span>' : ''}${label}${g.state === 'active' ? ` ${Math.round(g.pct)}%` : ''}</span>`,
      g.state === 'active' ? `<span class="dlbar" aria-hidden="true"><i style="width:${Math.max(3, g.pct)}%"></i></span>${g.speed ? `<span class="pill">${speed(g.speed)}</span>` : ''}` : '',
      bad ? `<span class="pill pill--warn">${bad} of ${g.files.length} ${esc(why || 'failed')}</span>` : '',
      c.queued && g.state !== 'queued' ? `<span class="pill">${c.queued} waiting</span>` : ''].join('');
    const acts = (g.state === 'active' || g.state === 'queued' ? `<button class="btn btn--soft btn--sm" type="button" data-s="cancel">Stop</button>` : '')
      + (bad ? `<button class="btn btn--sm" type="button" data-s="retry">Try again</button>` : '')
      + (g.state === 'done' ? '<a class="btn btn--soft btn--sm" href="#inbox">Inbox</a>' : '')
      + (g.state !== 'active' && g.state !== 'queued' ? `<button class="btn btn--ghost btn--sm" type="button" data-s="forget">Remove from list</button>` : '');
    return `<article class="drow drow--plain slk__row" data-user="${esc(g.user)}" data-dir="${esc(g.dir)}">
      <div class="drow__t"><b>${esc(g.folder)}</b><span>${plural(g.files.length, 'file')} · ${human(g.size)} · from ${esc(g.user)}${g.at ? ' · ' + A.when(g.at) : ''}</span>
        <div class="drow__pills">${pills}</div>
        <details class="slk__files"><summary>Files</summary><ul class="files">${g.files.map(fileLine).join('')}</ul></details></div>
      <div class="drow__acts">${acts}</div></article>`;
  }
  function downloadsHTML() {
    const v = st.view;
    if (!v) return '';
    const L = v.downloads, n = (s) => L.filter((g) => g.state === s).length;
    if (!L.length) return `<div class="empty"><b>No downloads</b><span>Search Soulseek and get a folder, or let deepcrate work through the wishlist.</span><a class="btn btn--sm" href="#soulseek-search">${ICON.search} Search</a></div>`;
    const done = L.filter((g) => g.state !== 'active' && g.state !== 'queued').length;
    return `<div class="ibx__bar"><p class="muted">${[n('active') && `${n('active')} downloading`, n('queued') && `${n('queued')} waiting`, n('done') && `${n('done')} downloaded`, (n('partial') + n('failed')) && `${n('partial') + n('failed')} with failed files`].filter(Boolean).join(' · ')}</p>
      ${done ? `<button class="btn btn--quiet btn--sm" type="button" data-s="clear">Clear finished from the list</button>` : ''}</div>
      <p class="small muted slk__note">Each finished folder goes from slskd to Doctor’s check, then waits in the <a class="link" href="#inbox">Inbox</a>. A folder with a failed file stays in slskd until you send it on from <a class="link" href="#doctor-intake">Doctor</a>.</p>
      <div class="dlist">${L.map(dlRow).join('')}</div>`;
  }

  /* ---------------------------------------------------------------- search */
  function resultRow(x) {
    const key = x.user + '\n' + x.dir, asked = st.asked.has(key);
    const lossless = x.rank >= 4;
    return `<article class="drow drow--plain slk__row" data-user="${esc(x.user)}" data-dir="${esc(x.dir)}">
      <div class="drow__t"><b>${esc(x.folder)}</b><span>${x.parent ? `<span class="ibx__folder" title="${esc(x.dir)}">${esc(x.parent)}</span>` : ''}from ${esc(x.user)}</span>
        <div class="drow__pills">${x.quality ? `<span class="pill ${lossless ? 'pill--ok' : ''}">${esc(x.quality)}</span>` : ''}<span class="pill">${plural(x.songs, 'song')}${x.length ? ' · ' + A.dur(x.length) : ''}</span><span class="pill">${human(x.size)}</span>
          ${x.free ? '<span class="pill pill--ok">Free slot</span>' : `<span class="pill pill--warn" title="People ahead of you in their queue">Queue ${A.fmtN(x.queue)}</span>`}${x.speed ? `<span class="pill">${speed(x.speed)}</span>` : ''}${x.files > x.songs ? `<span class="pill">+${x.files - x.songs} other file${x.files - x.songs === 1 ? '' : 's'}</span>` : ''}</div>
        <details class="slk__files"><summary>Songs</summary><ul class="files">${x.list.map((s) => `<li><b>${esc(s.name)}</b><span>${s.length ? A.dur(s.length) + ' · ' : ''}${human(s.size)}</span></li>`).join('')}${x.songs > x.list.length ? `<li><span>and ${x.songs - x.list.length} more</span></li>` : ''}</ul></details></div>
      <div class="drow__acts">${asked ? '<a class="btn btn--soft btn--sm" href="#soulseek">Asked · Downloads</a>' : `<button class="btn btn--sm" type="button" data-s="get">${ICON.get} Get</button>`}</div></article>`;
  }
  const SHOWN = 5;
  function searchesHTML() {
    const L = st.list;
    if (!L || !L.searches.length) return '';
    const cur = st.search?.id;
    const row = (x) => {
      const what = !x.done ? `<span class="ibx__spin" aria-hidden="true"></span>Searching${x.people ? ': ' + people(x.people) + ' so far' : ''}`
        : x.people ? `${people(x.people)} · ${plural(x.files, 'file')}` : 'Nobody answered';
      return `<button type="button" class="slk__srow" data-s="open" data-id="${esc(x.id)}" ${x.id === cur ? 'aria-current="true"' : ''} ${x.done ? '' : 'data-run'}>
        <b>${esc(x.q)}</b><span>${what}</span><small>${x.started ? A.when(x.started) : ''}</small></button>`;
    };
    const rows = st.allS ? L.searches : L.searches.slice(0, SHOWN);
    const more = L.searches.length > SHOWN ? `<button type="button" class="btn btn--quiet btn--sm slk__more" data-s="all">${st.allS ? 'Fewer' : `All ${L.searches.length}`}</button>` : '';
    return `<section class="slk__searches" aria-label="Searches"><h2 class="slk__h">Searches${L.running ? ` <span class="pill pill--accent">${L.running} running</span>` : ''}</h2>
      <div class="slk__slist">${rows.map(row).join('')}</div>${more}</section>`;
  }
  function searchHTML() {
    const s = st.search, q = st.pending || s?.q || st.last?.q || '';
    const form = `<form class="slk__form" data-s="form" role="search"><div class="field field--xl">${ICON.search}<input name="q" type="search" autocomplete="off" spellcheck="false" enterkeyhint="search" maxlength="200" placeholder="Artist and album" aria-label="Search Soulseek: artist and album" value="${esc(q)}"></div>
      <button class="btn" type="submit">Search</button></form>
      <p class="small muted slk__note">Soulseek looks for every word in people’s folder and file names. A word starting with a dash leaves out what has it. Get asks for the whole folder.</p>`;
    if (st.sErr) return form + `<div class="empty"><b>The search didn’t go</b><span>${esc(st.sErr)}</span></div>` + searchesHTML();
    if (!s) return form + searchesHTML();
    const running = !s.done;
    const head = `<p class="ibx__now">${running ? '<span class="ibx__spin" aria-hidden="true"></span>Searching' : 'Searched'} for “${esc(s.q)}”: ${people(s.people)} answered, ${plural(s.results.length, 'folder')} with songs${running ? '…' : '.'}</p>`;
    return form + searchesHTML() + head + (s.results.length ? `<div class="dlist">${s.results.map(resultRow).join('')}</div>`
      : running ? '' : `<div class="empty"><b>Nothing with songs</b><span>Try fewer words, or the album’s name alone.</span></div>`);
  }

  /* ---------------------------------------------------------------- the page */
  A.pages.soulseek = {
    theme: 'paper',
    title: (r) => (r.params[0] === 'search' ? 'Search · Soulseek' : 'Soulseek'),
    render(main, r) {
      const view = r.params[0] === 'search' ? 'search' : '';
      main.innerHTML = `<div class="page wrap doctor slk"><header class="phead"><div><h1>Soulseek</h1><p class="phead__sub">slskd in Atlas: search Soulseek, get a whole folder and follow it. What comes in goes through Doctor’s check to the Inbox, like every download.</p></div></header>
        <div id="sstat"></div><div id="stabs"></div>${A.live ? '' : '<p class="proto-note">Prototype: made-up downloads and results. On the NAS this page asks slskd through Atlas.</p>'}<div id="sbody"></div></div>`;
      const statEl = main.querySelector('#sstat'), tabsEl = main.querySelector('#stabs'), body = main.querySelector('#sbody');
      let alive = true, starting = false;
      const paint = () => {
        if (!alive) return;
        statEl.innerHTML = statusHTML();
        tabsEl.innerHTML = tabs(view);
        if (body.contains(document.activeElement) && document.activeElement.name === 'q') return;   // typing: don't redraw under it
        const open = new Set([...body.querySelectorAll('details[open]')].map((d) => d.closest('[data-dir]')?.dataset.dir));
        body.innerHTML = view === 'search' ? searchHTML() : (st.err ? '' : downloadsHTML());
        if (open.size) body.querySelectorAll('[data-dir]').forEach((el) => { if (open.has(el.dataset.dir)) el.querySelector('details')?.setAttribute('open', ''); });
      };
      const refresh = async () => {
        try { st.view = await ask('GET', 'api/slskd'); st.err = null; } catch (e) { st.err = e; }
        paint();
      };
      const schedule = () => {
        clearTimeout(st.poll);
        const busy = st.view && st.view.downloads.some((g) => g.state === 'active' || g.state === 'queued');
        st.poll = setTimeout(async () => { if (!alive) return; if (!document.hidden) await refresh(); schedule(); }, busy ? 3000 : 15000);
      };
      const follow = async (id) => {
        clearTimeout(st.sPoll);
        try { st.search = await ask('GET', 'api/slskd/search/' + encodeURIComponent(id)); st.sErr = null; }
        catch (e) { if (st.search?.id !== id) st.search = null; st.sErr = e.message; }
        paint();
        if (alive && st.search && !st.search.done && !st.sErr) st.sPoll = setTimeout(() => follow(id), 1500);
      };
      const loadList = async () => {
        try { st.list = await ask('GET', 'api/slskd/searches'); } catch { /* the list waits for the next try; the status line says if slskd is gone */ }
      };
      const listLoop = async () => {
        clearTimeout(st.lPoll);
        if (!alive || view !== 'search') return;
        if (!document.hidden) { await loadList(); paint(); }
        if (alive) st.lPoll = setTimeout(listLoop, st.list?.running || (st.search && !st.search.done) ? 3000 : 20000);
      };
      const openSearch = (id) => {
        const x = st.list?.searches.find((y) => y.id === id);
        if (!x) return;
        st.search = { id, q: x.q, done: x.done, people: x.people, results: [] }; st.sErr = null; st.pending = ''; st.asked.clear();
        st.last = { id, q: x.q }; try { sessionStorage.setItem(LAST, JSON.stringify(st.last)); } catch { /* it lasts until the page goes */ }
        paint(); follow(id);
      };
      const start = async (q) => {
        q = String(q || '').trim(); st.pending = '';
        if (!q || starting) return;   // a second press while the first is on its way (dupsearch1)
        starting = true;
        st.search = { id: '', q, done: false, people: 0, results: [] }; st.sErr = null; st.asked.clear(); paint();
        try {
          const j = await act({ action: 'search', q }).finally(() => { starting = false; });
          if (j.again) A.toast('Already searching for that: following it');
          st.last = { id: j.id, q: j.q }; try { sessionStorage.setItem(LAST, JSON.stringify(st.last)); } catch { /* it lasts until the page goes */ }
          follow(j.id);
        } catch (e) { st.search = null; st.sErr = e.message; paint(); }
        listLoop();   // the new search, or one slskd started all the same, shows in the list
      };
      paint();
      refresh().then(schedule);
      if (view === 'search') {
        listLoop();
        if (st.pending) start(st.pending);
        else if (!st.search && st.last?.id) follow(st.last.id);
        else if (st.search?.id) follow(st.search.id);
        if (!st.search) setTimeout(() => body.querySelector('input[name="q"]')?.focus(), 60);
      }
      const offFind = A.on('slsk-find', () => start(st.pending));
      main.addEventListener('submit', (e) => {
        const f = e.target.closest('[data-s="form"]'); if (!f) return;
        e.preventDefault();
        const q = f.q.value.trim();
        if (q.replace(/\s/g, '').length < 3) { A.toast('Type at least three letters to search'); return; }
        f.q.blur(); start(q);
      });
      main.addEventListener('click', (e) => {
        const b = e.target.closest('[data-s]'); if (!b || b.tagName === 'FORM' || !main.contains(b)) return;
        const a = b.dataset.s, row = b.closest('[data-dir]');
        const who = row ? { user: row.dataset.user, dir: row.dataset.dir } : {};
        const after = (p) => { b.disabled = true; return p.then((j) => { A.toast(j.msg || 'Done'); return refresh(); }, (err) => { b.disabled = false; A.fail(err, 'slskd didn’t do it'); }); };
        if (a === 'reload') { refresh().then(schedule); return; }
        if (a === 'open') { openSearch(b.dataset.id); return; }
        if (a === 'all') { st.allS = !st.allS; paint(); return; }
        if (a === 'clear') { after(act({ action: 'clear' })); return; }
        if (a === 'cancel' || a === 'retry' || a === 'forget') { after(act(Object.assign({ action: a }, who))).then(schedule); return; }
        if (a === 'get' && st.search?.id) {
          b.disabled = true;
          act(Object.assign({ action: 'get', search: st.search.id }, who)).then((j) => {
            st.asked.add(who.user + '\n' + who.dir);
            A.toast(j.msg || 'Asked for it', { label: 'Downloads', run: () => A.go('#soulseek') });
            paint(); refresh().then(schedule);
          }, (err) => { b.disabled = false; A.fail(err, 'slskd didn’t take it'); });
        }
      });
      return () => { alive = false; clearTimeout(st.poll); clearTimeout(st.sPoll); clearTimeout(st.lPoll); offFind(); };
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
    const view = () => ({ ok: true, status: { connected: true, loggedIn: true, state: 'Connected, LoggedIn', version: '0.26.2.0', files: 4752, folders: 447, scanning: false }, uploads: { active: 1, queued: 2 },
      downloads: al.length > 3 ? [dl(al[0], 'vinylfan', 'active', 46, 10), dl(al[1], 'quietroom', 'queued', 0, 8), dl(al[2], 'mp3hoarder', 'partial', 0, 12), dl(al[3], 'lossless_only', 'done', 100, 9)] : [] });
    const results = (q) => al.slice(4, 10).map((a, i) => {
      const list = songsOf(a, 8 + i);
      return { user: ['blue_hour', 'tapehiss', 'nightbus', 'oldcrates', 'foghorn', 'kettle'][i], dir: `@@x\\Music\\${a.artist}\\${a.title}`, folder: `${a.title} (${a.year || ''})`, parent: a.artist, songs: list.length, files: list.length + (i % 2), size: list.reduce((t, s) => t + s.size, 0),
        length: list.reduce((t, s) => t + s.length, 0), quality: ['FLAC 24/96', 'FLAC 16/44.1', 'FLAC 16/44.1', 'MP3 320', 'MP3 ~245', 'MP3 192'][i], rank: [5, 4, 4, 3, 2.5, 2][i], free: i !== 2, queue: i === 2 ? 14 : 0, speed: 3e6 - i * 3e5, list, q };
    });
    return {
      ask(method, path, body) {
        if (method === 'GET' && path === 'api/slskd') return Promise.resolve(view());
        if (method === 'GET' && path === 'api/slskd/searches') {
          const L = [st.last?.q, ...al.slice(4, 8).map((a) => a.artist + ' ' + a.title)].filter(Boolean).map((q, i) => ({ id: i ? 'proto' + i : 'proto', q, state: 'Completed, TimedOut', done: true, people: 40 + i * 13, files: 400 + i * 90, locked: 0, started: now - 300 - i * 900, ended: now - 240 - i * 900 }));
          return Promise.resolve({ ok: true, running: 0, total: L.length, searches: L });
        }
        if (method === 'GET' && path.startsWith('api/slskd/search/')) return Promise.resolve({ ok: true, id: 'proto', q: st.last?.q || '', done: true, people: 6, results: results(st.last?.q || '') });
        if (body?.action === 'search') return Promise.resolve({ ok: true, id: 'proto', q: body.q });
        return Promise.resolve({ ok: true, msg: 'Prototype: on the NAS this asks slskd.' });
      },
    };
  }
})();
