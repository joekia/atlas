'use strict';

// Time divisions stay anchored in seconds when the window changes size.
// Mark 15 s and 60 s for songs, coarsening the scale for long recordings.
function timeScale(seconds) {
  let minor='',major='';
  const step=[2.5,5,10,15,30,60,120,300,600].find(n=>seconds/n<=240);
  for (let i=0;i*step<=seconds;i++) {
    const half=i%24===0?12:i%6===0?9:i%2===0?6:3;
    const tick=`M${i*step} ${16-half}v${half*2}`;
    if (i%2===0) major+=tick;
    else minor+=tick;
  }
  return `<svg aria-hidden="true" viewBox="0 0 ${seconds} 32" preserveAspectRatio="none">
    <path d="${major}" vector-effect="non-scaling-stroke"/>
    <path class="minor" d="${minor}" vector-effect="non-scaling-stroke"/>
  </svg>`;
}

function playerBar(id) {
  const t = player.track;
  const title=id==='A3'?'Back to '+directions[playingOrigin].name:'Now playing · Cover and lyrics';
  const scale = timeScale(t.length);
  const name=escapeText(t.name),artist=escapeText(t.artist);
  return `<div class="player">
    <div class="player-track">
      <button class="track-button" data-do="now" title="${title}" aria-label="${title} · ${name} by ${artist}">
        <span class="cover">${artwork(t)}</span>
        <span class="detail"><strong>${name}</strong><span>${artist}</span></span>
      </button>
      ${loveButton(t)}
    </div>
    <div class="transport">
      ${iconButton('prev','prev','Previous track',21)}
      ${iconButton('play',player.playing?'pause':'play',player.playing?'Pause demo':'Play demo',18)}
      ${iconButton('next','next','Next track',21)}
    </div>
    <div class="scrubber">
      <span class="elapsed">${duration(player.seconds)}</span>
      <div class="time-scale" title="Seek · Long marks every minute, medium marks every 15 seconds">
        <div class="graduations">${scale}</div><div class="graduations played">${scale}</div>
        <input type="range" aria-label="Seek demo" min="0" max="${t.length}" value="${player.seconds}" data-seek>
      </div>
      <span>${duration(t.length)}</span>
    </div>
    <button class="format" data-do="format" aria-label="Audio controls, volume and equalizer" title="Audio controls · Volume and EQ">
      <span class="eq-key">${icon('sliders',16)} EQ</span>
      <span class="source-format"><span data-mode-label>${signalMode()}</span><small>FLAC &nbsp; ${t.format||'24/44.1'}</small></span>
    </button>
    ${volumeDial(true)}
    ${iconButton('queue','queue','Play queue',20)}
  </div>`;
}

function mixButton(v) {
  const pause = player.mixGenre===v.genre && player.playing;
  return `<button class="listen" data-do="mix">
    ${icon(pause?'pause':'play',16)}${pause?'Pause mix':'Play mix'}</button>`;
}

function selectedSong(i) {
  const t=skyModel.songs[i];
  const weekly=skyModel.songs===homeSongs && i===homeStar;
  const plays=weekly?3:t.plays;
  const reason=weekly?'Most played this week':i!==0?'You picked this':
    skyModel.songs===sampleSongs?'Daily mix':'In your library';
  return `<button class="song-tag" data-do="play-song" data-value="${i}"
    title="Play ${escapeText(t.name)} · ${duration(t.length)}">
    <strong>${escapeText(t.name)}</strong>
    <span class="tag-artist">${escapeText(t.artist)}</span>
    <span class="tag-details">[ ${reason} ] ${plays.toLocaleString('en-US')} ${plays===1?'play':'plays'}</span>
  </button>`;
}

function mapReadout(v) {
  const t=skyModel.songs[v.tag];
  const coords=skyModel.points[v.tag].map(n=>(n<0?'':'+')+n.toFixed(3)).join(' ');
  const colour=mapColours(skyModel,v.palette)[t.genre];
  return `<div><dt>Following</dt><dd class="cut">${escapeText(t.name)}</dd></div>
    <div><dt>Map</dt><dd>${coords}</dd></div>
    <div><dt>Genre</dt><dd class="cut"><i style="background:${colour}"></i>${escapeText(skyModel.groups[t.genre].name)}</dd></div>
    <div><dt>Year</dt><dd>${t.year||'Undated'}</dd></div>`;
}

