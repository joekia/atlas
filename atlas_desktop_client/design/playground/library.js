'use strict';

// Keep the original album, playlist and mix objects at the start of the
// demo. A private review can supply additional named tracks. Standalone
// checkouts use numbered test records, clearly labelled as sample data.
function sampleLibrary(size=4348) {
  const songs=examples.slice(0,size);
  if (packed.sample) {
    for (const [name,artist,album,year,genre,length] of packed.sample) {
      songs.push({name,artist,album,year,genre,length});
    }
  } else {
    const random=randomSource('ATLAS library');
    const families=[0,0,0,0,0,0,0,1,1,1,1,2,2,3,3,4,5,6,7,8];
    for (let album=1;songs.length<size;album++) {
      const artist='Sample artist '+(1+(album-1)%300);
      const genre=families[Math.floor(random()*families.length)];
      const year=2025-Math.floor(66*random()**1.8);
      for (let j=0;j<13 && songs.length<size;j++) {
        songs.push({artist,genre,year,album:'Study '+album,name:'Demo song '+(songs.length+1),
          length:100+Math.floor(random()*200)});
      }
    }
  }
  const plays=randomSource('Sample plays');
  for (const t of songs) t.plays??=Math.floor(180*plays()**3);
  return songs;
}

// The web app's lib.json and /api/lib use positional album and track rows.
// Read the fields used by Orbits and Songs. Ignore all account, path, image,
// listen history and service fields. A repeated title can be another
// recording, but a repeated track key would draw the same song twice.
function snapshotSongs(data) {
  if (!Array.isArray(data?.albums)||!Array.isArray(data.tracks)||!data.tracks.length) throw Error();
  const albums=new Map(), keys=new Set();
  const text=value=>typeof value==='string'?value.trim().slice(0,300):'';
  const key=value=>typeof value==='string'?value.length>0:Number.isSafeInteger(value);
  for (const row of data.albums) {
    if (!Array.isArray(row)||!key(row[0])||albums.has(row[0])) throw Error();
    const [id,name,artist,,year,family,added,format]=row;
    const familyRow=Number.isInteger(family)&&Array.isArray(data.families?.[family])?data.families[family]:[];
    const familyName=text(familyRow[0])||webFamilies[family]||'Other';
    const colour=typeof familyRow[1]==='string'&&/^#[0-9a-f]{6}$/i.test(familyRow[1])?familyRow[1]:null;
    const known=genres.findIndex(name=>name.toLowerCase()===familyName.toLowerCase());
    const genre=known<0?genres.indexOf(webFamilies[family]||'Other'):known;
    albums.set(id,{album:text(name)||'Unknown album',artist:text(artist)||'Unknown artist',
      added:Number.isSafeInteger(added)&&added>0?added:0,format:text(format).slice(0,35),
      year:Number.isInteger(year) && year>0 && year<10000 ? year:0,genre,familyName,colour});
  }
  return data.tracks.map(row=>{
    if (!Array.isArray(row)) throw Error();
    const [id,title,albumId,,artist,,seconds,plays,bpm,,point]=row;
    const album=albums.get(albumId);
    if (!key(id)||keys.has(id)||!album) throw Error();
    keys.add(id);
    const g=Array.isArray(point) && point.length===3 && point.every(n=>Number.isFinite(n)&&Math.abs(n)<1e6)
      ? point : null;
    return {...album,key:id,albumKey:albumId,name:text(title)||'Untitled',artist:text(artist)||album.artist,g,
      bpm:Number.isFinite(bpm)&&bpm>0&&bpm<1000?Math.round(bpm):0,
      length:Number.isFinite(seconds)?clamp(Math.round(seconds),1,86400):1,
      plays:Number.isSafeInteger(plays)&&plays>0?plays:0};
  });
}

const sampleSongs=sampleLibrary();
const homeSongs=snapshotSongs(homeSample());
const homeStar=homeSongs.findIndex(t=>t.name==='Fertilizer'&&t.artist==='Frank Ocean');
function libraryName() {
  return skyModel.songs===sampleSongs?'Sample library':skyModel.songs===homeSongs?'Home sample':'Local library';
}
const tracks=sampleSongs.slice();
const trackIndex=new Map(tracks.map((t,i)=>[t,i]));
// The desktop example includes one pending wishlist album. The home sample has six.
let skyModel=mapModel(sampleSongs,1);

function mapSelection(v) {
  let genre=v.genre, tag=v.tag;
  if (!skyModel.groups[genre]?.indices.length) genre=-1;
  if (!skyModel.songs[tag] || (genre>=0 && skyModel.songs[tag].genre!==genre)) {
    tag=genre<0?0:skyModel.groups[genre].indices[0];
  }
  return {genre,tag};
}

function songsInView(v) {
  return v.genre<0?skyModel.songs:skyModel.groups[v.genre].indices.map(i=>skyModel.songs[i]);
}
function dailyMix(v) {
  // Shuffle can reorder this copy without changing the library or the mix.
  if (v.genre<0) return skyModel.songs.slice(0,24);
  return skyModel.groups[v.genre].indices.slice(0,24).map(i=>skyModel.songs[i]);
}

function setLibrary(songs,wanted=songs===sampleSongs?1:songs===homeSongs?6:0) {
  const model=mapModel(songs,wanted);
  // Restore sample playback if the old local file is no longer available.
  const sample=t=>trackIndex.get(t)<sampleSongs.length;
  player.mixGenre=null;
  player.upNext=player.upNext.filter(sample);
  player.history=player.history.filter(sample);
  if (!sample(player.track)) Object.assign(player,{track:mix[1],seconds:0,playing:false});
  for (const t of tracks.slice(sampleSongs.length)) {
    player.loved.delete(t);
    lyricFiles.delete(t);
    trackIndex.delete(t);
  }
  tracks.length=sampleSongs.length;
  if (songs!==sampleSongs) for (const t of songs) {
    trackIndex.set(t,tracks.length);
    tracks.push(t);
  }
  skyModel=model;
  Object.assign(songBrowser,{query:'',page:0});
  comparison=null;
  const orbits=view.id==='A2'?view:drafts.get('A2')||preset('A2');
  Object.assign(orbits,homeCamera(orbits.pair,orbits.ordered),{genre:-1,tag:songs===homeSongs?homeStar:0,wishlist:false});
  drafts.set('A2',orbits);
  const table=view.id==='songs'?view:drafts.get('songs');
  if (table?.order==='newest'&&!songs.some(t=>t.added)) table.order='title';
  render();
  announce(songs.length.toLocaleString('en-US')+' songs · '+libraryName());
}

function chooseLibrary() {
  const input=document.createElement('input');
  input.type='file';
  input.accept='.json,application/json';
  input.onchange=async()=>{
    const file=input.files[0];
    if (!file) return;
    let songs,wanted=0;
    try {
      const data=JSON.parse(await file.text());
      songs=snapshotSongs(data);
      if (Array.isArray(data.wants)) wanted=data.wants.filter(w=>w&&!w.have&&w.status!=='got').length;
    } catch {
      pop('Couldn’t read the library','<p>Choose an ATLAS lib.json file with albums and one row per song. The current map has been kept.</p>');
      return;
    }
    if (page==='playground' && ['A2','songs'].includes(view.id)) setLibrary(songs,wanted);
  };
  input.click();
}
