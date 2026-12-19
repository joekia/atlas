'use strict';

// Archive codes persist in saved views, even when the desktop design and
// navigation have moved on. Pairings here are a curated subset of the board.
const directions = {
  A2: {name:'Orbits', pairs:['10','7'], sources:['A2a','A2b','A1b','A3a'], description:'Every song on decade rings or in a 3D sound map.'},
  A5: {name:'Albums', pairs:['1','3'], sources:['A5a','1a','3b'], description:'Browse releases without leaving the shelf.'},
  songs: {name:'Songs', pairs:['3','4'], sources:['A5a','3c','4a'], description:'Search and sort the whole library.'},
  A4: {name:'Artists', pairs:['5','2','9'], sources:['5a','2b','9b'], description:'Artist artwork, wordmarks and a discography.'},
  playlist: {name:'Playlists', pairs:['3','1'], sources:['A5b','3c','4a'], description:'One edit menu and a ruled list.'},
  A7: {name:'History', pairs:['8','11'], sources:['8b','11d'], description:'One mark per song, grouped by day.'},
  A3: {name:'Now playing', pairs:['3','1','2'], sources:['A3d','1a','2a'], description:'The cover, timed lyrics and signal readout.'},
  A8: {name:'Credits', pairs:['2','3'], sources:['2a','3a'], description:'A compact list of people and roles.'},
  A9: {name:'Browse & search', pairs:['3','4'], sources:['A9d','4b'], description:'All of ATLAS behind one menu.'},
};
const baseNames = {A2:'Orbits · 1', A5:'Cover and track list · 2'};
function pairOptions(id) { return directions[id].pairs; }
function preset(id,pair=pairOptions(id)[0]) {
  const v = {
    id,pair,palette:'genre',paper:false,density:78,glow:54,type:100,
    spacing:100,labels:true,player:true,zoom:1,rotation:0,genre:-1,tag:0,
  };
  // Values from the two exported studies. Keep the legacy genre key and
  // paper:false for round trips. Density and glow no longer drive Orbits.
  if (id==='A2') Object.assign(v,{density:100,glow:57,type:95,ordered:false,wishlist:false,motion:true,...homeCamera(pair)});
  if (id==='A5') Object.assign(v,{glow:17,type:85,spacing:105,record:'rainbows',shelf:'grid'});
  if (id==='songs') Object.assign(v,{order:'title',columns:['plays','year','loved']});
  if (id==='playlist') Object.assign(v,{glow:17,type:85,spacing:105});
  if (id==='A7') Object.assign(v,{day:6,session:0,glow:12});
  if (id==='A4'||id==='A8') Object.assign(v,{artist:'Radiohead',lettering:'artist'});
  return v;
}

function startingPoint(id) {
  const v=preset(id);
  if (id==='A5') v.shelf='strip';
  return v;
}

// The web picture archive is independent from the active desktop directions.
const webCues = {
  A1b:['Genre groups','Explore the library by sound in three dimensions.','A2'],
  A2b:['Decade rings','One dot per song, oldest at the centre.','A2'],
  A3d:['Song facts','Use small annotations for source and playback.','A3'],
  A5a:['Cover and track list','Light from the sleeve falls across a shared shelf.','A5'],
  A9d:['Top line','One line for navigation, menu and search.','A9'],
};
function studyForSource(key) {
  if (Object.hasOwn(webCues,key)) return webCues[key][2];
  if (key==='A1'||key==='A9') return;
  const group = pictures.get(key)?.theme.id || key;
  if (['A2','A3','A5'].includes(group)) return group;
  if (!inspirations.some(t=>t.id===group)) return;
  if (pairOptions(view.id).includes(group)) return view.id;
  return Object.keys(directions).find(id=>pairOptions(id).includes(group));
}


// Each item in the ATLAS web menu has a desktop destination. Keep the real
// integration boundary visible while reviewing the sample interactions.
const coverage = [
  ['Home', 'Orbits', 'Whole library, Daily Mix and player', 'New releases, alerts and recent activity', 'A2'],
  ['Explore', 'Rings / Genres', 'Rotate, pan, zoom and filter an offline library', 'Live library sync and tempo filters', 'A2'],
  ['Library', 'Albums / Songs', 'Browse covers or search, sort and play the full library', 'Release types, library filters and metadata', 'A5'],
  ['Playlists', 'Playlists', 'Artwork, edit menu and queue order', 'Synced folders, imports and missing songs', 'playlist'],
  ['People', 'Artists / Credits', 'Artwork, lettering and roles', 'Artist profiles, fonts and full credits', 'A4'],
  ['Connections', 'People & credits', 'Follow band members', 'Shared recording and production links', 'connections'],
  ['Lyrics', 'Now playing', 'Follow or seek timed lines', 'Library lyrics and device timing', 'A3'],
  ['History', 'History', 'Search a week and replay sessions', 'Complete listening history and date ranges', 'A7'],
  ['Stats', 'History / Stats', 'Open ranked releases', 'Listening trends, periods and breakdowns', 'stats'],
  ['Wishlist', 'Manage / Wishlist', 'Preview an item on hold', 'Additions, holds and fulfilment', 'wishlist'],
  ['Soulseek', 'Manage / Soulseek', 'Preview a search result', 'Search, transfers and download status', 'soulseek'],
  ['Inbox', 'Manage / Inbox', 'Inspect a sample match', 'Matching, review, import and recovery', 'inbox'],
  ['Doctor', 'Manage / Library Doctor', 'Preview a credit issue', 'Findings, corrections and undo', 'doctor'],
];
function coverageDialog() {
  pop('Desktop feature map',`<p>All 13 destinations in the web menu have a place in this design. Select a row to try it with sample data.</p>
    <div class="coverage">
      <div class="eyebrow"><span>Web</span><span>Desktop preview</span><span>Verify in the app</span></div>
      ${coverage.map(([web,desktop,now,later,key])=>`<button data-do="visit" data-value="${key}">
        <span>${web}</span><span><strong>${desktop}</strong><small>${now}</small></span>
        <span>${later}</span>${icon('arrow',15)}
      </button>`).join('')}
    </div>`,'scope-dialog');
}

function visitFeature(key) {
  comparison=null;
  if (Object.hasOwn(screens,key)) return goScreen(key);
  if (key==='stats') { goScreen('A7'); statsDialog(); }
  else if (key==='connections') { goScreen('A8'); connectionsDialog(); }
  else { goScreen('A9'); toolDialog(key); }
}
