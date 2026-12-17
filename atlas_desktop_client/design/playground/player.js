'use strict';

function updatePlayer() {
  // Keep the target, list scroll position and search field intact when the clock changes.
  for (const button of $$('.mix-buttons .play-button',preview)) {
    button.outerHTML = mixButton(button.closest('.baseline') ? comparison.view : view);
  }
  for (const bar of $$('.ma-player', preview)) bar.outerHTML = playerBar();
  for (const row of $$('.song-row')) {
    const button = $('[data-do=track]',row);
    const t = tracks[button.dataset.value];
    row.classList.toggle('current',t===player.track);
    $('.number',row).innerHTML = player.playing && player.track===t ?
      icon('play',13) : String(Number(button.dataset.index)+1).padStart(2,'0');
    $('[data-do=love]',row).setAttribute('aria-pressed',player.loved.has(t));
  }
  for (const scene of $$('.scene[data-id=A3]',preview)) {
    $('.scene-body',scene).innerHTML = nowView();
    const light = $('.ambient',scene);
    if (light) light.innerHTML = artwork(player.track);
  }
  for (const button of $$('[data-do=queue].ma-btn',preview)) button.textContent = 'Queue ('+player.upNext.length+')';
  syncClock();
}

let lastTime = performance.now();
function startTrack(track) {
  if (player.track !== track) player.history.push(player.track);
  player.track = track;
  player.seconds = 0;
  player.playing = true;
  lastTime = performance.now();
  updatePlayer();
}
function startList(list,mixGenre=null) {
  if (!list.length) return;
  player.mixGenre = mixGenre;
  player.upNext = list.slice(1);
  startTrack(list[0]);
}
function nextTrack() {
  if (!player.upNext.length) {
    player.playing = false;
    player.mixGenre = null;
    player.seconds = 0;
    updatePlayer();
    announce('End of demo queue');
  } else startTrack(player.upNext.shift());
}

function queueDialog() {
  pop('Play queue',`<div class="queue-title">Playing &nbsp; // &nbsp; ${player.track.name}</div>
    <div class="queue-scroll">${songRows(player.upNext,'queue') || '<p>The queue is empty.</p>'}</div>
    <div class="button-row"><button class="secondary" data-do="clear-queue"
      ${!player.upNext.length?'disabled':''}>Clear queue</button></div>`,'queue-dialog');
}

function playFromRow(button) {
  const {mode,value,index} = button.dataset;
  const t = tracks[value];
  if (mode==='queue') {
    dialog.close();
    startList(player.upNext.slice(Number(index)));
  } else {
    const list = mode==='album'?album:mode==='playlist'?december:[t];
    startList(list.slice(list.indexOf(t)));
  }
}