function mapFacts(list,count,albums,byYear) {
  // A quiet echo of the original home log, using only this library's data.
  const lines=[['atlas',libraryName()],['library',`${count} songs / ${albums} albums`],
    ['render',`${count} of ${skyModel.songs.length.toLocaleString('en-US')} songs`]];
  const totals=new Map();
  for (const t of list) {
    const group=byYear?(t.year?Math.floor(t.year/10)*10+'s':'Undated'):skyModel.groups[t.genre].name;
    totals.set(group,(totals.get(group)||0)+1);
  }
  for (const [key,num] of [...totals].sort().slice(0,10)) {
    lines.push([byYear?'orbit':'genre',key+' / '+num.toLocaleString('en-US')]);
  }
  return lines.map(([label,text])=>`<div><b>${label}</b>${escapeText(text)}</div>`).join('');
}

function explore(v) {
  v={...v,...mapSelection(v)};
  const colours=mapColours(skyModel,v.palette);
  const byYear=v.pair==='10',list=songsInView(v);
  const count=list.length.toLocaleString('en-US');
  const albums=new Set(list.map(t=>t.albumKey??t.artist+' / '+t.album)).size;
  const artists=new Set(list.map(t=>t.artist)).size;
  const families=new Set(list.map(t=>t.genre)).size;
  const hours=list.reduce((n,t)=>n+t.length,0)/3600;
  const tracksInMix=dailyMix(v).length;
  const amount=(n,name)=>n.toLocaleString('en-US')+' '+name+(n===1?'':'s');
  const reduced=window.matchMedia?.('(prefers-reduced-motion: reduce)').matches;
  const motion=reduced?'Reduced motion is on':v.motion?'Pause map motion':'Resume map motion';
  return `<div class="sky">
    <canvas tabindex="0" aria-label="${count} songs, ${byYear?'oldest at the centre':'grouped by sound'}. Drag or use arrows to rotate. Hold Shift to pan. Scroll or press plus and minus to zoom. Zero resets the view. Enter plays the selection."></canvas>
    <span class="hover-song" hidden></span>
    <div class="map-log" aria-hidden="true">${mapFacts(list,count,albums,byYear)}</div>
    ${v.labels?`<dl class="map-readout">${mapReadout(v)}</dl>${selectedSong(v.tag)}`:''}
    <div class="mix-title">
      ${byYear?`<div class="song-count${count.includes(',')?' separated':''}" style="--digits:${count.length}">${count}</div>
        <div class="song-unit">${list.length===1?'Song':'Songs'}</div>`:
        '<div class="song-unit">Every dot is a song</div>'}
      <button class="library-stats" data-do="library-list" title="Browse songs in this view">
        ${byYear?`${amount(albums,'album')} <b>/</b> ${amount(artists,'artist')} <b>/</b> ${amount(families,'genre')} <b>/</b> ${hours>=1?amount(Math.round(hours),'hour'):listeningTime(list)}`:
          `${count} songs <b>/</b> ${amount(families,'genre')} <b>/</b> Grouped by sound`}
      </button>
      <span class="map-key">${byYear?(v.ordered?'One orbit per year':'Orbits by decade')+', oldest at the centre':'Drag to turn / Shift-drag to pan / Scroll to zoom'}</span>
    </div>
    <div class="map-tools">
      <div class="mix-buttons">
        ${mixButton(v)}
        ${iconButton('shuffle','shuffle','Shuffle mix',16)}
        <button class="mix-list" data-do="mix-list" title="Browse the Daily Mix" aria-label="Browse the Daily Mix"><span>${tracksInMix} ${tracksInMix===1?'song':'songs'}</span>${icon('right',13)}</button>
      </div>
      <div class="zoom-buttons">
        <details class="choices legend">
          <summary title="Filter by genre" aria-label="Filter by genre">${icon('sliders',15)}
            <span class="cut">${v.genre<0?'All genres':escapeText(skyModel.groups[v.genre].name)}</span>${icon('down',13)}</summary>
          <div>
            <button data-do="genre" data-value="-1" aria-pressed="${v.genre===-1}">All genres <small>${skyModel.songs.length.toLocaleString('en-US')}</small></button>
            ${skyModel.groups.map(({name,genre:i,indices})=>!indices.length?'':`<button data-do="genre" data-value="${i}"
              aria-pressed="${v.genre===i}"><i style="background:${colours[i]}"></i><span class="cut">${escapeText(name)}</span>
              <small>${indices.length.toLocaleString('en-US')}</small></button>`).join('')}
          </div>
        </details>
        <div class="plot-mode">
          <button data-do="plot" data-value="10" aria-pressed="${byYear}" aria-label="Rings" title="Rings by decade">${icon('rings',17)}<span>Rings</span></button>
          <button data-do="plot" data-value="7" aria-pressed="${!byYear}" aria-label="Genres" title="Group by sound">${icon('groups',17)}<span>Genres</span></button>
        </div>
        ${byYear?`${iconButton('toggle','grid','Year grid',16,`data-value="ordered" aria-pressed="${v.ordered}"`)}
          ${iconButton('toggle','bookmark','Wishlist orbit · '+skyModel.wanted+' wanted',16,`data-value="wishlist" aria-pressed="${v.wishlist}" ${skyModel.wanted?'':'disabled'}`)}`:''}
        ${iconButton('toggle',v.motion&&!reduced?'pause':'play',motion,15,`data-value="motion" ${reduced?'disabled':''}`)}
        ${iconButton('out','minus','Zoom out',15)}
        ${iconButton('in','plus','Zoom in',15)}
        ${iconButton('center','target','Reset map position, tilt and zoom',17)}
      </div>
    </div>
  </div>`;
}

