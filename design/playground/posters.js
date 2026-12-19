'use strict';

// Keep the profile picture, wide backdrop and lettering independent. The
// portable file may supply catalog art. Local trials take priority per artist.
const artistProfiles = {
  Radiohead: {id:'radiohead',place:'Oxford, UK',key:'kid',backdrop:'radiohead',face:'dots',members:[
    ['Thom Yorke','Vocals, guitar'], ['Jonny Greenwood','Guitar, keyboards'],
    ['Colin Greenwood','Bass'], ['Philip Selway','Drums'], ['Ed O’Brien','Guitar, vocals'],
  ]},
  'Balu Brigada': {id:'balu',place:'Auckland, NZ',key:'portal',face:'serif',members:[
    ['Henry Beasley','Vocals, guitar'], ['Pierre Beasley','Vocals, bass'],
  ]},
};
const artistNames = Object.keys(artistProfiles);

function portrait(p) {
  const src=p.cover || catalogImage(p.id);
  return src ? `<img src="${src}" alt="">` : cover(p.key);
}

function wordmark(v,p) {
  if (v.lettering==='artist') {
    const logo=p.logo || catalogImage(p.id+'-logo','png');
    if (logo) return `<h1 class="wordmark"><img src="${logo}" alt="${v.artist}"></h1>`;
    // Radiohead's public artist portrait is itself the three-line mark.
    const stack=p.id==='radiohead' && catalogImage(p.id);
    if (stack) return `<h1 class="stacked-mark"><img src="${stack}" alt="${v.artist}"></h1>`;
    if (p.id==='radiohead') return `<h1 class="block-mark" aria-label="Radiohead">RAD<br>IOH<br>EAD</h1>`;
    return `<h1 class="wide-mark">${v.artist}</h1>`;
  }
  const face=v.lettering==='house'?'house':p.font?'custom':p.face;
  return `<h1 data-face="${face}" style="--artist-font:Artist${artistNames.indexOf(v.artist)}">${v.artist}</h1>`;
}

function artistView(v) {
  const p=artistProfiles[v.artist];
  const releases=records.filter(r=>r.artist===v.artist).sort((a,b)=>b.year-a.year);
  const backdrop=p.background || (p.backdrop ? asset('artwork/'+p.backdrop+'.webp') : catalogImage(p.id));
  const useSleeve=!backdrop || (v.pair==='2' && !p.background);
  return `<div class="artist-layout" data-artist="${p.id}">
    <div class="artist-banner">
      <div class="artist-art ${useSleeve?'art-sleeve':''}">
        ${useSleeve ? cover(p.key) : `<img src="${backdrop}" alt="" ${p.background?'class="custom"':''}>`}
      </div>
      <div class="artist-top">
        ${artistNames.map(name=>`<button data-do="artist" data-value="${name}" aria-pressed="${v.artist===name}">
          <span class="portrait">${portrait(artistProfiles[name])}</span>${name}</button>`).join('')}
      </div>
      ${wordmark(v,p)}
      <div class="artist-actions">
        ${iconButton('customise','more','Artwork & type',21)}
        ${iconButton('artist-play','play','Play '+v.artist,25)}
        ${iconButton('love-artist','heart','Loved · '+v.artist,21,`aria-pressed="${!!p.loved}"`)}
      </div>
    </div>
    <div class="releases">
      <div class="release-heading">
        <h2>${releases.length===1?'Featured release':'Studio albums'}</h2>
        <span class="spacer"></span>
        <span class="place">${p.place}</span>
        <button data-do="credits" data-value="${v.artist}">${icon('link',15)}Credits${icon('right',14)}</button>
      </div>
      ${releases.length===1?`<div class="highlight">
        <button class="release-feature" data-do="record" data-value="${releases[0].key}">
          <span class="sleeve">${cover(releases[0].key)}</span>
          <span><strong>${releases[0].title}</strong><small>${releases[0].year} · ${releases[0].songs.length} tracks</small></span>
        </button>
        <div class="top-tracks">${songRows(releases[0].songs.slice(0,3),'highlight')}</div>
      </div>`:albumShelf(null,releases)}
    </div>
  </div>`;
}
