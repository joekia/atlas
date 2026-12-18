'use strict';
/* The quick add page, /atlas/add (quickadd1, Joey Dec 18): "a quick, easy to use separate quick add page that just gives
   a prompt to add a song", for an iOS Shortcut in the share sheet (TikTok → Share → Atlas). Not in the tile menu.
   It stands alone: no library, no sky, just Atlas's own API (api/mb/search, api/wants) and atlas.css.
   ?q=  what the Shortcut sends: a song name, a link, or both. A link in it is kept with what gets added (w.link).
   ?link= a link alone.  ?kind=album opens on Albums.
   Something added as is (no MusicBrainz ID) gets up to three MusicBrainz matches from the server (typed_loop); they show
   here and on the Wishlist page, and one press uses one. */
(function () {
  const $ = (s) => document.querySelector(s);
  const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  const hint = $('#qaHint'), input = $('#qaQ'), res = $('#qaRes'), list = $('#qaList'), recent = $('#qaRecent'), from = $('#qaFrom'), toastEl = $('#qaToast');
  const PLUS = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 5v14M5 12h14"/></svg>';
  const IS_ID = /^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$|musicbrainz\.org\/(release-group|release|recording|artist)\/[0-9a-f-]{36}/i;
  const HINT = { song: ['Song, or Artist - Song', 'Song to find on MusicBrainz', 'Add a song'], album: ['Album, or Artist - Album', 'Album to find on MusicBrainz', 'Add an album'] };
  let mode = 'song', q = '', seq = 0, timer = 0, results = [], err = '', waiting = false, items = [], loadT = 0, quick = 0;

  /* ------------------------------------------------ what the share sheet sent */
  const params = new URLSearchParams(location.search);
  const LINK = /https?:\/\/[^\s<>"]+/gi;
  let shared = (params.get('q') || '').trim(), link = (params.get('link') || '').trim();
  const found = shared.match(LINK);
  if (found && !link) link = found[0];
  shared = shared.replace(LINK, ' ').replace(/\s+/g, ' ').trim().slice(0, 200);
  link = link.replace(/[).,!?'"]+$/, '');
  if (!/^https?:\/\/[^\s<>"]+$/i.test(link) || link.length > 300) link = '';
  const site = (u) => { try { const h = new URL(u).hostname.replace(/^(www|vm|vt|m)\./, ''); return /(^|\.)tiktok\.com$/.test(h) ? 'TikTok' : h; } catch (e) { return 'a link'; } };
  function showFrom() {
    from.hidden = !link;
    if (link) from.innerHTML = `<span>From <a class="ulink" href="${esc(link)}" target="_blank" rel="noopener">${esc(site(link))} ↗</a>, kept with what you add.</span> <button type="button" class="qa__drop" data-drop>Leave it out</button>`;
  }
  from.addEventListener('click', (e) => { if (e.target.closest('[data-drop]')) { link = ''; showFrom(); input.focus(); } });

  /* ------------------------------------------------ talking to Atlas */
  async function getJSON(url, opts) {
    const r = await fetch(url, Object.assign({ credentials: 'same-origin', cache: 'no-store' }, opts));
    let j = {};
    try { j = await r.json(); } catch (e) { /* not JSON: the status says it */ }
    if (!r.ok || j.error) throw Object.assign(new Error(j.error || `Atlas answered ${r.status}`), { status: r.status });
    return j;
  }
  const post = (body) => getJSON('api/wants', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });

  let toastT = 0, toastRun = null;
  function toast(msg, act) {
    clearTimeout(toastT); toastRun = act ? act.run : null;
    toastEl.innerHTML = `<span>${esc(msg)}</span>${act ? `<button type="button" class="toast__act">${esc(act.label)}</button>` : ''}`;
    toastEl.classList.add('on');
    toastT = setTimeout(() => toastEl.classList.remove('on'), act ? 7000 : 4000);
  }
  toastEl.addEventListener('click', (e) => { if (e.target.closest('.toast__act') && toastRun) { const run = toastRun; toastRun = null; toastEl.classList.remove('on'); run(); } });

  /* ------------------------------------------------ the search */
  const ph = (s) => `<span class="qa__ph" aria-hidden="true">${esc((String(s || '?').trim()[0] || '?').toUpperCase())}</span>`;
  const cov = (id, s) => (id ? `<img class="cov" alt="" src="api/caa/${esc(id)}" loading="lazy" data-ph="${esc(s)}">` : ph(s));
  function setMode(m) {
    mode = m;
    document.querySelectorAll('[data-mode]').forEach((b) => b.setAttribute('aria-pressed', String(b.dataset.mode === m)));
    input.placeholder = HINT[m][0]; input.setAttribute('aria-label', HINT[m][1]); $('.qa__h').textContent = HINT[m][2];
    search(true);
  }
  document.querySelector('.qa__mode').addEventListener('click', (e) => { const b = e.target.closest('[data-mode]'); if (b && b.dataset.mode !== mode) { setMode(b.dataset.mode); input.focus(); } });
  const typedOf = () => { const m = q.split(/\s+[-–—]\s+/); return m.length > 1 ? { artist: m[0].trim(), title: m.slice(1).join(' - ').trim() } : { artist: 'Unknown artist', title: q }; };
  function render() {
    const tag = (r) => (r.owned ? '<span class="pill">In your library</span>' : r.wanted ? '<span class="pill pill--ok">On the wishlist</span>' : `<span class="mbrow__add">${PLUS}Add</span>`);
    const rows = results.map((r, i) => (mode === 'song'
      ? `<button type="button" class="mbrow" data-i="${i}" ${r.owned || r.wanted ? 'aria-disabled="true"' : ''}>${cov(r.rg, r.title)}<span class="mbrow__t"><b>${esc(r.title)}</b><span>${esc(r.artist)}${r.album ? ' · ' + esc(r.album) : ''}${r.year ? ' · ' + esc(r.year) : ''}</span></span>${tag(r)}</button>`
      : `<button type="button" class="mbrow" data-i="${i}" ${r.owned || r.wanted ? 'aria-disabled="true"' : ''}>${cov(r.mbid, r.title)}<span class="mbrow__t"><b>${esc(r.title)}</b><span>${esc(r.artist)}${r.year ? ' · ' + esc(r.year) : ''}${r.type ? ' · ' + esc(r.type[0].toUpperCase() + r.type.slice(1)).replace('Ep', 'EP') : ''}</span></span>${tag(r)}</button>`)).join('');
    const none = waiting ? '<div class="mb__status"><span class="mb__spin"></span>MusicBrainz is busy. Asking again…</div>'
      : err ? `<div class="mb__status">${esc(err)}</div>` : rows ? '' : `<div class="mb__status">No ${mode} by that name came back from MusicBrainz.</div>`;
    const t = typedOf();
    const typed = IS_ID.test(q) ? '' : `<button type="button" class="mbrow mbrow--typed" data-typed="1"><span class="mbrow__blank">${PLUS}</span><span class="mbrow__t"><b>Add “${esc(q)}” as is</b><span>Atlas looks for it on MusicBrainz and suggests the match</span></span></button>`;
    res.innerHTML = `<div class="mb">${rows}${none}${typed}</div>`;
    input.setAttribute('aria-expanded', 'true');
  }
  // MusicBrainz's search is often busy (503): the page asks again by itself, three times, a few seconds apart; Add as is
  // stays there meanwhile.
  function search(now, again = 0) {
    q = input.value.trim(); waiting = false;
    clearTimeout(timer);
    hint.hidden = q.length >= 2;
    if (q.length < 2) { res.innerHTML = ''; input.setAttribute('aria-expanded', 'false'); return; }
    res.innerHTML = '<div class="mb"><div class="mb__status"><span class="mb__spin"></span>Searching MusicBrainz…</div></div>';
    const my = ++seq, kind = mode;
    timer = setTimeout(() => getJSON(`api/mb/search?q=${encodeURIComponent(q)}&kind=${kind}`).then((j) => {
      if (my !== seq) return;
      if (j.is && j.is !== kind && HINT[j.is]) { setMode(j.is); return; }
      results = j.results || []; err = j.is === 'artist' ? 'That’s an artist’s ID. Type one of their songs or albums.' : ''; render();
    }, (e) => {
      if (my !== seq) return;
      results = []; err = e.message;
      if ([429, 502, 503].includes(e.status) && again < 3) { waiting = true; render(); timer = setTimeout(() => { if (my === seq) search(true, again + 1); }, 4000); return; }
      render();
    }), now ? 0 : 450);
  }
  input.addEventListener('input', () => search());
  input.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); search(true); input.blur(); } if (e.key === 'Escape') { input.value = ''; search(); } });
  // a cover the Cover Art Archive doesn't have: its first letter instead
  document.addEventListener('error', (e) => { const im = e.target; if (im.tagName === 'IMG' && im.dataset.ph != null) im.outerHTML = ph(im.dataset.ph); }, true);

  function add(body, name) {
    body = Object.assign({ action: 'add', source: 'quickadd' }, body);
    if (link) body.link = link;
    return post(body).then((j) => {
      const it = j.item || {};
      input.value = ''; search(); link = ''; showFrom();
      if (j.already) toast(`${name} is on the wishlist already`);
      else toast(`Added ${name} to the wishlist`, { label: 'Undo', run: () => post({ action: 'remove', id: it.id }).then(load, (e) => toast(`Couldn’t take it off: ${e.message}`)) });
      quick = 0; load();
    }, (e) => toast(`Couldn’t add it: ${e.message}`));
  }
  res.addEventListener('click', (e) => {
    const b = e.target.closest('.mbrow');
    if (!b || b.getAttribute('aria-disabled') === 'true' || b.disabled) return;
    b.disabled = true;
    if (b.dataset.typed) { const t = typedOf(); add({ kind: mode, artist: t.artist, title: t.title, typed: true, note: 'Added as typed' }, `“${q}”`); return; }
    const r = results[+b.dataset.i];
    add(mode === 'song'
      ? { kind: 'song', artist: r.artist, title: r.title, album: r.album || '', year: r.year ? String(r.year) : '', mbid: r.mbid }
      : { kind: 'album', artist: r.artist, title: r.title, year: r.year ? String(r.year) : '', mbid: r.mbid, type: ['album', 'ep', 'single'].includes(r.type) ? r.type : '' }, r.title);
  });

  /* ------------------------------------------------ what was added here, with Atlas's matches */
  const isTyped = (w) => !w.mbid && w.why !== 'replace' && !!(w.typed || w.note === 'Added as typed');
  // what was typed, as it was typed: "Espresso - Sabrina Carpenter" would read as a song called Sabrina Carpenter
  const asTyped = (w) => (w.artist === 'Unknown artist' ? w.title : `${w.artist} - ${w.title}`);
  const ago = (iso) => {
    const s = (Date.now() - Date.parse(iso)) / 1000;
    if (!(s >= 0)) return '';
    if (s < 60) return 'just now';
    if (s < 3600) return `${Math.round(s / 60)} min ago`;
    if (s < 86400) return `${Math.round(s / 3600)} h ago`;
    return new Date(iso).toLocaleDateString(undefined, { month: 'short', day: 'numeric' });
  };
  function sug(w) {
    if (w.have || !isTyped(w)) return '';
    const m = w.match || {};
    if (m.options?.length) return `<div class="wsug" role="group" aria-label="MusicBrainz matches for ${esc(w.title)}"><span class="wsug__q">Did you mean</span>
      ${m.options.map((o) => `<button class="wsug__opt" type="button" data-match="${esc(o.mbid)}"><span class="wsug__t"><b>${esc(o.title)}</b><span>${esc(o.artist)}${o.album && o.album !== o.title ? ' · ' + esc(o.album) : ''}${o.year ? ' · ' + esc(o.year) : ''}${o.known ? ' · in your library' : ''}</span></span><span class="wsug__use">Use this</span></button>`).join('')}
      <button class="btn btn--ghost btn--sm wsug__no" type="button" data-nomatch>None of these</button></div>`;
    if (m.no) return '';
    return `<div class="wsug wsug--quiet">${m.none ? 'Nothing on MusicBrainz fits yet. Atlas looks again in a week.' : m.error ? 'MusicBrainz was busy. Atlas asks again in a few minutes.' : '<span class="mb__spin"></span>Looking for it on MusicBrainz…'}</div>`;
  }
  function paint() {
    const shown = items.filter((w) => w.source === 'quickadd' || (isTyped(w) && w.match?.options?.length && !w.have))
      .sort((a, b) => String(b.added).localeCompare(String(a.added))).slice(0, 12);
    recent.hidden = !shown.length;
    list.innerHTML = shown.map((w) => {
      const st = w.have ? '<span class="pill">In your library</span>' : isTyped(w) ? '<span class="pill pill--warn">As typed</span>' : '<span class="pill pill--ok">On the wishlist</span>';
      return `<article class="qa__item" data-id="${esc(w.id)}">${w.kind === 'album' && w.mbid ? cov(w.mbid, w.title) : ph(w.title)}
        <div class="qa__it">${isTyped(w) ? `<b>${esc(asTyped(w))}</b><span class="muted">${w.kind === 'album' ? 'An album' : 'A song'}, as you typed it</span>` : `<b>${esc(w.title)}</b><span class="muted">${esc(w.artist)}${w.kind === 'album' ? ' · album' : ''}</span>`}
          <div class="wrow__meta">${st}<span>${esc(ago(w.added))}</span>${w.link ? `<a class="ulink" href="${esc(w.link)}" target="_blank" rel="noopener">${esc(site(w.link))} ↗</a>` : ''}</div>${sug(w)}</div></article>`;
    }).join('');
  }
  function load() {
    clearTimeout(loadT);
    return getJSON('api/wants').then((j) => { items = j.items || []; paint(); }, () => {}).then(() => {
      // a match usually comes back within seconds of adding something as is: look again soon while one is pending
      const pending = items.some((w) => w.source === 'quickadd' && !w.have && isTyped(w) && !w.match);
      loadT = setTimeout(() => { if (!document.hidden) load(); else loadT = setTimeout(load, 30000); }, pending && quick++ < 20 ? 3000 : 30000);
    });
  }
  list.addEventListener('click', (e) => {
    const b = e.target.closest('[data-match], [data-nomatch]'); if (!b) return;
    const id = b.closest('[data-id]').dataset.id, w = items.find((x) => x.id === id);
    b.disabled = true;
    if (b.dataset.nomatch != null) { post({ action: 'nomatch', id }).then(load, (err2) => { b.disabled = false; toast(`Couldn’t change it: ${err2.message}`); }); return; }
    post({ action: 'match', id, mbid: b.dataset.match }).then((r) => {
      if (r.merged) toast(`${w ? w.title : 'It'} was on the wishlist already: kept that one`);
      else toast(`Matched ${(r.item || w || {}).title || 'it'} on MusicBrainz`, { label: 'Undo', run: () => post({ action: 'unmatch', id }).then(load, (err2) => toast(`Couldn’t undo it: ${err2.message}`)) });
      load();
    }, (err2) => { b.disabled = false; toast(`Couldn’t use that match: ${err2.message}`); });
  });
  document.addEventListener('visibilitychange', () => { if (!document.hidden) load(); });

  /* ------------------------------------------------ start */
  showFrom();
  if (params.get('kind') === 'album') setMode('album');
  if (shared) { input.value = shared; search(true); } else input.focus();
  load();
})();