function drawIllustration(scene,v) {
  const canvas=scene.querySelector('.sky canvas');
  if (!canvas) return;
  const frozen=scene.hasAttribute('inert');
  if (!mapFrames.has(canvas) && !frozen) bindMap(canvas);
  const current=frozen?{...v,...mapSelection(v)}:v;
  drawMap(canvas,skyModel,current,frozen);
  scene.querySelector('[data-do=in]').disabled=current.zoom>=maxZoom;
  scene.querySelector('[data-do=out]').disabled=current.zoom<=minZoom;
}

function queueActions(t) {
  const title=escapeText(t.name);
  return `<span class="row-queue">
    <button data-do="song-next" data-value="${trackIndex.get(t)}" title="Play next" aria-label="Play ${title} next">
      ${icon('playNext',16)}<span>Next</span>
    </button>
    <button data-do="song-last" data-value="${trackIndex.get(t)}" title="Add to queue" aria-label="Add ${title} to queue">
      ${icon('plus',15)}<span>Add to queue</span>
    </button>
  </span>`;
}

function songRows(list, mode='record',times=[],offset=0) {
  const playlistRow = mode==='playlist';
  const showArt = ['queue','loved','session','mix','library'].includes(mode);
  return list.map((t,i) => `<div class="song-row ${player.track===t?'current':''}" data-mode="${mode}">
    <button data-do="track" data-mode="${mode}" data-value="${trackIndex.get(t)}" data-index="${i+offset}">
      <span class="number">${player.track===t && player.playing ? icon('play',13) : String(i+offset+1).padStart(2,'0')}</span>
      ${showArt?`<span class="row-art">${artwork(t)}</span>`:''}
      <span class="cut">${escapeText(t.name)}${showArt?`<small>${escapeText(t.artist)}</small>`:''}</span>
      ${playlistRow?`<span class="artist cut">${escapeText(t.artist)}</span>`:''}
      ${times[i]?`<span class="play-time">${times[i]}</span>`:''}
      <span class="length">${duration(t.length)}</span>
      ${playlistRow?`<span class="plays">${t.plays}</span>
        <span class="sample">FLAC ${t.format} <small>${t.rate} kbps</small></span>`:''}
    </button>
    ${mode==='record'?queueActions(t):''}
    ${['mix','library','loved'].includes(mode) && skyModel.index.has(t) ?
      iconButton('locate','target','Find '+escapeText(t.name)+' in Orbits',18,`data-value="${skyModel.index.get(t)}"`):''}
    ${loveButton(t)}
  </div>`).join('');
}

