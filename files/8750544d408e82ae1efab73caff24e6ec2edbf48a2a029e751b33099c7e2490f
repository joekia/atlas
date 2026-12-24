'use strict';

// Desktop port of design/playground/map.js and navigation.js. This file
// owns geometry and canvas input only. No sample tracks or review controls.
const OrbitMap = (() => {
const genres=['Rock & Alt','Electronic','Hip-Hop & Rap','Pop','Jazz & Blues','R&B & Soul','Classical & Score','Folk & Country','Other'];
const webFamilies=['Hip-Hop & Rap','R&B & Soul','Jazz & Blues','Classical & Score','Folk & Country',
  'Electronic','Rock & Alt','Pop','Other'];
const palettes={
  genre:['#2BC4A5','#4C9BE0','#9B6CF0','#9CCBF2','#7FE3C9','#D58BB0','#D5DAE0','#C8B68A','#8A929C'],
  mono: ['#f1f3f5','#c3c6c9','#a5a7aa','#d9dbdd','#81858a','#c1bdbc','#fcfcfc','#b0adab','#94999c'],
  mist: ['#a5cbca','#86accc','#9096c3','#cee6ee','#88b9ae','#cdbfcf','#dfe8eb','#b2beb7','#8797a9'],
};
const TAU=Math.PI*2;
const clamp01 = (x) => (x < 0 ? 0 : x > 1 ? 1 : x);
const smooth = (a, b, x) => { const t = clamp01((x - a) / (b - a)); return t * t * (3 - 2 * t); };
const easeIO = (t) => (t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2);
const easeOut = (t) => 1 - Math.pow(1 - t, 4);
const lerp = (a, b, t) => a + (b - a) * t;
const hexRgb = (h) => { const n = parseInt(h.slice(1), 16); return [n >> 16, (n >> 8) & 255, n & 255]; };
// How far back the camera stands: 0 at the opening view and closer, 1 with the whole disc in the window.
// From there the songs read as one body, so their points are finer and nearer to one colour, and the names
// that would lie across each other go. Coming closer brings size, colour and names back.
const farAway = zoom => 1 - smooth(.5, 1, zoom);
const INK = [237, 237, 237], GROUND = '#0A0A0A';
const MONO = '"IBM Plex Mono", ui-monospace, "SF Mono", monospace';

const minZoom=.45, maxZoom=12;
/* The camera has weight: it is drawn by a spring to where it was sent. SPRING is how strong that spring is,
   SOFT how much of its swing is damped. At 1 there is none, and at .66 it goes a twelfth too far and comes
   back: Joey found that a bit much. What it is now eases to a stop, and the swing can hardly be seen. KICK is how much of a move is felt at once, LEAN how much a push against the end of the zoom
   still moves it, and GIVE how far past that end it can be pushed at most. REACH is how long, in seconds, the map would keep the speed it is let go with. */
const SPRING=9, SOFT=.86, KICK=.4, LEAN=.3, GIVE=.05, REACH=2*SOFT/SPRING;
function homeTilt(mode,ordered=false,portrait=false) {
  return mode==='genres' ? (portrait ? .95 : .5) : Math.asin(ordered ? .68 : .4);
}
function homeCamera(mode,ordered=false) {
  return {rotation:0,tilt:homeTilt(mode,ordered),zoom:1,panX:0,panY:0};
}
function cameraTilt(v,portrait) {
  return v.mode==='genres' && v.tilt===.5 ? homeTilt('genres',false,portrait) : v.tilt;
}
// Rings apply half the drag angle. Wrapping after only a single turn
// would jump half a circle when crossing the boundary during a long drag.
function wrapDrag(angle) {
  if (Math.abs(angle)<=TAU) return angle;
  return ((angle+TAU)%(2*TAU)+2*TAU)%(2*TAU)-TAU;
}
function clamp(n,min,max) { return Math.max(min,Math.min(max,n)); }

function mapHash(key) {
  let seed=2166136261;
  for (const ch of String(key)) seed=Math.imul(seed^ch.codePointAt(0),16777619);
  return seed>>>0;
}
// Same placement rules as ATLAS web's real.js expandLib. Keep measured
// coordinates. Place unanalysed songs near mapped album siblings, then
// fall back to their family's region. Inputs are stable across reloads.
function gaussian(hash) {
  const unit=h=>(h%100000)/100000;
  const u=Math.max(1e-6,unit(hash)),v=unit(Math.imul(hash,2654435761)>>>0);
  return Math.sqrt(-2*Math.log(u))*Math.cos(TAU*v);
}
function soundMap(songs) {
  const centres=genres.map(name=>{
    const i=webFamilies.indexOf(name),angle=TAU*i/webFamilies.length+.4,r=.48+i%3*.12;
    return [Math.cos(angle)*r,i%2 ? .18 : -.12,Math.sin(angle)*r];
  });
  const placed=new Map();
  const album=t=>t.albumKey ?? t.art ?? t.artist+'/'+t.album;
  for (const t of songs) if (t.g) {
    const key=album(t),sum=placed.get(key)||[0,0,0,0];
    for (let k=0;k<3;k++) sum[k]+=t.g[k];
    sum[3]++;
    placed.set(key,sum);
  }
  return songs.map(t=>{
    let point=t.g;
    if (!point) {
      const key=album(t),p=placed.get(key);
      const h=mapHash(t.key??(key+'/'+t.name)),a=mapHash(key);
      const c=centres[t.genre];
      point=p ? [
        p[0]/p[3]+gaussian(h)*.03,
        p[1]/p[3]+gaussian(h^7)*.03,
        p[2]/p[3]+gaussian(h^13)*.03,
      ] : [
        c[0]+gaussian(a)*.16+gaussian(h)*.07,
        c[1]+gaussian(a^3)*.14+gaussian(h^5)*.06,
        c[2]+gaussian(a^9)*.16+gaussian(h^11)*.07,
      ];
    }
    return [point[0],point[1],point[2]];
  });
}

// Some exports assign a single coordinate to an entire album. Separate
// only coincident points for picking, within the album placement tolerance.
function fanDuplicates(points) {
  const counts=new Map();
  for (const p of points) {
    const k=p.join(',');
    const count=counts.get(k)||0;
    counts.set(k,count+1);
    if (!count) continue;
    const a=count*Math.PI*(3-Math.sqrt(5)), r=.03*Math.sqrt(count/(count+4));
    p[0]+=r*Math.cos(a);
    p[1]+=r*Math.sin(a);
    p[2]+=r*Math.cos(a*2);
  }
}

// The ATLAS home renderer (atlas/app/js/lab.js, Cosmos), without the
// opening wordmark or page scroll sequences. Each track is always present.
// Both views and all saved studies share the same two sets of geometry.
function mapModel(songs) {
  const groups=genres.map((name,genre)=>({name,genre,indices:[]}));
  const colours=palettes.genre.slice();
  songs.forEach((t,i)=>{
    const group=groups[t.genre];
    group.indices.push(i);
    if (t.familyName) group.name=t.familyName;
    if (t.colour) colours[t.genre]=t.colour;
  });
  const model={songs,groups,colours,points:soundMap(songs)};
  fanDuplicates(model.points);
  return model;
}
function mapColours(model,palette) {
  return palette==='genre'?model.colours:palettes[palette];
}

// Every point drawn is a song. The web page's dust and fixed stars are left out: here a dot can be picked,
// and one that can't would be in the way (Joey, Dec 21).
function orbitLayout(model) {
  if (model.layout) return model.layout;
  const tracks=model.songs, N=tracks.length;
  let s0 = 977;
  const rnd = () => ((s0 = Math.imul(s0 ^ (s0 >>> 15), 2246822507) ^ Math.imul(s0 ^ (s0 >>> 13), 3266489909), (s0 ^= s0 >>> 16) >>> 0) / 4294967296);
  const F = (n = N) => new Float32Array(n);
  const gx = F(), gy = F(), gz = F();               // the constellation (the sound map)
  const ar = F(), ar2 = F(), aa = F(), aw = F();    // the system: orbit radius (loose, then exact), angle, speed
  const delay = F(), size = F(), base = F();
  const slot = new Uint8Array(N);
  const pl=Float32Array.from(tracks,t=>t.plays||0);
  let maxPlays = 1; for (let i = 0; i < N; i++) if (pl[i] > maxPlays) maxPlays = pl[i];
  // Most songs have a few plays and a handful have hundreds, so sizes go by the logarithm.
  const heat = (i) => Math.log1p(pl[i]) / Math.log1p(maxPlays);

  // the constellation: songs where the sound map puts them
  for (let i = 0; i < N; i++) {
    const t = tracks[i], g = model.points[i], q = Math.pow(heat(i), 1.6);
    gx[i] = g[0]; gy[i] = g[1] * 0.8; gz[i] = g[2];
    size[i] = 1.3 + 2.4 * q; base[i] = 0.66 + 0.34 * q; slot[i] = t.genre;
  }
  for (let i = 0; i < N; i++) delay[i] = clamp01(0.7 * Math.min(1, Math.hypot(gx[i], gz[i]) / 1.3) + 0.3 * rnd());

  // The system lays the map out flat. A real sound map is long and thin and bunched up, so it uses the map's two
  // widest directions, each spread out: half by rank (even), half by position (so clusters stay clusters).
  const spread = (vals) => {
    const n = vals.length, idx = Array.from({ length: n }, (_, i) => i).sort((p, q) => vals[p] - vals[q]), out = F(n);
    if (!n) return out;
    const lo = vals[idx[Math.floor(n * 0.02)]], hi = vals[idx[Math.min(n - 1, Math.floor(n * 0.98))]], span = hi - lo || 1;
    idx.forEach((i, k) => { out[i] = 0.55 * (n > 1 ? k / (n - 1) * 2 - 1 : 0) + 0.45 * Math.max(-1.15, Math.min(1.15, (vals[i] - lo) / span * 2 - 1)); });
    return out;
  };
  const wide = [0, 1, 2].map((k) => { let m = 0, v = 0; for (const g of model.points) m += g[k]; m /= N || 1; for (const g of model.points) v += (g[k] - m) ** 2; return [v, k]; }).sort((p, q) => q[0] - p[0]);
  const mu = spread(Float32Array.from(model.points, (g) => g[wide[0][1]])), mv = spread(Float32Array.from(model.points, (g) => g[wide[1][1]]));

  // A band of orbits per decade, oldest in the middle, and a busy decade gets a wider band. Along the band a song
  // sits in the order of its direction on the map, evenly spaced: every band is a full ring, and a sound is an
  // arc of colour on it. Loose at first (ar); once the page asks for order, each year is its own orbit (ar2).
  const decs = [...new Set(tracks.filter((t) => t.year > 0).map((t) => Math.floor(t.year / 10) * 10))].sort((p, q) => p - q);
  const rings = decs.map((d) => d + 's');
  if (tracks.some((t) => !(t.year > 0)) || !rings.length) rings.push('Undated');
  const K = rings.length, R0 = 0.16;
  const ringOf = (t) => (t.year > 0 ? decs.indexOf(Math.floor(t.year / 10) * 10) : K - 1);
  const inRing = Array.from({ length: K }, () => []);
  for (let i = 0; i < N; i++) inRing[ringOf(tracks[i])].push(i);
  const wts = inRing.map((r) => Math.sqrt(r.length)), wMax = Math.max(1, ...wts);
  const wid = wts.map((w) => Math.max(w, wMax * 0.3)), wSum = wid.reduce((p, q) => p + q, 0);
  const edge = [R0]; for (let k = 0; k < K; k++) edge.push(edge[k] + wid[k] / wSum * (1 - R0));
  const yearR = (k, y) => edge[k] + (edge[k + 1] - edge[k]) * (0.08 + 0.84 * (y + 0.5) / 10);
  for (let k = 0; k < K; k++) {
    const r = inRing[k], n = r.length, lo = edge[k], w = edge[k + 1] - lo, dir = new Map(r.map((i) => [i, Math.atan2(mv[i], mu[i])]));
    r.sort((p, q) => dir.get(p) - dir.get(q));
    r.forEach((i, j) => {
      const y = tracks[i].year;
      ar[i] = lo + w * (0.08 + 0.84 * (y > 0 ? ((y % 10) + rnd()) / 10 : rnd()));   // the year within the decade, inside to outside
      ar2[i] = y > 0 ? yearR(k, y % 10) : ar[i];
      aa[i] = (j + 0.5 + (rnd() - 0.5) * 0.9) / n * TAU;
    });
  }
  for (let i = 0; i < N; i++) aw[i] = Math.min(9, Math.pow(Math.max(0.08, ar[i]), -1.5));

  // The most played songs are marked sites on the system.
  const sites = Array.from({ length: N }, (_, i) => i).sort((p, q) => pl[q] - pl[p]).slice(0, 7).filter((i) => pl[i] > 0);

  return model.layout={N,gx,gy,gz,delay,ar,ar2,aa,aw,slot,size,base,sites,K,rings,edge,yearR};
}

// Pan is expressed in viewport units, so a saved camera can be resized.
// Scaling both the radius and the focal length keeps the pointer anchored.
function camera(v,w,h) {
  const portrait=h>w*1.15;
  const cxG=w*(.5+v.panX), cyG=h*(.5+v.panY);
  const cxA=w*((portrait ? .5 : .58)+v.panX),cyA=h*((portrait ? .44 : .5)+v.panY);
  const RG=Math.min(w*(portrait ? .56 : .42),h*.62)/.9*v.zoom;
  const RS=(portrait?Math.max(w*1.2,h*.62):Math.max(w*.52,h*.74))*v.zoom;
  const ring=v.mode==='rings';
  return {w,h,portrait,cxG,cyG,cxA,cyA,RG,RS,x:ring?cxA:cxG,y:ring?cyA:cyG};
}
function zoomAround(v,cam,zoom,x=cam.w/2,y=cam.h/2) {
  const after=clamp(zoom,minZoom,maxZoom);
  const k=1-after/v.zoom;
  v.zoom=after;
  panCamera(v,cam,(x-cam.x)*k,(y-cam.y)*k);
}

// Project and bucket into reusable arrays. px, py and pa are where each song can be picked.
function createOrbitFrame(ctx,model,v) {
  const {N,gx,gy,gz,delay,ar,ar2,aa,aw,slot,size,base,sites,K,rings,edge,yearR}=orbitLayout(model);
  const tracks=model.songs;
  const F=()=>new Float32Array(N);
  const px=F(), py=F(), pa=F();
  const ALEV=10, KMAX=genres.length*ALEV;
  const keyOf=new Int32Array(N), xs=F(), ys=F(), ss=F();
  const counts=new Int32Array(KMAX+1), orderBuf=new Int32Array(N);
  const ink=a=>`rgba(${INK.join(',')},${a.toFixed(3)})`;
  let styles,fogColours,palette,far=0,paled=-1;
  function updateStyles() {
    palette=v.palette;
    paled=pale();
    fogColours=mapColours(model,palette).map(hexRgb);
    const rgb=fogColours.map(c=>c.map((n,i)=>Math.round(lerp(n,INK[i],paled))));
    styles=rgb.flatMap(c=>Array.from({length:ALEV},(_,i)=>`rgba(${c.join(',')},${(i+1)/ALEV})`));
  }

  // In steps, so that zooming does not make the colours anew for every picture.
  const pale=()=>Math.round(lerp(.1,.35,far)*20)/20;

  let W,H,dpr,RG,cxG,cyG,ct,st,FG,RS,cxA,cyA,FA;
  let time=0,dtF=.016,still=true,star=v.tag,lift=0;
  let morph=Number(v.mode==='rings'),order=Number(v.ordered);
  // `v` is where the camera is going. `eye` is where it is, and what is drawn. The two views have a tilt each.
  const eye={get mode(){return v.mode;},zoom:v.zoom,panX:v.panX,panY:v.panY,rotation:v.rotation,sky:0,disc:0};
  const speed={zoom:0,x:0,y:0,turn:0,sky:0,disc:0}, parts=Object.keys(speed);
  // The point that stays in its place while the zoom changes (null: the middle), and what the drag did lately.
  let gliding=false, soft=SOFT, held=null, lately=[];
  const frame={model,v,px,py,pa,update,advance,draw,hover:-1,dragging:false,
    arrive,grab,drag,letGo,pinch,zoomBy,turnBy,panBy,go,get gliding(){return gliding;},
    get active(){
      return !still && (settling || gliding || v.motion || swapT<Math.max(RET,swapDur) ||
        morph!==Number(v.mode==='rings') || order!==Number(v.ordered));
    },get time(){return time;},get years(){return yearNames.map(y=>y.Y);},get morph(){return morph;},get order(){return order;},get still(){return still;}};
  // Following another song is a move, not a cut (swapT counts the seconds since; RET is how long the bracket takes).
  // Where the map stays as it is (the constellation), the bracket glides over to the new song. Where the map turns
  // to hold the song (the system), the bracket closes on the song where you clicked it, the old one fades, and the
  // system turns the short way round to bring it to where it held the last one (swapDur, longer the further it is).
  const RET = 0.55, TEXT = 0.3;   // TEXT: how far through RET the tag changes its words, unseen
  let star0 = star, swapT = 9, swapDur = 0, swing0 = 0, swingNow = 0, glide = false, oldShown = false, fromX = 0, fromY = 0, fl0x = false, fl0y = false;
  let settling = false;
  let retX = 0, retY = 0, retSeen = false, retFx = false, retFy = false;
  let oE = 0, sA = 0.4, cA = Math.sqrt(1 - sA * sA), RSe = 0;   // how ordered the system is this frame, and its tilt
  // The tilt each view is going to. The one that is not on show waits at its home.
  const skyTo=()=>{
    const portrait=H>W*1.15;
    return v.mode==='genres'?cameraTilt(v,portrait):homeTilt('genres',false,portrait);
  };
  const discTo=()=>v.mode==='rings'?v.tilt-homeTilt('rings',v.ordered):0;
  // What is still to go, for each part of the camera. The zoom is counted in steps of the same size to the eye.
  // The pan is counted from where the zoom alone would have it, so the held point does not slide meanwhile.
  function pinned(zoom) {
    const {x,y}=camera(v,W,H), k=1-zoom/v.zoom;
    return {x:v.panX+((held?held.x:W/2)-x)/W*k,y:v.panY+((held?held.y:H/2)-y)/H*k};
  }
  function toGo() {
    const at=pinned(eye.zoom), lap=2*TAU, turn=eye.rotation-v.rotation;
    return {zoom:Math.log(eye.zoom/v.zoom),x:eye.panX-at.x,y:eye.panY-at.y,
      turn:turn-lap*Math.round(turn/lap),sky:eye.sky-skyTo(),disc:eye.disc-discTo()};
  }
  const atRest=left=>parts.every(k=>Math.abs(left[k])<1e-4 && Math.abs(speed[k])<2e-3);
  // Puts the camera where it was going, at once.
  function arrive() {
    Object.assign(eye,{zoom:v.zoom,panX:v.panX,panY:v.panY,rotation:v.rotation,sky:skyTo(),disc:discTo()});
    for (const k of parts) speed[k]=0;
    gliding=false;
    soft=SOFT;
    held=null;
  }
  function travel(dt) {
    const left=toGo(), steps=Math.ceil(dt/.004), h=dt/steps;
    for (let n=0;n<steps;n++) for (const k of parts) {
      speed[k]-=(SPRING*SPRING*left[k]+2*soft*SPRING*speed[k])*h;
      left[k]+=speed[k]*h;
    }
    if (atRest(left)) { arrive(); return; }
    eye.zoom=v.zoom*Math.exp(left.zoom);
    const at=pinned(eye.zoom);
    eye.panX=at.x+left.x;
    eye.panY=at.y+left.y;
    eye.rotation=v.rotation+left.turn;
    eye.sky=skyTo()+left.sky;
    eye.disc=discTo()+left.disc;
  }
  function place() {
    const cam=frame.cam=camera(eye,W,H);
    ({RG,cxG,cyG,RS,cxA,cyA}=cam);
    FG=RG*3.4;
    FA=RS*2.6;
    ct=Math.cos(eye.sky);
    st=Math.sin(eye.sky);
    far=farAway(eye.zoom);
    if (v.palette!==palette || pale()!==paled) updateStyles();
  }

  /* What moves the camera. Each of these is followed by a paint. */
  const kick=(k,by)=>{ speed[k]+=2*SOFT*SPRING*by; };
  // `by` is a logarithm: the same number in and out are the same step.
  function zoomBy(by,x=W/2,y=H/2,push=true) {
    const was=v.zoom;
    zoomAround(v,camera(v,W,H),was*Math.exp(by),x,y);
    soft=SOFT;
    held={x,y};
    const got=Math.log(v.zoom/was);
    // However hard it is thrown at the end, it arrives there at a speed the spring can catch.
    if (Math.abs(got)<Math.abs(by)) speed.zoom=clamp(speed.zoom,-4,4);
    const past=clamp(Math.sign(by)*Math.log(eye.zoom/v.zoom),0,GIVE);
    if (push) kick('zoom',KICK*got+LEAN*clamp(by-got,-.06,.06)*(1-past/GIVE));
  }
  function turnBy(across,down) {
    soft=SOFT;
    turnCamera(v,camera(v,W,H),across,down);
    kick('turn',KICK*across);
  }
  function panBy(dx,dy) {
    soft=SOFT;
    panCamera(v,camera(v,W,H),dx,dy);
    kick('x',KICK*dx/W);
    kick('y',KICK*dy/H);
  }
  // To a camera of its own, such as home. It gets there without any swing, which is for a hand on the map.
  function go(to) {
    Object.assign(v,to);
    soft=1;
    held=null;
  }
  // A hand on the map stops it where it is.
  function grab() {
    lately=[];
    if (!gliding) return;
    const {sky,disc}=toGo();
    Object.assign(v,{zoom:clamp(eye.zoom,minZoom,maxZoom),panX:eye.panX,panY:eye.panY,rotation:wrapDrag(eye.rotation)});
    const tilted=v.mode==='rings'?disc:sky;
    if (Math.abs(tilted)>1e-3) turnCamera(v,camera(v,W,H),0,tilted);
    arrive();
  }
  // While it is held the map stays under the pointer: no spring.
  function drag(dx,dy,pan,at) {
    const cam=camera(v,W,H);
    if (pan) panCamera(v,cam,dx,dy);
    else turnCamera(v,cam,dx*.006,dy*Math.PI/(2*cam.h));
    arrive();
    lately.push({dx,dy,pan,at});
  }
  // Two fingers on a screen: a the middle between them and their distance, before and after.
  function pinch(a,b) {
    const cam=camera(v,W,H);
    zoomAround(v,cam,v.zoom*b.d/a.d,a.x,a.y);
    panCamera(v,cam,b.x-a.x,b.y-a.y);
    arrive();
  }
  // Let go while it moved, the map goes on for a moment and eases to a stop.
  function letGo(at) {
    const last=lately.filter(one=>at-one.at<80), pan=last.at(-1)?.pan;
    const time=clamp(at-(lately[0]?.at??at),16,80)/1000, most=2.5*W;
    let [x,y]=['dx','dy'].map(k=>clamp(last.reduce((sum,one)=>sum+(one.pan===pan?one[k]:0),0)/time,-most,most));
    lately=[];
    if (still || Math.hypot(x,y)<30) return;
    const cam=camera(v,W,H);
    if (pan) {
      speed.x=x/W;
      speed.y=y/H;
      panCamera(v,cam,x*REACH,y*REACH);
    } else {
      x*=.006;
      y*=Math.PI/(2*H);
      speed.turn=x;
      speed[v.mode==='rings'?'disc':'sky']=y;
      turnCamera(v,cam,x*REACH,y*REACH);
    }
  }

  function update(w,h,ratio,hold) {
    const first=W===undefined;
    still=hold;
    W=w;
    H=h;
    dpr=ratio;
    if (first || still) arrive();
    else gliding=!atRest(toGo());
    place();
    if (v.tag!==star) setStar(v.tag);
    if (still) {
      swapT=9;
      morph=Number(v.mode==='rings');
      order=Number(v.ordered);
    }
  }

  function setStar(i) {
    // Include any manual turn in the departure angle, then let the system
    // settle on its home bearing. Genres keeps its manual yaw.
    const turn=v.mode==='rings'?eye.rotation*.5:0;
    if (v.mode==='rings') v.rotation=eye.rotation=speed.turn=0;
    if (!still) {
      // start from where things are now (also when this comes in the middle of the last change): the system keeps
      // its angle and turns the short way round, the bracket leaves from where it is drawn
      const d = (aa[i] - aa[star]) + time * 0.012 * (aw[i] - aw[star]) + swingNow + turn;
      swing0 = ((d + Math.PI) % TAU + TAU) % TAU - Math.PI;
      swapDur = lerp(0.7, 1.4, Math.abs(swing0) / Math.PI); swapT = 0;
      // glide only where the map is not about to turn under the bracket: while this song is still in the constellation
      const inSystem = morph <= 0 ? 0 : easeIO(clamp01((morph - delay[i] * 0.42) / 0.58));
      oldShown = retSeen; glide = retSeen && inSystem < 0.5; fromX = retX; fromY = retY; fl0x = retFx; fl0y = retFy;
    }
    star0=star;
    star=i;
  }

  function advance(dt) {
    if (still) return;
    dtF=dt=clamp(dt,0,.05);
    if (v.motion) time+=dt;
    if (swapT<Math.max(RET,swapDur)) swapT+=dt;
    if (gliding && dt) {
      travel(dt);
      place();
    }
    const approach=(value,on,seconds)=>clamp(value+(on?dt:-dt)/seconds,0,1);
    morph=approach(morph,v.mode==='rings',1.4);
    order=approach(order,v.ordered,.85);
  }

  /* Each formation projects a point to the screen: oX, oY, size and alpha. */
  let oX = 0, oY = 0, oS = 0, oA = 0;
  let cr = 1, sr = 0, sysRot = 0;
  function pGal(i) {
    const x = gx[i] * RG, y = gy[i] * RG, z = gz[i] * RG;
    const x1 = x * cr - z * sr, z1 = x * sr + z * cr, y1 = y * ct - z1 * st, z2 = y * st + z1 * ct;
    if (z2 >= FG) { oX = oY = -99; oS = oA = 0; return; }
    const s = FG / (FG - z2);
    oX = cxG + x1 * s; oY = cyG - y1 * s; oS = size[i] * s; oA = base[i] * (0.55 + 0.45 * smooth(-RG, RG * 0.6, z2));
  }
  function pSys(i) {
    const ang = aa[i] + sysRot + time * 0.012 * aw[i], r = (ar[i] + (ar2[i] - ar[i]) * oE) * RSe;
    const x = Math.cos(ang) * r, z = Math.sin(ang) * r, z2 = z * cA;
    if (z2 > FA * 0.8) { oX = oY = -99; oS = oA = 0; return; }
    const s = FA / (FA - z2);
    oX = cxA + x * s; oY = cyA + z * sA * s; oS = size[i] * (0.5 + 0.62 * s);
    oA = base[i] * (0.5 + 0.5 * smooth(-RSe, RSe * 0.4, z2));
  }
  /* The fog. ATLAS web has a soft cloud of colour behind each genre. Here every song gives a little of its own
     colour to the space round it, so the fog is where the music is, in both views and on the way between them.
     It is worked out on a coarse grid, blurred there, and drawn at the window's size as the ground of the map. */
  const CELL=14, FOG=.24, ground=hexRgb(GROUND);
  const cloud=document.createElement('canvas'), cloudPen=cloud.getContext('2d',{alpha:false});
  let sums=new Float32Array(0), spare=sums, image=null, layGround;
  // Less than one step of a screen's colour, different for each cell. Without it the thin edge of the fog
  // shows as steps.
  const grain=Float32Array.from({length:997},(_,i)=>(Math.imul(i+1,2654435761)>>>0)/4294967296-.5);
  // A running mean over 2r+1 cells, along one direction. Three in a row are close to a true soft blur.
  function blur(from,to,lines,length,line,step,r) {
    const share=1/(2*r+1);
    for (let l=0;l<lines;l++) for (let k=0;k<4;k++) {
      const start=l*line+k, at=i=>i<0||i>=length?0:from[start+i*step];
      let sum=0;
      for (let i=0;i<r;i++) sum+=at(i);
      for (let i=0;i<length;i++) {
        sum+=at(i+r)-at(i-r-1);
        to[start+i*step]=sum*share;
      }
    }
  }
  // `size` is how wide the map is drawn, and `shown` how many songs are on it.
  function fog(c,size,shown) {
    const soft=Math.max(1,Math.min(9,Math.round(size*.055/CELL))), pad=soft*3;
    const w=Math.ceil(W/CELL)+1+2*pad, h=Math.ceil(H/CELL)+1+2*pad;
    if (sums.length!==w*h*4) { sums=new Float32Array(w*h*4); spare=new Float32Array(w*h*4); }
    if (cloud.width!==w || cloud.height!==h || !image) { cloud.width=w; cloud.height=h; image=cloudPen.createImageData(w,h); }
    sums.fill(0);
    for (let i=0;i<N;i++) {
      if (!pa[i]) continue;
      const x=Math.round(px[i]/CELL)+pad, y=Math.round(py[i]/CELL)+pad;
      if (x<0||y<0||x>=w||y>=h) continue;
      const at=(y*w+x)*4, colour=fogColours[slot[i]], a=pa[i];
      sums[at]+=colour[0]*a; sums[at+1]+=colour[1]*a; sums[at+2]+=colour[2]*a; sums[at+3]+=a;
    }
    for (let pass=0;pass<3;pass++) {
      blur(sums,spare,h,w,w*4,4,soft);
      blur(spare,sums,w,h,4,w*4,soft);
    }
    // How thick it is does not change with the zoom: songs move apart as much as the map grows. Coming closer
    // the camera goes into it, and it thins out.
    const thick=1.5*(size/CELL)**2/Math.max(1,shown), most=FOG*(1-.75*smooth(1,3.2,eye.zoom));
    for (let at=0;at<sums.length;at+=4) {
      const a=sums[at+3], t=a>0?most*(1-Math.exp(-a*thick))/a:0;
      for (let k=0;k<3;k++) image.data[at+k]=ground[k]+sums[at+k]*t+grain[(at+k)%997];
      image.data[at+3]=255;
    }
    cloudPen.putImageData(image,0,0);
    // The grid is soft already, so the quickest way to stretch it will do.
    c.imageSmoothingEnabled=true; c.imageSmoothingQuality='low';
    layGround=()=>c.drawImage(cloud,-(pad+.5)*CELL,-(pad+.5)*CELL,w*CELL,h*CELL);
    layGround();
  }

  // Where the decades are named in this picture, and how much height each name needs.
  const yearNames = [], YEAR_ROOM = 30;
  function inKeep(X,Y) {
    const k=frame.room?.keep;
    return k && X>k[0] && X<k[2] && Y>k[1] && Y<k[3];
  }
  function ringPoint(r, ang) {
    const x = Math.cos(ang) * r * RSe, z = Math.sin(ang) * r * RSe, z2 = z * cA;
    if (z2 > FA * 0.8) return false;
    const s = FA / (FA - z2); oX = cxA + x * s; oY = cyA + z * sA * s; return true;
  }
  function ringPath(c, r, steps) {
    c.beginPath();
    let pen = false;
    for (let j = 0; j <= steps; j++) {
      if (!ringPoint(r, j / steps * TAU)) { pen = false; continue; }
      if (pen) c.lineTo(oX, oY); else { c.moveTo(oX, oY); pen = true; }
    }
    c.stroke();
  }

  // where a song will be once the system has finished turning (into oX, oY): the tag picks its side from that,
  // so it does not change sides on the way
  function settled(i) {
    const eM = morph <= 0 ? 0 : easeIO(clamp01((morph - delay[i] * 0.42) / 0.58));
    let X = 0, Y = 0;
    if (eM < 1) { pGal(i); X = oX; Y = oY; }
    if (eM > 0) {
      const was = sysRot; sysRot -= swingNow; pSys(i); sysRot = was;
      if (eM < 1) { const dx = oX - X, dy = oY - Y, k = Math.sin(Math.PI * eM) * 0.2; X += dx * eM - dy * k; Y += dy * eM + dx * k; } else { X = oX; Y = oY; }
    }
    oX = X; oY = Y;
  }

  // The player bar lies over the foot of the map. The fog goes on under it, and nothing sharper.
  function underBar(c) {
    const deck=frame.room?.deck||0;
    if (!deck) return;
    c.save(); c.beginPath(); c.rect(0,H-deck,W,deck); c.clip(); layGround(); c.restore();
  }

  function draw() {
    const c = ctx;
    c.setTransform(dpr, 0, 0, dpr, 0, 0);
    c.globalCompositeOperation = 'source-over';
    const mE = easeIO(clamp01(morph));
    oE = easeIO(clamp01(order));
    const pitch=Math.asin(lerp(.4,.68,oE))+eye.disc;
    sA=Math.sin(clamp(pitch,.09,Math.PI/2));
    cA=Math.sqrt(1-sA*sA);
    RSe=RS*lerp(1,frame.cam.portrait ? .72 : .9,oE);
    const rot=.6+time*.045+eye.rotation;
    const sp = star;
    cr = Math.cos(rot); sr = Math.sin(rot);
    // a change of song under way: how far the bracket has got (tR, eased eR) and how much of the turn is still to come
    const swapping = swapT < Math.max(RET, swapDur);
    const tR = swapping ? clamp01(swapT / RET) : 1, eR = glide ? easeIO(tR) : easeOut(tR);
    swingNow = swapping && swapT < swapDur ? swing0 * (1 - easeIO(swapT / swapDur)) : 0;
    // the followed song is held up and to the right; on a tall screen nearer straight up, so it never leaves the side
    sysRot = (H > W * 1.15 ? -1.34 : -0.97) - aa[sp] - time * 0.012 * aw[sp] + eye.rotation * 0.5 + swingNow;

    // where the points are
    counts.fill(0);
    let n=0, shown=0;
    for (let i=0;i<N;i++) {
      if (v.genre>=0 && slot[i]!==v.genre) { pa[i]=0; continue; }
      let X = 0, Y = 0, sz = 0, a = 0;
      const eM = morph <= 0 ? 0 : morph >= 1 ? 1 : easeIO(clamp01((morph - delay[i] * 0.42) / 0.58));
      if (eM < 1) {
        pGal(i); X = oX; Y = oY; sz = oS; a = oA;
      }
      if (eM > 0) {
        pSys(i);
        if (eM < 1) {
          const dx = oX - X, dy = oY - Y, k = Math.sin(Math.PI * eM) * 0.2;
          X += dx * eM - dy * k; Y += dy * eM + dx * k; sz = lerp(sz, oS, eM); a = lerp(a, oA, eM);
        } else { X = oX; Y = oY; sz = oS; a = oA; }
      }
      // From far away plays count for less: no song stands out of the body the others make.
      sz = lerp(sz, 1 + (sz - 1) * 0.35, far); a = lerp(a, 0.35 + a * 0.45, far);
      // the followed song is a bigger, brighter dot; the one before it gives that up as the bracket leaves
      if (i === sp) { sz = lerp(sz, Math.max(sz, 3.6), eR); a = lerp(a, Math.max(a, 0.95), eR); }
      else if (i === star0 && eR < 1) { sz = lerp(sz, Math.max(sz, 3.6), 1 - eR); a = lerp(a, Math.max(a, 0.95), 1 - eR); }
      px[i] = X; py[i] = Y; pa[i] = a; shown++;
      if (a < 0.03 || X < -8 || Y < -8 || X > W + 8 || Y > H + 8) continue;
      const k = slot[i] * ALEV + Math.max(0, Math.min(ALEV - 1, Math.round(a * ALEV) - 1));
      keyOf[n] = k; xs[n] = X; ys[n] = Y; ss[n] = sz; counts[k + 1]++; n++;
    }
    fog(c, lerp(RG,RSe,mE), shown);

    // what the system is drawn on: the decade bands, and once it is ordered the year orbits, the axes and a scale
    c.lineWidth = 1;
    if (mE > 0.02) {
      const al = mE * mE;
      c.strokeStyle = ink(lerp(0.11, 0.2, oE) * al);
      for (let k = 0; k <= K; k++) ringPath(c, edge[k], 160);
      if (oE > 0.02) {
        c.strokeStyle = ink(0.07 * oE * al);
        for (let k = 0; k < K; k++) for (let y = 0; y < 10; y++) ringPath(c, yearR(k, y), 96);
        c.strokeStyle = ink(0.1 * oE * al);
        c.beginPath();
        for (const ang of [0, TAU / 4]) { if (ringPoint(1.12, ang)) { c.moveTo(oX, oY); if (ringPoint(1.12, ang + Math.PI)) c.lineTo(oX, oY); } }
        c.stroke();
        c.strokeStyle = ink(0.34 * oE * al);
        c.beginPath();
        for (let j = 0; j < 72; j++) {
          const ang = j / 72 * TAU;
          if (!ringPoint(1.012, ang)) continue;
          const X0 = oX, Y0 = oY;
          if (ringPoint(j % 6 ? 1.03 : 1.055, ang)) { c.moveTo(X0, Y0); c.lineTo(oX, oY); }
        }
        c.stroke();
      }
      if (ringPoint(0, 0)) { c.fillStyle = ink(0.5 * al); c.fillRect(oX - 6, oY, 13, 1); c.fillRect(oX, oY - 6, 1, 13); }
    }

    // the points
    for (let k = 1; k <= KMAX; k++) counts[k] += counts[k - 1];
    for (let j = 0; j < n; j++) orderBuf[counts[keyOf[j]]++] = j;
    let cur = -1;
    for (let q = 0; q < n; q++) {
      const j = orderBuf[q], k = keyOf[j];
      if (k !== cur) { c.fillStyle = styles[k]; cur = k; }
      const h = ss[j];
      c.fillRect(xs[j] - h / 2, ys[j] - h / 2, h, h);
    }

    // The decades' names, over the points and with the ring and the dots cleared from behind each. The newest
    // is named first, and an older one only where it has a line to itself.
    yearNames.length = 0;
    // With the header and the player bar out of the way, names may use the height those had.
    const above = frame.room?.bare ? 24 : 100, below = H - (frame.room?.bare ? 24 : 96);
    if (mE > 0.02) {
      const al = mE * mE;
      c.font = `10.5px ${MONO}`; c.textBaseline = 'middle'; c.textAlign = 'right';
      try { c.letterSpacing = '0.08em'; } catch (e) { /* older browsers draw it unspaced */ }
      for (let k = K - 1; k >= 0; k--) {
        if (!ringPoint(edge[k], TAU / 4)) continue;
        if (oX < 70 || oX > W - 20 || oY < above || oY > below || inKeep(oX, oY)) continue;
        if (yearNames.length && yearNames[yearNames.length - 1].Y - oY < YEAR_ROOM) continue;
        const name = rings[k].toUpperCase(), X0 = oX - 16 - c.measureText(name).width;
        c.save(); c.beginPath(); c.rect(X0, oY - 8, oX - 8 - X0, 16); c.clip(); c.globalAlpha = 0.85 * al; layGround(); c.restore();
        c.fillStyle = ink(lerp(0.62, 0.8, oE) * al); c.fillText(name, oX - 12, oY);
        c.fillStyle = ink(0.5 * al); c.fillRect(oX - 7, oY, 7, 1);
        yearNames.push({ X0, X1: oX, Y: oY });
      }
    }

    if (!v.labels) { underBar(c); return; }
    // the followed song: a bracket around it and a leader out to its tag (the tag itself is on the page)
    const onStage = (X, Y) => X > -20 && X < W + 20 && Y > -20 && Y < H + 20;
    const moving = tR < 1, sx = moving && glide ? lerp(fromX, px[sp], eR) : px[sp], sy = moving && glide ? lerp(fromY, py[sp], eR) : py[sp];
    const vis=pa[sp]>.05 && onStage(sx,sy), retA=vis?1:0;
    // The tag hangs off the bracket. During a change it keeps the old words, place and side until they have faded
    // (TEXT), then takes the new ones on the side the song will end on, so it never changes sides on the way.
    const old = moving && !glide && tR < TEXT;   // still beside the song before this one
    const tx = old ? px[star0] : sx, ty = old ? py[star0] : sy;
    let flipX = tx > W - Math.min(360, W * 0.6), flipY = ty < 170;
    if (swapping && tR < TEXT) { flipX = fl0x; flipY = fl0y; }
    else if (swapping) { settled(sp); flipX = oX > W - Math.min(360, W * 0.6); flipY = oY < 170; }
    const seen = old ? oldShown && pa[star0] > 0.05 && onStage(tx, ty) : vis;
    const tagK = !moving ? 1 : tR < TEXT ? 1 - tR / TEXT : smooth(glide ? 0.55 : 0.4, 1, tR);
    const r = 11, dx = flipX ? -1 : 1, dy = flipY ? 1 : -1;
    const bracket = (X, Y, q, al) => {
      c.strokeStyle = ink(0.92 * al); c.lineWidth = 1; c.beginPath();
      for (const ux of [-1, 1]) for (const uy of [-1, 1]) { c.moveTo(X + ux * q, Y + uy * (q - 4)); c.lineTo(X + ux * q, Y + uy * q); c.lineTo(X + ux * (q - 4), Y + uy * q); }
      c.stroke();
    };
    // gliding, it is one bracket on its way; otherwise a new one closes on the new song while the old one fades where it was
    const inA = moving && !glide ? smooth(0, 0.5, tR) : 1;
    if (retA * inA > 0.01) bracket(sx, sy, r + (moving && !glide ? 14 * (1 - eR) : 0), retA * inA);
    if (moving && !glide && oldShown && pa[star0] > 0.05 && onStage(px[star0], py[star0])) bracket(px[star0], py[star0], r, 1 - smooth(0, 0.45, tR));
    // The page's own words (the headline, the count) can be where the tag would go. It moves up or down clear of
    // them, whichever is nearer and still on the screen, and the leader is drawn longer to reach it.
    let liftTo = 0;
    const room=seen?frame.room:null;
    if (room && room.keep) {
      const k = room.keep, m = 12, ax0 = tx + dx * (r + 60), top = ty + dy * (r + 20) - 14;
      const X0 = Math.max(10, Math.min(W - room.w - 10, flipX ? ax0 - room.w : ax0));
      if (X0 < k[2] && X0 + room.w > k[0] && top < k[3] + m && top + room.h > k[1] - m) {
        const up = k[1] - m - room.h - top, down = k[3] + m - top;
        const upOk = top + up > 96, downOk = top + down + room.h < Math.min(H - 8, room.floor ?? H);
        liftTo = upOk && (!downOk || -up <= down) ? up : downOk ? down : up;
      }
    }
    if (room) {
      const top=ty+dy*(r+20)-14;
      liftTo=clamp(top+liftTo,room.ceiling,room.floor-room.h)-top;
    }
    // it slides there; unseen (or with motion off) it is simply there
    if (still || tagK < 0.03 || Math.abs(liftTo - lift) < 0.5) lift = liftTo;
    else { lift += (liftTo - lift) * (1 - Math.exp(-dtF * 9)); }
    settling = Math.abs(liftTo - lift) >= .5;
    const tagY = ty + dy * (r + 20) + lift, ly = tagY < ty ? -1 : 1;
    if (seen && tagK > 0.01) {
      c.strokeStyle = ink(0.5 * tagK); c.lineWidth = 1; c.beginPath();
      c.moveTo(tx + dx * r, ty + ly * r); c.lineTo(tx + dx * (r + 20), tagY); c.lineTo(tx + dx * (r + 52), tagY); c.stroke();
    }
    retX = sx; retY = sy; retSeen = retA * inA > 0.01; retFx = flipX; retFy = flipY;

    // the most played songs as marked sites, once the system has formed
    const sa = smooth(0.85, 1, mE) * (1 - smooth(0.25, 0.6, far));
    if (sa > 0.02) {
      c.font = `10.5px ${MONO}`; c.textBaseline = 'middle'; c.textAlign = 'left';
      const placed = [{ X: tx + dx * 160, Y: ty + dy * 40 + lift, w: 380, h: 110 }];
      for (const i of sites) {
        if (i === sp || pa[i] < 0.3) continue;
        const X = px[i], Y = py[i];
        if (X < 40 || X > W - 260 || Y < above + 20 || Y > below - 14 || inKeep(X, Y) || inKeep(X + 200, Y)) continue;
        if (placed.some((p) => Math.abs(p.X - X) < p.w && Math.abs(p.Y - Y) < p.h)) continue;
        const title = tracks[i].name.length > 26 ? tracks[i].name.slice(0, 25) + '…' : tracks[i].name;
        const end = X + 48 + c.measureText(title.toUpperCase()).width;
        if (yearNames.some((y) => Math.abs(y.Y - Y) < 14 && X - 8 < y.X1 && end > y.X0)) continue;
        placed.push({ X, Y, w: 240, h: 22 });
        const k = sa * (i === star0 && moving ? eR : 1);   // the song just left gets its site mark back as the bracket goes
        c.strokeStyle = ink(0.7 * k); c.beginPath(); c.arc(X, Y, 5.5, 0, TAU); c.stroke();
        c.fillStyle = ink(0.32 * k); c.fillRect(X + 8, Y, 34, 1);
        c.fillStyle = ink(0.72 * k); c.fillText(title.toUpperCase(), X + 48, Y);
      }
    }
    const hover=frame.hover;
    if (hover >= 0 && hover !== sp && pa[hover] > 0.05) { c.strokeStyle = ink(0.8); c.beginPath(); c.arc(px[hover], py[hover], 8, 0, TAU); c.stroke(); }
    underBar(c);
    frame.onTag?.(moving && tR<TEXT?star0:sp,tx+dx*(r+60),tagY,flipX,seen?tagK:0);
  }

  return frame;
}

function pickSong({px,py,pa},x,y,radius=7) {
  let best=-1, nearest=radius*radius;
  for (let i=0;i<px.length;i++) {
    if (pa[i]<.08) continue;
    const dx=px[i]-x, dy=py[i]-y, d=dx*dx+dy*dy;
    if (d<nearest) { nearest=d; best=i; }
  }
  return best;
}

function panCamera(v,cam,dx,dy) {
  v.panX=clamp(v.panX+dx/cam.w,-maxZoom,maxZoom);
  v.panY=clamp(v.panY+dy/cam.h,-maxZoom,maxZoom);
}
function turnCamera(v,cam,dx,dy) {
  v.rotation=wrapDrag(v.rotation+dx);
  if (dy) v.tilt=clamp(cameraTilt(v,cam.portrait)+dy,v.mode==='rings' ? Math.PI/30 : -Math.PI/2,Math.PI/2);
}
function mapKey(event,frame,resetMap,play,redraw) {
  const {key,shiftKey}=event;
  if (event.ctrlKey||event.metaKey||event.altKey) return;
  const dx=Number(key==='ArrowRight')-Number(key==='ArrowLeft');
  const dy=Number(key==='ArrowDown')-Number(key==='ArrowUp');
  if (dx||dy) {
    if (shiftKey) frame.panBy(40*dx,40*dy);
    else frame.turnBy(.12*dx,.08*dy);
  } else if (['+','=','-'].includes(key)) {
    frame.zoomBy(Math.log(key==='-' ? .8 : 1.25));
  } else if (key==='0'||key==='Home') resetMap();
  else if (key==='Enter') play();
  // Space is the player's, here as everywhere: it pauses and goes on.
  else return;
  event.preventDefault();
  event.stopPropagation();
  redraw();
}

/* A Mac's trackpad goes on sending a scroll after the fingers have left it, slower and slower. Followed to its
   end the map would creep to a halt. So once a scroll is seen to die down, the map takes COAST seconds of its
   speed in one go, and what still comes of that scroll is left out. Fingers that go on after all are heard
   again: they do not slow down as a scroll by itself does. Gives how far to zoom, and whether that was a push. */
const COAST=.25;
function scrollReader() {
  let at=-1e9, last=0, most=0, falls=0, span=.016, dying=null;
  return (by,now)=>{
    const since=(now-at)/1000;
    if (since>.09 || by*last<0) { most=falls=0; span=.016; dying=null; }
    else span+=(clamp(since,.004,.09)-span)*.3;
    falls=Math.abs(by)<Math.abs(last) ? falls+1 : Math.abs(by)>Math.abs(last)*1.05 ? 0 : falls;
    most=Math.max(most,Math.abs(by));
    at=now;
    last=by;
    if (dying && Math.abs(by)<=1.25*dying.by*Math.exp((dying.at-now)/600)) return {by:0};
    if (dying) { dying=null; most=Math.abs(by); falls=0; }
    if (falls<3 || Math.abs(by)>.8*most) return {by,push:true};
    dying={by:Math.abs(by),at:now};
    return {by:by*COAST/span,push:false};
  };
}

// `pressSong` is a click on a dot. With the right button or Shift it is `selectSong`: that only selects it.
function bindMap(canvas, frame, selectSong, pressSong, resetMap, play, redraw, hideRest) {
  const view=frame.v, skyModel=frame.model;
  const pointers=new Map();
  const scroll=scrollReader();
  const relative=event=>{
    const box=canvas.getBoundingClientRect();
    return {
      x:Number.isFinite(event.clientX)?event.clientX-box.left:box.width/2,
      y:Number.isFinite(event.clientY)?event.clientY-box.top:box.height/2,
    };
  };
  const midpoint=()=>{
    const [a,b]=pointers.values();
    return {x:(a.x+b.x)/2,y:(a.y+b.y)/2,d:Math.max(1,Math.hypot(a.x-b.x,a.y-b.y))};
  };
  const hit=event=>{
    const {x,y}=relative(event);
    return pickSong(frame,x,y,event.pointerType==='touch'?16:7);
  };
  let drag=false,panning=false;
  function clearHover() {
    if (frame.hover<0) return;
    frame.hover=-1;
    canvas.parentElement.querySelector('.hover-song').hidden=true;
    if (!frame.active && frame.cam) frame.draw();
    canvas.style.cursor='';
  }
  canvas.addEventListener('pointerleave',clearHover);
  canvas.addEventListener('contextmenu',event=>event.preventDefault());
  // The outline is for someone who got here with Tab. The map fills the window, so after a click and a key
  // press the browser's own rule would draw a frame round everything.
  canvas.addEventListener('keyup',event=>{ if (event.key==='Tab') canvas.classList.add('tabbed-to'); });
  canvas.addEventListener('blur',()=>canvas.classList.remove('tabbed-to'));
  canvas.addEventListener('keydown',event=>{
    clearHover();
    mapKey(event,frame,resetMap,play,redraw);
  });
  canvas.addEventListener('pointerdown',event=>{
    if (pointers.size>=2 || event.button>2) return;
    event.preventDefault();
    canvas.classList.remove('tabbed-to');
    canvas.focus({preventScroll:true});
    canvas.setPointerCapture(event.pointerId);
    clearHover();
    frame.dragging=true;
    frame.grab();
    pointers.set(event.pointerId,relative(event));
    panning=event.shiftKey || event.button!==0;
    drag=pointers.size>1;
  });
  canvas.addEventListener('pointermove',event=>{
    const prev=pointers.get(event.pointerId);
    if (!prev) {
      if (pointers.size || event.pointerType==='touch') return;
      // A name would stay behind while its dot moves on.
      if (frame.gliding) { clearHover(); return; }
      const i=hit(event);
      if (frame.hover===i) return;
      if (i<0 || !view.labels || i===view.tag) { clearHover(); return; }
      frame.hover=i;
      const t=skyModel.songs[i],hint=canvas.parentElement.querySelector('.hover-song');
      const {px,py,cam}=frame;
      hint.textContent=t.name+' · '+t.artist;
      hint.hidden=false;
      hint.style.left=clamp(px[i]+12,4,cam.w-hint.offsetWidth-4)+'px';
      const y=py[i];
      hint.style.top=(y<110?y+14:y-hint.offsetHeight-12)+'px';
      if (!frame.active && frame.cam) frame.draw();
      canvas.style.cursor='pointer';
      return;
    }
    const pos=relative(event);
    const dx=pos.x-prev.x,dy=pos.y-prev.y;
    if (!drag && Math.hypot(dx,dy)<4) return;
    drag=true;
    if (pointers.size===2) {
      const a=midpoint();
      pointers.set(event.pointerId,pos);
      frame.pinch(a,midpoint());
    } else {
      pointers.set(event.pointerId,pos);
      frame.drag(dx,dy,panning || event.shiftKey,event.timeStamp);
    }
    redraw();
  });
  function end(event) {
    if (!pointers.delete(event.pointerId)) return;
    if (pointers.size===0) frame.dragging=false;
    if (event.type==='pointerup' && drag && pointers.size===0) frame.letGo(event.timeStamp);
    if (event.type==='pointerup' && !drag) {
      const i=hit(event);
      if (i>=0) (panning || event.ctrlKey ? selectSong : pressSong)(i);
    }
    redraw();
  }
  for (const type of ['pointerup','pointercancel','lostpointercapture']) canvas.addEventListener(type,end);
  // Twice beside every dot. Twice on a dot is about that song.
  canvas.addEventListener('dblclick',event=>{ if (hit(event)<0) hideRest(); });
  // Safari delivers native trackpad pinches as GestureEvents. Chromium
  // sends Ctrl+wheel, while touchscreens use the two pointers above.
  let scale;
  canvas.addEventListener('gesturestart',event=>{
    event.preventDefault();
    if (pointers.size>=2) return;
    scale=1;
    clearHover();
  });
  canvas.addEventListener('gesturechange',event=>{
    if (!scale || pointers.size>=2 || !(event.scale>0)) return;
    event.preventDefault();
    const {x,y}=relative(event);
    frame.zoomBy(Math.log(event.scale/scale),x,y);
    scale=event.scale;
    redraw();
  });
  canvas.addEventListener('gestureend',()=>{scale=null;});
  canvas.addEventListener('wheel',event=>{
    event.preventDefault();
    clearHover();
    const {x,y}=relative(event);
    const delta=event.deltaY*(event.deltaMode===1?18:event.deltaMode===2?canvas.clientHeight:1);
    const {by,push}=scroll(-delta*(event.ctrlKey ? .009 : .0016),event.timeStamp);
    if (!by) return;
    frame.zoomBy(by,x,y,push);
    redraw();
  },{passive:false});
}

return {mapModel, createOrbitFrame, bindMap, homeCamera, clamp, genres, webFamilies};
})();
