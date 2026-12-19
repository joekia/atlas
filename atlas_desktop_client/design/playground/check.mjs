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
for (const file of ['catalog','media','map','samples','home-sample','library','navigation','listening','posters','dials','now-playing','songs','scenes','directions','saved','panels']) {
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
assert.equal(context.orbitLayout(skyModel,false).rings.length,7);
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

// Draw the two formations with the same frame object used by the browser.
// Dust has no hit coordinates. At zoom 1 the near edge is intentionally
// cropped, while zooming out reveals the rest of the library.
function plot(model,v,w=1440,h=900,still=false) {
  const noop=()=>{};
  const calls={dots:0,squares:0,labels:[],blends:[],marks:[],bottom:0};
  const ctx={
    setTransform:noop,beginPath:noop,moveTo:noop,lineTo(x,y) { calls.bottom=Math.max(calls.bottom,y); },stroke:noop,arc:noop,
    set globalCompositeOperation(value) { calls.blends.push(value); },
    fillRect(x,y,s,t) {
      assert([x,y,s,t].every(Number.isFinite));
      if (s===t) calls.dots++;
      if (s===13||t===13) calls.marks.push([x,y,s,t]);
    },
    fillText(label) { calls.labels.push(label); },
    strokeRect(x,y,s,t) { assert(s===7&&t===7); calls.squares++; },
  };
  const frame=context.createOrbitFrame(ctx,model,v,Math.min(w,h)<600);
  frame.calls=calls;
  frame.update(w,h,1,still);
  frame.draw();
  return frame;
}
function step(frame,count) {
  for (let i=0;i<count;i++) frame.advance(.05);
  frame.draw();
}
const homeModel=run('mapModel(homeSongs,6)');
const ref=run('homeStar');
assert.equal(homeModel.songs.length,883);
assert.equal(homeModel.songs[ref].name,'Fertilizer');
assert.equal(homeModel.songs[ref].artist,'Frank Ocean');
assert.equal(homeModel.colours[0],'#2BC4A5');
const layout=context.orbitLayout(homeModel,false);
assert.equal(layout.rings.length,8);
assert.equal(layout.BG.length,130);
assert.equal(layout.sites.length,7);
assert.equal(layout.D,5600);
assert.equal(layout.DG,2400);
const small=context.orbitLayout(homeModel,true);
assert.equal(small.D,2600);
assert.equal(small.DG,1300);
assert.equal(small.M,3483);
assert.equal(layout.edge[0],.16);
const shot=plot(homeModel,{...disc,tag:ref,wishlist:true});
assert.equal(shot.cam.x,1440*.58);
assert.equal(shot.cam.y,450);
assert.equal(shot.cam.RS,1440*.52);
assert(shot.px.some(x=>x>1440));
assert(shot.calls.bottom>900); // The outer band can cross even if the latest years are empty.
assert(shot.calls.dots>layout.N+4000);
assert.equal(shot.calls.squares,6);
assert.equal(shot.calls.marks.length,2);
assert(shot.calls.labels.includes('1950S'));
assert(shot.calls.labels.includes('PITCH THE BABY'));
assert(shot.calls.blends.includes('lighter'));
const bearing=i=>Math.atan2((shot.py[i]-shot.cam.y)/.4,shot.px[i]-shot.cam.x);
assert(Math.abs(bearing(ref)+.97)<1e-5);
const x0=shot.px.slice();
step(shot,100);
assert.notDeepEqual(shot.px,x0);
assert.equal(shot.px[ref],x0[ref]);
const held=plot(homeModel,{...disc,tag:ref},1440,900,true);
step(held,100);
assert.deepEqual(held.px,x0);
const clicked=shot.px.findIndex((x,i)=>x<560&&x>130&&shot.py[i]>200&&shot.py[i]<650);
assert(clicked>=0);
assert.equal(context.pickSong(shot,shot.px[clicked],shot.py[clicked]),clicked);
shot.v.tag=clicked;
shot.update(1440,900,1,false);
const start=shot.px[clicked];
shot.draw();
assert(Math.abs(start-shot.px[clicked])<.001);
step(shot,29);
assert(Math.abs(bearing(clicked)+.97)<1e-5);
shot.v.pair='7';
Object.assign(shot.v,context.homeCamera('7'));
shot.update(1440,900,1,false);
step(shot,14);
assert(Math.abs(shot.morph-.5)<1e-6);
const mid=shot.px.slice();
step(shot,15);
assert.equal(shot.morph,0);
assert(mid.some((x,i)=>Math.abs(x-shot.px[i])>10&&Math.abs(x-x0[i])>10));
shot.velocity=.1;
step(shot,1);
assert.equal(shot.velocity,.1*.94);
shot.v.pair='10';
shot.v.ordered=true;
Object.assign(shot.v,context.homeCamera('10',true));
assert.equal(Math.sin(shot.v.tilt),.68);
assert(Math.abs(Math.cos(context.wrapDrag(Math.PI*2+.02)*.5)-Math.cos(Math.PI+.01))<1e-10);
shot.update(1440,900,1,true);
assert.equal(shot.morph,1);
assert.equal(shot.order,1);
assert.equal(shot.velocity,0);
for (const model of [skyModel,context.mapModel(context.sampleLibrary(4000)),context.mapModel(context.sampleLibrary(12000))]) {
  const layout=context.orbitLayout(model,false);
  assert.equal(layout.N,model.songs.length);
  assert.equal(layout.M,model.songs.length+5600);
  assert(Math.abs(layout.edge.at(-1)-1)<1e-9);
  const max=Math.max(...model.songs.map(t=>t.plays));
  model.songs.forEach((t,i)=>{
    const q=(Math.log1p(t.plays)/Math.log1p(max))**1.6;
    assert(Math.abs(layout.size[i]-(1.3+2.4*q))<1e-6);
    assert(Math.abs(layout.base[i]-(.66+.34*q))<1e-6);
    const k=layout.rings.indexOf(Math.floor(t.year/10)*10+'s');
    assert(layout.ar[i]>layout.edge[k]&&layout.ar[i]<layout.edge[k+1]);
    assert(Math.abs(layout.ar2[i]-layout.yearR(k,t.year%10))<1e-6);
    assert(Math.abs(layout.aw[i]-Math.min(9,layout.ar[i]**-1.5))<1e-5);
  });
  for (const pair of ['10','7']) {
    const v=preset('A2',pair);
    for (const [w,h] of [[1140,620],[1024,415],[390,770]]) {
      const frame=plot(model,v,w,h);
      assert.equal(frame.px.length,model.songs.length);
      const i=model.songs.length-1;
      assert.equal(context.pickSong(frame,frame.px[i],frame.py[i]),i);
    }
    const filtered=plot(model,{...v,genre:1,tag:2});
    assert.equal(filtered.pa.filter(x=>x>0).length,model.groups[1].indices.length);
    const before=plot(model,v);
    const x=before.px[7],y=before.py[7];
    context.zoomAround(v,before.cam,2,x,y);
    const next=plot(model,v);
    assert(Math.hypot(next.px[7]-x,next.py[7]-y)<.001);
    context.panCamera(v,next.cam,-40,15);
    const after=plot(model,v);
    assert(Math.hypot(after.px[7]-x+40,after.py[7]-y-15)<.001);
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
assert.equal(context.soundMap([local])[0].join(','),'0.2,0.5,0.1');
const duplicates=context.mapModel(Array.from({length:100},(_,key)=>({...local,key})));
const constellation=preset('A2','7');
const stack=plot(duplicates,constellation);
for (let i=0;i<duplicates.songs.length;i++) {
  assert.equal(context.pickSong(stack,stack.px[i],stack.py[i]),i);
  assert.equal(duplicates.songs[i].g.join(','),'0.2,0.5,0.1');
}
const familyFile={...input,families:[]};
familyFile.families[6]=['Rock & alt','#12AE45'];
assert.equal(context.mapModel(context.snapshotSongs(familyFile)).colours[0],'#12AE45');
familyFile.families[6][1]='url(https://example.invalid/)';
assert.equal(context.mapModel(context.snapshotSongs(familyFile)).colours[0],'#2BC4A5');
assert.equal(study({...disc,motion:'false'}),undefined);
assert.equal(study({...disc,ordered:true,wishlist:true}).view.ordered,true);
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
