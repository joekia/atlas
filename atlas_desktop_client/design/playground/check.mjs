// Run with node check.mjs. Exercise the exported settings, sample library
// and links between screens without a browser, server or Tauri runtime.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createContext,runInContext} from 'node:vm';

const context=createContext({
  document:{getElementById(id) {
    assert.equal(id,'packed');
    return {textContent:'{}',remove(){}};
  }},
});
for (const file of ['catalog','media','map','samples','listening','scenes','directions','saved','panels']) {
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
assert.equal(preset('A5').shelf,'grid');
assert.equal(startingPoint('A5').shelf,'strip');
assert.deepEqual(Object.keys(screens).sort(),Object.keys(directions).sort());
for (const [key,direction] of Object.entries(directions)) {
  for (const id of direction.sources) assert(pictures.has(id),id);
  for (const pair of direction.pairs) {
    assert(themeIndex.has(pair),pair);
    const v=preset(key,pair);
    assert.deepEqual(study(v).view,v);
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
  assert(Object.hasOwn(screens,id)||Object.hasOwn(management,id)||['lyrics','stats','connections'].includes(id),id);
}

for (const invalid of [
  {...orbits,id:'constructor'}, {...orbits,tag:1.5}, {...orbits,pair:'1'}, {...orbits,glow:101},
  {...orbits,palette:'unknown'}, {...covers,shelf:'bad'}, {...covers,record:'missing'},
  {...preset('A4'),artist:'unknown'}, {...preset('A7'),day:2,session:2},
]) assert.equal(study(invalid),undefined);
assert(!Object.hasOwn(study({...orbits,markup:'extra'}).view,'markup'));
assert(run('mix.every(t=>Number.isFinite(songAngle(t)))'));
assert(run('records.every(r=>r.songs.every(t=>tracks.includes(t) && t.art===r.key))'));
assert(run('week.every(d=>d.sessions.every(s=>s.songs.length>0 && s.songs.every(t=>tracks.includes(t))))'));
console.log('Desktop studies, saved settings, references and sample music passed.');
