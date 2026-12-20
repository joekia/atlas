'use strict';

// Only sort and column choices belong in a saved design. A query and
// position describe this particular library and stay in this window.
const songBrowser={query:'',page:0};
const songsPerPage=100;
const songOrders={title:'A to Z',artist:'By artist',album:'By album',plays:'Most played',year:'Release year',newest:'Added last'};
const songFields={
  genre:['Genres','Genre',112,t=>t.familyName||genres[t.genre]],
  tempo:['BPM and key','BPM / key',88,t=>[t.bpm,t.musicalKey].filter(Boolean).join(' / ')],
  rate:['Sample rate and bitrate','Format / kbps',140,t=>[t.format,t.rate].filter(Boolean).join(' · ')],
  plays:['Plays','Plays',57,t=>t.plays],
  year:['Year','Year',57,t=>t.year||''],
  loved:['Loved'],
};
const songCollator=new Intl.Collator('en',{numeric:true,sensitivity:'base'});
function songPage(v,query=songBrowser.query,page=songBrowser.page) {
  const q=query.trim().toLowerCase();
  const all=skyModel.songs;
  const filtered=q?all.filter(t=>[t.name,t.artist,t.album].some(s=>s.toLowerCase().includes(q))):all.slice();
  const cmp=songCollator.compare;
  const sort={
    title:()=>0, artist:(a,b)=>cmp(a.artist,b.artist), album:(a,b)=>cmp(a.album,b.album),
    plays:(a,b)=>b.plays-a.plays, year:(a,b)=>b.year-a.year, newest:(a,b)=>(b.added||0)-(a.added||0),
  }[v.order];
  filtered.sort((a,b)=>sort(a,b)||cmp(a.name,b.name)||cmp(a.artist,b.artist));
  const pages=Math.ceil(filtered.length/songsPerPage);
  const offset=clamp(page,0,Math.max(0,pages-1))*songsPerPage;
  return {offset,pages,total:filtered.length,items:filtered.slice(offset,offset+songsPerPage)};
}

function songsView(v) {
  const choices=(group,options)=>`<details class="choices song-${group}">
    <summary>${group==='sort'?songOrders[v.order]:'Show'}${icon('down',14)}</summary>
    <div>${Object.entries(options).map(([key,name])=>{
      const selected=group==='sort'?v.order===key:v.columns.includes(key);
      const missing=key==='newest'&&!skyModel.songs.some(t=>t.added);
      return `<button data-do="songs-${group}" data-value="${key}" aria-pressed="${selected}"
        ${missing?'disabled title="This library has no dates added"':''}>
        ${name}${selected?icon('check',14):''}</button>`;
    }).join('')}</div></details>`;
  return `<div class="songs-view">
    <div class="songs-heading">
      <h1>Songs</h1><span class="eyebrow">${skyModel.songs.length.toLocaleString('en-US')} in library</span>
      <label class="search-input">${icon('search',17)}<input type="search" data-song-query aria-label="Filter all songs"
        placeholder="Song, artist or album" value="${escapeText(songBrowser.query)}"></label>
      ${choices('sort',songOrders)}
      ${choices('columns',Object.fromEntries(Object.entries(songFields).map(([key,[label]])=>[key,label])))}
    </div>
    <div class="songs-results">${songResults(v)}</div>
  </div>`;
}

