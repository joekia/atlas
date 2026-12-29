'use strict';
/* Inner pages: Explore, the Wishlist, People and person pages (black), the Library and album pages (white). */
(function () {
  const A = window.Atlas, db = A.db, S = db.S, esc = A.esc;
  const SVG = {
    search: '<svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="11" cy="11" r="7"/><path d="M20 20l-4-4"/></svg>',
    chev: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 9l6 6 6-6"/></svg>',
    x: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18"/></svg>',
    flag: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5 21V4M5 4h11l-2 4 2 4H5"/></svg>',
    copy: '<svg viewBox="0 0 24 24" aria-hidden="true"><rect x="9" y="9" width="11" height="11" rx="3"/><path d="M5 15V6a2 2 0 012-2h9"/></svg>',
    check: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5 12.5l4.5 4.5L19 7.5"/></svg>',
    plus: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 5v14M5 12h14"/></svg>',
    map: '<svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="8"/><circle cx="9" cy="10" r="1.2"/><circle cx="14.5" cy="13.5" r="1.2"/><circle cx="13" cy="8.5" r="1"/></svg>',
    trash: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v6M14 11v6"/></svg>',
    pen: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 20h4L19 9l-4-4L4 16v4zM13.5 6.5l4 4"/></svg>',
    orbit: '<svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="6" cy="7" r="2.2"/><circle cx="18" cy="8" r="2.2"/><circle cx="11" cy="18" r="2.2"/><path d="M8.2 7.3l7.6.6M16.7 9.9l-4.4 6.3M7 9.1l2.9 6.9"/></svg>',
  };
  const hm = (s) => { const h = Math.floor(s / 3600), m = Math.round((s % 3600) / 60); return h ? `${h} h ${m} min` : `${m} min`; };
  const plural = (n, one, many = one + 's') => `${A.fmtN(n)} ${n === 1 ? one : many}`;
  A.copyText = async (text) => {
    try { await navigator.clipboard.writeText(text); return true; } catch (_) {
      const t = document.createElement('textarea'); t.value = text; t.style.position = 'fixed'; t.style.opacity = '0'; document.body.appendChild(t); t.select();
      let ok = false; try { ok = document.execCommand('copy'); } catch (__) {} t.remove(); return ok;
    }
  };
  function songCard(card, tr, onClose) {
    const a = db.album[tr.album];
    card.innerHTML = `${A.art(a)}<div><b>${esc(tr.title)}</b><span>${esc(tr.artist)} · ${esc(a.title)} · ${A.dur(tr.len)}</span>
      <div class="row"><a class="btn btn--sm" href="#album-${a.key}">Open album</a><a class="btn btn--ghost btn--sm" href="#person-${tr.artistId}">${esc(tr.artist)}</a></div></div>
      <button class="iconbtn sky__x" type="button" aria-label="Close">${SVG.x}</button>`;
    card.querySelector('.sky__x').onclick = onClose;
    gsap.fromTo(card, { autoAlpha: 0, y: 18 }, { autoAlpha: 1, y: 0, duration: A.reduced ? 0.01 : 0.7, ease: 'expo.out' });
  }

  /* ---------------------------------------------------------------- Explore */
  A.pages.explore = {
    theme: 'void', title: 'Explore',
    render(main, r) {
      const L = A.SKY_LAYERS;
      main.innerHTML = `<section class="explore">
        <canvas class="sky__canvas" aria-label="Every song in the library as a dot. Drag to turn, Shift-drag or two fingers to move, scroll or pinch to zoom, tap a dot to fly to the song. Arrow keys move, plus and minus zoom, 0 goes back to the whole map."></canvas>
        <div class="explore__top"><h1>Explore</h1><p id="exSub">${A.fmtN(db.tracks.length)} songs.</p></div>
        <div class="explore__zoom" role="group" aria-label="Map view"><button class="iconbtn" type="button" id="exIn" aria-label="Zoom in"><svg viewBox="0 0 24 24"><path d="M12 6v12M6 12h12"/></svg></button><button class="iconbtn" type="button" id="exOut" aria-label="Zoom out"><svg viewBox="0 0 24 24"><path d="M6 12h12"/></svg></button><button class="iconbtn" type="button" id="exHome" aria-label="Back to the whole map"><svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="7"/><circle cx="12" cy="12" r="1.5"/></svg></button></div>
        <div class="sky__tip" aria-hidden="true"></div><div class="sky__card" role="dialog" aria-label="Song"></div>
        <div class="explore__ui"><div class="legend" id="legend"></div>
          <div class="seg" role="group" aria-label="Colour the dots by">${Object.entries(L).map(([k, l]) => `<button type="button" data-layer="${k}" aria-pressed="${k === 'genre'}">${l.label}</button>`).join('')}</div>
          <div class="field">${SVG.search}<input id="exQ" type="search" autocomplete="off" placeholder="Find a song, album or artist" aria-label="Find on the map"></div></div></section>`;
      const sec = main.querySelector('.explore'), card = sec.querySelector('.sky__card'), legend = sec.querySelector('#legend'), sub = sec.querySelector('#exSub');
      let open = false;
      const hide = () => { if (!open) return; open = false; sky.pick(-1); gsap.to(card, { autoAlpha: 0, y: 10, duration: 0.25 }); };
      const show = (tr) => { if (!tr) return hide(); open = true; songCard(card, tr, hide); };
      const p = r.params[0] || '';   // #explore-t123 (a song), #explore-a4 (an album), #explore-ar-pixies (an artist)
      const keep = /^t\d+$/.test(p) && db.track[p] ? [db.track[p]] : /^a\d+$/.test(p) && db.album[p] ? db.album[p].tracks.map((k) => db.track[k]).filter(Boolean)
        : db.artist[p] ? db.tracks.filter((t) => t.artistId === p) : null;
      const box = (sel) => sec.querySelector(sel).getBoundingClientRect();
      let safeBox = null;
      const safe = () => {
        if (!safeBox) {
          const s = sec.getBoundingClientRect(), top = box('#exSub').bottom - s.top + 16, ui = box('.explore__ui').top - s.top - 16, zb = box('.explore__zoom');
          const phone = s.width < 641;
          safeBox = { top, bottom: phone ? Math.min(ui, zb.top - s.top - 12) : ui, right: phone ? s.width : zb.left - s.left - 12 };
        }
        return safeBox;
      };
      const onResize = () => { safeBox = null; };
      addEventListener('resize', onResize);
      const safeRo = new ResizeObserver(onResize);
      ['#exSub', '.explore__ui', '.explore__zoom'].forEach((q) => safeRo.observe(sec.querySelector(q)));
      const sky = A.Sky(sec.querySelector('canvas'), { tip: sec.querySelector('.sky__tip'), onPick: show, keep, safe });
      const sampled = sky.count() < db.tracks.length;
      const how = matchMedia('(pointer: coarse)').matches ? 'Drag to turn, two fingers to move and zoom, tap a song to fly to it.' : 'Drag to turn, Shift-drag to move, scroll to zoom, click a song to fly to it.';
      const allLine = () => `${A.fmtN(db.tracks.length)} songs${sampled ? `, ${A.fmtN(sky.count())} of them drawn` : ''}. ${how}`;
      sub.textContent = allLine();
      const paintLegend = () => {
        const l = L[sky.layer()];
        legend.innerHTML = l.legend ? l.legend().map(({ name, c }) => `<span><i style="--c:${c}"></i>${esc(name)}</span>`).join('')
          : `<span>${l.ramp[0]}</span><span class="legend__ramp" style="background:linear-gradient(90deg, ${l.pal.map((c) => `rgb(${c.join(',')})`).join(',')})"></span><span>${l.ramp[1]}</span>`;
      };
      paintLegend();
      sec.querySelector('.seg').onclick = (e) => {
        const b = e.target.closest('[data-layer]'); if (!b) return;
        sec.querySelectorAll('[data-layer]').forEach((x) => x.setAttribute('aria-pressed', String(x === b)));
        sky.setLayer(b.dataset.layer); paintLegend();
      };
      sec.querySelector('#exIn').onclick = () => sky.zoomBy(1.8);
      sec.querySelector('#exOut').onclick = () => sky.zoomBy(1 / 1.8);
      sec.querySelector('#exHome').onclick = () => { hide(); sky.resetView(); };
      const matchIdx = (m) => db.tracks.filter(m).map((t) => sky.indexOf(t)).filter((i) => i >= 0);
      const q = sec.querySelector('#exQ');
      let lastMatch = null;
      q.addEventListener('input', () => {
        const f = A.fold(q.value.trim());
        if (!f) { sky.setFilter(null); sub.textContent = allLine(); lastMatch = null; return; }
        const m = (t) => { const al = db.album[t.album]; return A.fold(t.title + ' ' + t.artist + ' ' + al.title + ' ' + (t.en || '') + ' ' + (al.en || '') + ' ' + (db.artist[t.artistId]?.en || '')).includes(f); };
        sky.setFilter(m); lastMatch = m;
        const n = db.tracks.filter(m).length;
        sub.textContent = n ? `${plural(n, 'song')} match “${q.value.trim()}”. Press Enter to fly there.` : `Nothing matches “${q.value.trim()}”`;
      });
      q.addEventListener('keydown', (e) => { if (e.key === 'Enter' && lastMatch) { e.preventDefault(); sky.flyToSet(matchIdx(lastMatch)); q.blur(); } });
      if (/^t\d+$/.test(p) && db.track[p]) { const i = sky.indexOf(db.track[p]); setTimeout(() => { sky.pick(i); sky.flyToSong(i); show(db.track[p]); }, 400); }
      else if (/^a\d+$/.test(p) && db.album[p]) { q.value = db.album[p].title; q.dispatchEvent(new Event('input')); setTimeout(() => sky.flyToSet(matchIdx(lastMatch)), 400); }
      else if (db.artist[p]) { q.value = db.artist[p].name; q.dispatchEvent(new Event('input')); setTimeout(() => sky.flyToSet(matchIdx(lastMatch)), 400); }
      return () => { sky.destroy(); removeEventListener('resize', onResize); safeRo.disconnect(); };
    },
  };

  /* ---------------------------------------------------------------- Library (paper) */
  const lib = { q: '', fam: -1, sort: 'added' };
  const SORTS = [['added', 'Recently added'], ['artist', 'Artist'], ['title', 'Title'], ['year', 'Newest first'], ['plays', 'Most played']];
  const acard = (a, sub) => `<a class="acard" href="#album-${a.key}"><div class="acard__art">${A.art(a, 'cov')}${A.doc.issuesFor(a.key).length ? '<span class="pill pill--bad acard__flag">Needs a fix</span>' : ''}</div><b>${esc(a.title)}</b><span>${sub ?? `${esc(a.artist)}${A.yr(a.year)}`}</span></a>`;
  A.acard = acard;
  /* Library's tabs (slskmerge1; Joey, Dec 19: "'Library' and 'Playlists' can be merged under just Library"): every
     album, and the playlists brought over from Apple Music and Spotify (playlists.js), opening on the ones not imported. */
  A.libTabs = (cur) => `<nav class="dtabs" aria-label="Library pages"><a class="dtab" href="#library" ${cur ? '' : 'aria-current="page"'}>Albums <b>${A.fmtN(db.totals().albums)}</b></a>`
    + `<a class="dtab" href="#library-playlists" ${cur === 'playlists' ? 'aria-current="page"' : ''}>Playlists <b data-pltodo>${S.plTodo ? A.fmtN(S.plTodo) : ''}</b></a></nav>`;
  A.pages.library = {
    theme: 'paper', title: (r) => (r.params[0] === 'playlists' ? 'Playlists · Library' : 'Library'),
    render(main, r) {
      if (r && r.params[0] === 'playlists') return A.playlistsTab(main, A.libTabs('playlists'));
      const t = db.totals();
      const fams = db.families.map(([n, c], i) => [i, n, c, db.albums.filter((a) => a.fam === i).length]).filter((f) => f[3]);
      main.innerHTML = `<div class="page wrap">
        <header class="phead"><div><h1>Library</h1><p class="phead__sub">${t.albums} albums, ${A.fmtN(t.songs)} songs, about ${A.fmtN(Math.round(t.hours))} hours of music.</p></div>
          <div class="row"><a class="btn btn--soft" href="#wishlist">Wishlist</a><button class="btn btn--ghost" type="button" data-report>${SVG.flag} Report a problem</button></div></header>
        ${A.libTabs('')}
        <div class="bar"><div class="field">${SVG.search}<input id="libQ" type="search" autocomplete="off" placeholder="Find an album or artist" aria-label="Find an album or artist" value="${esc(lib.q)}"></div>
          <label class="selwrap"><span class="sr-only">Sort albums</span><select id="libSort">${SORTS.map(([k, l]) => `<option value="${k}" ${lib.sort === k ? 'selected' : ''}>${l}</option>`).join('')}</select>${SVG.chev}</label>
          <div class="chips" role="group" aria-label="Genre"><button class="chip" type="button" data-fam="-1" aria-pressed="${lib.fam < 0}">All <b>${t.albums}</b></button>${fams.map(([i, n, c, k]) => `<button class="chip" type="button" data-fam="${i}" aria-pressed="${lib.fam === i}"><i style="--c:${c}"></i>${esc(n)} <b>${k}</b></button>`).join('')}</div></div>
        <p class="lib__count" id="libCount" aria-live="polite"></p><div class="agrid" id="libGrid"></div></div>`;
      const grid = main.querySelector('#libGrid'), count = main.querySelector('#libCount');
      let first = true;
      const paint = () => {
        const f = A.fold(lib.q.trim());
        let list = db.albums.filter((a) => (lib.fam < 0 || a.fam === lib.fam) && (!f || A.fold(a.title + ' ' + a.artist + ' ' + (a.en || '') + ' ' + (db.artist[a.artistId]?.en || '')).includes(f)));
        const by = { added: (a, b) => b.added - a.added, artist: (a, b) => a.artist.localeCompare(b.artist) || a.year - b.year, title: (a, b) => a.title.localeCompare(b.title), year: (a, b) => b.year - a.year, plays: (a, b) => b.plays - a.plays }[lib.sort];
        list = list.sort(by);
        count.textContent = list.length === db.albums.length ? '' : list.length ? `${plural(list.length, 'album')}` : '';
        paged(grid, list, (a) => acard(a), `<div class="empty" style="grid-column:1/-1"><b>No albums match</b><span>Try another word, or add it to the wishlist.</span><a class="btn" href="#wishlist">Open the wishlist</a></div>`, 180);
        if (first && !A.reduced) {
          first = false;
          A.reveal(grid.querySelectorAll('.acard'));
        }
      };
      paint();
      main.querySelector('#libQ').addEventListener('input', (e) => { lib.q = e.target.value; paint(); });
      main.querySelector('#libSort').addEventListener('change', (e) => { lib.sort = e.target.value; paint(); });
      main.querySelector('.chips').addEventListener('click', (e) => {
        const b = e.target.closest('[data-fam]'); if (!b) return;
        lib.fam = +b.dataset.fam; main.querySelectorAll('[data-fam]').forEach((x) => x.setAttribute('aria-pressed', String(x === b))); paint();
      });
      main.querySelector('[data-report]').onclick = () => A.openReport();
      const off = A.on('doctor', paint);
      return off;
    },
  };

  /* ---------------------------------------------------------------- Album (paper) */
  /* The ID beets matched the album to, linked to its page (mbidlink1, Joey, Dec 22): a MusicBrainz release, or a Spotify
     album for one matched through beets' Spotify plugin (its 22-letter ID sits in the same field). */
  const MB_RELEASE = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;
  const SP_ALBUM = /^[A-Za-z0-9]{22}$/;
  const idLink = (id) => (MB_RELEASE.test(id || '')
    ? `<a class="meta__id link" href="https://musicbrainz.org/release/${id.toLowerCase()}" target="_blank" rel="noopener noreferrer" aria-label="Open this release on MusicBrainz (opens a new tab)">MusicBrainz <code>${id.toLowerCase()}</code> ↗</a>`
    : SP_ALBUM.test(id || '')
      ? `<a class="meta__id link" href="https://open.spotify.com/album/${id}" target="_blank" rel="noopener noreferrer" aria-label="Open this album on Spotify (opens a new tab)">Spotify <code>${id}</code> ↗</a>`
      : '');
  A.albumIdLink = idLink;

  A.pages.album = {
    theme: 'paper',
    title: (r) => db.album[r.params[0]]?.title || 'Album',
    render(main, r) {
      const a = db.album[r.params[0]];
      if (!a) { main.innerHTML = `<div class="page wrap"><div class="empty"><b>Not in the library</b><a class="btn" href="#library">Back to the library</a></div></div>`; return; }
      if (a.stub) {
        main.innerHTML = `<div class="page wrap"><div class="empty"><b>${esc(a.title)}</b><span>${a.gone ? 'This album isn’t in beets any more. It was deleted, or imported again as a new album.' : 'Atlas adds a new album a few minutes after it’s imported, so this one isn’t in the Library yet.'}</span>
          <a class="btn" href="#doctor-album-${a.key}">Open it in Doctor</a><a class="btn btn--soft" href="#library">Back to the library</a></div></div>`;
        return;
      }
      const paint = () => {
        const tracks = a.tracks.map((k) => db.track[k]);
        const maxP = Math.max(1, ...tracks.map((t) => t.plays));
        const dmg = new Map(S.doctor.damaged.filter((d) => d.album === a.key).map((d) => [d.track, d]));
        const issues = A.doc.issuesFor(a.key);
        const credits = [[a.artist, 'Artist', a.artistId], ...a.credits.map(([n, role, pid]) => { const p = pid ? db.person[pid] : S.people.find((x) => x.name === n); return [n, role, p ? (p.artistId || p.id) : null]; })];
        const more = db.albums.filter((x) => x.artistId === a.artistId && x.key !== a.key);
        // a repaint (Doctor's state, a rename) keeps keyboard focus on the button it was on
        const fb = main.contains(document.activeElement) && ['data-report', 'data-rename', 'data-delete'].find((n) => document.activeElement.hasAttribute(n));
        let lastPlay = a.last || 0; if (!A.live) { const L = S.listens; for (let i = L.ts.length - 1; i >= 0 && i > L.ts.length - 8000; i--) if (L.ti[i] >= 0 && db.tracks[L.ti[i]].album === a.key) { lastPlay = L.ts[i]; break; } }
        main.innerHTML = `<div class="page wrap">
          <div class="ahero"><div class="ahero__art">${A.art(a, 'cov')}</div>
            <div><a class="ahero__by link" href="#person-${a.artistId}">${esc(a.artist)}</a><h1>${esc(a.title)}</h1>${a.en ? `<p class="ahero__en" lang="en">${esc(a.en)}</p>` : ''}${a.dis ? `<p class="ahero__dis">${esc(a.dis)}</p>` : ''}
              <div class="meta">${a.year ? `<span>${a.year}</span>` : ''}<span>${plural(tracks.length, 'song')}</span><span>${hm(a.len)}</span><span>${esc(a.format)}</span><span>${plural(a.plays, 'play')}</span>${lastPlay ? `<span>Last played ${A.when(lastPlay)}</span>` : ''}${idLink(a.mb)}</div>
              <div class="acts"><a class="btn" href="#explore-${a.key}">${SVG.map} Find on the map</a><button class="btn btn--soft" type="button" data-rename>${SVG.pen} Rename</button><button class="btn btn--soft" type="button" data-report>${SVG.flag} Report a problem</button><button class="btn btn--bad" type="button" data-delete>${SVG.trash} Delete album</button></div>
              ${issues.length ? `<div class="alert"><p><b>Doctor found ${issues.length === 1 ? 'a problem' : issues.length + ' problems'}.</b> ${esc(A.doc.summary(a.key))}</p><a class="btn btn--sm" href="#doctor-album-${a.key}">Fix it</a></div>` : ''}
            </div></div>
          <section class="sec"><div class="sec__head"><h2>Songs</h2><p>Bars show how often you play each one.</p></div>
            <ol class="tracks" role="list">${tracks.map((t) => { const d = dmg.get(t.n); return `<li class="trk" data-k="${t.key}"><span class="trk__n">${t.n}</span><span class="trk__t"><b>${esc(t.title)}</b>${t.en ? `<span class="trk__en" lang="en">${esc(t.en)}</span>` : ''}${d && A.doc.issuesFor(a.key).some((i) => i.kind === 'damaged' && i.d.track === t.n) ? `<span class="pill pill--bad">${d.kind === 'short' ? 'Plays short' : 'Skips'}</span>` : ''}</span><span class="trk__p" title="${plural(t.plays, 'play')}"><i style="width:${(t.plays / maxP) * 100}%"></i></span><span class="trk__l">${A.dur(t.len)}</span></li>`; }).join('')}</ol></section>
          <section class="sec"><div class="sec__head"><h2>On this record</h2></div>
            <div class="credits">${credits.map(([n, role, id]) => { const w = id ? db.who[id] : { name: n, kind: 'person', family: 'production' }; return `<${id ? `a href="#person-${id}"` : 'div'} class="credit">${A.face(w)}<span><b>${esc(n)}</b><span>${esc(role)}</span></span></${id ? 'a' : 'div'}>`; }).join('')}</div></section>
          ${more.length ? `<section class="sec"><div class="sec__head"><h2>More by ${esc(a.artist)}</h2></div><div class="covrow">${more.map((x) => acard(x, String(x.year))).join('')}</div></section>` : ''}
        </div>`;
        if (fb) main.querySelector(`.acts [${fb}]`)?.focus({ preventScroll: true });
        main.querySelector('[data-rename]').onclick = () => renameAlbum(a);
        main.querySelector('[data-report]').onclick = () => A.openReport(a.key);
        main.querySelector('[data-delete]').onclick = (e) => deleteAlbum(a, e.currentTarget);
        // songs with a music video get a Video button, songs with lyrics (beets' lyrics plugin) a Lyrics one
        const tl = main.querySelector('.tracks');
        tl.onclick = (e) => { const b = e.target.closest('.trk__lyr'); if (b) (b.dataset.vid ? A.openVideo(b.dataset.vid) : A.openLyrics(b.dataset.lyr)); };
        A.videoKeys(tl).then(A.lyricsHave).then((have) => {
          if (!have.size || !tl.isConnected) return;
          tl.querySelectorAll('.trk[data-k]').forEach((li) => {
            if (have.has(li.dataset.k) && !li.querySelector('[data-lyr]')) li.querySelector('.trk__t').insertAdjacentHTML('beforeend', `<button type="button" class="trk__lyr" data-lyr="${li.dataset.k}" aria-label="Lyrics for ${esc(db.track[li.dataset.k]?.title || 'this song')}">Lyrics</button>`);
          });
        });
      };
      paint();
      const offDoc = A.on('doctor', paint), offAlb = A.on('album', (k) => { if (k === a.key) { document.title = `${a.title} · Atlas`; paint(); } });
      const offVid = A.on('videos', () => { const tl = main.querySelector('.tracks'); if (tl) A.videoKeys(tl); });   // "Wrong video", or its Undo
      return () => { offDoc(); offAlb(); offVid(); };
    },
  };

  /* Rename an album: a new title and/or disambiguation (beets' albumdisambig, what tells two albums with the same
     name apart, like Weezer's Blue Album). Doctor's album_rename has beets write them into the files and move the
     folder to match, as `beet modify -a` would; Navidrome rescans and Atlas rebuilds. Undo renames it back.
     0.6.23: English names in the same sheet, for the album and each song. Doctor's album_english has beets write
     them into their own tags (albumversion, subtitle), which Narjo and Feishin show in brackets after the title:
     ラブソング (Love Song). The title and the folder stay as they are.
     0.6.39: names Doctor found (A.doc.english) are filled into the empty fields, each marked with where it came
     from. They are saved like typed ones, only when Save is pressed. */
  const oneLine = (v) => String(v || '').replace(/[\x00-\x1f\x7f]/g, ' ').replace(/\s+/g, ' ').trim();
  const foreign = (v) => /(?!\p{Script=Latin})\p{L}/u.test(v || '');
  function renameAlbum(a) {
    const tracks = a.tracks.map((k) => db.track[k]).filter(Boolean);
    const was = { title: a.title, dis: a.dis || '', en: a.en || '', songs: Object.fromEntries(tracks.map((t) => [t.key, t.en || ''])) };
    const named = tracks.filter((t) => t.en).length, openSongs = named > 0 || tracks.some((t) => foreign(t.title));
    const sug = A.doc.english(a.key), sugSong = Object.fromEntries((sug?.songs || []).map((x) => [x.t.key, x]));
    const found = (x) => (x ? ` <span class="muted">· suggested, ${esc(A.doc.from(x.src))}</span>` : '');
    const s = A.sheet(`<form class="form" id="ren" novalidate>
        <div><h2>Rename album</h2><p class="muted">beets writes the new name into the files and renames the album’s folder to match. Navidrome and the Library catch up within a few minutes.</p></div>
        <div><label class="label" for="renT">Title</label><div class="field"><input id="renT" name="title" type="text" maxlength="300" autocomplete="off" spellcheck="false" enterkeyhint="done" value="${esc(was.title)}"></div></div>
        <div><label class="label" for="renD">Disambiguation</label><div class="field"><input id="renD" name="dis" type="text" maxlength="300" autocomplete="off" spellcheck="false" enterkeyhint="done" placeholder="For example: Blue Album, or 2016 remaster" aria-describedby="renDHint" value="${esc(was.dis)}"></div>
          <p class="form__hint small muted" id="renDHint">Tells albums with the same name apart. Leave it empty if this one doesn’t need it. beets adds it to the folder name in brackets when another album has the same title, and Navidrome shows it as the album’s version unless the album has an English name.</p></div>
        ${sug ? '<p class="form__note small"><b>Doctor found English names for this album.</b> They are filled in below. Change or clear any you don’t want; nothing is saved until you press Save.</p>' : ''}
        <div><label class="label" for="renE">English name${found(sug?.name)}</label><div class="field"><input id="renE" name="en" type="text" maxlength="300" autocomplete="off" lang="en" enterkeyhint="done" placeholder="For example: Love Song" aria-describedby="renEHint" value="${esc(was.en || sug?.name?.name || '')}"></div>
          <p class="form__hint small muted" id="renEHint">For a title in another language or alphabet. Narjo and Feishin show it in brackets after the title, like ラブソング (Love Song). The title and the folder stay as they are.</p></div>
        ${tracks.length ? `<details class="form__songs"${openSongs ? ' open' : ''}><summary>English names for songs <span class="muted">${named ? `${named} of ${tracks.length} set` : plural(tracks.length, 'song')}</span></summary>
          <ol class="form__list" role="list">${tracks.map((t, i) => `<li><label class="label small" for="renS${i}"><span class="muted">${t.n}</span> ${esc(t.title)}${found(sugSong[t.key])}</label><div class="field"><input id="renS${i}" data-tk="${t.key}" type="text" maxlength="300" autocomplete="off" lang="en" enterkeyhint="next" value="${esc(t.en || sugSong[t.key]?.name || '')}"></div></li>`).join('')}</ol></details>` : ''}
        ${a.mb ? '' : '<p class="form__note small"><b>No MusicBrainz ID.</b> Navidrome knows this album by its name, so after a rename or a new English name it may count it as a new album and start its plays and stars over.</p>'}
        <p class="form__err small" role="alert" hidden></p>
        <div class="row"><button class="btn btn--accent btn--lg" type="submit" id="renGo" disabled>Save</button><button class="btn btn--quiet" type="button" data-close>Cancel</button></div>
      </form>`, { theme: 'paper', label: 'Rename album' });
    const form = s.root.querySelector('#ren'), t = form.elements.title, d = form.elements.dis, e = form.elements.en, go = form.querySelector('#renGo'), err = form.querySelector('.form__err');
    const songInputs = [...form.querySelectorAll('[data-tk]')];
    const wanted = () => {
      const w = { title: oneLine(t.value), dis: oneLine(d.value), en: oneLine(e.value), songs: {} };
      for (const inp of songInputs) { const v = oneLine(inp.value); if (v !== was.songs[inp.dataset.tk]) w.songs[inp.dataset.tk] = v; }
      w.rename = w.title !== was.title || w.dis !== was.dis;
      w.english = w.en !== was.en || Object.keys(w.songs).length > 0;
      return w;
    };
    const check = () => { const w = wanted(); go.disabled = !w.title || !(w.rename || w.english); return w; };
    form.oninput = () => { err.hidden = true; check(); };
    check();                             // suggestions are already a change: Save is ready
    setTimeout(() => { if (sug) e.focus(); else { t.focus(); t.select(); } }, 120);
    const busy = (on) => { for (const x of [t, d, e, ...songInputs]) x.disabled = on; go.textContent = on ? 'Saving…' : 'Save'; on ? form.setAttribute('aria-busy', 'true') : form.removeAttribute('aria-busy'); };
    form.onsubmit = (ev) => {
      ev.preventDefault();
      const w = check();
      if (go.disabled) return;
      busy(true); go.disabled = true;
      const msgs = [];
      let renamed = false;
      const step1 = w.rename ? setName(a, w.title, w.dis).then((m) => { renamed = true; msgs.push(m); }) : Promise.resolve();
      step1.then(() => (w.english ? setEnglish(a, w.en !== was.en ? w.en : null, w.songs).then((m) => msgs.push(m)) : null)).then(() => {
        s.close();
        // the page repainted under the sheet, so the button it would hand focus back to is gone: use the new one
        setTimeout(() => document.querySelector('.ahero [data-rename]')?.focus({ preventScroll: true }), A.reduced ? 60 : 450);
        const back = Object.fromEntries(Object.keys(w.songs).map((k) => [k, was.songs[k]]));
        const undo = () => (w.rename ? setName(a, was.title, was.dis) : Promise.resolve())
          .then(() => (w.english ? setEnglish(a, w.en !== was.en ? was.en : null, back) : null))
          .then(() => A.toast(w.rename ? `Back to ${a.title}.` : 'English names put back.'), (er) => A.fail(er, 'Couldn’t undo that'));
        const msg = w.rename && w.english ? 'Renamed, and the English names are saved.' : msgs.filter(Boolean).join(' ') || (w.rename ? `Renamed to ${a.title}.` : 'English names saved.');
        A.toast(msg, { label: 'Undo', run: undo });
      }, (er) => {
        busy(false); check();
        // a rename that went through before the English names failed stays: the sheet now starts from it
        if (renamed) { was.title = a.title; was.dis = a.dis || ''; t.value = a.title; d.value = a.dis || ''; check(); }
        err.textContent = A.api.errText(er); err.hidden = false;
        (renamed ? e : t).focus();
      });
    };
  }
  // Doctor answers with the names as beets now has them; the page and every list show them at once
  function setName(a, title, dis) {
    return A.api.doctor('album_rename', { aid: +String(a.key).replace(/^a/, ''), title, disambig: dis }).then((j) => {
      Object.assign(a, j.album ? { title: j.album.title, dis: j.album.disambig } : { title, dis });
      A.emit('album', a.key);
      return j.msg;
    });
  }
  // en: the album's English name (null leaves it); songs: {track key: name}, '' takes one off
  function setEnglish(a, en, songs) {
    const body = { aid: +String(a.key).replace(/^a/, '') };
    if (en != null) body.english = en;
    const ks = Object.keys(songs || {});
    if (ks.length) body.tracks = Object.fromEntries(ks.map((k) => [k.replace(/^t/, ''), songs[k]]));
    return A.api.doctor('album_english', body).then((j) => {
      if (j.album) {
        a.en = j.album.english || '';
        for (const [k, v] of Object.entries(j.album.tracks || {})) if (db.track[k]) db.track[k].en = v || '';
      } else {
        if (en != null) a.en = en;
        for (const k of ks) if (db.track[k]) db.track[k].en = songs[k];
      }
      A.emit('album', a.key);
      return j.msg;
    });
  }

  A.renameAlbum = renameAlbum; A.setEnglish = setEnglish;   // Doctor's English-names page uses both

  /* Delete an album: Doctor moves its files into the library trash and takes it out of beets (its trash_album), and
     Navidrome drops it on its next look. The trash keeps it 14 days; Inbox → Trash puts it back. The Library drops it
     at once; Atlas's own rebuild a few minutes later makes that stick. */
  function deleteAlbum(a, el) {
    const r = el.getBoundingClientRect();
    const p = A.pop(r.left + r.width / 2, r.bottom, `<h3>Delete ${esc(a.title)}?</h3><p>Its ${plural(a.tracks.length, 'song')} go to the trash and leave beets, Navidrome and the Library. The trash keeps them 14 days, and Inbox → Trash puts them back.</p>
      <div class="pop__acts"><button class="btn btn--bad" type="button" data-yes>Delete album</button><button class="btn btn--soft" type="button" data-no>Keep it</button></div>`);
    p.panel.onclick = (e) => {
      if (e.target.closest('[data-no]')) { p.close('no'); return; }
      if (!e.target.closest('[data-yes]')) return;
      p.close('yes');
      el.disabled = true;
      A.api.doctor('trash_album', { id: +String(a.key).replace(/^a/, '') }).then(() => {
        const i = db.albums.indexOf(a);
        if (i >= 0) db.albums.splice(i, 1);
        Object.assign(a, { stub: true, gone: true });
        location.hash = '#library';
        A.toast(`Deleted ${a.title}. It’s in the trash for 14 days.`, { label: 'Open the trash', run: () => { location.hash = '#inbox-trash'; } });
      }, (err) => { el.disabled = false; A.fail(err); });
    };
  }

  /* Long lists draw a page at a time, with a button for the next page. */
  function paged(el, items, row, empty, step = 240) {
    let n = 0;
    const tag = el.tagName === 'UL' || el.tagName === 'OL' ? 'li' : 'div';
    const more = () => (items.length > n ? `<${tag} class="more" style="grid-column:1/-1;list-style:none;padding-top:12px"><button class="btn btn--soft" type="button" data-more>${items.length - n <= step ? `Show the last ${A.fmtN(items.length - n)}` : `Show ${A.fmtN(step)} more <span class="more__left">· ${A.fmtN(items.length - n)} left</span>`}</button></${tag}>` : '');
    const add = () => { el.querySelector(':scope > .more')?.remove(); el.insertAdjacentHTML('beforeend', items.slice(n, n + step).map(row).join('') + (n += step, more())); };
    if (!items.length) { el.innerHTML = empty; return; }
    el.innerHTML = ''; add();
    el.onclick = (e) => { if (e.target.closest('[data-more]')) { e.preventDefault(); add(); } };
  }
  A.paged = paged;

  /* ---------------------------------------------------------------- People (night) */
  const ROLES = [['all', 'Everyone'], ['artist', 'Artists'], ['production', 'Producers'], ['engineering', 'Engineers'], ['writing', 'Writers'], ['performance', 'Players']];
  const ppl = { q: '', role: 'all' };
  const roleLine = (w) => {
    if (w.kind === 'artist') return `Artist · ${plural(w.albums.length, 'album')}`;
    if (w.kind === 'both') return `Artist, also ${Object.keys(w.creditRoles).join(', ').toLowerCase()} · ${plural(w.albums.length, 'album')}`;
    return `${Object.keys(w.roles).join(', ')} · ${plural(w.albums.length, 'album')}`;
  };
  A.roleLine = roleLine;
  A.pages.people = {
    theme: 'void', title: 'People',
    render(main) {
      const count = (k) => (k === 'all' ? db.whoList.length : db.whoList.filter((w) => (k === 'artist' ? w.kind !== 'person' : w.family === k || (w.creditRoles && Object.keys(w.creditRoles).some((r) => S.ROLE_FAMILY[r] === k)))).length);
      main.innerHTML = `<div class="page wrap">
        <header class="phead"><div><h1>People</h1><p class="phead__sub">Every artist in the library and everyone credited on the records: producers, engineers, writers and players.</p></div>
          <a class="btn btn--soft" href="#connections">${SVG.orbit} Open the connections map</a></header>
        <div class="bar"><div class="field">${SVG.search}<input id="pplQ" type="search" autocomplete="off" placeholder="Search for someone" aria-label="Search for someone" value="${esc(ppl.q)}"></div>
          <div class="chips" role="group" aria-label="Role">${ROLES.map(([k, l]) => `<button class="chip" type="button" data-role="${k}" aria-pressed="${ppl.role === k}">${l} <b>${count(k)}</b></button>`).join('')}</div></div>
        <ul class="plist" id="plist" role="list"></ul></div>`;
      const listEl = main.querySelector('#plist');
      const paint = () => {
        const f = A.fold(ppl.q.trim());
        const list = db.whoList.filter((w) => (ppl.role === 'all' || (ppl.role === 'artist' ? w.kind !== 'person' : w.family === ppl.role || (w.creditRoles && Object.keys(w.creditRoles).some((r) => S.ROLE_FAMILY[r] === ppl.role)))) && (!f || A.fold(w.name + ' ' + (w.en || '')).includes(f)));
        paged(listEl, list, (w) => `<li><a class="prow" href="#person-${w.id}">${A.face(w)}<div><b>${esc(w.name)}</b>${w.en ? `<span class="prow__en" lang="en">${esc(w.en)}</span>` : ''}<span>${esc(roleLine(w))}</span><span>${plural(w.tracks, 'song')}</span></div></a></li>`, `<li class="empty" style="grid-column:1/-1"><b>Nobody by that name</b><span>The credits come from MusicBrainz when an album is imported.</span></li>`);
      };
      paint();
      main.querySelector('#pplQ').addEventListener('input', (e) => { ppl.q = e.target.value; paint(); });
      main.querySelector('.chips').addEventListener('click', (e) => { const b = e.target.closest('[data-role]'); if (!b) return; ppl.role = b.dataset.role; main.querySelectorAll('[data-role]').forEach((x) => x.setAttribute('aria-pressed', String(x === b))); paint(); });
      A.reveal(listEl.querySelectorAll('li'), { y: 30, duration: 0.9, stagger: 0.03 });
    },
  };

  /* ---------------------------------------------------------------- Person (night) */
  A.pages.person = {
    theme: 'void',
    title: (r) => db.who[r.params[0]]?.name || 'Person',
    render(main, r) {
      const w = db.who[r.params[0]];
      if (!w) { main.innerHTML = `<div class="page wrap"><div class="empty"><b>Nobody here</b><a class="btn" href="#people">Back to people</a></div></div>`; return; }
      // 0.6.25: an artist whose name isn't in Latin letters (or that has an English name) gets an English-name button
      const canEn = w.kind !== 'person' && (foreign(w.name) || !!w.en);
      const paint = () => {
        const fb = main.contains(document.activeElement) && document.activeElement.hasAttribute('data-en');
        const albums = w.albums.map((k) => db.album[k]).sort((a, b) => a.year - b.year);
        const plays = albums.reduce((s, a) => s + a.plays, 0);
        const nb = db.neighbours(w.id);
        const roleOn = (a) => (a.artistId === w.id ? String(a.year) : `${a.credits.filter(([n]) => n === w.name).map(([, role]) => role).join(', ') || 'Credited'} · ${esc(a.artist)}`);
        const topSongs = w.kind !== 'person' ? db.tracks.filter((t) => t.artistId === w.id).sort((a, b) => b.plays - a.plays).slice(0, 5) : [];
        const maxP = Math.max(1, ...topSongs.map((t) => t.plays));
        main.innerHTML = `<div class="page wrap">
          <div class="phero">${A.face(w)}<div><h1>${esc(w.name)}</h1>${w.en ? `<p class="phero__en" lang="en">${esc(w.en)}</p>` : ''}<p class="phero__roles">${esc(roleLine(w))}</p>
            <div class="nums"><div><b>${albums.length}</b><span>${albums.length === 1 ? 'album' : 'albums'}</span></div><div><b>${A.fmtN(w.tracks)}</b><span>songs</span></div><div><b>${A.fmtN(plays)}</b><span>plays of those albums</span></div><div><b>${nb.length}</b><span>${nb.length === 1 ? 'person' : 'people'} they worked with</span></div></div>
            <div class="acts"><a class="btn" href="#connections-${w.id}">${SVG.orbit} See their connections</a>${w.kind !== 'person' ? `<a class="btn btn--soft" href="#explore-${w.id}">${SVG.map} Find on the map</a>` : ''}${canEn ? `<button class="btn btn--soft" type="button" data-en>${SVG.pen} English name</button>` : ''}</div></div></div>
          ${topSongs.length ? `<section class="sec"><div class="sec__head"><h2>Most played</h2></div><ol class="bars" role="list">${topSongs.map((t, i) => `<li><span class="bars__n">${i + 1}</span><a class="bars__b" href="#album-${t.album}" style="--w:${(t.plays / maxP) * 100}%;--c:${db.fam(t.fam)[1]}">${A.coverImg(db.album[t.album])}<span>${esc(t.title)} <small>· ${esc(db.album[t.album].title)}</small></span></a><span class="bars__v">${t.plays}</span></li>`).join('')}</ol></section>` : ''}
          <section class="sec"><div class="sec__head"><h2>Records</h2><p>${plural(albums.length, 'album')} in the library.</p></div><div class="agrid">${albums.map((a) => acard(a, roleOn(a))).join('')}</div></section>
          ${nb.length ? `<section class="sec"><div class="sec__head"><h2>Worked with</h2><p>Sorted by songs made together.</p></div><div class="withlist">${nb.slice(0, 24).map((n) => { const o = db.who[n.id]; return `<a class="credit" href="#person-${o.id}">${A.face(o)}<span><b>${esc(o.name)}</b><span>${plural(n.w, 'song')} together</span></span></a>`; }).join('')}</div></section>` : ''}
        </div>`;
        if (canEn) main.querySelector('[data-en]').onclick = () => englishArtist(w);
        if (fb) main.querySelector('[data-en]')?.focus({ preventScroll: true });
      };
      paint();
      const off = A.on('artist', (id) => { if (id === w.id) { document.title = `${w.name} · Atlas`; paint(); } });
      return off;
    },
  };

  /* An artist's English name (0.6.25): their sort name, which MusicBrainz already gives most artists and Navidrome
     searches, so Narjo and Feishin find 草東沒有派對 by "No Party". Doctor's artist_english has beets write it on every
     album and song that credits them. The artist's name, the folders and the plays stay as they are. The page shows
     it the way the server does (english_name in server/atlas.py): "Kitadani, Mitsuhiro" reads "Mitsuhiro Kitadani". */
  const UUID_RE = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
  const enName = (name, sort) => {
    let v = oneLine(sort);
    if (!v || !foreign(name) || foreign(v) || A.fold(v) === A.fold(name)) return '';
    const parts = v.split(', ');
    if (parts.length === 2 && parts[0].trim() && parts[1].trim() && !parts[1].includes(',')) v = `${parts[1].trim()} ${parts[0].trim()}`;
    return v;
  };
  function englishArtist(w) {
    const was = w.en || '', mb = UUID_RE.test(w.id);
    const s = A.sheet(`<form class="form" id="aen" novalidate>
        <div><h2>English name</h2><p class="muted">For ${esc(w.name)}. Narjo and Feishin find the artist when you search for it. The artist’s name, folders and plays stay as they are.</p></div>
        <div><label class="label" for="aenE">English name</label><div class="field"><input id="aenE" name="en" type="text" maxlength="300" autocomplete="off" lang="en" enterkeyhint="done" placeholder="For example: No Party For Cao Dong" aria-describedby="aenHint" value="${esc(was)}"></div>
          <p class="form__hint small muted" id="aenHint">beets saves it as the artist’s sort name in every song’s tags. Leave it empty to take it off.</p></div>
        ${mb ? '<p class="form__note small"><b>From MusicBrainz.</b> Retagging one of their albums from MusicBrainz in Doctor puts MusicBrainz’s spelling back on that album.</p>' : ''}
        <p class="form__err small" role="alert" hidden></p>
        <div class="row"><button class="btn btn--accent btn--lg" type="submit" id="aenGo" disabled>Save</button><button class="btn btn--quiet" type="button" data-close>Cancel</button></div>
      </form>`, { theme: 'paper', label: 'English name' });
    const form = s.root.querySelector('#aen'), e = form.elements.en, go = form.querySelector('#aenGo'), err = form.querySelector('.form__err');
    const check = () => { const v = oneLine(e.value); go.disabled = v === was; return v; };
    form.oninput = () => { err.hidden = true; check(); };
    setTimeout(() => { e.focus(); e.select(); }, 120);
    const busy = (on) => { e.disabled = on; go.textContent = on ? 'Saving…' : 'Save'; on ? form.setAttribute('aria-busy', 'true') : form.removeAttribute('aria-busy'); };
    form.onsubmit = (ev) => {
      ev.preventDefault();
      const v = check();
      if (go.disabled) return;
      busy(true); go.disabled = true;
      setArtistEnglish(w, v).then((j) => {
        s.close();
        setTimeout(() => document.querySelector('.phero [data-en]')?.focus({ preventScroll: true }), A.reduced ? 60 : 450);
        const before = j.artist ? j.artist.before || '' : was;
        const undo = () => setArtistEnglish(w, before).then(() => A.toast(before ? 'English name put back.' : 'English name taken off.'), (er) => A.fail(er, 'Couldn’t undo that'));
        if (j.msg === 'Nothing to change.') A.toast(j.msg); else A.toast(j.msg || 'English name saved.', { label: 'Undo', run: undo });
      }, (er) => {
        busy(false); check();
        err.textContent = A.api.errText(er); err.hidden = false;
        e.focus();
      });
    };
  }
  // Doctor answers with the name as beets now has it; the page, search and lists show it at once
  function setArtistEnglish(w, en) {
    const body = { name: db.artist[w.id]?.name || w.name, english: en };
    if (UUID_RE.test(w.id)) body.mbid = w.id;
    return A.api.doctor('artist_english', body).then((j) => {
      const v = enName(w.name, j.artist ? j.artist.english : en);
      w.en = v;
      if (db.artist[w.id]) db.artist[w.id].en = v;
      A.emit('artist', w.id);
      return j;
    });
  }

  /* ---------------------------------------------------------------- Wishlist */
  const WL_MISS = 'atlas-wl-miss';   // "Top songs you're missing" shows only when switched on here (kept in this browser)
  A.pages.wishlist = {
    theme: 'void', title: 'Wishlist',
    render(main) {
      let showMiss = false; try { showMiss = localStorage.getItem(WL_MISS) === '1'; } catch (e) { /* no storage: it stays off */ }
      main.innerHTML = `<div class="page wrap">
        <header class="phead"><div><h1>Wishlist</h1><p class="phead__sub" id="wlSub"></p><p class="phead__sub wl__dcnote" id="wlDc" hidden></p>
          <div class="wl__sw" id="wlSw"></div></div>
          <button class="btn btn--soft" type="button" id="wlCopy">${SVG.copy} Copy the list for slskd</button></header>
        <section class="wish wish--page" id="wlAdd"><label class="label" for="wlQ" style="display:block;margin-bottom:12px">Add an album</label>
          <div class="field field--xl pulse">${SVG.plus}<input id="wlQ" type="search" autocomplete="off" spellcheck="false" enterkeyhint="search" placeholder="Type an album or an artist" aria-label="Add to the wishlist: an album or an artist" role="combobox" aria-expanded="false" aria-controls="wlRes" aria-autocomplete="list"></div>
          <div class="wish__res" id="wlRes" role="listbox" aria-label="Matches from MusicBrainz"></div><p class="wish__foot">Matches come from MusicBrainz. A MusicBrainz ID or link works too.</p>${A.live ? '<p class="wish__foot"><button class="btn btn--soft btn--sm" type="button" id="wlList">Add a whole list</button></p>' : ''}</section>
        <section class="sec"><div class="sec__head"><h2>To get</h2><p id="wlN"></p></div><div id="wlOpen"></div></section>
        <section class="sec" id="wlIncSec"><div class="sec__head"><h2>Incomplete albums</h2><p>In the library with songs missing. Drag one onto the list above, or press Get the album.</p></div><div class="wl" id="wlInc"></div></section>
        <section class="sec" id="wlMissSec"><div class="sec__head"><h2>Top songs you’re missing</h2><p>Songs you play elsewhere that aren’t in the library.</p></div><div class="wl" id="wlMiss"></div></section>
        <section class="sec" id="wlGotSec"><div class="sec__head"><h2>Got lately</h2></div><div class="wl" id="wlGot"></div></section></div>`;
      const openEl = main.querySelector('#wlOpen'), incEl = main.querySelector('#wlInc'), missEl = main.querySelector('#wlMiss'), gotEl = main.querySelector('#wlGot');
      const dcOn = () => !!(S.dc && S.dc.on), paused = () => dcOn() && !!S.dc.paused;
      const TONE = { failed: 'bad', held: 'bad', gone: 'warn', lost: 'warn', dropped: 'warn', partial: 'warn', stuck: 'warn', choose: 'accent', inbox: 'accent', imported: 'ok' };
      const dlLine = (w) => {
        if (!w.dl || w.status === 'got') return '';
        const d = w.dl, bar = d.state === 'downloading' ? `<span class="dlbar" aria-hidden="true"><i style="width:${Math.max(3, d.pct || 0)}%"></i></span>` : '';
        return `<span class="pill pill--wrap ${TONE[d.state] ? 'pill--' + TONE[d.state] : ''}">${esc(A.dlText(d))}</span>${bar}`;
      };
      const dlActs = (w) => {
        if (!w.dl || w.status === 'got') return '';
        if (w.dl.state === 'choose' && S.dc.link) return `<a class="btn btn--soft btn--sm" href="${esc(S.dc.link)}" target="_blank" rel="noopener">Open deepcrate</a>`;
        const go = { inbox: ['#inbox', 'Open the Inbox'], held: ['#doctor-intake', 'See it in Doctor'], partial: ['#doctor-intake', 'See it in Doctor'], stuck: ['#doctor-intake', 'Send it on in Doctor'] }[w.dl.state];
        return (go ? `<a class="btn btn--sm" href="${go[0]}">${go[1]}</a>` : '') +
          (w.dl.retry && !paused() && !w.hold ? `<button class="btn btn--soft btn--sm" type="button" data-w="retry">${esc(w.dl.retry)}</button>` : '');
      };
      // Added as typed (no MusicBrainz ID): Atlas's suggestions for it, one press to use one (quickadd1).
      const sugLine = (w) => {
        if (w.status === 'got' || !A.want.typed(w)) return '';
        const m = w.match || {};
        if (m.options?.length) return `<div class="wsug" role="group" aria-label="MusicBrainz matches for ${esc(w.title)}"><span class="wsug__q">Did you mean</span>
          ${m.options.map((o) => `<button class="wsug__opt" type="button" data-w="match" data-mbid="${esc(o.mbid)}"><span class="wsug__t"><b>${esc(o.title)}</b><span>${esc(o.artist)}${o.album && o.album !== o.title ? ' · ' + esc(o.album) : ''}${o.year ? ' · ' + esc(o.year) : ''}${o.known ? ' · in your library' : ''}</span></span><span class="wsug__use">Use this</span></button>`).join('')}
          <button class="btn btn--ghost btn--sm wsug__no" type="button" data-w="nomatch">None of these</button></div>`;
        if (m.no) return '';
        const say = m.none ? 'Nothing on MusicBrainz fits yet. Atlas looks again in a week.' : m.error ? 'MusicBrainz was busy. Atlas asks again in a few minutes.' : '<span class="mb__spin"></span>Looking for it on MusicBrainz…';
        return `<div class="wsug wsug--quiet">${say}</div>`;
      };
      const heard = (w) => (w.link ? `<a class="ulink" href="${esc(w.link)}" target="_blank" rel="noopener">${/tiktok\.com/i.test(w.link) ? 'TikTok' : 'Where you heard it'} ↗</a>` : '');
      const sw = (id, label, on) => `<button class="swt" type="button" role="switch" aria-checked="${on}" data-sw="${id}"><i aria-hidden="true"></i>${label} <b>${on ? 'On' : 'Off'}</b></button>`;
      const head = () => {
        const sub = main.querySelector('#wlSub'), note = main.querySelector('#wlDc');
        sub.innerHTML = paused()
          ? 'What you want next. deepcrate is switched off: nothing here is sent to it, and what it hadn’t finished has come back. A download that already arrived still goes through Doctor’s check and the Inbox.'
          : dcOn()
            ? `What you want next. deepcrate downloads everything in its list below on its own, with your quality filters. Each download goes through Doctor’s check, then waits in the Inbox for you to import it, and this page follows it the whole way.${S.dc.link ? ` <a class="ulink" href="${esc(S.dc.link)}" target="_blank" rel="noopener">Open deepcrate</a>` : ''}`
            : 'What you want next. Doctor and slskd work from this list, and every download still goes through Doctor’s check.';
        const down = dcOn() && !paused() && S.dc.ok === false;
        note.hidden = !down;
        if (down) note.textContent = `deepcrate isn’t answering right now (${S.dc.error || 'no answer'}). New items wait here until it’s back.`;
        main.querySelector('#wlSw').innerHTML = (dcOn() ? sw('dc', 'deepcrate', !paused()) : '') + sw('miss', 'Top songs you’re missing', showMiss);
      };
      // With deepcrate set up, a wanted item is either deepcrate's to find or yours (hold): two lists, and a row can be dragged from one to the other.
      const row = (w) => `<article class="wrow ${w.status === 'got' ? 'got' : ''}" data-id="${w.id}"${dcOn() && w.status !== 'got' ? ' draggable="true"' : ''}><img class="cov" alt="" src="${A.wantCover(w)}" draggable="false">
        <div style="min-width:0">${A.want.typed(w) ? `<b>${esc(w.artist === 'Unknown artist' ? w.title : w.artist + ' - ' + w.title)}</b><span class="muted">${w.kind === 'song' ? 'A song' : 'An album'}, as you typed it</span>` : `<b>${esc(w.title)}</b><span class="muted">${esc(w.artist)}${w.year ? ' · ' + esc(w.year) : ''}${w.kind === 'song' ? ' · song' : ''}</span>`}
          <div class="wrow__meta"><span class="pill ${w.why === 'replace' ? 'pill--warn' : ''}">${esc(A.wantLabel(w))}</span><span>Added ${A.when(Date.parse(w.added) / 1000)}</span>${w.note && !A.want.typed(w) ? `<span>${esc(w.note)}</span>` : ''}${heard(w)}</div>
          ${dlLine(w) ? `<div class="wrow__meta wrow__dl">${dlLine(w)}</div>` : ''}</div>
        <div class="wrow__acts">${w.status === 'got' ? `<button class="btn btn--ghost btn--sm" type="button" data-w="undo-got">Still need it</button>` : `${dlActs(w)}${dcOn() ? `<button class="btn btn--soft btn--sm" type="button" data-w="hold">${w.hold ? 'Send to deepcrate' : 'I’ll find it'}</button>` : ''}${dcOn() && !w.hold ? '' : `<button class="btn btn--soft btn--sm" type="button" data-w="find">${SVG.search} Find on Soulseek</button><button class="btn btn--soft btn--sm" type="button" data-w="copy">${SVG.copy} Copy</button>`}<button class="btn btn--soft btn--sm" type="button" data-w="got">${SVG.check} Got it</button><button class="btn btn--ghost btn--sm" type="button" data-w="remove">Remove</button>`}</div>${sugLine(w)}</article>`;
      const zone = (id, title, items) => `<div class="wl__zone" data-zone="${id}"><h3 class="label">${title} <span>${items.length}</span></h3>
        <div class="wl">${items.map(row).join('') || '<p class="wl__drop">Nothing here. Drag one in.</p>'}</div></div>`;
      const incRow = ({ album: k, x }) => {
        const a = db.album[k], gone = x.of - x.have;
        return `<article class="wrow" data-inc="${esc(k)}" draggable="true"><img class="cov" alt="" src="${A.cover(a)}"${A.liveAttr(a)} loading="lazy" draggable="false">
          <div style="min-width:0"><b>${esc(a.title)}</b><span class="muted">${esc(a.artist)}${a.year ? ' · ' + a.year : ''}</span>
            <div class="wrow__meta"><span class="pill pill--warn">${x.have} of ${x.of} songs here</span><span>Missing: ${x.missing.slice(0, 4).map(esc).join(', ')}${gone > 4 ? ` and ${gone - 4} more` : ''}</span></div></div>
          <div class="wrow__acts"><button class="btn btn--sm" type="button" data-inc-get>Get the album</button><a class="btn btn--ghost btn--sm" href="#album-${esc(k)}">Open</a></div></article>`;
      };
      let dragging = null, stale = false;   // what is being dragged: {id} a wishlist row, {inc} an incomplete album
      const paint = () => {
        if (dragging) { stale = true; return; }   // a redraw would take the row out from under the pointer
        head();
        const open = A.want.open(), got = S.wants.filter((w) => w.status === 'got');
        main.querySelector('#wlN').textContent = open.length ? plural(open.length, 'item') : '';
        openEl.innerHTML = dcOn()
          ? zone('dc', paused() ? 'Waiting: deepcrate is switched off' : 'deepcrate looks for these', open.filter((w) => !w.hold)) + zone('me', 'You look for these', open.filter((w) => w.hold))
          : open.length ? `<div class="wl">${open.map(row).join('')}</div>` : '<div class="empty"><b>Nothing on the list</b><span>Add an album above.</span></div>';
        const inc = A.doc.open().filter((i) => i.kind === 'incomplete' && db.album[i.album] && !A.doc.hasClean(i.album));
        incEl.innerHTML = inc.map(incRow).join('');
        main.querySelector('#wlIncSec').hidden = !inc.length;
        main.querySelector('#wlMissSec').hidden = !showMiss;
        if (showMiss) {
          const miss = S.topMissing.filter((m) => !A.want.find(m.artist, m.title));
          missEl.innerHTML = miss.length ? miss.map((m) => `<article class="wrow"><img class="cov" alt="" src="${A.wantCover(m)}"><div style="min-width:0"><b>${esc(m.title)}</b><span class="muted">${esc(m.artist)} · ${esc(m.album)}</span><div class="wrow__meta"><span>Top ${m.rank} for ${esc(m.artist)}</span></div></div>
            <div class="wrow__acts"><button class="btn btn--sm" type="button" data-miss="${esc(m.artist)}|${esc(m.title)}|${esc(m.album)}">${SVG.plus} Add</button></div></article>`).join('') : '<div class="empty"><b>None missing</b></div>';
        }
        gotEl.innerHTML = got.map(row).join('');
        main.querySelector('#wlGotSec').hidden = !got.length;
      };
      paint();
      A.quickAdd(main.querySelector('#wlAdd'), { onAdded: (w, from, src) => {
        const target = openEl.querySelector(`[data-id="${w.id}"] .cov`);
        if (target && from) { target.style.visibility = 'hidden'; A.flyCover(src, from, target, () => { target.style.visibility = ''; }); }
      } });
      // An incomplete album can't be completed song by song, so it goes on the list as a fresh copy of the whole album.
      const getAlbum = (k, hold) => { const r = A.doc.wantClean(k, hold); A.toast(`Added ${db.album[k].title} to the wishlist`, { label: 'Undo', run: r.undo }); };
      main.addEventListener('click', async (e) => {
        const s = e.target.closest('[data-sw]');
        if (s && s.dataset.sw === 'dc') { const off = !paused(); A.want.pause(off); A.toast(off ? 'deepcrate is off: nothing on the wishlist goes to it' : 'deepcrate is on again'); return; }
        if (s) { showMiss = !showMiss; try { localStorage.setItem(WL_MISS, showMiss ? '1' : '0'); } catch (err) { /* it lasts until the page is closed */ } paint(); return; }
        const b = e.target.closest('[data-w]'), m = e.target.closest('[data-miss]'), g = e.target.closest('[data-inc-get]');
        if (g) { getAlbum(g.closest('[data-inc]').dataset.inc, false); return; }
        if (m) { const [artist, title, album] = m.dataset.miss.split('|'); const w = A.want.add({ kind: 'song', artist, title, album, source: 'stats' }); A.toast(`Added ${title} to the wishlist`, { label: 'Undo', run: () => A.want.remove(w.id) }); return; }
        if (!b) return;
        const id = b.closest('[data-id]').dataset.id, w = S.wants.find((x) => x.id === id);
        if (b.dataset.w === 'find') A.slsk.find(`${w.artist} ${w.title}`);
        if (b.dataset.w === 'copy') { const ok = await A.copyText(`${w.artist} - ${w.title}`); A.toast(ok ? `Copied “${w.artist} - ${w.title}”` : 'Couldn’t reach the clipboard'); }
        if (b.dataset.w === 'hold') A.want.hold(id, !w.hold);
        if (b.dataset.w === 'got') { A.want.got(id); A.toast(`Marked ${w.title} as got`, { label: 'Undo', run: () => A.want.got(id, false) }); }
        if (b.dataset.w === 'undo-got') A.want.got(id, false);
        if (b.dataset.w === 'retry') { b.disabled = true; A.want.retry(id).catch((err) => { b.disabled = false; A.fail(err, 'deepcrate didn’t take it'); }); }
        if (b.dataset.w === 'remove') { const undo = A.want.remove(id); A.toast(`Removed ${w.title}`, { label: 'Undo', run: undo }); }
        if (b.dataset.w === 'match') {
          b.disabled = true;
          A.want.match(id, b.dataset.mbid).then((r) => {
            if (r?.merged) A.toast(`${w.title} was on the wishlist already: kept that one`);
            else A.toast(`Matched ${(r?.item || w).title} on MusicBrainz`, { label: 'Undo', run: () => A.want.unmatch(id) });
          }, () => { b.disabled = false; });
        }
        if (b.dataset.w === 'nomatch') A.want.nomatch(id);
      });
      /* Dragging: a wishlist row between the two lists, or an incomplete album onto either. The buttons do the same. */
      const overOff = () => main.querySelectorAll('.is-over').forEach((x) => x.classList.remove('is-over'));
      main.addEventListener('dragstart', (e) => {
        const r = e.target.closest?.('.wrow[draggable="true"]'); if (!r) return;
        dragging = r.dataset.inc ? { inc: r.dataset.inc } : { id: r.dataset.id };
        e.dataTransfer.effectAllowed = 'move'; e.dataTransfer.setData('text/plain', r.querySelector('b').textContent);
        r.classList.add('is-drag');
      });
      main.addEventListener('dragend', () => { dragging = null; overOff(); main.querySelectorAll('.is-drag').forEach((x) => x.classList.remove('is-drag')); if (stale) { stale = false; paint(); } });
      openEl.addEventListener('dragover', (e) => {
        if (!dragging) return;
        e.preventDefault(); e.dataTransfer.dropEffect = 'move';
        const z = e.target.closest('[data-zone]') || openEl;
        if (!z.classList.contains('is-over')) { overOff(); z.classList.add('is-over'); }
      });
      openEl.addEventListener('dragleave', (e) => { if (!openEl.contains(e.relatedTarget)) overOff(); });
      openEl.addEventListener('drop', (e) => {
        if (!dragging) return;
        e.preventDefault();
        const z = e.target.closest('[data-zone]'), hold = !!z && z.dataset.zone === 'me', d = dragging;
        dragging = null; overOff();
        if (d.inc) getAlbum(d.inc, hold);
        else { const w = S.wants.find((x) => x.id === d.id); if (w && z && !!w.hold !== hold) A.want.hold(w.id, hold); }
      });
      if (A.live) main.querySelector('#wlList').onclick = () => A.addList({ deepcrate: dcOn() && !paused() });
      main.querySelector('#wlCopy').onclick = async () => {
        const lines = A.want.open().map((w) => `${w.artist} - ${w.title}`);
        const ok = await A.copyText(lines.join('\n'));
        A.toast(ok ? `Copied ${plural(lines.length, 'line')} for slskd` : 'Couldn’t reach the clipboard');
      };
      const offs = [A.on('wants', paint), A.on('doctor', paint)];
      const off = () => offs.forEach((f) => f());
      if (!A.live) return off;
      A.want.reload();
      const poll = setInterval(() => { if (!document.hidden) A.want.reload(); }, 20000);
      return () => { off(); clearInterval(poll); };
    },
  };
})();
