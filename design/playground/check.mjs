// Run with node check.mjs. Exercise the exported settings, sample library
// and links between screens without a browser, server or Tauri runtime.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createContext,runInContext} from 'node:vm';

const context=createContext({
  expanded:false,window:{devicePixelRatio:1},
  document:{getElementById(id) {
    assert.equal(id,'packed');
    return {textContent:'{}',remove(){}};
  }},
});
for (const file of ['catalog','media','map','samples','library','navigation','listening','posters','dials','now-playing','songs','scenes','directions','saved','panels']) {
  const path=new URL('./'+file+'.js',import.meta.url);
  runInContext(readFileSync(path,'utf8'),context,{filename:path.pathname});
}
const run=code=>runInContext(code,context);
const {startingPoint,preset,readStudy}=context;
const {directions,pictures,themeIndex,coverage,screens,webCues,management}=run(
  '({directions,pictures,themeIndex,coverage,screens,webCues,management})'
);
function study(view) {
  return readStudy({version:1,name:'Test',notes:'',view});
}

// The two original files have no shelf, day, session or artist fields.
const orbits={id:'A2',pair:'10',palette:'genre',paper:false,density:100,glow:57,type:95,
  spacing:100,labels:true,player:true,zoom:1,rotation:0,genre:-1,tag:0};
const covers={...orbits,id:'A5',pair:'1',density:78,glow:17,type:85,spacing:105};
for (const original of [orbits,covers]) {
  const start=startingPoint(original.id);
  for (const [field,value] of Object.entries(original)) assert.equal(start[field],value,field);
  assert.deepEqual(study(original).view,start);
}
const disc=startingPoint('A2');
assert.match(context.sceneView(disc),/aria-label="ATLAS home">ATLAS<\/button>/);
assert.equal(context.pairOptions('A2').join(','),'10,7');
assert.equal(context.studyForSource('A2a'),'A2');
// Past studies can include a viewing angle or automatic motion. Ignore the
// retired settings, keeping the user's chosen manual orientation.
for (const spin of [true,false]) {
  assert.deepEqual(study({...disc,pitch:28,spin}).view,disc);
}
assert.deepEqual({...study({...orbits,pair:'6',rotation:.25}).view},{...disc,rotation:.25});
assert.equal(study({...disc,genre:3,tag:0}).view.tag,run('mix.findIndex(t=>t.genre===3)'));

const {mix,frequencies,curves,sound,skyModel}=run('({mix,frequencies,curves,sound,skyModel})');
assert.equal(mix.length,24);
const shuffled=context.dailyMix(disc);
assert.deepEqual(shuffled,mix);
shuffled.reverse();
assert.equal(context.dailyMix(disc)[0],mix[0]);
assert(context.dailyMix({...disc,genre:1}).every(t=>t.genre===1));
assert.equal(skyModel.songs.length,4348);
assert.equal(skyModel.groups.length,9);
assert.equal(skyModel.bands.length,7);
assert.equal(skyModel.index.size,skyModel.songs.length);
assert.equal(new Set(skyModel.songs.map(t=>t.artist+'/'+t.name)).size,skyModel.songs.length);
assert.equal(study({...disc,tag:4347}).view.tag,4347);
assert.equal(study({...disc,tag:123456}).view.tag,0);
const table=preset('songs');
assert.equal(context.songPage(table).total,4348);
const end=context.songPage(table,'',43);
assert.equal(end.offset,4300);
assert.equal(end.items.length,48);
assert.equal(context.songPage(table,'weird fishes').items[0],mix[1]);
assert.equal(context.songPage(table,'No song here').total,0);
assert.equal(context.songPage({...table,order:'plays'}).items[0].plays,
  Math.max(...skyModel.songs.map(t=>t.plays)));
assert.equal(study({...table,order:'constructor'}),undefined);
assert.equal(study({...table,columns:['plays','<script>']}),undefined);
assert.equal(study({...table,query:'private'}).view.query,undefined);
assert.match(context.sceneView(preset('A5')),/data-do="song-next"[\s\S]+data-do="song-last"/);
const moved={...disc,rotation:.7,tilt:.32,zoom:4,panX:.2,panY:-.1};
assert.deepEqual({...study(moved).view},moved);
assert.doesNotMatch(context.sceneView(disc),/rim-index|per minute played|Track 01/);
assert.match(context.sceneView(preset('A4')),/data-do="love-artist"/);
assert(!context.sceneView(preset('A4')).toLowerCase().includes('favourite'));