function songResults(v) {
  const {items,offset,pages,total}=songPage(v);
  const active=Object.keys(songFields).filter(k=>k!=='loved'&&v.columns.includes(k));
  const loved=v.columns.includes('loved');
  const format=n=>n.toLocaleString('en-US');
  const page=offset/songsPerPage;
  const row=(t,i)=>{
    const index=trackIndex.get(t);
    const title=[t.name,t.artist,t.album].map(escapeText);
    const meta=active.map(k=>escapeText(songFields[k][3](t)??''));
    return `<div class="song-row ${player.track===t?'current':''}" data-mode="songs">
      <button data-do="track" data-mode="songs" data-index="${i}" data-value="${index}" data-number="${offset+i+1}"
        title="${title.join(' · ')}">
        <span class="number">${player.track===t&&player.playing?icon('play',13):String(offset+i+1).padStart(2,'0')}</span>
        <span class="cut">${title[0]}<small>${title.slice(1).join(' · ')}</small>
          ${active.length?`<small class="narrow-meta">${active.map((k,j)=>meta[j]?songFields[k][1]+' '+meta[j]:'').filter(Boolean).join(' · ')}</small>`:''}
        </span>
        <span class="cut song-performer">${title[1]}</span><span class="cut song-release">${title[2]}</span>
        ${meta.map(val=>`<span class="song-meta">${val||'—'}</span>`).join('')}
        <span class="length">${duration(t.length)}</span>
      </button>
      ${iconButton('locate','target','Find '+title[0]+' in Orbits',17,`data-value="${skyModel.index.get(t)}"`)}
      ${loveButton(t)}
    </div>`;
  };
  const widths=active.map(k=>songFields[k][2]+10);
  return `<div class="song-scroll">
    <div class="song-table ${loved?'with-hearts':''}" style="--columns:${widths.map(n=>n-10+'px').join(' ')||' '};--extra:${widths.reduce((n,x)=>n+x,0)}px">
      <div class="song-titles">
        <span class="number">#</span><span>Title</span><span class="song-performer">Artist</span><span class="song-release">Album</span>
        ${active.map(k=>`<span class="song-meta">${songFields[k][1]}</span>`).join('')}<span class="length">Time</span>
      </div>
      ${items.map(row).join('')}
    </div>
    ${items.length?'':'<p class="no-songs">No matches. Try another song, artist or album.</p>'}
  </div>
  <div class="song-pagination">
    <span role="status">${items.length?`${format(offset+1)}–${format(offset+items.length)} of ${format(total)}`:'0 songs'}</span>
    ${iconButton('songs-go','left','Previous page',17,`data-value="${page-1}" ${page?'':'disabled'}`)}
    <select aria-label="Songs page" data-song-jump ${pages>1?'':'disabled'}>
      ${Array.from({length:pages||1},(_,i)=>`<option value="${i}" ${i===page?'selected':''}>${i+1} / ${pages||1}</option>`).join('')}
    </select>
    ${iconButton('songs-go','right','Next page',17,`data-value="${page+1}" ${page+1<pages?'':'disabled'}`)}
  </div>`;
}

function refreshSongs() {
  for (const el of $$('.songs-results',preview)) {
    el.innerHTML=songResults(el.closest('.baseline')?comparison.view:view);
  }
}

function browseSongs(action,button) {
  const key=button.dataset.value;
  if (action==='songs-columns') {
    const active=!view.columns.includes(key);
    view.columns=active?[...view.columns,key]:view.columns.filter(k=>k!==key);
    button.setAttribute('aria-pressed',active);
    if (active) button.insertAdjacentHTML('beforeend',icon('check',14));
    else $('svg',button).remove();
    const list=$('.song-scroll',button.closest('.songs-view'));
    const top=list.scrollTop;
    refreshSongs();
    $('.song-scroll',preview).scrollTop=top;
    return;
  }
  if (action==='songs-sort') {
    view.order=key;
    const menu=button.closest('details');
    menu.open=false;
    $('summary',menu).innerHTML=songOrders[key]+icon('down',14);
    for (const item of $$('button',menu)) {
      item.setAttribute('aria-pressed',item===button);
      $('svg',item)?.remove();
    }
    button.insertAdjacentHTML('beforeend',icon('check',14));
    $('summary',menu).focus();
  }
  const go=action==='songs-go';
  const forward=go&&Number(key)>songBrowser.page;
  const focus=go&&button.matches(':focus-visible');
  songBrowser.page=go?Number(key):0;
  refreshSongs();
  if (focus) {
    const options=$$('[data-do=songs-go]:enabled',preview);
    options[forward?options.length-1:0]?.focus({preventScroll:true});
  }
}
