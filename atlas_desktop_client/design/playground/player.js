'use strict';

function updatePlayer() {
  // Keep the target, list scroll position and search field intact when the clock changes.
  for (const button of $$('.mix-buttons .listen',preview)) {
    button.outerHTML = mixButton(button.closest('.baseline') ? comparison.view : view);
  }
  for (const bar of $$('.player', preview)) bar.outerHTML = playerBar(bar.closest('.scene').dataset.id);
  for (const row of $$('.song-row')) {
    const button = $('[data-do=track]',row);
    const t = tracks[button.dataset.value];
    row.classList.toggle('current',t===player.track);
    $('.number',row).innerHTML = player.playing && player.track===t ?
      icon('play',13) : String(button.dataset.number||Number(button.dataset.index)+1).padStart(2,'0');
    const heart=$('[data-do=love]',row);
    heart.setAttribute('aria-pressed',player.loved.has(t));
    heart.title=loveLabel(t);
    heart.setAttribute('aria-label',heart.title);
  }
  for (const scene of $$('.scene[data-id=A3]',preview)) {
    const layout=$('.now-layout',scene);
    if (Number(layout.dataset.playing)===trackIndex.get(player.track)) {
      $('[data-do=love]',layout).outerHTML=loveButton(player.track);
      continue;
    }
    $('.scene-body',scene).innerHTML = nowView();
    const light = $('.ambient',scene);
    if (light) light.innerHTML = artwork(player.track);
  }
  if (dialog.open && dialog.classList.contains('loved-dialog')) lovedDialog();
  if (dialog.open && dialog.classList.contains('live-queue') && dialog.dataset.track!==String(trackIndex.get(player.track))) queueDialog();
  for (const button of $$('.list-heading [data-do=queue]',preview)) button.textContent = 'Queue ('+player.upNext.length+')';
  syncClock();
  syncSound();
}

let lastTime = performance.now();
function startTrack(track) {
  if (player.track !== track) player.history.push(player.track);
  player.track = track;
  player.seconds = 0;
  player.playing = true;
  lastTime = performance.now();
  if (view.id==='A2' && skyModel.index.has(track) &&
      (view.genre===-1 || view.genre===track.genre)) {
    view.tag=skyModel.index.get(track);
    drawScenes();
  }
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
  dialog.dataset.track=trackIndex.get(player.track);
  pop('Play queue',`<div class="queue-title">Playing &nbsp; // &nbsp; ${escapeText(player.track.name)}</div>
    <div class="queue-scroll">${songRows(player.upNext,'queue') || '<p>The queue is empty.</p>'}</div>
    <div class="button-row"><button class="secondary" data-do="clear-queue"
      ${!player.upNext.length?'disabled':''}>Clear queue</button></div>`,'queue-dialog live-queue');
}

function playFromRow(button) {
  const {mode,value,index} = button.dataset;
  const lists = {
    queue:()=>player.upNext, record:()=>recordsByKey.get(view.record).songs, playlist:()=>december,
    mix:()=>dailyMix(view), songs:()=>songPage(view).items,
    highlight:()=>recordsByKey.get(tracks[value].art).songs,
    session:()=>week[view.day].sessions[view.session].songs, loved:()=>[...player.loved],
  };
  dialog.close();
  startList(lists[mode]?lists[mode]().slice(Number(index)):[tracks[value]],mode==='mix'?view.genre:null);
}

function queueList(list,next) {
  if (next) player.upNext.unshift(...list);
  else player.upNext.push(...list);
  updatePlayer();
  const what=list.length===1?list[0].name:list.length+' tracks';
  announce((next?'Playing next · ':'Added to queue · ')+what);
}

