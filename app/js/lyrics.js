'use strict';
/* Lyrics (night): the words of whatever is playing in Narjo or Feishin, lit as they are sung (0.6.41).

   Where the song is comes from Doctor (GET /doctor/api/playing, Doctor 2.19), which asks Navidrome's getNowPlaying.
   A player that sends OpenSubsonic's reportPlayback has its position, state and speed there, and Navidrome keeps the
   position moving between the player's reports. The page asks every POLL ms and runs its own clock in between: a
   small difference is eased in (so a late answer doesn't make the words stutter), a big one is a seek and jumps.
   A player that doesn't report is timed by Doctor from when its song started. A pause or a seek can't be followed
   then; the page says so, and tapping the line being sung, or Earlier / Later, lines the words up.

   The words come from Doctor too (GET /doctor/api/lyrics?id=, Navidrome's getLyricsBySongId) as TTML, and are drawn
   by the am-lyrics web component (js/vendor/am-lyrics.js, MPL-2.0, github.com/binimum/am-lyrics), loaded only when
   this page opens. It is only ever handed TTML, so it never looks lyrics up itself, and the NAS build takes its
   `fetch` away (tools/build.py). The claude.ai copy has no player to follow and says so. */
(function () {
  const A = window.Atlas, S = A.db.S, esc = A.esc, R = window.AtlasReal;
  const POLL = 1500, FEED = 200, JUMP = 350, STEP = 250, KEEP = 'atlas.lyrics.nudge';
  const V = document.querySelector('script[src*="js/real.js"]')?.src.split('?')[1] || '';
  let component = null;
  const loadComponent = () => component || (component = import(new URL('js/vendor/am-lyrics.js' + (V ? '?' + V : ''), document.baseURI).href)
    .catch((e) => { component = null; throw e; }));
  const clockTime = (ms) => { const s = Math.max(0, Math.floor(ms / 1000)); return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`; };
  const kept = () => { try { return JSON.parse(localStorage.getItem(KEEP) || '{}') || {}; } catch { return {}; } };

  /* The song's position between Doctor's answers. set(): `p` ms was right at local time `when`.
     tests/lyrics_clock.js runs this function on a made-up timer (tools/nas-check.sh). */
  function makeClock() {
    let pos = 0, at = performance.now(), rate = 1, playing = false, err = 0;
    const read = () => {
      const t = performance.now(), dt = Math.max(0, t - at);
      at = t;
      if (playing) { const step = dt * rate, fix = Math.max(-0.2 * step, Math.min(0.2 * step, err)); err -= fix; pos += step + fix; }
      return pos;
    };
    const set = (p, when, isPlaying, r) => {
      read();
      const target = p + (isPlaying ? (at - when) * r : 0), off = target - pos;
      if (!playing || !isPlaying || Math.abs(off) > JUMP) { pos = target; err = 0; } else err = off;
      playing = isPlaying; rate = r || 1;
    };
    return { read, set };
  }

  A.pages.lyrics = {
    title: 'Lyrics', theme: 'void',
    render(main) {
      main.innerHTML = `<div class="live" data-state="wait"><div class="wrap live__grid">
        <aside class="live__side">
          <div class="live__cover" id="liveCover"></div>
          <div class="live__what"><p class="label">Lyrics</p><h1 class="live__title" id="liveTitle">Lyrics</h1><p class="live__by" id="liveBy"></p></div>
          <div class="live__players" id="livePlayers" role="group" aria-label="Player" hidden></div>
          <p class="live__time" id="liveTime" aria-hidden="true"></p>
          <p class="live__sync" id="liveSync" role="status"></p>
          <div class="live__nudge" id="liveNudge" hidden>
            <button class="btn btn--soft btn--sm" type="button" data-nudge="${STEP}">Earlier</button>
            <button class="btn btn--soft btn--sm" type="button" data-nudge="${-STEP}">Later</button>
            <span class="live__off" id="liveOff"></span>
          </div>
        </aside>
        <section class="live__stage" id="liveStage" data-lenis-prevent aria-label="Lyrics"></section></div></div>`;
      const $ = (id) => main.querySelector('#' + id);
      const root = main.querySelector('.live'), stage = $('liveStage');
      const empty = (title, text) => { stage.innerHTML = `<div class="empty"><b>${esc(title)}</b><span>${esc(text)}</span></div>`; };
      if (!A.live) {
        root.dataset.state = 'idle';
        empty('Nothing to follow here', 'On the NAS this page shows the words of whatever is playing in Narjo or Feishin, lit as they are sung. This copy has a sample library and no player.');
        return null;
      }
      empty('Looking for what’s playing…', '');

      const clock = makeClock(), byNd = new Map(S.albums.filter((a) => a.nd).map((a) => [a.nd, a]));
      let alive = true, timer = 0, feed = 0, chosen = null, row = null, songKey = '', el = null, timing = 'none', nudge = 0, told = false;
      const playing = () => !!row && row.state === 'playing';

      function paintNudge() {
        const on = !!el && !!row;
        $('liveNudge').hidden = !on;
        if (!on) return;
        const s = Math.abs(nudge) / 1000, shown = s >= 10 ? String(Math.round(s)) : s.toFixed(2).replace(/\.?0+$/, '');
        $('liveOff').innerHTML = nudge ? `Words ${shown} s ${nudge > 0 ? 'earlier' : 'later'} <button class="link" type="button" data-nudge="0">Reset</button>` : '';
      }
      function setNudge(ms) {
        nudge = ms;
        if (row && row.reported) { const k = kept(); if (ms) k[row.player] = ms; else delete k[row.player]; try { localStorage.setItem(KEEP, JSON.stringify(k)); } catch { /* private window */ } }
        paintNudge(); tick();
      }
      function paintSync() {
        const p = esc(row.player), how = timing === 'words' ? 'word by word' : timing === 'lines' ? 'line by line: these lyrics have no word timing' : '';
        let t;
        if (row.state === 'stopped') t = `${p} has stopped.`;
        else if (row.reported) t = row.state === 'paused' ? `${p} is paused.` : row.state === 'starting' ? `${p} is starting the song.` : `Following ${p}${how ? ', ' + how : ''}.`;
        else t = `<b>${p} doesn’t report its place in the song.</b> ${row.exact ? 'The words are timed from the song’s start' : 'The song was already on, so the place is a guess'}; a pause or a seek won’t be followed.${el ? ' Tap the line being sung to line the words up.' : ''}`;
        if ($('liveSync').innerHTML !== t) $('liveSync').innerHTML = t;
        root.dataset.sync = row.reported ? 'reported' : row.exact ? 'timed' : 'guess';
      }
      // the component takes the time like a player's own clock ticks: a few times a second, and it fills in between
      function tick() {
        if (!row) return;
        const t = clock.read() + nudge;
        $('liveTime').textContent = `${clockTime(Math.min(t, row.length || t))}${row.length ? ' / ' + clockTime(row.length) : ''}`;
        if (el) { el.paused = !playing(); el.currentTime = Math.max(0, t); }
      }

      async function showLyrics(song) {
        const key = song.key + '|' + song.id;
        el = null; timing = 'none'; paintNudge();
        empty('Finding the words…', '');
        let d;
        try { d = await R.getJSON(R.DOC + '/api/lyrics?id=' + encodeURIComponent(song.id)); } catch (e) { d = { ok: false, msg: A.api.errText(e) }; }
        if (!alive || songKey !== key) return;
        timing = d.ok ? d.timing : 'none';
        if (!d.ok) empty('Couldn’t get the words', d.msg || 'Doctor didn’t answer.');
        else if (d.timing === 'none') empty('No lyrics for this song', 'Navidrome found none in the file and its lyrics plugin found none.');
        else if (d.timing === 'plain') {
          stage.innerHTML = `<div class="live__plain"><p class="muted">These lyrics have no timing, so they can’t follow the song.</p>${(d.text || []).map((l) => (l ? `<p>${esc(l)}</p>` : '<p class="live__gap"></p>')).join('')}</div>`;
        } else {
          try { await loadComponent(); } catch (e) { if (alive && songKey === key) empty('The lyrics view didn’t load', A.api.errText(e)); return; }
          if (!alive || songKey !== key) return;
          const c = document.createElement('am-lyrics');
          c.setAttribute('no-auto-alternates', '');      // never ask Google for a translation or a reading
          c.setAttribute('highlight-color', '#EDEDED');
          c.ttml = d.ttml;
          c.addEventListener('line-click', (e) => {
            const at = e.detail && e.detail.timestamp;
            if (!row || typeof at !== 'number') return;
            if (row.reported) { if (!told) { told = true; A.toast(`${row.player} sets the place. Atlas follows it and can’t move it.`); } return; }
            setNudge(Math.round(at - clock.read()));
          });
          stage.innerHTML = ''; stage.appendChild(c);
          // the component's own buttons (romanise, translate, save a file) have nothing to work with here, and its
          // "Source: Local" says nothing; its credit line stays
          c.updateComplete?.then(() => {
            if (!c.shadowRoot || !window.CSSStyleSheet || !c.shadowRoot.adoptedStyleSheets) return;
            const sheet = new CSSStyleSheet(); sheet.replaceSync('.lyrics-header, .lyrics-footer .source-info { display: none !important; }');
            c.shadowRoot.adoptedStyleSheets = [...c.shadowRoot.adoptedStyleSheets, sheet];
          });
          el = c;
        }
        paintNudge(); if (row) paintSync(); tick();
      }

      function show(rows) {
        const box = $('livePlayers');
        box.hidden = rows.length < 2;
        const chips = rows.length < 2 ? '' : rows.map((r) => `<button class="chip" type="button" data-player="${esc(r.key)}" aria-pressed="${r.key === row.key}">${esc(r.player)}${r.state === 'playing' ? '' : ' · ' + esc(r.state)}</button>`).join('');
        if (box.innerHTML !== chips) box.innerHTML = chips;
      }
      // The cover. An album with an animated cover (a.live; GET live/<key>.webp, 15 MB on average) shows its still one
      // until the animated one has arrived, and keeps it running while the songs stay on that album. Not with
      // reduced motion, not when the browser asks to save data, and not for the small cover on a phone.
      let coverFor = null, moving = null;
      function paintCover(a) {
        const k = a ? a.key : '';
        if (k === coverFor) return;
        coverFor = k;
        if (moving) { moving.onload = moving.onerror = null; moving.removeAttribute('src'); moving = null; }
        const box = $('liveCover');
        box.innerHTML = a ? A.coverImg(a) : '';
        if (!a || !a.live || !A.live || A.reduced || box.clientWidth < 120 || (navigator.connection && navigator.connection.saveData)) return;
        const im = moving = new Image();
        im.className = 'cov'; im.alt = ''; im.decoding = 'async';
        im.onload = () => { if (moving === im && coverFor === k) box.replaceChildren(im); };
        im.onerror = () => { if (moving === im) moving = null; };
        im.src = 'live/' + encodeURIComponent(k) + '.webp';
      }
      function idle(title, text) {
        row = null; songKey = ''; el = null; root.dataset.state = 'idle'; delete root.dataset.sync;
        $('liveTitle').textContent = 'Lyrics'; $('liveBy').textContent = ''; paintCover(null); $('liveTime').textContent = '';
        $('liveSync').textContent = ''; $('livePlayers').hidden = true; paintNudge();
        empty(title, text);
      }
      async function poll() {
        clearTimeout(timer);
        const t0 = performance.now();
        let d;
        try { d = await R.getJSON(R.DOC + '/api/playing'); } catch (e) { d = { ok: false, msg: 'Doctor didn’t answer: ' + A.api.errText(e) }; }
        const t1 = performance.now();
        if (!alive) return;
        if (!document.hidden) timer = setTimeout(poll, POLL);
        const rows = d.ok ? d.players || [] : [];
        if (!d.ok) { if (!row) idle('Can’t see what’s playing', d.msg || ''); return; }   // one missed answer: the clock keeps going
        if (!rows.length) { idle('Nothing is playing', 'Start a song in Narjo or Feishin and its words show up here.'); return; }
        const next = rows.find((r) => r.key === chosen) || rows[0];
        const key = next.key + '|' + next.id, isNew = key !== songKey;
        const sameWay = row && row.key === next.key && row.reported === next.reported;
        row = next; root.dataset.state = 'on';
        clock.set(next.pos, (t0 + t1) / 2, next.state === 'playing', next.rate);
        if (isNew) {
          songKey = key;
          // a reporting player keeps its saved nudge; a timed one keeps this session's only while its start was seen
          nudge = next.reported ? kept()[next.player] || 0 : sameWay && next.exact ? nudge : 0;
          const a = byNd.get(next.albumId);
          $('liveTitle').textContent = next.title || 'Untitled';
          $('liveBy').innerHTML = `${esc(next.artist)}${next.album ? ` · ${a ? `<a class="link" href="#album-${esc(a.key)}">${esc(next.album)}</a>` : esc(next.album)}` : ''}`;
          paintCover(a);
          showLyrics(next);
        }
        show(rows); paintSync(); tick();
      }

      const click = (e) => {
        const n = e.target.closest('[data-nudge]'), p = e.target.closest('[data-player]');
        if (n) setNudge(+n.dataset.nudge ? nudge + +n.dataset.nudge : 0);
        if (p) { chosen = p.dataset.player; poll(); }
      };
      const seen = () => { if (!document.hidden) poll(); };
      main.addEventListener('click', click);
      document.addEventListener('visibilitychange', seen);
      feed = setInterval(tick, FEED);
      poll();
      return () => { alive = false; clearTimeout(timer); clearInterval(feed); document.removeEventListener('visibilitychange', seen); main.removeEventListener('click', click); };
    },
  };
})();