function albumShelf(key,items=records) {
  return `<div class="discography" style="--items:${items.length}" aria-label="Browse covers">
    ${items.map(r=>`<button data-do="record" data-value="${r.key}"
      aria-pressed="${r.key===key}" aria-label="${r.title}" title="${r.title} · ${r.year}">
      ${cover(r.key)}<span>${r.title}</span><small>${r.year}</small>
    </button>`).join('')}
  </div>`;
}

function albumsView(v) {
  const record = recordsByKey.get(v.record);
  const {title,artist,year,key,songs} = record;
  const index = records.indexOf(record);
  return `<div class="albums-layout">
    <div class="collection" data-shelf="${v.shelf}">
      <div class="rack-head">
        <div class="eyebrow">Albums <span>${String(index+1).padStart(2,'0')} / ${String(records.length).padStart(2,'0')}</span></div>
        ${iconButton('shelf',v.shelf==='grid'?'image':'grid',v.shelf==='grid'?'Highlight selected cover':'Show all covers',16)}
        ${iconButton('record-back','left','Previous album',17)}
        ${iconButton('record-next','right','Next album',17)}
      </div>
      ${v.shelf==='strip'?`<div class="sleeve">${cover(key)}</div>`:''}
      ${albumShelf(key)}
    </div>
    <div class="record">
      <div class="eyebrow"><i class="hatch"></i>
        <button data-do="artist" data-value="${artist}">${artist}</button> / ${year}</div>
      <h1>${title}</h1>
      <div class="byline">${summary(songs)}
        <div class="spacer"></div>
        ${iconButton('record-play','play','Play record',19)}
        ${iconButton('record-next-up','playNext','Play record next',20)}
        ${iconButton('record-last','playLast','Play record last',20)}
      </div>
      <div class="track-list">${songRows(songs)}</div>
    </div>
  </div>`;
}

function playlistView() {
  if (playlist.removed) return `<div class="empty"><h1>Playlist removed</h1>
    <button class="action" data-do="restore-playlist">Undo</button></div>`;
  const actions = [
    ['list-play','play','Play'],['list-next','playNext','Play Next'],['list-last','playLast','Play Last'],
    ['list-edit','edit','Edit'],['list-delete','trash','Delete'],
  ];
  return `<div class="list-layout">
    <div class="list-heading">
      ${playlist.art ? `<div class="sleeve">${playlist.art.startsWith('blob:')?
        `<img src="${playlist.art}" alt="">`:cover(playlist.art)}</div>` : ''}
      <div class="list-facts">
        <div class="eyebrow">${escapeText(playlist.folder)} / ${summary(december)}</div>
        <h1>${escapeText(playlist.name)}</h1>
        <div class="list-actions">${actions.map(([action,ico,label]) =>
          iconButton(action,ico,label,20)).join('')}</div>
      </div>
      <button class="action" data-do="queue">Queue (${player.upNext.length})</button>
    </div>
    <div class="track-list">
      <div class="row-head"><span>#</span><span>Title</span><span class="artist">Artist</span><span>Time</span>
        <span>Plays</span><span>Sample / Bitrate</span><span aria-label="Loved">${icon('heart',14)}</span></div>
      ${songRows(december,'playlist')}
    </div>
  </div>`;
}