// Count actual draw calls, including the selected song. A point must be
// visible initially and remain pickable by the same index in both layouts.
function plot(model,v,w=1170,h=550) {
  const marks=new Set();
  const noop=()=>{};
  const ctx={setTransform:noop,clearRect:noop,beginPath:noop,moveTo:noop,lineTo:noop,closePath:noop,stroke:noop,
    fillRect(x,y,width,height) {
      assert(width===height && width>0);
      assert(x+width/2>=0 && x+width/2<=w && y+height/2>=0 && y+height/2<=h);
      marks.add(x+'/'+y);
    }};
  const canvas={clientWidth:w,clientHeight:h,getContext:()=>ctx};
  const frame=context.drawMap(canvas,model,{...v,labels:false});
  const expected=v.genre<0?model.songs.length:model.groups[v.genre].indices.length;
  assert.equal(marks.size,expected,`${v.pair}, ${w}×${h}, ${expected} distinct songs`);
  return frame;
}
for (const model of [skyModel,context.mapModel(context.sampleLibrary(4000)),context.mapModel(context.sampleLibrary(12000))]) {
  let inner=0, centreCount=0;
  for (const band of model.bands) {
    for (const i of band.ids) {
      const radius=Math.hypot(...model.disc[i]);
      if (!radius) centreCount++;
      assert(radius>=inner && radius<band.edge);
    }
    inner=band.edge;
  }
  assert.equal(centreCount,1);
  assert(Math.abs(inner-1)<1e-9);
  for (const pair of ['10','7']) {
    const v=preset('A2',pair);
    for (const [w,h] of [[1140,620],[1024,415],[390,370]]) {
      const frame=plot(model,v,w,h);
      const index=model.songs.length-1;
      const [x,y]=frame.screen.slice(3*index,3*index+2);
      assert.equal(context.pickSong(frame,x,y),index);
      assert.equal(context.pickSong(frame,-10,-10),-1);
    }
    plot(model,{...v,rotation:.51,tilt:.82});
    const filtered=plot(model,{...v,genre:1,tag:2});
    assert.equal(filtered.groups.length,1);
    const p=(pair==='10'?model.disc:model.points)[7];
    const cam=context.camera(model,v,950,510), [x,y]=cam.project(p,[]);
    context.zoomAround(v,cam,2,x,y);
    const next=context.camera(model,v,950,510);
    const [u,z]=next.project(p,[]);
    assert(Math.hypot(u-x,z-y)<1e-8);
    context.panCamera(v,next,-40,15);
    const [a,b]=context.camera(model,v,950,510).project(p,[]);
    assert(Math.hypot(a-x+40,b-y-15)<1e-8);
  }
}

// Only the selected file's song fields should enter the playground.
const input={albums:[['a','Record','Artist',null,1988,6]],
  tracks:[['key','Title','a',null,null,1,193,7,0,1,[.2,.5,.1]]]};
const [local]=context.snapshotSongs(input);
assert.equal(local.artist,'Artist');
assert.equal(local.plays,7);
assert.equal(local.genre,0);
assert.equal(local.g.join(','),'0.2,0.5,0.1');
assert.equal(context.soundMap([local])[0].join(','),'0.2,0.4,0.1');
const duplicates=context.mapModel(Array.from({length:100},(_,key)=>({...local,key})));
const constellation=preset('A2','7');
const stack=plot(duplicates,constellation);
for (let i=0;i<duplicates.songs.length;i++) {
  assert.equal(context.pickSong(stack,stack.screen[i*3],stack.screen[i*3+1]),i);
  assert.equal(duplicates.songs[i].g.join(','),'0.2,0.5,0.1');
}
const one=context.mapModel([{...local,g:[100,200,300]}]);
const centered=plot(one,constellation);
context.zoomAround(constellation,centered.cam,12);
const closeUp=plot(one,constellation);
assert.deepEqual(closeUp.screen,centered.screen);
assert(context.timeScale(86400).length<5000);
assert.throws(()=>context.snapshotSongs({...input,tracks:input.tracks.concat(input.tracks)}));
assert.throws(()=>context.snapshotSongs({...input,albums:[]}));
assert.throws(()=>context.snapshotSongs({tracks:[],albums:[]}));
assert.doesNotMatch(context.songRows([{...local,name:'<b>test</b>',artist:'<img>'}],'library'),/<img>|<b>test/);

// The displayed response is the sum of the five filter responses in dB.
// At an isolated band's centre, its response should equal its gain.
assert.equal(context.signalMode(),'Bit-perfect');
for (const rate of [44100,192000]) {
  for (const [i,hz] of frequencies.entries()) {
    for (const gain of [-12,0,3,12]) {
      const gains=[...curves.Flat];
      gains[i]=gain;
      assert(Math.abs(context.responseAt(hz,gains,rate)-gain)<1e-7);
    }
  }
}
sound.gains=[...curves.Warm];
assert.equal(context.signalMode(),'Audio Lab');
assert.doesNotMatch(context.responsePlot(),/NaN|Infinity/);
sound.bypass=true;
assert.equal(context.signalMode(),'Bit-perfect');
sound.volume=-.5;
assert.equal(context.signalMode(),'Audio Lab');
sound.volume=0;
sound.muted=true;
assert.equal(context.signalMode(),'Audio Lab');
Object.assign(sound,{gains:[...curves.Flat],bypass:false,muted:false});
assert.equal(context.angleOf(-60,-60,0),-135);
assert.equal(context.angleOf(0,-12,12),0);
assert.equal(context.angleOf(0,-60,0),135);

