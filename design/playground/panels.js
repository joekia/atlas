'use strict';

function artistDialog() {
  const p = artistProfiles[view.artist];
  const slots=[['cover','Profile picture','artist'],['background','Background','image'],
    ['logo','Wordmark','upload'],['font','Typeface','upload']];
  pop(view.artist,`<p>Artwork & type · Choose files for this artist. They stay in this window until you reload or close it.</p>
    <div class="edit-items artist-choices">
      ${slots.map(([id,name,ico])=>`<div>
        <button data-do="artist-${id}">${icon(ico)}${name}<small>${p[id]?'Replace':'Choose'}</small></button>
        ${p[id]?iconButton('restore-art','reset','Reset '+name.toLowerCase(),17,`data-value="${id}"`):''}
      </div>`).join('')}
    </div>
    <div class="segment artist-lettering">
      ${[['artist','Wordmark'],['font','Typeface'],['house','House type']].map(([key,name])=>
        `<button data-do="lettering" data-value="${key}" aria-pressed="${view.lettering===key}">${name}</button>`).join('')}
    </div>
    <p class="artist-credit">${p.id==='radiohead'?
      'Stage photo · Radiohead New Jersey 2012 by haiderzs, CC BY 2.0. Cropped and shaded.':
      catalogImage(p.id)?'':'Cover · Portal (The Otherside), from the ATLAS reference sheet.'}
      ${catalogImage(p.id)?'Catalog artwork · Apple Music.':''}</p>`);
}

function setArtistImage(p,slot,url) {
  if (p[slot]) URL.revokeObjectURL(p[slot]);
  p[slot]=url;
  if (slot==='logo') view.lettering=p.lettering='artist';
  dialog.close();
  renderPreview();
}

function setArtistFont(p,face) {
  if (p.font) document.fonts.delete(p.font);
  if (face) document.fonts.add(face);
  p.font=face;
  view.lettering=p.lettering=face?'font':'artist';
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
  const artists=artistNames.filter(name=>artistProfiles[name].loved);
  pop('Loved',`${artists.length?`<div class="queue-title">Artists</div><div class="edit-items loved-artists">
      ${artists.map(name=>`<button data-do="artist" data-value="${name}">
        <span class="portrait">${portrait(artistProfiles[name])}</span>${name}${icon('right',15)}</button>`).join('')}
    </div>`:''}
    <div class="queue-title">Tracks</div>
    <div class="queue-scroll">${songRows([...player.loved],'loved') ||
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

// These panels establish where the remaining web tools live. They never
// contact a service or mutate the real library.
const management = {
  wishlist: {name:'Wishlist',title:'Waiting for a release', detail:'OKNOTOK 1997 2017 · Radiohead',
    facts:[['Status','On hold'],['Release','2017'],['Tracks','23']],
    next:'soulseek',action:'See sample search'},
  soulseek: {name:'Soulseek',title:'Search results',detail:'OKNOTOK 1997 2017 · Radiohead',
    facts:[['Format','FLAC 16/44.1'],['Files','23 of 23'],['Size','625 MB']],
    next:'inbox',action:'Preview in Inbox'},
  inbox: {name:'Inbox',title:'Review a match',detail:'OKNOTOK 1997 2017 · Radiohead',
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