function peopleView(v) {
  const {members,key} = artistProfiles[v.artist];
  return `<div class="people-layout">
    <div class="credits-poster">
      <div class="sleeve">${cover(key)}</div>
      <button class="eyebrow" data-do="screen" data-value="A4">${icon('back',16)}${v.artist}</button>
    </div>
    <div>
      <div class="eyebrow"><i class="hatch"></i>People / ${v.artist}</div>
      <h1>Credits</h1>
      <div class="cast">${members.map(([name,role],i)=>`<button data-do="person" data-value="${i}">
        <small>0${i+1}</small><span>${name}</span><small>${role}</small>${icon('external',16)}</button>`).join('')}</div>
    </div>
  </div>`;
}

const menuGroups = [
  ['Listen', [
    ['screen','A2','Orbits','rings'], ['screen','A3','Now playing','play'], ['queue','','Queue','queue'],
    ['format','','Audio controls','sliders'], ['screen','A7','History','history'], ['stats','','Stats','bars'],
  ]],
  ['Library', [
    ['screen','A5','Albums','disc'], ['screen','songs','Songs','queue'], ['screen','A4','Artists','artist'], ['screen','playlist','Playlists','music'],
    ['loved','','Loved','heart'], ['screen','A8','People & credits','link'], ['connections','','Connections','network'],
  ]],
  ['Manage', [
    ['tool','wishlist','Wishlist','bookmark'], ['tool','soulseek','Soulseek','search'],
    ['tool','inbox','Inbox','inbox'], ['tool','doctor','Library Doctor','tools'],
  ]],
];

function menuView() {
  return `<div class="menu-layout">
    <label class="search-input">${icon('search',23)}<input type="search" placeholder="Search songs, artists and albums" aria-label="Search demo library" data-filter></label>
    <div class="menu-grid">${menuGroups.map(([heading,items])=>`<div>
      <div class="eyebrow">${heading}</div>
      ${items.map(([action,value,name,ico])=>`<button data-do="${action}" data-value="${value}">${icon(ico,17)}${name}${icon('right',14)}</button>`).join('')}
    </div>`).join('')}</div>
    <div class="results" hidden></div>
  </div>`;
}

const screens = {
  A2:explore, A3:nowView, A4:artistView, A5:albumsView, songs:songsView, playlist:playlistView,
  A7:historyView, A8:peopleView, A9:menuView,
};

function backdrop(v) {
  if (v.id==='A3') return artwork(player.track);
  if (v.id==='A7' && v.pair==='8') return cover(week[v.day].sessions[v.session].record.key);
  if (v.id==='A5' && v.pair==='1') return cover(v.record);
  if (v.id==='playlist' && v.pair==='1' && playlist.art && !playlist.removed) {
    return playlist.art.startsWith('blob:')?`<img src="${playlist.art}" alt="">`:cover(playlist.art);
  }
  return '';
}

function sceneView(v, compare = false) {
  const nav = [
    ['A2','Orbits'],['A5','Albums'],['songs','Songs'],['A4','Artists'],['playlist','Playlists'],['A7','History'],
  ];
  const selected = v.id==='A8'?'A4':v.id;
  const light = backdrop(v);
  return `<div class="scene ${v.player?'with-player':''}" data-id="${v.id}" data-pair="${v.pair}"
    style="--type:${v.type/100};--glow:${v.glow/100};--spacing:${v.spacing/100}"
    ${compare?'inert':''}>
    ${light?`<div class="ambient">${light}</div>`:''}
    <div class="scene-nav">
      <div class="identity">
        ${iconButton('screen',v.id==='A9'?'close':'menu',v.id==='A9'?'Close menu':'Browse and search',19,'data-value="A9"')}
        <button class="home-name" data-do="screen" data-value="A2" aria-label="ATLAS home">ATLAS</button>
      </div>
      <nav aria-label="Desktop">
        ${nav.map(([key,label]) => `<button data-do="screen" data-value="${key}" aria-pressed="${selected===key}">${label}</button>`).join('')}
      </nav>
      <div class="utilities">
        ${iconButton('find','search','Search library',18)}
        ${iconButton('expand',expanded?'shrink':'expand',expanded?'Exit preview':'Expand preview',17)}
      </div>
    </div>
    <div class="scene-body">${screens[v.id](v)}</div>
    ${v.player?playerBar(v.id):''}
  </div>`;
}