// Exercise the real pointer listeners. Moving vertically or moving a second
// pointer must not alter the value, even after crossing the dial's rim.
{
  const handlers=new Map();
  context.document.addEventListener=context.window.addEventListener=(type,f)=>handlers.set(type,f);
  context.Event=Event;
  context.bindDials();
  let captured;
  const input={min:'-60',max:'0',value:'0',focus(){},dispatchEvent(){},
    setPointerCapture(id){captured=id;},hasPointerCapture(id){return captured===id;},
    releasePointerCapture(){captured=null;},
    closest:()=>({classList:{add(){},remove(){}}})};
  const send=(type,clientX,clientY,extra={})=>handlers.get(type)({
    type,clientX,clientY,pointerId:3,button:0,target:{closest:()=>input},preventDefault(){},...extra,
  });
  send('pointerdown',250,90);
  send('pointermove',250,480);
  send('pointermove',205,480,{pointerId:4});
  assert.equal(input.value,'0');
  send('pointermove',170,50);
  assert.equal(input.value,'-20');
  send('pointermove',190,410,{shiftKey:true});
  assert.equal(input.value,'-19');
  send('pointermove',360,55);
  assert.equal(input.value,'0');
  send('pointermove',356,55);
  assert.equal(input.value,'-1');
  send('pointercancel',356,55);
  send('pointermove',150,0);
  assert.equal(input.value,'-1');
  assert.equal(captured,null);
}

assert.match(context.sceneView(preset('A3')),/class="verse-scroll"/);
assert.doesNotMatch(context.sceneView(preset('A9')),/Lyrics/);
const words=context.timedCues('[offset:100]\n[00:03.50]Two\n[00:01.2][00:06]One\n[00:70]Bad\n[05:00]Late',120);
assert.equal(words.map(c=>c.text).join(','),'One,Two,One');
assert(Math.abs(words[0].time-1.1)<1e-8);
assert(Math.abs(context.lyricTime('0:01:34.520')-94.52)<1e-8);
assert.equal(context.lyricTime('2400ms'),2.4);
assert.equal(context.lyricTime('18.040s'),18.04);
assert.equal(context.timedCues('[ar:artist]\n[00:04.30]  ',9).length,0);

assert.equal(preset('A5').shelf,'grid');
assert.equal(startingPoint('A5').shelf,'strip');
assert.deepEqual(Object.keys(screens).sort(),Object.keys(directions).sort());
for (const [key,direction] of Object.entries(directions)) {
  for (const id of direction.sources) assert(pictures.has(id),id);
  for (const pair of direction.pairs) {
    assert(themeIndex.has(pair),pair);
    const v=preset(key,pair);
    assert.deepEqual(study(v).view,v);
    assert.doesNotMatch(context.sceneView(v),/undefined|NaN/,key);
  }
}
for (const [key,[,,target]] of Object.entries(webCues)) {
  assert(pictures.has(key));
  assert.equal(context.studyForSource(key),target);
}
assert.equal(Object.keys(webCues).join(','),'A1b,A2b,A3d,A5a,A9d');
for (const id of ['A1','A6']) assert(!Object.hasOwn(screens,id));
for (const key of ['A1a','A6b','A9e']) assert.equal(context.studyForSource(key),undefined);
assert.equal(study({...orbits,id:'A1',pair:'7',palette:'ember'}).view.id,'A2');
const legacy=study({...orbits,id:'A6',pair:'5',paper:true});
assert.equal(legacy.view.id,'A5');
assert.equal(legacy.view.paper,false);
assert.equal(coverage.length,13);
for (const [,,,,id] of coverage) {
  assert(Object.hasOwn(screens,id)||Object.hasOwn(management,id)||['stats','connections'].includes(id),id);
}

for (const invalid of [
  {...disc,panX:Infinity},{...disc,tilt:-.1},{...disc,zoom:99},
  {...orbits,id:'constructor'}, {...orbits,tag:1.5}, {...orbits,pair:'1'}, {...orbits,glow:101},
  {...orbits,genre:-2}, {...orbits,genre:2.1}, {...preset('A4'),lettering:'unknown'},
  {...orbits,palette:'unknown'}, {...covers,shelf:'bad'}, {...covers,record:'missing'},
  {...preset('A4'),artist:'unknown'}, {...preset('A7'),day:2,session:2},
]) assert.equal(study(invalid),undefined);
assert(!Object.hasOwn(study({...orbits,markup:'extra'}).view,'markup'));
assert(run("records.filter(r=>r.artist==='Radiohead').length===9"));
assert(run("recordsByKey.get('portal').songs.length===16 && listeningTime(recordsByKey.get('portal').songs)==='59 min'"));
assert(run('examples.every(t=>t.art?recordsByKey.has(t.art):t.album&&t.sleeve)'));
assert(run("['Radiohead','Balu Brigada'].every(artist=>!artistView({...preset('A4'),artist}).includes('undefined'))"));
assert(run('records.every(r=>r.songs.every(t=>tracks.includes(t) && t.art===r.key))'));
assert(run('week.every(d=>d.sessions.every(s=>s.songs.length>0 && s.songs.every(t=>tracks.includes(t))))'));
console.log('Desktop views, song map, dials, timed lines, saved settings and references passed.');
