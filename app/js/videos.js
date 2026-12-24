'use strict';
/* Music videos (musicvid1): a Video key where a song has one, and the player it opens.

   Which song has one comes from Atlas (GET api/videos, server/atlas_videos.py): files in the videos folder on the NAS.
   A video is something Joey opens, never a background, so nothing of one loads before the key is pressed. It plays with
   its own sound. "Wrong video" keeps it away from that song on every album it is on, with Undo. */
(function () {
  const A = window.Atlas, db = A.db, esc = A.esc;
  let have = null, at = 0;

  /* The songs with a video, by Atlas's own keys. Asked again after a minute. */
  A.videosHave = () => {
    if (!A.live || !window.AtlasReal) return Promise.resolve(new Set());
    if (have && Date.now() - at < 60000) return Promise.resolve(have);
    return window.AtlasReal.getJSON('api/videos?by=t').then((d) => { have = new Set(Object.keys(d.songs || {})); at = Date.now(); return have; }).catch(() => have || new Set());
  };
  /* The Video keys in a list of songs: added after the title where there is one, taken away where there is none any more. */
  A.videoKeys = (list) => A.videosHave().then((songs) => {
    if (!list.isConnected) return;
    list.querySelectorAll('.trk[data-k]').forEach((li) => {
      const k = li.dataset.k, key = li.querySelector('.trk__vid');
      if (key && !songs.has(k)) key.remove();
      else if (!key && songs.has(k)) li.querySelector('.trk__t').insertAdjacentHTML('beforeend', `<button type="button" class="trk__lyr trk__vid" data-vid="${esc(k)}" aria-label="Music video of ${esc(db.track[k]?.title || 'this song')}">Video</button>`);
    });
  });
  const one = (id) => window.AtlasReal.getJSON('api/video/' + encodeURIComponent(id));
  /* The file for a song by Navidrome's id or Atlas's key, or null: for the Lyrics page. */
  A.videoOf = (id) => (A.live && window.AtlasReal ? one(id).then((d) => d.file, () => null) : Promise.resolve(null));

  async function say(action, id, name) {
    const r = await fetch('api/video', { method: 'POST', credentials: 'same-origin', headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ action, song: id, which: 'file', name }) });
    let j = {};
    try { j = await r.json(); } catch { /* the status says enough */ }
    if (!r.ok || j.error) throw new Error(j.error || `Atlas answered ${r.status}`);
    have = null;
    A.emit('videos');
    return j;
  }

  /* id: Atlas's key or Navidrome's id. what: {title, artist} for a song the library here doesn't list by that id. */
  A.openVideo = function (id, what) {
    const t = db.track[id] || what || { title: 'Music video', artist: '' };
    let v = null, gone = false;
    const s = A.sheet(`<div class="vid"><p class="label">Music video</p><h2>${esc(t.title)}</h2><p class="vid__by">${esc(t.artist)}</p>
      <div class="vid__stage" id="vidStage"><video id="vidV" controls playsinline preload="auto" tabindex="0" aria-label="${esc(`Music video: ${t.title} by ${t.artist}`)}"></video>
        <p class="vid__msg" id="vidMsg" role="status"></p></div>
      <div class="vid__foot"><p class="vid__info" id="vidInfo"></p><button class="btn btn--soft btn--sm" type="button" id="vidWrong" disabled>Wrong video</button></div></div>`,
    { wide: true, theme: 'void', label: 'Music video', onClose: (instant) => {
      gone = true;
      const el = v, end = () => { el.pause(); el.removeAttribute('src'); el.load(); };   // load() lets go of the file
      if (instant || A.reduced) end(); else gsap.to(el, { volume: 0, duration: 0.3, ease: 'none', onComplete: end });
    } });
    const $ = (n) => s.root.querySelector('#' + n), stage = $('vidStage'), msg = $('vidMsg'), wrong = $('vidWrong');
    v = $('vidV');
    v.load();                            // inside the press: iPhones only let a player start by itself after this
    setTimeout(() => { if (!gone) v.focus({ preventScroll: true }); }, 80);   // space pauses, instead of closing the sheet
    let file = null;
    const note = (text) => { msg.textContent = text; stage.classList.remove('is-on'); };
    v.addEventListener('loadeddata', () => { msg.textContent = ''; stage.classList.add('is-on'); });   // it fades in with its first picture
    // Chrome and Firefox pause on the space bar by themselves; Safari only does in full screen
    if (/AppleWebKit/.test(navigator.userAgent) && !/Chrom/.test(navigator.userAgent)) v.addEventListener('keydown', (e) => {
      if (e.key !== ' ' || e.defaultPrevented || e.repeat) return;
      e.preventDefault();
      if (v.paused) v.play().catch(() => {}); else v.pause();
    });
    v.addEventListener('error', () => { if (!gone && v.getAttribute('src')) note('This video didn’t play. The file may be damaged, or have moved.'); });
    function show(f) {
      file = f;
      stage.style.setProperty('--shape', f.width && f.height ? `${f.width} / ${f.height}` : '16 / 9');
      stage.style.setProperty('--wide', String(f.width && f.height ? f.width / f.height : 16 / 9));
      $('vidInfo').textContent = [A.dur(f.seconds), f.height ? `${f.height}p` : '', f.called].filter(Boolean).join(' · ');
      wrong.disabled = false;
      v.src = 'videos/' + encodeURIComponent(f.name);
      v.play().catch(() => { /* not allowed to start by itself: its own play key is there */ });
    }
    wrong.onclick = () => {
      const was = file, from = document.activeElement;
      wrong.disabled = true;
      say('wrong', id, was.name).then((d) => {
        const undo = { label: 'Undo', run: () => say('right', id, was.name).then(() => A.toast('It’s back.'), (e) => A.fail(e, 'Couldn’t undo that')) };
        if (gone) { A.toast('That video won’t come up for this song again.', undo); return; }
        if (!d.file) { s.close(); A.toast('That video won’t come up for this song again.', undo); return; }
        A.toast('Here’s the next one. The other won’t come up for this song again.', undo);
        const next = () => { if (!gone) { show(d.file); from?.focus?.({ preventScroll: true }); } };
        stage.classList.remove('is-on');
        if (A.reduced) next(); else setTimeout(next, 300);
      }, (e) => { wrong.disabled = false; A.fail(e, 'Couldn’t keep that'); });
    };
    one(id).then((d) => {
      if (gone) return;
      if (d.file) show(d.file); else note('This song has no video any more.');
    }, (e) => { if (!gone) note('Couldn’t get the video. ' + A.api.errText(e)); });
  };

  /* ---------------------------------------------------------------- the Videos page (videopage1; Joey, Dec 24: "add a page in Atlas that shows video progress")
     How far the helper beside Vidarr is (GET api/videos/progress), every video there is to press and play, and the songs
     without one. It asks again every POLL ms while it is on screen and only redraws what changed. */
  const POLL = 15000;
  const SEARCH = '<svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="11" cy="11" r="7"/><path d="M20 20l-4-4"/></svg>';
  const plural = (n, one, many = one + 's') => `${A.fmtN(n)} ${n === 1 ? one : many}`;
  const size = (b) => (b >= 1e12 ? `${(b / 1e12).toFixed(1)} TB` : b >= 1e9 ? `${(b / 1e9).toFixed(1)} GB` : `${Math.round(b / 1e6)} MB`);
  const clock = (ts) => new Date(ts * 1000).toLocaleTimeString('en-US', { hour: 'numeric', minute: '2-digit' });
  const day = (ts) => { const d = new Date(ts * 1000); return `${A.MONTHS[d.getMonth()]} ${d.getDate()}`; };
  const span = (s) => (s < 5400 ? `about ${plural(Math.max(1, Math.round(s / 60)), 'minute')}` : s < 129600 ? `about ${plural(Math.round(s / 3600), 'hour')}` : `about ${plural(Math.round(s / 86400), 'day')}`);
  const by = (x) => (x.artist ? `${x.title} by ${x.artist}` : x.title);
  const ui = { show: 'videos', q: '' };
  const TABS = [['videos', 'Videos'], ['none', 'No video found'], ['fail', 'Failed'], ['next', 'Up next']];

  function statusLine(p) {
    if (p.state === 'work') return p.now ? `Looking for ${by(p.now)}` : 'Looking for the next video';
    if (p.state === 'rest') return `YouTube is refusing downloads, so it’s waiting until ${A.when(p.until).startsWith('today') ? '' : day(p.until) + ', '}${clock(p.until)}`;
    if (p.state === 'full') return 'Paused: the NAS is running out of space';
    if (p.state === 'idle') return 'Every song has been tried. New albums are picked up by themselves';
    return p.at ? `Not running. It last reported ${A.when(p.at)}. Check the vidarr app in TrueNAS` : 'The video downloader isn’t running. Check the vidarr app in TrueNAS';
  }
  const cover = (x) => { const a = db.album[x.album]; return a ? A.coverImg(a, 'srow__cov') : '<span class="srow__cov srow__cov--none" aria-hidden="true"></span>'; };
  const row = (x, right) => {
    const tag = db.album[x.album] ? `a href="#album-${esc(x.album)}"` : 'div';
    return `<${tag} class="srow vrow">${cover(x)}<span class="srow__t"><b>${esc(x.title)}</b><span>${esc(x.artist || '')}</span>${x.line ? `<span class="vrow__why">${esc(x.line)}</span>` : ''}</span><span class="srow__k">${esc(right)}</span></${tag.split(' ')[0]}>`;
  };
  const vcard = (v) => `<button class="vcard" type="button" data-play="${esc(v.key)}" aria-label="${esc(`Play the video of ${by(v)}`)}"><span class="vcard__art"><img src="videos/${esc(v.name.replace(/\.mp4$/, '.jpg'))}" alt="" loading="lazy" decoding="async" data-album="${esc(v.album || '')}"><i>${A.dur(v.seconds)}</i></span><b>${esc(v.title)}</b><span>${esc(v.artist)}</span></button>`;

  A.pages.videos = {
    theme: 'void', title: 'Videos',
    render(main) {
      main.innerHTML = `<div class="page wrap">
        <header class="phead"><div><h1>Videos</h1><p class="phead__sub vnow" id="vNow" role="status"></p></div></header>
        <div id="vHead"></div>
        <div class="bar" id="vBar" hidden><div class="field">${SEARCH}<input id="vQ" type="search" autocomplete="off" placeholder="Find a song or an artist" aria-label="Find a song or an artist" value="${esc(ui.q)}"></div>
          <div class="chips" role="group" aria-label="Show" id="vShow"></div></div>
        <div id="vList"></div></div>`;
      const $ = (id) => main.querySelector('#' + id), now = $('vNow'), head = $('vHead'), bar = $('vBar'), chips = $('vShow'), list = $('vList');
      const blank = (title, text) => `<div class="empty"><b>${esc(title)}</b><span>${esc(text)}</span></div>`;
      if (!A.live) {
        now.textContent = 'Music videos for the songs you own.';
        list.innerHTML = blank('Nothing to show here', 'On the NAS this page shows how far the video downloads are, and every video there is. This copy has a sample library.');
        return null;
      }
      now.textContent = 'Asking the NAS…';
      let p = null, alive = true, timer = 0, drawn = null;
      const rows = (k) => (k === 'videos' ? p.videos : k === 'next' ? p.next : p.missed.filter((x) => x.what === k));
      const put = (el, html) => { if (el._html !== html) { el._html = html; el.innerHTML = html; } };   // unchanged parts stay, with their focus
      function paint() {
        if (!p) return;
        const known = p.tried + p.left + (p.now ? 1 : 0), done = known ? p.tried / known : 0, running = p.state === 'work' && p.left > 0;
        put(now, `<i class="dot vdot" data-state="${esc(p.state)}"></i> ${esc(statusLine(p))}.`);
        put(head, `<dl class="sst__nums vnums"><div><dt>Videos</dt><dd><b>${A.fmtN(p.videos.length)}</b><span>${size(p.bytes)}</span></dd></div>
          <div><dt>Songs tried</dt><dd><b>${A.fmtN(p.tried)}</b><span>of ${A.fmtN(known)}</span></dd></div>
          <div><dt>Still to go</dt><dd><b>${A.fmtN(p.left)}</b><span>${running && p.pace ? span(p.left * p.pace) : p.left ? 'waiting' : 'all done'}</span></dd></div></dl>
          <div class="plbar vbar" role="progressbar" aria-label="Songs tried" aria-valuemin="0" aria-valuemax="100" aria-valuenow="${Math.floor(done * 100)}"><i style="width:${(done * 100).toFixed(2)}%"></i></div>`);
        bar.hidden = false;
        put(chips, TABS.filter(([k]) => k !== 'fail' || ui.show === 'fail' || rows('fail').length).map(([k, l]) => `<button class="chip" type="button" data-show="${k}" aria-pressed="${ui.show === k}">${l}${k === 'next' ? '' : ` <b>${A.fmtN(rows(k).length)}</b>`}</button>`).join(''));
        const f = A.fold(ui.q.trim()), L = rows(ui.show).filter((x) => !f || A.fold(`${x.title} ${x.artist}`).includes(f));
        const draw = ui.show === 'videos' ? vcard : (x) => row(x, ui.show === 'next' ? '' : x.again ? `Again ${day(x.again)}` : ui.show === 'fail' ? 'Given up' : '');
        const view = ui.show + '|' + f, ids = L.map((x) => [x.key, x.title, x.name, x.at].join('|')), was = drawn;
        drawn = { view, ids };
        if (was && was.view === view) {
          const more = ids.length - was.ids.length;
          if (more >= 0 && was.ids.length && was.ids.every((id, i) => id === ids[i + more])) {      // only new ones at the front: the rest stays where it is
            if (more) list.insertAdjacentHTML('afterbegin', L.slice(0, more).map(draw).join(''));
            return;
          }
          if (!more && !was.ids.length) return;
        }
        list.className = ui.show === 'videos' ? 'vgrid' : 'vlist';
        const none = f ? blank('Nothing matches', 'Try another word.')
          : ui.show === 'videos' ? blank('No videos yet', 'The first ones show up here within minutes of being found.')
            : ui.show === 'next' ? blank('Nothing is waiting', 'New albums are picked up by themselves.') : blank('None', 'Every song tried so far has its video.');
        A.paged(list, L, draw, none, 60);
      }
      const ask = () => {
        clearTimeout(timer);
        return window.AtlasReal.getJSON('api/videos/progress').then((d) => { p = d; if (alive) paint(); },
          (e) => { if (alive && !p) { now.textContent = ''; list.className = ''; list.innerHTML = blank('Couldn’t ask the NAS', A.api.errText(e)); } })
          .finally(() => { if (alive && !document.hidden) { clearTimeout(timer); timer = setTimeout(ask, POLL); } });
      };
      chips.addEventListener('click', (e) => {
        const b = e.target.closest('[data-show]');
        if (!b) return;
        ui.show = b.dataset.show; paint();
        chips.querySelector(`[data-show="${ui.show}"]`)?.focus({ preventScroll: true });
      });
      $('vQ').addEventListener('input', (e) => { ui.q = e.target.value; paint(); });
      list.addEventListener('click', (e) => { const b = e.target.closest('[data-play]'); if (b) A.openVideo(b.dataset.play, p.videos.find((v) => v.key === b.dataset.play)); });
      // a new video has no picture of its own for some minutes: its album's cover stands in
      list.addEventListener('error', (e) => { const im = e.target; if (im.tagName === 'IMG' && im.closest('.vcard') && im.dataset.album && db.album[im.dataset.album]) { im.src = A.cover(db.album[im.dataset.album]); delete im.dataset.album; } }, true);
      const seen = () => { if (!document.hidden) ask(); };
      document.addEventListener('visibilitychange', seen);
      const off = A.on('videos', ask);
      ask();
      return () => { alive = false; clearTimeout(timer); off(); document.removeEventListener('visibilitychange', seen); };
    },
  };
})();
