'use strict';

function artistDialog() {
  const p = artistProfiles[view.artist];
  pop(view.artist,`<p>Try a cover and a name treatment. Files stay in this window until you close or reload it.</p>
    <div class="edit-items">
      <button data-do="artist-cover">${icon('image')}Choose cover</button>
      ${p.cover?`<button data-do="reset-cover">${icon('reset')}Use sample artwork</button>`:''}
      <button data-do="artist-font">${icon('upload')}Choose a font</button>
      ${p.font?`<button data-do="reset-font">${icon('reset')}Use sample lettering</button>`:''}
    </div>
    <div class="segment">
      ${[['artist','Artist font'],['house','House font']].map(([key,name])=>
        `<button data-do="lettering" data-value="${key}" aria-pressed="${view.lettering===key}">${name}</button>`).join('')}
    </div>`);
}

function setArtistImage(p,url) {
  if (p.cover) URL.revokeObjectURL(p.cover);
  p.cover=url;
  dialog.close();
  renderPreview();
}

function setArtistFont(p,face) {
  if (p.font) document.fonts.delete(p.font);
  if (face) document.fonts.add(face);
  p.font=face;
  p.lettering='artist';
  view.lettering='artist';
  dialog.close();
  renderPreview();
}
function chooseFont() {
  const name=view.artist;
  const input=document.createElement('input');
  input.type='file';
  input.accept='.woff,.woff2,.ttf,.otf';
  input.onchange=async()=>{
    const file=input.files[0];
    if (!file) return;
    try {
      if (file.size>16*1024*1024) throw Error();
      const face=new FontFace('Artist'+artistNames.indexOf(name),await file.arrayBuffer());
      await face.load();
      if (view.id==='A4' && view.artist===name) setArtistFont(artistProfiles[name],face);
    } catch {
      pop('Font unavailable','<p>Choose a valid WOFF, WOFF2, TTF or OTF file up to 16 MB.</p>');
    }
  };
  input.click();
}

function lovedDialog() {
  pop('Loved tracks',`<div class="queue-scroll">${songRows([...player.loved],'loved') ||
    '<p>Tap a heart in the player or a track list to add a song here.</p>'}</div>`,'queue-dialog loved-dialog');
}
function personDialog(artist,i) {
  const [name,role]=artistProfiles[artist].members[i];
  pop(name,`<p>${role} · ${artist}</p>
    <div class="edit-items"><button data-do="artist" data-value="${artist}">${icon('artist')}${artist}</button>
    <button data-do="connections">${icon('link')}Band connections</button></div>`);
}
function connectionsDialog() {
  const name = view.artist || drafts.get('A4')?.artist || 'Radiohead';
  pop('Connections',`<p>Played together in ${name}</p>
    <div class="edit-items">${artistProfiles[name].members.map(([person,role],i)=>
      `<button data-do="person" data-artist="${name}" data-value="${i}">${icon('link')}${person}<small>${role}</small></button>`
    ).join('')}</div>
    <div class="button-row"><button class="secondary" data-do="credits" data-value="${name}">View credits ${icon('arrow',15)}</button></div>`);
}

// A timing study with invented lines, independent of the selected recording.
const timingLines = ['Inside a quiet room','A needle finds the groove','The outline of a sound','And every circle turns'];
function lyricsDialog() {
  pop('Lyrics',`<p>Timing sample · Original test lines</p>
    <div class="timing">${timingLines.map((line,i)=>`<button data-do="cue" data-value="${i}">${line}</button>`).join('')}</div>
    <div class="button-row"><span class="elapsed"></span>
    <button class="secondary" data-do="lyric-play">${player.playing?'Pause':'Play'} sample</button></div>`,'lyrics-dialog');
  syncClock();
}
function syncPanels() {
  if (!dialog.open || !dialog.classList.contains('lyrics-dialog')) return;
  const line=Math.floor(player.seconds/4)%timingLines.length;
  for (const b of $$('[data-do=cue]',dialog)) b.setAttribute('aria-pressed',line===Number(b.dataset.value));
  $('.elapsed',dialog).textContent=duration(player.seconds);
  $('[data-do=lyric-play]',dialog).textContent=(player.playing?'Pause':'Play')+' sample';
}

// These panels establish where the remaining web tools live. They never
// contact a service or mutate the real library.
const management = {
  wishlist: {name:'Wishlist',title:'Waiting for a release', detail:'A Moon Shaped Pool · Radiohead',
    facts:[['Status','On hold'],['Release','2016'],['Tracks','11']],
    next:'soulseek',action:'See sample search'},
  soulseek: {name:'Soulseek',title:'Search results',detail:'A Moon Shaped Pool · Radiohead',
    facts:[['Format','FLAC 16/44.1'],['Files','11 of 11'],['Size','312 MB']],
    next:'inbox',action:'Preview in Inbox'},
  inbox: {name:'Inbox',title:'Review a match',detail:'A Moon Shaped Pool · Radiohead',
    facts:[['Tracks matched','11 of 11'],['Artwork','Found'],['Ready for review','1 release']],
    next:'doctor',action:'Open Library Doctor'},
  doctor: {name:'Library Doctor',title:'Review an issue',detail:'In Rainbows · Radiohead',
    facts:[['Issue','Missing credits'],['Tracks affected','2 of 10'],['Suggestion','Check release data']],
    next:'wishlist',action:'Review wishlist'},
};
function toolDialog(key) {
  const t=management[key];
  pop(t.name,`<div class="eyebrow">Layout preview / Sample data</div>
    <h3>${t.title}</h3><p>${t.detail}</p>
    <div class="facts">${t.facts.map(([name,value])=>`<div>${name}<span>${value}</span></div>`).join('')}</div>
    <div class="button-row"><button class="secondary" data-do="tool" data-value="${t.next}">${t.action} ${icon('arrow',15)}</button></div>`,'management');
}
