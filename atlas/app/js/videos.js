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
})();