function demoAction(action,button) {
  const list = dailyMix(view);
  const value = button.dataset.value;
  const p = artistProfiles[view.artist];
  const record = recordsByKey.get(view.record);
  switch (action) {
    case 'songs-sort':
    case 'songs-columns':
    case 'songs-go': return browseSongs(action,button);
    case 'library-list':
      pop('Songs',`<label class="search-input">${icon('search',18)}<input data-songs type="search"
        placeholder="Search songs, artists and albums" aria-label="Search visible songs"></label>
        <div class="queue-scroll library-page"></div>`,'queue-dialog');
      renderSongPage($('.library-page',dialog),songsInView(view));
      break;
    case 'songs-page': {
      const field=$('[data-songs]',dialog);
      if (dialog.open && field) filterLibrary(field,Number(value));
      else filterTracks($('[data-filter]',preview),Number(value));
      break;
    }
    case 'mix-list':
      pop('Daily Mix',`<div class="queue-title">${summary(list)}</div><div class="queue-scroll">${songRows(list,'mix')}</div>`,'queue-dialog');
      break;
    case 'locate': {
      const t=skyModel.songs[value];
      const from=view.id==='A2'?view:drafts.get('A2')||preset('A2');
      goScreen('A2',{...homeCamera(from.pair,from.ordered),tag:Number(value),labels:true,
        genre:from.genre===t.genre?from.genre:-1});
      revealSong($('.sky canvas',preview),Number(value));
      break;
    }
    case 'artist': goScreen('A4',{artist:value}); break;
    case 'artist-play': startList(records.filter(r=>r.artist===view.artist).flatMap(r=>r.songs)); break;
    case 'customise': artistDialog(); break;
    case 'love-artist':
      p.loved=!p.loved;
      for (const heart of $$('.artist-layout[data-artist="'+p.id+'"] [data-do=love-artist]',preview)) {
        heart.setAttribute('aria-pressed',p.loved);
      }
      announce((p.loved?'Added to Loved · ':'Removed from Loved · ')+view.artist);
      break;
    case 'artist-cover':
    case 'artist-logo':
    case 'artist-background':
      chooseImage(file=>{
        if (view.id==='A4' && artistProfiles[view.artist]===p) {
          setArtistImage(p,action.slice('artist-'.length),URL.createObjectURL(file));
        }
      });
      break;
    case 'artist-font': chooseFont(); break;
    case 'restore-art':
      if (value==='font') setArtistFont(p,null);
      else setArtistImage(p,value,null);
      break;
    case 'lettering':
      p.lettering=value;
      view.lettering=value;
      dialog.close();
      renderPreview();
      break;
    case 'connections': connectionsDialog(); break;
    case 'credits': goScreen('A8',{artist:value}); break;
    case 'person': personDialog(button.dataset.artist||view.artist,value); break;
    case 'tool': toolDialog(value); break;
    case 'now': goScreen(view.id==='A3'?playingOrigin:'A3'); break;
    case 'load-lyrics': chooseLyrics(); break;
    case 'clear-lyrics': lyricFiles.delete(player.track); renderPreview(); break;
    case 'follow': followLyrics(); break;
    case 'cue':
      player.seconds=Number(value);
      lastTime=performance.now();
      followLyrics();
      syncClock();
      break;
    case 'search-history': historyDialog(); break;
    case 'jump-session':
      view.day=Number(button.dataset.day);
      view.session=Number(value);
      dialog.close();
      renderPreview();
      break;
    case 'day': view.day=Number(value); view.session=0; renderPreview(); break;
    case 'session': view.session=Number(value); renderPreview(); break;
    case 'replay': startList(week[view.day].sessions[view.session].songs); break;
    case 'stats': statsDialog(); break;
    case 'loved': lovedDialog(); break;
    case 'shelf': view.shelf=view.shelf==='grid'?'strip':'grid'; renderPreview(); break;
    case 'record': goScreen('A5',{record:value}); break;
    case 'record-back':
    case 'record-next': {
      const index = records.indexOf(record)+(action==='record-next'?1:-1);
      view.record=records[(index+records.length)%records.length].key;
      renderPreview();
      break;
    }
    case 'song-next':
    case 'song-last': queueList([tracks[value]],action==='song-next'); break;
    case 'record-play': startList(record.songs); break;
    case 'record-next-up': queueList(record.songs,true); break;
    case 'record-last': queueList(record.songs,false); break;
    case 'list-play': startList(december); break;
    case 'list-next': queueList(december,true); break;
    case 'list-last': queueList(december,false); break;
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
    case 'play-song':
      dialog.close();
      view.tag = Number(value);
      startList([skyModel.songs[value], ...list.filter(t=>t!==skyModel.songs[value])]);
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
    case 'format': soundDialog(); break;
    case 'mute': sound.muted=!sound.muted; syncSound(); break;
    case 'bypass': sound.bypass=!sound.bypass; syncSound(); break;
    case 'curve':
      sound.gains=[...curves[value]];
      sound.bypass=false;
      syncSound();
      break;
    case 'queue': queueDialog(); break;
    case 'clear-queue': player.upNext = []; updatePlayer(); queueDialog(); break;
    case 'track': playFromRow(button); break;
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
      pop('Move to folder',`<div class="edit-items">${['Playlists','Loved','To listen','Monthly mixes'].map(name =>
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
  renderInspector();
}

function matchSongs(list,term) {
  return term ? list.filter(t=>(t.name+' '+t.artist+' '+t.album).toLowerCase().includes(term)) : list;
}
// Search, play and locate every song without creating thousands of controls.
function renderSongPage(section,songs,offset=0) {
  const size=50, end=Math.min(offset+size,songs.length);
  const controls=songs.length<=size?'':`<div class="song-pages">
    <span>${offset+1}–${end} of ${songs.length.toLocaleString('en-US')}</span>
    ${iconButton('songs-page','left','Previous songs',16,`data-value="${offset-size}" ${offset?'':'disabled'}`)}
    ${iconButton('songs-page','right','Next songs',16,`data-value="${end}" ${end===songs.length?'disabled':''}`)}
  </div>`;
  section.innerHTML=controls+(songRows(songs.slice(offset,end),'library',[],offset)||'<p>No matching songs.</p>');
  section.scrollTop=0;
}
function filterLibrary(input,offset=0) {
  const songs=matchSongs(songsInView(view),input.value.trim().toLowerCase());
  renderSongPage($('.library-page',dialog),songs,offset);
}
function filterTracks(input,offset=0) {
  const term = input.value.trim().toLowerCase();
  const section = input.closest('.menu-layout');
  $('.menu-grid',section).hidden = !!term;
  const results = $('.results',section);
  results.hidden = !term;
  if (!term) { results.replaceChildren(); return; }
  const albums=records.filter(r=>r.title.toLowerCase().includes(term));
  const people=artistNames.filter(name=>name.toLowerCase().includes(term));
  const matches=matchSongs(skyModel.songs,term);
  const found = albums.length || people.length || matches.length;
  results.innerHTML = found ? `<div class="found">
    ${people.map(name=>`<button class="action" data-do="artist" data-value="${name}">${icon('artist',16)}${name}</button>`).join('')}
    ${albums.map(r=>`<button class="action" data-do="record" data-value="${r.key}">${icon('disc',16)}${r.title}</button>`).join('')}
    </div><div class="song-results"></div>` : '<p>No matching music.</p>';
  if (matches.length) {
    renderSongPage($('.song-results',results),matches,offset);
    section.closest('.scene-body').scrollTop=0;
  }
}

setInterval(() => {
  if (!player.playing) return;
  const now = performance.now();
  player.seconds += (now-lastTime)/1000;
  lastTime = now;
  if (player.seconds >= player.track.length) nextTrack();
  else syncClock();
}, 300);