function demoAction(action,button) {
  const list = mix.filter(t => view.genre < 0 || t.genre===view.genre);
  const value = button.dataset.value;
  switch (action) {
    case 'play':
      lastTime = performance.now();
      player.playing = !player.playing;
      updatePlayer();
      break;
    case 'mix':
      if (player.mixGenre===view.genre) {
        player.playing=!player.playing;
        lastTime=performance.now();
        updatePlayer();
      } else startList(list,view.genre);
      break;
    case 'shuffle':
      for (let i=list.length-1; i>0; i--) {
        const j = Math.floor(Math.random()*(i+1));
        [list[i],list[j]] = [list[j],list[i]];
      }
      startList(list,view.genre);
      break;
    case 'play-star':
      view.tag = Number(value);
      startList([mix[value], ...list.filter(t=>t!==mix[value])]);
      drawScenes();
      break;
    case 'prev':
      if (player.history.length) {
        player.upNext.unshift(player.track);
        player.track = player.history.pop();
      }
      startTrack(player.track);
      break;
    case 'next': nextTrack(); break;
    case 'love': {
      const t = tracks[button.dataset.track];
      if (player.loved.has(t)) player.loved.delete(t);
      else player.loved.add(t);
      updatePlayer();
      break;
    }
    case 'format':
      pop('Output preview',`<p>The player simulates playback with a silent clock and a sample queue. It has no connection to your devices.</p>
        <div class="facts"><div>Source <span>FLAC ${player.track.format||'24/44.1'}</span></div>
        <div>Mode <span class="perfect">● Bit-perfect</span></div></div>`);
      break;
    case 'queue': queueDialog(); break;
    case 'clear-queue': player.upNext = []; updatePlayer(); queueDialog(); break;
    case 'track': playFromRow(button); break;
    case 'person': {
      const [name,role] = members[value];
      pop(name,`<p>${role} · Radiohead</p><div class="button-row">
        <button class="primary" data-do="screen" data-value="A4">Artist page ${icon('arrow')}</button></div>`);
      break;
    }
    case 'record':
      if (value==='rainbows') choose('A5');
      else pop(records[value],`<div class="sleeve">${cover(value)}</div>
        <div class="button-row"><button class="secondary" data-do="close">Back</button>
        <button class="primary" data-do="screen" data-value="A5">Try In Rainbows track list ${icon('arrow')}</button></div>`);
      break;
    case 'list-play': startList(december); break;
    case 'list-next':
      player.upNext.unshift(...december);
      updatePlayer();
      announce('Playing next · 3 tracks');
      break;
    case 'list-last':
      player.upNext.push(...december);
      updatePlayer();
      announce('Playing last · 3 tracks');
      break;
    case 'list-edit':
      pop('Edit playlist',`<div class="edit-items">
        ${[['rename','edit','Rename'],['new-cover','image','New cover'],['cover-off','hide','Cover off'],['move','folder','Move to folder']].map(
          ([id,ico,label]) => `<button data-do="${id}">${icon(ico)}${label}</button>`).join('')}</div>`,'edit-dialog');
      break;
    case 'rename':
      pop('Rename playlist',`<form data-form="rename"><label>Name
        <input maxlength="60" required name="title" value="${escapeText(playlist.name)}" autofocus></label>
        <div class="button-row"><button class="primary">Rename</button></div></form>`);
      break;
    case 'new-cover':
      chooseImage(file => {
        replaceCover(URL.createObjectURL(file));
        dialog.close();
        renderPreview();
      });
      break;
    case 'cover-off': replaceCover(''); dialog.close(); renderPreview(); break;
    case 'move':
      pop('Move to folder',`<div class="edit-items">${['Playlists','Favourites','To listen','Monthly mixes'].map(name =>
        `<button data-do="folder" data-value="${name}">${icon('folder')}${name}
          ${playlist.folder===name?icon('check'):''}</button>`).join('')}</div>`);
      break;
    case 'folder': playlist.folder=value; dialog.close(); renderPreview(); break;
    case 'list-delete':
      pop('Delete sample playlist?',`<p>This only removes the demo playlist until you undo or reload.</p>
        <div class="button-row"><button class="secondary" data-do="close">Cancel</button>
        <button class="primary" data-do="confirm-delete">Delete</button></div>`);
      break;
    case 'confirm-delete':
    case 'restore-playlist':
      playlist.removed = action==='confirm-delete';
      dialog.close();
      renderPreview();
      break;
  }
}

function replaceCover(next) {
  if (playlist.art.startsWith('blob:')) URL.revokeObjectURL(playlist.art);
  playlist.art = next;
}

function filterTracks(input) {
  const term = input.value.trim().toLowerCase();
  const section = input.closest('.menu-layout');
  $('.menu-grid',section).hidden = !!term;
  const results = $('.results',section);
  results.hidden = !term;
  const matches = tracks.filter(t => (t.name + ' ' + t.artist).toLowerCase().includes(term));
  results.innerHTML = term ? songRows(matches,'search') || '<p>No matching sample tracks.</p>' : '';
}

setInterval(() => {
  if (!player.playing) return;
  const now = performance.now();
  player.seconds += (now-lastTime)/1000;
  lastTime = now;
  if (player.seconds >= player.track.length) nextTrack();
  else syncClock();
}, 300);
