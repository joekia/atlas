'use strict';
/* The Inbox (/music/review), handled in Atlas instead of beets-flask. Library Doctor does the work in its
   container with the same beets, config and library (atlas_beets.py): it looks every folder up in the background,
   and imports, trashes, restores and undoes on request. Single files can go to the trash too (a second copy of a song,
   a stray track): the bin icon on a file's row, with an Undo. Trash keeps everything 14 days. Songs of one album that
   came in one by one are one folder here (Doctor puts them together); Take apart on its page puts them back.
   Soulseek lives here too (slskmerge1; Joey, Dec 19: "merge Soulseek and Inbox"): the Downloads and Search tabs and the
   "Soulseek stats" panel under the tabs come from soulseek.js (A.slsk.mount, A.slsk.stats). Trash is the button next
   to the filters.
   Routes: #inbox, #inbox-<key> (one folder), #inbox-downloads, #inbox-search, #inbox-trash, #inbox-history.
   In the claude.ai prototype it runs on a made-up inbox built from the sample library and changes nothing real. */
(function () {
  const A = window.Atlas, db = A.db, S = db.S, esc = A.esc;
  const { human } = A;
  const R = window.AtlasReal;
  const DAY = 86400;
  const ICON = {
    trash: '<svg viewBox="0 0 24 24"><path d="M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13"/></svg>',
    in: '<svg viewBox="0 0 24 24"><path d="M12 4v11M7 10l5 5 5-5"/><path d="M4 16v4h16v-4"/></svg>',
    undo: '<svg viewBox="0 0 24 24"><path d="M9 7L4 12l5 5"/><path d="M4 12h11a5 5 0 0 1 0 10h-3"/></svg>',
    search: '<svg viewBox="0 0 24 24"><circle cx="11" cy="11" r="7"/><path d="M20 20l-4-4"/></svg>',
    back: '<svg viewBox="0 0 24 24"><path d="M15 6l-6 6 6 6"/></svg>',
  };
  const ago = (t) => { if (!t) return ''; const s = Date.now() / 1000 - t; if (s < 90) return 'just now'; if (s < 3600) return Math.round(s / 60) + ' min ago'; if (s < DAY) return Math.round(s / 3600) + ' h ago'; return Math.round(s / DAY) + ' days ago'; };
  // where an album you already have lives: its Atlas page, or (if Atlas hasn't built since it arrived) its folder
  const libPath = (d) => { const p = String(d.path || ''); const i = p.indexOf('/library/'); return i >= 0 ? p.slice(i + 9) : p; };
  const haveLink = (d) => (db.album['a' + d.id]
    ? `<a class="pill pill--warn pill--link" href="#album-a${d.id}" title="Open ${esc(d.album)} in your library">In your library <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M7 17L17 7M9 7h8v8"/></svg></a>`
    : `<span class="pill pill--warn" title="In ${esc(libPath(d))}. Atlas lists it a few minutes after an import.">In your library</span>`);
  const qual = (q) => (q ? [q.format, q.bitdepth && q.samplerate ? `${q.bitdepth}/${(q.samplerate / 1000).toFixed(q.samplerate % 1000 ? 1 : 0)}` : q.bitrate ? Math.round(q.bitrate / 1000) + ' kbps' : ''].filter(Boolean).join(' ') : '');
  // Where a match comes from: MusicBrainz, or Spotify through beets' Spotify plugin (spotlink1). Each gets a link to
  // its own page; a Spotify match gives the album Spotify's ID instead of a MusicBrainz one, and says so.
  const MBID = /[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}/i;
  const SPOTIFY_LINK = /spotify\.(com|link)\/|^spotify:/i;
  const fromSpotify = (inf) => !!inf && inf.source === 'Spotify';
  const srcLink = (inf) => (fromSpotify(inf)
    ? `<a class="ibx__mb" href="https://open.spotify.com/album/${encodeURIComponent(inf.id)}" target="_blank" rel="noopener" aria-label="Open this album on Spotify">Spotify ↗</a>`
    : !inf.source || inf.source === 'MusicBrainz' ? `<a class="ibx__mb" href="https://musicbrainz.org/release/${esc(inf.id)}" target="_blank" rel="noopener" aria-label="Open this release on MusicBrainz">MB ↗</a>` : '');
  const pctTone = (p) => (p >= 90 ? 'ok' : p >= 70 ? 'warn' : 'bad');
  const STATE = {
    ready: ['Ready', 'ok', 'A strong match with every track there'],
    dupe: ['Already in your library', 'warn', 'You have this album: choose to replace it, keep both, merge or skip'],
    look: ['Needs a look', 'warn', 'The best match is unsure, tracks are missing or a file is on the wrong track'],
    nomatch: ['No match', 'bad', 'beets found nothing on MusicBrainz: search, paste a link or import as it is'],
    waiting: ['Looking it up', 'accent', 'beets is checking MusicBrainz'],
    error: ['Lookup failed', 'bad', ''],
    empty: ['No music', 'bad', 'Nothing beets can import in this folder'],
  };
  const FILTERS = [['', 'All'], ['ready', 'Ready'], ['dupe', 'Already have'], ['look', 'Needs a look'], ['nomatch', 'No match'], ['waiting', 'Looking up']];
  const DUP_TXT = {
    replace: ['Replace the copy you have', 'The old copy goes to the trash for 14 days. Undo puts it back.'],
    keep: ['Keep both', 'Both copies stay in the library.'],
    merge: ['Merge into the album you have', 'The songs your album is missing are added to it, tagged as the release you have. Songs it already has go to the trash for 14 days. A merge has no Undo.'],
    skip: ['Skip', 'Leave this folder in the Inbox.'],
  };

  /* ---------------------------------------------------------------- data: Doctor on the NAS, a pretend inbox in the prototype */
  const st = { list: null, item: {}, bin: null, hist: null, sel: new Set(), filter: '', pick: {}, dup: {}, open: {}, poll: null };
  const P = A.live ? null : makeSample();

  async function getJSON(path) {
    if (!A.live) return P.get(path);
    return R.getJSON(R.DOC + path);
  }
  async function act(op, fields) {
    if (!A.live) return P.act(op, fields);
    return A.api.doctor(op, fields);
  }
  async function loadList() { st.list = await getJSON('/api/inbox'); S.inboxCount = st.list.counts?.all ?? st.list.items.length; return st.list; }
  async function loadItem(key) { st.item[key] = await getJSON('/api/inbox/item/' + key); return st.item[key]; }

  /* ---------------------------------------------------------------- shared bits */
  const SLSK = ['downloads', 'search'], OWN = ['trash', 'history', ...SLSK];
  const tabs = (cur, c) => `<nav class="dtabs" aria-label="Inbox pages">${[['', 'Inbox', c?.all], ['downloads', 'Downloads', A.slsk?.busy()], ['search', 'Search', null], ['history', 'History', null]].map(([id, label, n]) =>
    `<a class="dtab" href="#inbox${id ? '-' + id : ''}" ${cur === id || (id === '' && cur === 'trash') ? 'aria-current="page"' : ''}>${label}${n ? ` <b>${n}</b>` : ''}</a>`).join('')}</nav>`;
  const trashBtn = () => `<a class="btn btn--soft btn--sm ibx__trashbtn" href="#inbox-trash">${ICON.trash} Trash${st.bin?.batches?.length ? ` <b>${A.fmtN(st.bin.batches.length)}</b>` : ''}</a>`;
  const head = (sub) => `<header class="phead"><div><h1>Inbox</h1><p class="phead__sub">${sub}</p></div>
    ${A.live ? '<div class="row"><a class="btn btn--soft btn--sm" href="' + (location.protocol + '//' + location.hostname) + ':8443/" target="_blank" rel="noopener">beets-flask ↗</a></div>' : ''}</header>`;
  const coverOf = (b, name) => A.coverImg({ key: 'ibx:' + (b?.rg || name), mbid: b?.rg || '', fam: A.hash(name) % 8 }, 'ibx__cov');
  const pctBadge = (p) => `<span class="ibx__pct" data-tone="${pctTone(p)}" title="How closely beets matched the files">${p}<small>%</small></span>`;
  // Songs of one album that were downloaded one by one, put together by Doctor before the lookup (bundle1).
  const togetherPill = (b) => (b && b.downloads > 1 ? `<span class="pill" title="${esc(b.from.join('\n'))}">${b.downloads} downloads in one</span>` : '');
  const togetherNote = (key, I) => (I.bundle && I.bundle.downloads > 1 ? `<p class="small muted ibx__together">Doctor put ${A.fmtN(I.bundle.songs)} songs from ${I.bundle.downloads} downloads together, because they’re of the same album.
    <button class="btn btn--quiet btn--sm" type="button" data-act="split" data-key="${key}" title="Puts every song back in the folder it came in: ${esc(I.bundle.from.join(', '))}">Take apart</button></p>` : '');
  const jobLine = (j) => {
    if (!j) return '';
    const what = { import: 'Importing', split: 'Taking it apart', trash: 'Moving to the trash', undo: 'Undoing', restore: 'Restoring', delete: 'Deleting' }[j.op] || 'Working';
    if (j.state === 'queued') return `<p class="ibx__job"><span class="pill pill--accent">Waiting</span> ${what} next</p>`;
    if (j.state === 'running') return `<p class="ibx__job"><span class="pill pill--accent"><span class="ibx__spin" aria-hidden="true"></span>${what}…</span></p>`;
    const short = j.state !== 'failed' && { undo: 'Import undone: back in the Inbox', restore: 'Back from the trash' }[j.op];
    return `<p class="ibx__job"><span class="pill pill--${j.state === 'failed' ? 'bad' : 'ok'} pill--wrap">${esc(short || j.msg || '')}</span></p>`;
  };

  /* ---------------------------------------------------------------- the list */
  function rowHTML(it) {
    const b = (it.best || [])[0];
    const [label, tone] = STATE[it.state] || ['', ''];
    const title = b && !b.none ? `${esc(b.artist || '')} — ${esc(b.album || '')}` : esc(it.name);
    const why = it.state === 'look' && b ? [b.pct < 90 ? `${b.pct}% match` : '', b.missing ? `${b.missing} track${b.missing > 1 ? 's' : ''} missing` : '', b.misplaced ? `${b.misplaced} file${b.misplaced > 1 ? 's' : ''} on the wrong track` : '', b.extra ? `${b.extra} extra file${b.extra > 1 ? 's' : ''}` : ''].filter(Boolean).join(' · ')
      : it.state === 'error' ? esc(it.error || '') : '';
    const busy = it.job && (it.job.state === 'queued' || it.job.state === 'running');
    return `<article class="drow ibx__row" data-key="${it.key}">
      <label class="ibx__check"><input type="checkbox" data-sel="${it.key}" ${st.sel.has(it.key) ? 'checked' : ''} aria-label="Select ${esc(it.name)}"></label>
      <a href="#inbox-${it.key}" class="ibx__art" tabindex="-1" aria-hidden="true">${coverOf(b, it.name)}</a>
      <div class="drow__t"><b><a href="#inbox-${it.key}">${title}</a></b>
        <span>${b && !b.none && b.year ? b.year + ' · ' : ''}${it.files} file${it.files === 1 ? '' : 's'} · ${human(it.size)}${it.quality ? ' · ' + esc(qual(it.quality)) : ''}</span>
        <span class="ibx__folder" title="Folder in the Inbox (/music/review)">${esc(it.name)}</span>
        <div class="drow__pills">${b && !b.none ? pctBadge(b.pct) : ''}${b && !b.none && b.source === 'Spotify' ? '<span class="pill" title="The best match is from Spotify">Spotify</span>' : ''}<span class="pill pill--${tone}">${it.looking ? '<span class="ibx__spin" aria-hidden="true"></span>' : ''}${label}</span>${why ? `<span class="pill">${why}</span>` : ''}${togetherPill(it.bundle)}${it.albums > 1 ? `<span class="pill">${it.albums} albums in this folder</span>` : ''}</div>
        ${jobLine(it.job)}</div>
      <div class="drow__acts">${busy ? '' : it.state === 'ready' ? `<button class="btn btn--sm" type="button" data-act="import-best" data-key="${it.key}">${ICON.in} Import</button>` : `<a class="btn btn--sm" href="#inbox-${it.key}">Review</a>`}
        ${busy ? '' : `<button class="btn btn--bad btn--sm" type="button" data-act="trash" data-key="${it.key}" aria-label="Trash ${esc(it.name)}">${ICON.trash}</button>`}</div></article>`;
  }

  function listHTML() {
    const L = st.list;
    if (!L) return `<div class="empty"><b>Opening the Inbox…</b></div>`;
    const c = L.counts || {};
    const items = L.items.filter((i) => !st.filter || i.state === st.filter || (st.filter === 'look' && i.state === 'error'));
    const plug = L.plugins && L.plugins.missing && L.plugins.missing.length
      ? `<p class="proto-note">These beets plugins are in your config but didn’t load in Doctor, so imports from the Inbox run without them: <b>${L.plugins.missing.map(esc).join(', ')}</b>.</p>` : '';
    const running = L.running ? `<p class="ibx__now"><span class="ibx__spin" aria-hidden="true"></span>${esc({ import: 'Importing', split: 'Taking apart', trash: 'Trashing', undo: 'Undoing', restore: 'Restoring', delete: 'Deleting' }[L.running.op] || 'Working')} ${esc(L.running.name || '')}${L.queued?.length ? ` · ${L.queued.length} more waiting` : ''}</p>` : '';
    const ready = items.filter((i) => i.state === 'ready').length;
    const selReady = [...st.sel].filter((k) => L.items.find((i) => i.key === k && i.state === 'ready')).length;
    return `${plug}${running}
      <div class="ibx__bar"><div class="seg" role="group" aria-label="Show">${FILTERS.map(([id, label]) => {
        const n = id ? (id === 'look' ? (c.look || 0) + (c.error || 0) : c[id] || 0) : c.all || 0;
        return `<button type="button" data-filter="${id}" aria-pressed="${st.filter === id}">${label} ${n}</button>`; }).join('')}</div>
        <div class="row">${ready && !st.sel.size ? `<button class="btn btn--sm" type="button" data-act="import-all-ready">${ICON.in} Import all ${ready} ready</button>` : ''}${trashBtn()}</div></div>
      ${items.length ? `<div class="dlist">${items.map(rowHTML).join('')}</div>` : `<div class="empty"><b>${L.items.length ? 'Nothing here' : 'The Inbox is empty'}</b><span>${L.items.length ? 'Try another filter.' : 'New downloads land here once Doctor has checked them.'}</span></div>`}
      ${st.sel.size ? `<div class="ibx__selbar" role="region" aria-label="Selected folders"><span><b>${st.sel.size}</b> selected</span>
        <button class="btn btn--sm" type="button" data-act="import-sel" ${selReady ? '' : 'disabled'}>${ICON.in} Import ${selReady} ready</button>
        <button class="btn btn--bad btn--sm" type="button" data-act="trash-sel">${ICON.trash} Trash ${st.sel.size}</button>
        <button class="btn btn--quiet btn--sm" type="button" data-act="sel-none">Clear</button></div>` : ''}`;
  }

  /* ---------------------------------------------------------------- one folder */
  function candidateCard(a, c, i, chosen) {
    const inf = c.info;
    const on = chosen === inf.id;
    const facts = [inf.year, inf.label, inf.country, inf.media, inf.albumdisambig].filter(Boolean).map(esc).join(' · ');
    return `<label class="ibx__cand" data-on="${on}"><input type="radio" name="cand${a.n}" value="${esc(inf.id)}" data-pick="${a.n}" ${on ? 'checked' : ''}>
      ${pctBadge(c.pct)}<span class="ibx__cand__t"><b>${esc(inf.artist || '')} — ${esc(inf.album || '')}</b><span>${facts || 'No release details'}</span>
      <span class="ibx__cand__pills">${i === 0 ? '<span class="pill pill--accent">beets’ pick</span>' : ''}${fromSpotify(inf) ? '<span class="pill">Spotify</span>' : ''}<span class="pill">${inf.tracks} tracks / ${inf.files} files</span>${c.missing ? `<span class="pill pill--warn">${c.missing} missing</span>` : ''}${c.misplaced ? `<span class="pill pill--warn">${c.misplaced} on the wrong track</span>` : ''}${c.extra?.length ? `<span class="pill pill--warn">${c.extra.length} extra</span>` : ''}${c.dups?.length ? haveLink(c.dups[0]) : ''}${(c.penalties || []).filter((p) => !/tracks/.test(p)).slice(0, 3).map((p) => `<span class="pill">${esc(p)} differs</span>`).join('')}</span></span>
      ${srcLink(inf)}</label>`;
  }

  // One file out of the folder (Dec 18: a second copy of a song in another format, a stray track). Doctor moves it to
  // the trash and beets looks the folder up again; until then its row says so.
  const fileName = (f) => (f.gone ? `<s class="muted">${esc(f.file)}</s> <span class="pill">In the trash</span>` : esc(f.file));
  const fileBin = (f) => (f && f.rel && !f.gone
    ? `<button class="btn btn--bad btn--sm ibx__fx" type="button" data-act="trash-file" data-rel="${esc(f.rel)}" aria-label="Trash ${esc(f.file)}" title="Trash this file">${ICON.trash}</button>` : '');
  const binHead = '<th class="ibx__x"><span class="sr-only">Trash a file</span></th>';

  // A file beets put on a track that isn't its own (Dec 18: a second copy of track 1 on the missing track 8). Doctor
  // marks the row with the track the file's title names (looksLike), and the folder isn't counted as ready.
  const trackNo = (t, c) => `${t.medium > 1 || c.info.mediums > 1 ? t.medium + '-' : ''}${t.medium_index || t.index || ''}`;
  const looksLike = (L, c) => (L.copy ? `Second copy of track ${trackNo(L, c)}` : `Track ${trackNo(L, c)}’s title`);
  function oddNote(c) {
    const odd = (c.rows || []).filter((r) => r.looksLike);
    if (!odd.length) return '';
    if (odd.length > 1) return `<p class="ibx__odd">beets put ${odd.length} files on tracks that aren’t theirs; they’re marked below. Imported with this match, each would come in under the title of the track it’s on. Trash the ones you don’t want and beets looks the folder up again.</p>`;
    const r = odd[0], L = r.looksLike, on = `track ${trackNo(r.track, c)} “${esc(r.track.title || '')}”`;
    return `<p class="ibx__odd">beets put <b>${esc(r.file.file)}</b> on ${on}, but ${L.copy ? 'it’s a second copy of' : 'its title is'} track ${trackNo(L, c)} “${esc(L.title || '')}”. Imported with this match, it would come in as “${esc(r.track.title || '')}”. ${L.copy ? 'Trash it with its bin and beets looks the folder up again.' : 'If that’s the song you want there, import away; if not, trash it or pick another match.'}</p>`;
  }

  function trackTable(c) {
    const rows = c.rows.map((r) => {
      const f = r.file, t = r.track;
      const diff = f && !f.gone ? Math.abs(r.lengthDiff || 0) : 0;
      return `<tr ${!f ? 'data-miss' : f.gone ? 'data-gone' : r.looksLike ? 'data-odd' : ''}><td class="num">${trackNo(t, c)}</td><td>${esc(t.title || '')}</td><td class="num">${A.dur(t.length)}</td>
        <td>${f ? `${r.titleSame || f.gone ? '' : '<span class="ibx__warn" title="The file’s title is different">≠</span> '}${fileName(f)}${r.looksLike ? ` <span class="pill pill--warn pill--wrap">${looksLike(r.looksLike, c)}</span>` : ''}` : '<span class="pill pill--warn">Missing</span>'}</td>
        <td class="num">${f && !f.gone ? A.dur(f.length) : ''}${diff > 5 ? ` <span class="ibx__warn" title="Length differs by ${diff.toFixed(0)} s">±${diff.toFixed(0)}s</span>` : ''}</td><td class="ibx__x">${fileBin(f)}</td></tr>`;
    }).join('');
    const extra = (c.extra || []).map((f) => `<tr data-extra ${f.gone ? 'data-gone' : ''}><td class="num">·</td><td><span class="pill">Not on this release</span></td><td></td><td>${fileName(f)}</td><td class="num">${f.gone ? '' : A.dur(f.length)}</td><td class="ibx__x">${fileBin(f)}</td></tr>`).join('');
    return `<div class="ibx__tablewrap"><table class="ibx__table"><thead><tr><th class="num">#</th><th>MusicBrainz track</th><th class="num">Length</th><th>Your file</th><th class="num">Length</th>${binHead}</tr></thead><tbody>${rows}${extra}</tbody></table></div>`;
  }

  function asisTable(a) {
    return `<div class="ibx__tablewrap"><table class="ibx__table"><thead><tr><th class="num">#</th><th>Title (from the file)</th><th>Artist</th><th>File</th><th class="num">Length</th>${binHead}</tr></thead><tbody>${
      a.files.map((f) => `<tr ${f.gone ? 'data-gone' : ''}><td class="num">${f.track || ''}</td><td>${esc(f.title || '')}</td><td>${esc(f.artist || '')}</td><td>${fileName(f)}</td><td class="num">${f.gone ? '' : A.dur(f.length)}</td><td class="ibx__x">${fileBin(f)}</td></tr>`).join('')}</tbody></table></div>`;
  }

  // A copy that has every song of the folder already (`there`, from Doctor): then there is nothing to merge into it.
  const allThere = (a, d) => d.there?.length > 0 && d.there.length >= a.files.filter((f) => !f.gone).length;
  // A folder with fewer songs than the copy you have is a part of that album: merge it by default, don't replace.
  const dupDefault = (a, dups) => (a.files.length >= Math.max(...dups.map((d) => d.tracks || 0)) ? 'replace' : dups.some((d) => allThere(a, d)) ? 'skip' : 'merge');
  const thereNote = (a, d) => (!d.there?.length ? '' : `<small>${!allThere(a, d) ? `${d.there.length} of the ${a.files.length} songs in this folder are on it already.`
    : `${d.there.length === 1 ? 'This song is' : `All ${d.there.length} songs are`} on it already${d.there.length === 1 ? `: ${d.there[0].track}. ${esc(d.there[0].title)}, ${A.dur(d.there[0].length)}` : ''}. The folder can go to the trash.`}</small>`);
  // What the last merge has to ask: a file as long as the track it would go on, under another name (I.ask, from Doctor).
  const askBlock = (key, I) => (!I.ask?.length ? '' : `<div class="ibx__dup"><h3>Is it the same song?</h3>
      <ul class="ibx__have">${I.ask.map((q) => `<li><b>${esc(q.title)}</b> (${A.dur(q.length)}) is as long as ${q.is.medium_index || q.is.index}. <b>${esc(q.is.title)}</b> (${A.dur(q.is.length)}).${q.here ? ' Your album has that one, so the file would go to the trash.' : ''}</li>`).join('')}</ul>
      <button class="btn" type="button" data-act="same" data-key="${key}" ${I.job && (I.job.state === 'queued' || I.job.state === 'running') ? 'disabled' : ''}>Yes, ${I.ask.length > 1 ? 'the same songs' : 'the same song'}</button></div>`);
  // Replace with more than one album to go: each is named with its year and number of songs, and nothing is sent without
  // a yes (Dec 22: the whole 1994 "Weezer" went to the trash with one song of the 2001 one). Doctor refuses it too.
  const allDups = (lists) => [...new Map(lists.flat().map((d) => [d.id, d])).values()];
  const replaceAsk = (dups, days) => (dups.length < 2 ? '' : `This puts ${dups.length} albums you have in the trash (kept ${days} days):\n\n${
    dups.map((d) => `• ${d.albumartist} — ${d.album} (${d.year || 'no year'}, ${d.tracks} song${d.tracks === 1 ? '' : 's'})`).join('\n')}\n\nReplace them all?`);
  // (end of replaceAsk: tests/inbox_replace.js reads the code above)
  function dupBlock(key, a, dups) {
    if (!dups?.length) return '';
    const nothing = dups.some((d) => allThere(a, d)), cur = (!(nothing && st.dup[key] === 'merge') && st.dup[key]) || dupDefault(a, dups);
    const txt = Object.assign({}, DUP_TXT, dups.length > 1 ? { replace: [`Replace all ${dups.length} copies you have`, DUP_TXT.replace[1]] } : {});
    if (nothing) delete txt.merge;
    return `<div class="ibx__dup"><h3>You already have this album</h3>
      <ul class="ibx__have">${dups.map((d) => `<li>${db.album['a' + d.id] ? `<a class="link" href="#album-a${d.id}"><b>${esc(d.albumartist)} — ${esc(d.album)}</b></a>` : `<b>${esc(d.albumartist)} — ${esc(d.album)}</b>`}${d.year ? ' · ' + d.year : ''} · ${d.tracks} tracks${d.format ? ' · ' + esc(qual(d)) : ''}${d.path ? `<small class="ibx__where">Library / ${esc(libPath(d))}</small>` : ''}${thereNote(a, d)}</li>`).join('')}</ul>
      <div class="ibx__dupopts" role="radiogroup" aria-label="What to do with the copy you have">${Object.entries(txt).map(([id, [t, s]]) =>
        `<label class="ibx__opt" data-on="${cur === id}"><input type="radio" name="dup-${key}" value="${id}" data-dup="${key}" ${cur === id ? 'checked' : ''}><span><b>${t}</b><small>${s}</small></span></label>`).join('')}</div></div>`;
  }

  function editBlock(key, a, c) {
    const inf = c ? c.info : { album: a.tags?.album, artist: a.tags?.artist };
    const v = st.open[key + ':edit'] || {};
    const f = (name, label, val, type = 'text') => `<label class="ibx__field"><span>${label}</span><input type="${type}" data-edit="${name}" value="${esc(v[name] ?? val ?? '')}" placeholder="${esc(val ?? '')}"></label>`;
    return `<details class="ibx__edit" ${v._open ? 'open' : ''} data-editbox="${key}"><summary>Edit tags before importing</summary>
      <p class="small muted">Only what you change is written; the rest comes from ${c ? 'MusicBrainz' : 'the files'}.</p>
      <div class="ibx__fields">${f('album', 'Album', inf.album)}${f('albumartist', 'Album artist', inf.artist)}${f('year', 'Year', inf.year, 'number')}${f('genre', 'Genre', '')}</div></details>`;
  }

  function itemHTML(key) {
    const I = st.item[key];
    if (!I) return `<div class="empty"><b>Opening…</b></div>`;
    if (I.error && !I.lookup) {
      return `<a class="btn btn--quiet btn--sm" href="#inbox">${ICON.back} Inbox</a>
        <div class="sec" style="margin-top:24px"><h2 class="ibx__h">${esc(I.name)}</h2><p class="pill pill--bad pill--wrap">${esc(I.error)}</p>${searchBlock(key, I)}
        ${actsBlock(key, I, null)}${filesBlock(I)}</div>`;
    }
    if (!I.lookup) return `<a class="btn btn--quiet btn--sm" href="#inbox">${ICON.back} Inbox</a><div class="empty"><b><span class="ibx__spin" aria-hidden="true"></span> beets is looking this up</b><span>${esc(I.name)} · ${I.files} files · ${human(I.size)}</span></div>${filesBlock(I)}`;
    const albums = I.lookup.albums || [];
    const n = Math.min(st.open[key + ':n'] || 0, albums.length - 1);
    const a = albums[n];
    const chosen = st.pick[key + ':' + a.n] ?? (a.candidates[0]?.info.id || 'asis');
    const c = a.candidates.find((x) => x.info.id === chosen) || null;
    const dups = c ? c.dups : a.asisDups;
    const inf = c ? c.info : null;
    const heroTitle = inf ? `${esc(inf.artist)} — ${esc(inf.album)}` : `${esc(a.tags?.artist || 'Unknown artist')} — ${esc(a.tags?.album || I.name)}`;
    const q = a.files.find((f) => f.format);
    return `<a class="btn btn--quiet btn--sm" href="#inbox">${ICON.back} Inbox</a>
      <div class="ibx__hero">${coverOf({ rg: inf?.releasegroup_id }, I.name)}
        <div><p class="ibx__folder">Folder: ${esc(I.name)}${I.searched?.id || I.searched?.artist ? ' · searched by hand' : ''}</p><h2 class="ibx__h">${heroTitle}</h2>
          <div class="meta">${inf?.year ? `<span>${inf.year}</span>` : ''}<span>${a.files.length} files</span><span>${human(I.size)}</span>${q ? `<span>${esc(qual(q))}</span>` : ''}${I.lookedUp ? `<span>looked up ${ago(I.lookedUp)}</span>` : ''}</div>
          ${I.stale && !(I.job && I.job.state !== 'done' && I.job.state !== 'failed') ? '<p class="ibx__job"><span class="pill pill--accent"><span class="ibx__spin" aria-hidden="true"></span>The folder changed: beets is looking it up again</span></p>' : ''}
          ${togetherNote(key, I)}${jobLine(I.job)}</div></div>
      ${albums.length > 1 ? `<div class="seg" role="group" aria-label="Albums in this folder" style="margin-top:24px">${albums.map((x, i) => `<button type="button" data-album-n="${i}" aria-pressed="${i === n}">${esc(x.tags?.album || 'Album ' + (i + 1))}${x.dir && x.dir !== '.' ? ' · ' + esc(x.dir) : ''}</button>`).join('')}</div>` : ''}
      <section class="ibx__sec"><h3>Pick the match</h3><p class="small muted">${a.candidates.length ? `beets found ${a.candidates.length} release${a.candidates.length > 1 ? 's' : ''}. The percentage is how closely the files fit.` : 'beets found no release for these files.'}</p>
        <div class="ibx__cands">${a.candidates.map((x, i) => candidateCard(a, x, i, chosen)).join('')}
          <label class="ibx__cand ibx__cand--asis" data-on="${chosen === 'asis'}"><input type="radio" name="cand${a.n}" value="asis" data-pick="${a.n}" ${chosen === 'asis' ? 'checked' : ''}>
            <span class="ibx__pct" data-tone="none">—</span><span class="ibx__cand__t"><b>As it is</b><span>Keep the files’ own tags: ${esc(a.tags?.artist || '?')} — ${esc(a.tags?.album || '?')}</span></span></label></div>
        ${fromSpotify(inf) ? `<p class="small muted">This match is from Spotify, so the album gets Spotify’s ID instead of a MusicBrainz one. Doctor can’t name its missing songs, and the Cover Art Archive and MusicBrainz’s English names won’t find it. beets still looks for a cover in the folder and on iTunes.</p>` : ''}
        ${searchBlock(key, I)}</section>
      <section class="ibx__sec"><h3>${c ? 'Track by track' : 'The files'}</h3>${c ? oddNote(c) + trackTable(c) : asisTable(a)}</section>
      ${dupBlock(key, a, dups)}
      ${askBlock(key, I)}
      ${editBlock(key, a, c)}
      ${actsBlock(key, I, a)}
      ${filesBlock(I)}`;
  }

  const searchBlock = (key, I) => `<form class="ibx__search" data-search="${key}"><span class="small muted">Not right? Paste a MusicBrainz release or Spotify album link, or search:</span>
    <div class="ibx__searchrow"><input name="q" placeholder="MusicBrainz or Spotify link,  or  Artist - Album" value="${esc(I.searched?.id || (I.searched?.artist ? I.searched.artist + ' - ' + (I.searched.album || '') : ''))}" aria-label="MusicBrainz or Spotify link, or artist and album">
    <button class="btn btn--soft btn--sm" type="submit">${ICON.search} Look up</button></div></form>`;

  function actsBlock(key, I, a) {
    const busy = I.job && (I.job.state === 'queued' || I.job.state === 'running') || I.looking;
    return `<div class="ibx__acts">${a ? `<button class="btn btn--lg" type="button" data-act="import" data-key="${key}" ${busy || I.stale ? 'disabled' : ''}>${ICON.in} Import</button>` : ''}
      <button class="btn btn--bad" type="button" data-act="trash" data-key="${key}" ${busy ? 'disabled' : ''}>${ICON.trash} Trash this folder</button>
      <span class="small muted">Trash keeps it ${st.list?.trashDays || 14} days.</span></div>`;
  }
  const filesBlock = (I) => (I.all && I.all.length ? `<details class="ibx__files"><summary>All ${I.all.length} files in the folder</summary><ul>${I.all.map((f) => `<li${f.audio ? '' : ' class="muted"'}>${esc(f.rel)} <small>${human(f.size)}</small></li>`).join('')}</ul></details>` : '');

  /* ---------------------------------------------------------------- trash and history */
  const ORIGIN = { inbox: 'Trashed from the Inbox', file: 'Taken out of an Inbox folder', leftovers: 'Left over after an import', replace: 'Replaced by an import', library: 'Removed from the library' };
  function binHTML() {
    const B = st.bin;
    if (!B) return `<div class="empty"><b>Opening the trash…</b></div>`;
    if (!B.batches.length) return `<h2 class="ibx__h2">Trash</h2><div class="empty"><b>The trash is empty</b><span>Anything trashed stays here ${B.days} days, then it’s deleted for good.</span></div>`;
    return `<h2 class="ibx__h2">Trash</h2><p class="small muted ibx__lead">Everything stays ${B.days} days, then it’s deleted for good. ${human(B.size)} in all.</p><div class="dlist">${B.batches.map((b) => {
      const left = Math.max(0, b.daysLeft), frac = Math.max(0.02, Math.min(1, left / B.days));
      return `<article class="drow drow--plain ibx__binrow"><div class="drow__t"><b>${esc(b.label || '')}</b>
        <span>${ORIGIN[b.origin] || ORIGIN[b.where]} · ${new Date(b.created * 1000).toLocaleDateString('en-US', { month: 'short', day: 'numeric' })} · ${b.audio} song${b.audio === 1 ? '' : 's'}${b.files > b.audio ? ` + ${b.files - b.audio} other` : ''} · ${human(b.size)}</span>
        <div class="ibx__left" title="${left} days left"><i style="--f:${frac}"></i><small>${left < 1 ? 'goes today' : Math.ceil(left) + ' days left'}</small></div>
        ${b.sample?.length ? `<p class="small muted">${b.sample.map(esc).join(' · ')}${b.audio > b.sample.length ? ' …' : ''}</p>` : ''}</div>
        <div class="drow__acts"><button class="btn btn--sm" type="button" data-act="restore" data-id="${esc(b.id)}">${ICON.undo} Restore</button>
        <button class="btn btn--bad btn--sm" type="button" data-act="delete" data-id="${esc(b.id)}" aria-label="Delete ${esc(b.label || '')} now">${ICON.trash}</button></div></article>`;
    }).join('')}</div>`;
  }
  function histHTML() {
    const H = st.hist;
    if (!H) return `<div class="empty"><b>Opening the history…</b></div>`;
    if (!H.imports.length) return `<div class="empty"><b>No imports from Atlas yet</b><span>Imports show here, and you can undo each one for ${H.days} days.</span></div>`;
    return `<div class="dlist">${H.imports.map((r) => `<article class="drow drow--plain"><div class="drow__t"><b>${r.albums.map((a) => db.album['a' + a.albumId] ? `<a href="#album-a${a.albumId}">${esc(a.albumartist)} — ${esc(a.album)}</a>` : `${esc(a.albumartist)} — ${esc(a.album)}`).join(', ') || esc(r.name)}</b>
      <span>${ago(r.at)} · from ${esc(r.name)}${r.albums[0]?.tracks ? ` · ${r.albums.reduce((s, a) => s + (a.tracks || 0), 0)} tracks` : ''}</span>
      <div class="drow__pills">${r.replaced ? '<span class="pill pill--warn">Replaced the old copy</span>' : ''}${r.dup === 'keep' ? '<span class="pill">Kept both</span>' : ''}${r.dup === 'merge' ? '<span class="pill">Merged</span>' : ''}${(r.set || []).length ? '<span class="pill">Tags edited</span>' : ''}${r.undone ? '<span class="pill">Undone</span>' : ''}</div></div>
      <div class="drow__acts">${r.undoable ? `<button class="btn btn--soft btn--sm" type="button" data-act="undo" data-id="${esc(r.id)}">${ICON.undo} Undo</button>` : ''}</div></article>`).join('')}</div>`;
  }

  /* ---------------------------------------------------------------- the page */
  A.pages.inbox = {
    theme: 'paper',
    title: (r) => (r.params[0] && !OWN.includes(r.params[0]) ? `${st.item[r.params[0]]?.name || 'Folder'} · Inbox` : ({ trash: 'Trash', history: 'History', downloads: 'Downloads', search: 'Search' }[r.params[0]] ? `${{ trash: 'Trash', history: 'History', downloads: 'Downloads', search: 'Search' }[r.params[0]]} · Inbox` : 'Inbox')),
    render(main, r) {
      const view = r.params[0] || '';
      const key = view && !OWN.includes(view) ? view : null;
      const sub = view === 'downloads' ? 'What slskd is getting and what it got. Each finished folder goes through Doctor’s check, then waits in the Inbox.'
        : view === 'search' ? 'Search Soulseek and get a whole folder. What comes in goes through Doctor’s check to the Inbox, like every download.'
          : 'New downloads, checked by Doctor and matched by beets. Import them, fix the match, or trash them: the trash keeps everything 14 days.';
      main.innerHTML = `<div class="page wrap doctor ibx slk">${head(sub)}
        <div id="itabs"></div><div id="istats"></div>${A.live ? '' : `<p class="proto-note">${SLSK.includes(view) ? 'Prototype: made-up downloads and results. On the NAS this asks slskd through Atlas.' : 'Prototype: a made-up inbox from the sample library. On the NAS these buttons ask Doctor to run beets.'}</p>`}<div id="ibody"></div></div>`;
      const tabsEl = main.querySelector('#itabs'), body = main.querySelector('#ibody');
      const offStats = A.slsk ? A.slsk.stats(main.querySelector('#istats')) : () => {};
      let alive = true;
      const offPeek = A.slsk && !SLSK.includes(view) ? A.slsk.onChange(() => { if (alive) tabsEl.innerHTML = tabs(key ? '' : view, st.list?.counts); }) : () => {};
      if (A.slsk && !SLSK.includes(view)) A.slsk.peek();
      if (SLSK.includes(view)) {
        // Downloads and Search: soulseek.js draws the body; the Inbox count on the tab still comes from Doctor
        const paintTabs = () => { if (alive) tabsEl.innerHTML = tabs(view, st.list?.counts); };
        paintTabs();
        const offTabs = A.slsk.onChange(paintTabs);
        const off = A.slsk.mount(body, view);
        const countLoop = () => { loadList().then(paintTabs, () => {}); st.poll = setTimeout(countLoop, 30000); };
        countLoop();
        return () => { alive = false; clearTimeout(st.poll); off(); offTabs(); offStats(); };
      }
      const paint = () => {
        if (!alive) return;
        tabsEl.innerHTML = tabs(key ? '' : view, st.list?.counts);
        const y = scrollY, focusSel = document.activeElement?.dataset?.edit;
        body.innerHTML = key ? itemHTML(key) : view === 'trash' ? binHTML() : view === 'history' ? histHTML() : listHTML();
        if (focusSel) body.querySelector(`[data-edit="${focusSel}"]`)?.focus();
        if (Math.abs(scrollY - y) > 2) scrollTo(0, y);
      };
      const refresh = async (quiet) => {
        try {
          await loadList();
          if (key) await loadItem(key);
          const now = key && st.item[key]?.key;
          if (now && now !== key && alive) { location.replace('#inbox-' + now); return; }   // its songs were put together with others of the album
          if (view === 'trash') st.bin = await getJSON('/api/bin');
          if (view === 'history') st.hist = await getJSON('/api/inbox/history');
          if (!st.bin && view !== 'trash') getJSON('/api/bin').then((b) => { st.bin = b; if (alive && !view) paint(); }).catch(() => {});
        } catch (e) { if (!quiet) A.fail(e, 'Couldn’t reach Doctor'); }
        if (key && !st.item[key] && alive) { body.innerHTML = `<div class="empty"><b>That folder isn’t in the Inbox any more</b><span><a class="link" href="#inbox">Back to the Inbox</a></span></div>`; return; }
        if (!(key && document.activeElement?.closest?.('#ibody input, #ibody details'))) paint();
        document.title = A.pages.inbox.title(r) + ' · Atlas';
      };
      const schedule = () => {
        clearTimeout(st.poll);
        const L = st.list;
        const busy = L && (L.running || L.queued?.length || L.looking || L.items.some((i) => i.state === 'waiting'));
        st.poll = setTimeout(async () => { if (!alive) return; if (!document.hidden) await refresh(true); schedule(); }, busy ? 2500 : 15000);
      };
      paint();
      refresh().then(schedule);
      const after = (p, msg) => p.then((res) => { A.toast(res?.msg || msg); return refresh(true); }).catch((e) => A.fail(e));
      main.addEventListener('change', (e) => {
        const t = e.target;
        if (t.dataset.sel) { t.checked ? st.sel.add(t.dataset.sel) : st.sel.delete(t.dataset.sel); paint(); return; }
        if (t.dataset.pick != null) { st.pick[key + ':' + t.dataset.pick] = t.value; paint(); return; }
        if (t.dataset.dup) { st.dup[t.dataset.dup] = t.value; paint(); return; }
      });
      main.addEventListener('input', (e) => {
        const t = e.target;
        if (t.dataset.edit) { const o = st.open[key + ':edit'] || (st.open[key + ':edit'] = {}); o[t.dataset.edit] = t.value; o._open = true; }
      });
      main.addEventListener('toggle', (e) => { if (e.target.dataset?.editbox) { const o = st.open[key + ':edit'] || (st.open[key + ':edit'] = {}); o._open = e.target.open; } }, true);
      main.addEventListener('submit', (e) => {
        const f = e.target.closest('[data-search]'); if (!f) return;
        e.preventDefault();
        const q = f.q.value.trim();
        if (A.spotifyPlaylist && A.spotifyPlaylist.test(q)) { A.spotifyPlaylist.read(q); return; }   // a playlist: the Playlists page reads it (spotplay1)
        const fields = { key: f.dataset.search };
        if (MBID.test(q) || SPOTIFY_LINK.test(q)) fields.id = q;   // Doctor says if a Spotify link isn't an album's
        else if (q) { const m = q.split(/\s+[-–—]\s+/); if (m.length > 1) { fields.artist = m[0]; fields.album = m.slice(1).join(' - '); } else fields.album = q; }
        Object.keys(st.pick).forEach((k) => { if (k.startsWith(key + ':')) delete st.pick[k]; });
        after(act('inbox_lookup', fields), 'Looking it up…');
      });
      main.onclick = (e) => {
        const fb = e.target.closest('[data-filter]');
        if (fb) { st.filter = fb.dataset.filter; paint(); return; }
        const an = e.target.closest('[data-album-n]');
        if (an) { st.open[key + ':n'] = +an.dataset.albumN; paint(); return; }
        const b = e.target.closest('[data-act]');
        if (!b || !main.contains(b)) return;
        const a = b.dataset.act;
        if (a === 'sel-none') { st.sel.clear(); paint(); return; }
        if (a === 'import-best') { after(act('inbox_import_best', { keys: [b.dataset.key] }), 'Importing…'); return; }
        if (a === 'import-all-ready') { after(act('inbox_import_best', { keys: st.list.items.filter((i) => i.state === 'ready').map((i) => i.key) }), 'Importing…'); return; }
        if (a === 'import-sel') { after(act('inbox_import_best', { keys: [...st.sel] }), 'Importing…'); st.sel.clear(); return; }
        if (a === 'trash') {
          const it = st.list?.items.find((i) => i.key === b.dataset.key);
          after(act('inbox_trash', { keys: [b.dataset.key] }), 'Moved to the trash').then(() => { if (key) A.go('#inbox'); });
          A.toast(`Trashing ${it?.name || 'it'}. It stays in the trash ${st.list?.trashDays || 14} days.`);
          return;
        }
        if (a === 'trash-file') {
          const rel = b.dataset.rel, name = rel.split('/').pop();
          b.disabled = true;
          act('inbox_trash_file', { key, rel }).then((res) => {
            const u = res && res.undo;
            A.toast(`${name} is in the trash. beets looks the folder up again.`, u ? { label: 'Undo', run: () => after(act(u.op, { id: u.id }), 'Putting it back…') } : null);
            return refresh(true);
          }).catch((e) => { b.disabled = false; A.fail(e); });
          return;
        }
        if (a === 'trash-sel') { const keys = [...st.sel]; st.sel.clear(); after(act('inbox_trash', { keys }), `Moving ${keys.length} to the trash…`); return; }
        if (a === 'import' || a === 'same') {
          const I = st.item[key]; if (!I?.lookup) return;
          const albums = I.lookup.albums || [];
          const choice = albums.map((x) => `${x.n}=${st.pick[key + ':' + x.n] ?? (x.candidates[0]?.info.id || 'asis')}`);
          const dupsOf = (x) => { const ch = st.pick[key + ':' + x.n] ?? (x.candidates[0]?.info.id || 'asis'); const c = x.candidates.find((y) => y.info.id === ch); return (c ? c.dups : x.asisDups) || []; };
          const withDup = albums.find((x) => dupsOf(x).length);
          const edits = st.open[key + ':edit'] || {};
          const set = Object.entries(edits).filter(([k, v]) => k !== '_open' && String(v).trim() !== '').map(([k, v]) => `${k}=${String(v).trim()}`);
          const dup = a === 'same' ? 'merge' : withDup ? st.dup[key] || dupDefault(withDup, dupsOf(withDup)) : 'skip';
          const old = dup === 'replace' ? allDups(albums.map(dupsOf)) : [];
          const ask = replaceAsk(old, st.list?.trashDays || 14);
          if (ask && !confirm(ask)) return;
          after(act('inbox_import', Object.assign({ key, choice, dup, set }, old.length ? { replace: old.map((d) => d.id) } : {}, a === 'same' ? { same: I.ask.map((q) => q.rel) } : {})), 'Importing…');
          return;
        }
        if (a === 'restore') { after(act('bin_restore', { id: b.dataset.id }), 'Restoring…'); return; }
        if (a === 'delete') {
          const B = st.bin?.batches.find((x) => x.id === b.dataset.id);
          if (!confirm(`Delete “${B?.label || 'this'}” for good? This can’t be undone.`)) return;
          after(act('bin_delete', { id: b.dataset.id }), 'Deleted');
          return;
        }
        if (a === 'split') {
          b.disabled = true;
          after(act('inbox_split', { key: b.dataset.key }), 'Taking it apart…').then(() => A.go('#inbox'));
          return;
        }
        if (a === 'undo') { after(act('inbox_undo', { id: b.dataset.id }), 'Undoing…'); return; }
      };
      return () => { alive = false; clearTimeout(st.poll); offStats(); offPeek(); };
    },
  };

  /* ---------------------------------------------------------------- the prototype's pretend inbox */
  function makeSample() {
    const albums = S.albums.slice(0, 40);
    const pickA = (i) => albums[(i * 7) % albums.length];
    const tracksOf = (al) => S.tracks.filter((t) => t.album === al.key).slice(0, 12);
    const fakeId = (n) => `00000000-0000-4000-8000-${String(n).padStart(12, '0')}`;
    const mk = (i, name, kind) => {
      const al = pickA(i), tr = tracksOf(al);
      const len = (t, j) => t.len || 180 + ((A.hash(t.title) % 120) | 0) + j;
      const files = tr.map((t, j) => ({ file: `${String(j + 1).padStart(2, '0')} ${t.title}.flac`, rel: `${String(j + 1).padStart(2, '0')} ${t.title}.flac`, title: t.title, artist: al.artist, track: j + 1, length: len(t, j), format: 'FLAC', bitdepth: i % 2 ? 24 : 16, samplerate: i % 2 ? 96000 : 44100 }));
      const drop = kind === 'look' ? 1 : 0;
      const myFiles = files.slice(0, files.length - drop);
      const cand = (pct, id, extraTitle) => ({ pct, penalties: pct < 90 ? ['album'] : [], info: { id, album: al.title + (extraTitle || ''), artist: al.artist, year: al.year, label: 'Sample Records', country: 'US', media: 'Digital Media', mediums: 1, tracks: files.length, files: myFiles.length, releasegroup_id: '' },
        rows: files.map((f, j) => ({ track: { title: f.title, index: j + 1, medium: 1, medium_index: j + 1, length: f.length }, file: j < myFiles.length ? myFiles[j] : null, lengthDiff: 0, titleSame: true })), extra: [], missing: drop,
        dups: kind === 'dupe' ? [{ id: Number(String(al.key).slice(1)) || 9000 + i, albumartist: al.artist, album: al.title, year: al.year, tracks: files.length, format: 'MP3', bitrate: 320000, path: `/music/library/${al.artist}/${al.title} (${al.year})` }] : [] });
      const cands = kind === 'nomatch' ? [] : [cand(kind === 'look' ? 84 : 98, fakeId(i * 10 + 1)), cand(71, fakeId(i * 10 + 2), ' (Deluxe)')];
      const result = { albums: [{ n: 0, dir: '.', files: myFiles, tags: { artist: al.artist, album: al.title }, rec: kind === 'ready' ? 'strong' : 'medium', candidates: cands, asisDups: [] }] };
      return { key: 'p' + i, name, files: myFiles.length, size: myFiles.length * 31e6, changed: Date.now() / 1000 - i * 3600, state: kind, lookup: result, quality: { format: 'FLAC', bitdepth: myFiles[0]?.bitdepth, samplerate: myFiles[0]?.samplerate } };
    };
    const items = [
      mk(1, `${pickA(1).artist} - ${pickA(1).title} (${pickA(1).year || ''}) [FLAC]`, 'ready'),
      mk(2, `${pickA(2).title} 24-96`, 'ready'),
      mk(3, `${pickA(3).artist} - ${pickA(3).title}`, 'dupe'),
      mk(4, `${pickA(4).title} WEB FLAC`, 'look'),
      mk(5, 'Digital Media 04', 'nomatch'),
    ];
    const bin = [{ id: 'l:old', label: `replaced ${pickA(6).artist} - ${pickA(6).title}`, origin: 'replace', where: 'library', created: Date.now() / 1000 - 3 * DAY, files: 11, audio: 10, size: 4.1e8, sample: ['01 Intro.flac', '02 Song.flac'] }];
    const hist = [];
    const summary = (it) => {
      const a = it.lookup.albums[0], c = a.candidates[0];
      return { key: it.key, name: it.name, files: it.files, size: it.size, changed: it.changed, state: it.state, quality: it.quality, albums: 1, lookedUp: it.changed + 60, job: null,
        best: [c ? { n: 0, pct: c.pct, id: c.info.id, album: c.info.album, artist: c.info.artist, year: c.info.year, tracks: c.info.tracks, files: c.info.files, missing: c.missing, extra: 0, rg: '', dups: c.dups.length, alts: a.candidates.length - 1 } : { n: 0, none: true }] };
    };
    const counts = () => { const c = { all: items.length }; for (const i of items) c[i.state] = (c[i.state] || 0) + 1; return c; };
    return {
      get(path) {
        if (path === '/api/inbox') return Promise.resolve({ version: 'prototype', trashDays: 14, readyPct: 90, counts: counts(), items: items.map(summary), running: null, queued: [] });
        if (path.startsWith('/api/inbox/item/')) { const it = items.find((i) => i.key === path.split('/').pop()); return Promise.resolve(it ? { key: it.key, name: it.name, files: it.files, size: it.size, lookup: it.lookup, lookedUp: it.changed + 60, all: it.lookup.albums[0].files.map((f) => ({ rel: f.file, size: 31e6, audio: true })) } : null); }
        if (path === '/api/bin') return Promise.resolve({ days: 14, size: bin.reduce((s, b) => s + b.size, 0), batches: bin.map((b) => Object.assign({}, b, { daysLeft: Math.max(0, 14 - (Date.now() / 1000 - b.created) / DAY), expires: b.created + 14 * DAY })) });
        if (path === '/api/inbox/history') return Promise.resolve({ days: 14, imports: hist.slice().reverse() });
        return Promise.reject(new Error('Not in the prototype'));
      },
      act(op, f) {
        const take = (k) => { const i = items.findIndex((x) => x.key === k); return i >= 0 ? items.splice(i, 1)[0] : null; };
        if (op === 'inbox_trash') { for (const k of f.keys) { const it = take(k); if (it) bin.unshift({ id: 'i:' + it.key, label: it.name, origin: 'inbox', where: 'inbox', created: Date.now() / 1000, files: it.files, audio: it.files, size: it.size, sample: it.lookup.albums[0].files.slice(0, 4).map((x) => x.file), item: it }); } return Promise.resolve({ ok: true, msg: 'Moved to the trash (kept 14 days).' }); }
        if (op === 'inbox_import' || op === 'inbox_import_best') {
          const keys = f.keys || [f.key]; let n = 0;
          for (const k of keys) { const it = items.find((x) => x.key === k); if (!it || (op === 'inbox_import_best' && it.state !== 'ready')) continue; take(k); n++;
            const c = it.lookup.albums[0].candidates[0];
            hist.push({ id: 'h' + Date.now() + n, at: Date.now() / 1000, name: it.name, albums: [{ albumId: 0, albumartist: c?.info.artist || it.lookup.albums[0].tags.artist, album: c?.info.album || it.lookup.albums[0].tags.album, tracks: it.files }], replaced: f.dup === 'replace' ? 'x' : null, dup: f.dup || 'skip', set: f.set || [], undoable: true, item: it }); }
          return n ? Promise.resolve({ ok: true, msg: `Imported ${n}.` }) : Promise.reject(new Error('Nothing was ready to import on its own.'));
        }
        if (op === 'bin_restore') { const i = bin.findIndex((b) => b.id === f.id); const b = bin.splice(i, 1)[0]; if (b?.item) items.push(b.item); return Promise.resolve({ ok: true, msg: 'Back where it was.' }); }
        if (op === 'bin_delete') { const i = bin.findIndex((b) => b.id === f.id); bin.splice(i, 1); return Promise.resolve({ ok: true, msg: 'Deleted for good.' }); }
        if (op === 'inbox_undo') { const r = hist.find((h) => h.id === f.id); if (r) { r.undone = Date.now() / 1000; r.undoable = false; items.push(r.item); } return Promise.resolve({ ok: true, msg: 'Back in the Inbox.' }); }
        if (op === 'inbox_lookup') return Promise.resolve({ ok: true, msg: 'On the NAS this asks MusicBrainz again.' });
        if (op === 'inbox_trash_file') { const it = items.find((x) => x.key === f.key); for (const x of it ? it.lookup.albums[0].files : []) if (x.rel === f.rel) x.gone = true; return Promise.resolve({ ok: true, msg: 'On the NAS this moves the file to the trash.', undo: null }); }
        return Promise.resolve({ ok: true, msg: '' });
      },
    };
  }
})();
