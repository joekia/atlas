// Run with node check.mjs. Exercise the exported settings, sample library
// and links between screens without a browser, server or Tauri runtime.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createContext,runInContext} from 'node:vm';

const context=createContext({
  expanded:false,
  document:{getElementById(id) {
    assert.equal(id,'packed');
    return {textContent:'{}',remove(){}};
  }},
});
for (const file of ['catalog','media','map','samples','listening','posters','dials','now-playing','scenes','directions','saved','panels']) {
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

const {mix,frequencies,curves,sound}=run('({mix,frequencies,curves,sound})');
const {firstYear,lastYear}=run('({firstYear,lastYear})');
assert.equal(firstYear,1983);
assert.equal(lastYear,2025);
assert.equal(context.yearRadius(firstYear),0);
for (let year=firstYear+1;year<=lastYear;year++) {
  const r=context.yearRadius(year);
  assert(r>context.yearRadius(year-1) && r<1);
}
const turn=2*Math.PI;
const rim=context.timeline(mix);
const total=mix.reduce((n,t)=>n+t.length,0);
assert.equal(rim[0].start,-Math.PI/2);
assert.equal(rim.at(-1).end-rim[0].start,turn);
for (const {index,start,end} of rim) {
  if (index) assert.equal(rim[index-1].end,start);
  assert(Math.abs((end-start)/turn*total-mix[index].length)<1e-9);
}

for (const pair of ['10','7']) {
  const v={...disc,pair};
  const songs=context.positions(v);
  const field=context.listeningCloud(pair);
  assert.equal(field.length,mix.length);
  assert.equal(context.listeningCloud(pair),field);
  for (const {index,r,phase} of songs) {
    const song=mix[index];
    assert.equal(field[index].length,Math.round(song.plays*song.length/60));
    if (pair==='10') assert.equal(r,context.yearRadius(song.year));
    else {
      assert(Math.abs(r*Math.cos(phase)-song.x)<1e-10);
      assert(Math.abs(r*Math.sin(phase)-song.y)<1e-10);
    }
    for (const [w,h] of [[1140,620],[1024,457],[390,599]]) {
      const plane=context.discPlane(w,h,v);
      const [x,y]=context.discPoint(plane,r,phase);
      assert(x>0 && y>0 && x<w && y<h,song.name);
      if (r) assert(Math.abs(1-Math.cos(context.discAngle(plane,x,y)-phase))<1e-12,song.name);
      else assert(x===plane.cx && y===plane.cy);
    }
  }
}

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
  {...orbits,id:'constructor'}, {...orbits,tag:1.5}, {...orbits,pair:'1'}, {...orbits,glow:101},
  {...orbits,genre:-2}, {...orbits,genre:2.1}, {...preset('A4'),lettering:'unknown'},
  {...orbits,palette:'unknown'}, {...covers,shelf:'bad'}, {...covers,record:'missing'},
  {...preset('A4'),artist:'unknown'}, {...preset('A7'),day:2,session:2},
]) assert.equal(study(invalid),undefined);
assert(!Object.hasOwn(study({...orbits,markup:'extra'}).view,'markup'));
assert(run("records.filter(r=>r.artist==='Radiohead').length===9"));
assert(run("recordsByKey.get('portal').songs.length===16 && listeningTime(recordsByKey.get('portal').songs)==='59 min'"));
assert(run('tracks.every(t=>t.art?recordsByKey.has(t.art):t.album&&t.sleeve)'));
assert(run("['Radiohead','Balu Brigada'].every(artist=>!artistView({...preset('A4'),artist}).includes('undefined'))"));
assert(run('records.every(r=>r.songs.every(t=>tracks.includes(t) && t.art===r.key))'));
assert(run('week.every(d=>d.sessions.every(s=>s.songs.length>0 && s.songs.every(t=>tracks.includes(t))))'));
console.log('Desktop views, song map, dials, timed lines, saved settings and references passed.');
