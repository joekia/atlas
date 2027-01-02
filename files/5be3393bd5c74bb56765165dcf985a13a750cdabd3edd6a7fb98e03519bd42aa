'use strict';

// Desktop port of design/playground/map.js and navigation.js. This file owns the geometry, the camera and
// the hand on the map: where every song is at home in a picture and where it is shown, which song the
// pointer is on, a press that holds a song, the clock of the opening, and the canvases under the top one.
// What a picture looks like is not decided here. That is the look's (orbit-look.js), which is called at
// fixed places of every picture: see `draw`. No sample tracks or review controls.
const OrbitMap = (() => {
const genres=['Rock & Alt','Electronic','Hip-Hop & Rap','Pop','Jazz & Blues','R&B & Soul','Classical & Score','Folk & Country','Other'];
const webFamilies=['Hip-Hop & Rap','R&B & Soul','Jazz & Blues','Classical & Score','Folk & Country',
  'Electronic','Rock & Alt','Pop','Other'];
// A song whose album has no colour of its own wears its genre's.
const genreColours=['#2BC4A5','#4C9BE0','#9B6CF0','#9CCBF2','#7FE3C9','#D58BB0','#D5DAE0','#C8B68A','#8A929C'];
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
const INK = [237, 237, 237];
const MONO = '"IBM Plex Mono", ui-monospace, "SF Mono", monospace';

const minZoom=.45, maxZoom=12;
/* The camera has weight: it is drawn by a spring to where it was sent. SPRING is how strong that spring is,
   SOFT how much of its swing is damped. At 1 there is none, and at .66 it goes a twelfth too far and comes
   back: Joey found that a bit much. What it is now eases to a stop, and the swing can hardly be seen. KICK is how much of a move is felt at once, LEAN how much a push against the end of the zoom
   still moves it, and GIVE how far past that end it can be pushed at most. REACH is how long, in seconds, the map would keep the speed it is let go with. */
const SPRING=9, SOFT=.86, KICK=.4, LEAN=.3, GIVE=.05, REACH=2*SOFT/SPRING;
// A press on a song that stays put for this many seconds holds the song. One that moves sooner turns the map.
const HOLD=.2;
/* In page dots: how far beside a song a press still finds it, how far a press may slip and still be a click, and how far from
   the first of two quick clicks the second one is still about the same song. A finger is less exact than a mouse. (How far a
   mouse reaches is the look's: `pick`.) `rest`, in seconds: a finger that let go sooner than that only tapped slowly. */
const MOUSE={slip:4,near:6}, FINGER={reach:16,slip:10,near:24,rest:.35};
function homeTilt(mode,ordered=false,upright=0) {
  return mode==='genres' ? lerp(.5,.95,upright) : Math.asin(ordered ? .68 : .4);
}
function homeCamera(mode,ordered=false) {
  return {rotation:0,tilt:homeTilt(mode,ordered),zoom:1,panX:0,panY:0};
}
function cameraTilt(v,upright) {
  return v.mode==='genres' && v.tilt===.5 ? homeTilt('genres',false,upright) : v.tilt;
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
  const colours=genreColours.slice();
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

// Every point laid out here is a song, and every dot that can be picked is one (Joey, Dec 21). The fine
// grain that runs along the orbits is the look's (orbit-grain.js): it cannot be picked.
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
  // Most songs have a few plays and a handful have hundreds, so sizes go by the logarithm: `heat`, 0 to 1.
  const heat = Float32Array.from(pl, (plays) => Math.log1p(plays) / Math.log1p(maxPlays));

  // the constellation: songs where the sound map puts them
  for (let i = 0; i < N; i++) {
    const t = tracks[i], g = model.points[i], q = Math.pow(heat[i], 1.6);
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

  return model.layout={N,gx,gy,gz,delay,ar,ar2,aa,aw,slot,size,base,heat,K,rings,edge,yearR};
}

// Pan is expressed in viewport units, so a saved camera can be resized.
// Scaling both the radius and the focal length keeps the pointer anchored.
function camera(v,w,h,lies=homeLies(w,h)) {
  const {upright}=lies;
  const cxG=w*(.5+v.panX), cyG=h*(.5+v.panY);
  const cxA=w*(lies.x+v.panX),cyA=h*(lies.y+v.panY);
  const RG=lies.RG*v.zoom, RS=lies.RS*v.zoom;
  const ring=v.mode==='rings';
  return {w,h,upright,cxG,cyG,cxA,cyA,RG,RS,x:ring?cxA:cxG,y:ring?cyA:cyG};
}
// How the map lies at home in a window of this size: the middle of the disc, in parts of the window, and both radii. In an
// upright window (1, not 0) it lies another way. Between two of these (`between`) it is on its way from the one to the other.
function homeLies(w,h) {
  return h>w*1.15
    ? {upright:1,x:.5,y:.44,RG:Math.min(w*.56,h*.62)/.9,RS:Math.max(w*1.2,h*.62)}
    : {upright:0,x:.58,y:.5,RG:Math.min(w*.42,h*.62)/.9,RS:Math.max(w*.52,h*.74)};
}
const between=(one,other,part)=>Object.fromEntries(Object.keys(one).map(k=>[k,lerp(one[k],other[k],part)]));
function zoomAround(v,cam,zoom,x=cam.w/2,y=cam.h/2) {
  const after=clamp(zoom,minZoom,maxZoom);
  const k=1-after/v.zoom;
  v.zoom=after;
  panCamera(v,cam,(x-cam.x)*k,(y-cam.y)*k);
}

/* A web view gives a page only so many WebGL contexts (WebKit: sixteen), and one that a page has given up
   still counts until the browser has cleared its canvas away, which can be long after. A map that asked for
   new ones at every visit would soon push out the oldest context on the page, and that may be the one that
   draws the colours behind Now playing (dressed.js). So a canvas with a WebGL2 context is kept here when a
   map leaves the page, one dot small, and the next map that comes onto the page takes it: all maps together
   never have more than a map's own layers. `options`: what the context was asked for.
   Gives {canvas, gl, lost}, or null where there is no WebGL2. `lost` is called when the graphics chip takes
   the context away: whoever has the layer says what happens then. */
const spareLayers=[];
function glLayer(options) {
  const asked=JSON.stringify(options||{}), kept=spareLayers.findIndex(one=>one.asked===asked);
  if (kept>=0) {
    const [one]=spareLayers.splice(kept,1);
    if (!one.gl.isContextLost()) return one;
  }
  const canvas=document.createElement('canvas');
  const made={canvas,asked,lost:null,gl:canvas.getContext('webgl2',{alpha:false,antialias:false,powerPreference:'low-power',...options})};
  if (!made.gl) return null;
  canvas.addEventListener('webglcontextlost',event=>{
    event.preventDefault();
    made.lost?.();
  });
  return made;
}

/* The frame: where every song is in one picture, and the camera that looks at it. It works out where each
   song is at home on the screen (hx, hy). The look may then move songs away from there: where it puts one
   (px, py) is where the song is drawn and where it is picked. `look` is what draws (orbit-look.js). */
function createOrbitFrame(top,model,v,look) {
  const ctx=top.getContext('2d');
  const lay=orbitLayout(model);
  const {N,gx,gy,gz,delay,ar,ar2,aa,aw,slot,size,base,heat,K,rings,edge,yearR}=lay;
  const tracks=model.songs;
  const F=()=>new Float32Array(N);
  // Home and shown place, brightness (0: not on the map now), and size in page dots.
  const hx=F(), hy=F(), px=F(), py=F(), pa=F(), ps=F();
  const ink=a=>`rgba(${INK.join(',')},${Math.max(0,Math.min(1,a)).toFixed(3)})`;
  // Each song's own colour is its album's main colour, which ATLAS works out from the cover. A song that has
  // none wears its genre's. `tone` is the colour's number in `tones`, the list of all the different ones, so
  // that dots of one colour can be drawn in one go. `acc` holds the same as red, green and blue.
  const tones=[], tone=new Uint16Array(N), acc=new Uint8Array(N*3), known=new Map();
  for (let i=0;i<N;i++) {
    const own=tracks[i].accent, hex=(/^#[0-9a-f]{6}$/i.test(own||'')?own:model.colours[slot[i]]).toUpperCase();
    if (!known.has(hex)) { known.set(hex,tones.length); tones.push(hexRgb(hex)); }
    tone[i]=known.get(hex);
    acc.set(tones[tone[i]],i*3);
  }

  let far=0;
  let W,H,dpr,RG,cxG,cyG,ct,st,FG,RS,cxA,cyA,FA;
  let time=0,dtF=.016,still=true,star=v.tag,lift=0;
  let morph=Number(v.mode==='rings'),order=Number(v.ordered);
  // `v` is where the camera is going. `eye` is where it is, and what is drawn. The two views have a tilt each.
  const eye={get mode(){return v.mode;},zoom:v.zoom,panX:v.panX,panY:v.panY,rotation:v.rotation,sky:0,disc:0};
  const speed={zoom:0,x:0,y:0,turn:0,sky:0,disc:0}, parts=Object.keys(speed);
  // The point that stays in its place while the zoom changes (null: the middle), and what the drag did lately.
  let gliding=false, soft=SOFT, held=null, lately=[];
  /* The hand: where the pointer is over the map, how fast it goes (page dots a second, smoothed, dying away
     when it stops), whether it is over the map, and for how many seconds it has not moved (`still`).
     `held` is the song it holds and `pulled` whether that song has been moved. `maybe` is the song under a
     press that has not yet lasted long enough to be a hold, `since` when its button went down (seconds, on
     the clock of `env.now`), and `wait` how far it has come, 0 to 1.
     `near`: it rests on the songs or close to them, not beside them. `loose`: it lies there and means nothing,
     so the map moves on under it, until it moves again (see `lets`). `rest`: for how long it has lain so. */
  const hand={x:-9999,y:-9999,vx:0,vy:0,in:false,down:false,held:-1,pulled:false,still:9,maybe:-1,wait:0,since:0,near:false,loose:false,rest:0};
  // How far the music's drift stands still because a song is under the hand (0 to 1). See advance.
  let calm=0;
  // `busy`: the look still moves something. `intro`: how far the opening is, 0 to 1 (1: over, or there is none).
  let busy=false, intro=1, introRate=1, introPace=1, worn=false;
  /* What the look reads of the place it runs in. `now` is the clock in seconds, set by the page before each
     picture. `playing`: music is on. `nogl`: the graphics chip took a WebGL context away, so none is asked for. */
  const env={now:0,playing:false,nogl:false};
  const frame={model,v,eye,lay,tracks,N,hx,hy,px,py,pa,ps,heat,slot,tone,tones,acc,K,rings,edge,yearR,hand,env,top,look,
    update,size:fitAll,advance,draw,hover:-1,dragging:false,
    arrive,grab,drag,letGo,pinch,zoomBy,turnBy,panBy,go,get gliding(){return gliding;},get landing(){return landing;},
    // False when nothing moves any more: the page asks for no further picture then.
    get active(){
      return !still && (busy || intro<1 || settling || gliding || turned || v.motion || hand.maybe>=0 || swapT<Math.max(RET,swapDur) ||
        morph!==Number(v.mode==='rings') || order!==Number(v.ordered));
    },
    get time(){return time;},get morph(){return morph;},get order(){return order;},get still(){return still;},
    get W(){return W;},get H(){return H;},get dpr(){return dpr;},get far(){return far;},get zoom(){return eye.zoom;},
    get star(){return star;},get intro(){return intro;},get dt(){return dtF;},
    // how far the map is the rings (1) or the sound map (0), eased; and how far the rings are in order by year
    get mE(){return easeIO(clamp01(morph));},get oE(){return oE;},
    get RG(){return RG;},get RS(){return RSe;},get centre(){return {sky:[cxG,cyG],disc:[cxA,cyA]};},
    get tilt(){return {sin:sA,cos:cA,focal:FA};},get turn(){return {cos:cr,sin:sr,ct,st,focal:FG,sysRot};},
    // The disc as the home camera shows it in this window, wherever the camera is now: its middle, its radius,
    // its focal length and its tilt. (The grain counts by it how much the window holds at home: orbit-grain.js.)
    get home(){return discAs(camera({...homeCamera('rings'),mode:'rings'},W,H,lies),0);},
    start,end,startIntro,skipIntro,endIntro,ink,ringPoint:ringAt,ringPath,crowd,under,followed,
    // What the page has measured: where its own words and keys lie. The look lays its frame out by that.
    setRoom(room){ frame.room=room; look.room(frame,room); },
    slidesTo,get turning(){return Boolean(turned);},
  };
  // Following another song is a move, not a cut (swapT counts the seconds since; RET is how long the bracket takes).
  // Where the map stays as it is (the constellation), the bracket glides over to the new song. Where the map turns
  // to hold the song (the system), the bracket closes on the song where you clicked it, the old one fades, and the
  // system turns the short way round to bring it to where it held the last one (swapDur, longer the further it is).
  const RET = 0.55, TEXT = 0.3;   // TEXT: how far through RET the tag changes its words, unseen
  let star0 = star, swapT = 9, swapDur = 0, swing0 = 0, swingNow = 0, glide = false, oldShown = false, fromX = 0, fromY = 0, fl0x = false, fl0y = false;
  let settling = false;
  let retX = 0, retY = 0, retSeen = false, retFx = false, retFy = false;
  /* How the map lies in the window now. Beside a panel that slides it goes evenly from how it lay to how it will lie: the page
     says how wide the map will be (`slidesTo`). By its width alone it would grow as in an upright window, and be cut back to a
     wide one's in one picture (Joey, Jan 2, 2027: "the view resets harshly"). A window that is pulled from upright to wide, or
     the other way, has no such end: there the map goes over in TURNS seconds. */
  const TURNS=.45;
  let lies=null, upright=0, slide=null, turned=null;
  function slidesTo(end,anew) {
    if (!end || still || !lies) slide=null;
    else if (anew || !slide) slide={from:lies,start:W,end};
    else slide.end=end;
  }
  function settle() {
    const home=homeLies(W,H);
    const part=slide ? (W-slide.start)/(slide.end-slide.start) : 1;
    if (part>=0 && part<1) {
      turned=null;
      lies=between(slide.from,homeLies(slide.end,H),part);
    } else {
      if (still) turned=null;
      else if (lies && !slide && home.upright!==upright) turned={from:lies,left:1};
      slide=null;
      lies=turned ? between(home,turned.from,easeIO(turned.left)) : home;
    }
    upright=home.upright;
  }
  let oE = 0, sA = 0.4, cA = Math.sqrt(1 - sA * sA), RSe = 0;   // how ordered the system is this frame, and its tilt
  // The tilt each view is going to. The one that is not on show waits at its home.
  // (a map that was left before it was ever on show lies in no window yet)
  const skyTo=()=>{
    const leans=lies ? lies.upright : 0;
    return v.mode==='genres'?cameraTilt(v,leans):homeTilt('genres',false,leans);
  };
  const discTo=()=>v.mode==='rings'?v.tilt-homeTilt('rings',v.ordered):0;
  // What is still to go, for each part of the camera. The zoom is counted in steps of the same size to the eye.
  // The pan is counted from where the zoom alone would have it, so the held point does not slide meanwhile.
  function pinned(zoom) {
    const {x,y}=camera(v,W,H,lies), k=1-zoom/v.zoom;
    return {x:v.panX+((held?held.x:W/2)-x)/W*k,y:v.panY+((held?held.y:H/2)-y)/H*k};
  }
  function toGo() {
    const at=pinned(eye.zoom), lap=2*TAU, turn=eye.rotation-v.rotation;
    return {zoom:Math.log(eye.zoom/v.zoom),x:eye.panX-at.x,y:eye.panY-at.y,
      turn:turn-lap*Math.round(turn/lap),sky:eye.sky-skyTo(),disc:eye.disc-discTo()};
  }
  /* The camera is at rest when what is left of its way would move no point of the window by more than NEAR
     page dots, and its speed would carry no point further than that in a tenth of a second. It is then put
     where it was going (`arrive`), and that last step cannot be seen. `lever` says by how many page dots each
     part of the camera moves the point of the window that it moves the most: the zoom by that point's distance
     from the point that is held in its place, a pan by the window's width or height, a turn or a tilt by how
     far a point of the map can be from the map's middle and still be in the window (the rings turn by half
     of the camera's turn). The parts are added up: a camera that is sent home zooms, pans and turns at once,
     and with each part measured alone its last step moved a song by 0.7 of a dot. Until Dec 25, 2026 the
     measure was the same small number for every part, whatever the window and the zoom: about a tenth of a
     dot at home, and the glide went on for pictures in which nothing could be seen to move.
     One thing the measure leaves out. A turn's and a tilt's lever is taken as two and a half of the window's
     diagonals at the most. From close by, with the rim of the disc in the window, the map's middle is further
     away than that: worked out for zoom 12 in a window of 1512 by 982, a turn's last step can be 0.7 of a
     dot there, not a third.
     `landing`: the camera still glides, and has no more than LAND page dots left by the same measure. The look
     may begin then with what it does when the camera has come to rest (the grain fills in again). */
  const NEAR=1/3, LAND=3, lever={zoom:0,x:0,y:0,turn:0,sky:0,disc:0};
  let landing=false;
  const atRest=left=>within(left,NEAR);
  function within(left,dots) {
    const x=held?held.x:W/2, y=held?held.y:H/2;
    const arm=Math.min(1.6*Math.max(1.3*RG,RS),2.5*Math.hypot(W,H));
    lever.zoom=Math.hypot(Math.max(x,W-x),Math.max(y,H-y));
    lever.x=W;
    lever.y=H;
    lever.turn=v.mode==='rings'?arm/2:arm;
    lever.sky=lever.disc=arm;
    let way=0, coast=0;
    for (const k of parts) {
      way+=Math.abs(left[k])*lever[k];
      coast+=Math.abs(speed[k])*lever[k]*.1;
    }
    return way<dots && coast<dots;
  }
  // Puts the camera where it was going, at once.
  function arrive() {
    Object.assign(eye,{zoom:v.zoom,panX:v.panX,panY:v.panY,rotation:v.rotation,sky:skyTo(),disc:discTo()});
    for (const k of parts) speed[k]=0;
    gliding=landing=false;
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
    landing=within(left,LAND);
    eye.zoom=v.zoom*Math.exp(left.zoom);
    const at=pinned(eye.zoom);
    eye.panX=at.x+left.x;
    eye.panY=at.y+left.y;
    eye.rotation=v.rotation+left.turn;
    eye.sky=skyTo()+left.sky;
    eye.disc=discTo()+left.disc;
  }
  // The disc as a camera shows it: how it is tilted (`lean`: how far from its home tilt) and how large it is.
  // In order by year it stands steeper and is drawn smaller.
  function discAs(cam,lean) {
    const sin=Math.sin(clamp(Math.asin(lerp(.4,.68,oE))+lean,.09,Math.PI/2));
    return {sin,cos:Math.sqrt(1-sin*sin),RS:cam.RS*lerp(1,lerp(.9,.72,cam.upright),oE),focal:cam.RS*2.6,disc:[cam.cxA,cam.cyA]};
  }
  function place() {
    const cam=frame.cam=camera(eye,W,H,lies);
    ({RG,cxG,cyG,RS,cxA,cyA}=cam);
    FG=RG*3.4;
    FA=RS*2.6;
    ct=Math.cos(eye.sky);
    st=Math.sin(eye.sky);
    far=farAway(eye.zoom);
  }

  /* What moves the camera. Each of these is followed by a paint. */
  const kick=(k,by)=>{ speed[k]+=2*SOFT*SPRING*by; };
  // `by` is a logarithm: the same number in and out are the same step.
  function zoomBy(by,x=W/2,y=H/2,push=true) {
    const was=v.zoom;
    zoomAround(v,camera(v,W,H,lies),was*Math.exp(by),x,y);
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
    turnCamera(v,camera(v,W,H,lies),across,down);
    kick('turn',KICK*across);
  }
  function panBy(dx,dy) {
    soft=SOFT;
    panCamera(v,camera(v,W,H,lies),dx,dy);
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
    if (Math.abs(tilted)>1e-3) turnCamera(v,camera(v,W,H,lies),0,tilted);
    arrive();
  }
  // While it is held the map stays under the pointer: no spring.
  function drag(dx,dy,pan,at) {
    const cam=camera(v,W,H,lies);
    if (pan) panCamera(v,cam,dx,dy);
    else turnCamera(v,cam,dx*.006,dy*Math.PI/(2*cam.h));
    arrive();
    lately.push({dx,dy,pan,at});
  }
  // Two fingers on a screen: a the middle between them and their distance, before and after.
  function pinch(a,b) {
    const cam=camera(v,W,H,lies);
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
    const cam=camera(v,W,H,lies);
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

  /* The layers under the top canvas, on which the look draws its ground. It asks for them when it is put on:
     under('2d') gives {canvas, ctx}, under('webgl2') gives {canvas, gl}, or null where there is no WebGL2.
     The first asked for is the lowest. They are as large as the top canvas (`fitAll`, from the page).
     A map that is taken off the page gives its layers back (`end`) and asks again when it is shown (`start`).
     Those with a WebGL2 context are kept for the next time: see `spareLayers`. */
  const layers=[];
  let wide=0, high=0;
  function fit(canvas) {
    if (wide && (canvas.width!==wide || canvas.height!==high)) Object.assign(canvas,{width:wide,height:high});
  }
  // `w` and `h`: the size of every canvas, in dots of the screen.
  function fitAll(w,h) {
    wide=w;
    high=h;
    fit(top);
    for (const l of layers) fit(l.canvas);
  }
  function under(kind='2d',options) {
    if (kind==='webgl2' && env.nogl) return null;
    const made=kind==='webgl2' ? glLayer(options) : {canvas:document.createElement('canvas')};
    if (!made) return null;
    if (kind==='2d') made.ctx=made.canvas.getContext('2d',options||{alpha:false});
    // The graphics chip took the context away: the look is put on again, and draws without WebGL2 from here on.
    else made.lost=()=>{
      if (env.nogl) return;
      env.nogl=true;
      setTimeout(()=>{ if (worn) { end(); start(true); frame.ask?.(); } },0);
    };
    made.canvas.className='under';
    made.canvas.setAttribute('aria-hidden','true');
    top.before(made.canvas);
    layers.push(made);
    fit(made.canvas);
    return made;
  }
  // The look is put on: when the map comes onto the page. `again`: after the chip took a context away.
  function start(again) {
    if (worn) return;
    if (!again) env.nogl=false;
    worn=true;
    look.start(frame);
  }
  // And taken off, when the map leaves the page. A layer with a WebGL2 context is put by, small and empty.
  function end() {
    if (!worn) return;
    worn=false;
    look.end(frame);
    for (const l of layers.splice(0)) {
      l.canvas.remove();
      if (!l.gl) continue;
      l.lost=null;
      l.canvas.removeAttribute('style');
      Object.assign(l.canvas,{width:1,height:1});
      if (!l.gl.isContextLost()) spareLayers.push(l);
    }
    hand.in=hand.down=false;
    hand.held=hand.maybe=-1;
    // (the page is told: it shows a pointing hand over a song)
    if (frame.hover>=0) { frame.hover=-1; frame.onHover?.(-1); }
    frame.dragging=busy=false;
    intro=1;
  }
  // The opening. It runs from 0 to 1 in `seconds`. A press or a key runs it out six times as fast: no cut.
  function startIntro(seconds) {
    if (still || !(seconds>0)) { intro=1; return; }
    intro=0;
    introRate=introPace=1/seconds;
  }
  // True while there is an opening to run out.
  function skipIntro() {
    if (intro<1) introRate=6*introPace;
    return intro<1;
  }
  function endIntro() { intro=1; }

  function update(w,h,ratio,hold) {
    const first=W===undefined;
    still=hold;
    if (still) hand.loose=false;
    W=w;
    H=h;
    dpr=ratio;
    settle();
    if (first || still) arrive();
    else {
      const left=toGo();
      gliding=!atRest(left);
      landing=gliding && within(left,LAND);
    }
    place();
    if (v.tag!==star) setStar(v.tag);
    if (still) {
      swapT=9;
      intro=1;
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

  /* Does the map move on under a pointer that rests on it? In full screen the map is everywhere, and there is
     no place beside it to put the pointer. So beside the songs it holds nothing, and among them, on no song,
     only for LIES seconds. Beside: no song within BESIDE page dots, and more the closer the camera is, as the
     songs stand further apart then. Back among them is a little closer than that, so that a hand on the rim
     does not make the map stop and go. Once loose it stays so until it moves: the songs that drift by under it
     are not pointed at, or the first of them would stop the map again. */
  const BESIDE=44, LIES=4;
  function lets(dt) {
    if (!v.motion || frame.hover>=0 || hand.down || hand.held>=0 || gliding || intro<1) { hand.rest=0; return; }
    const wide=BESIDE*clamp(eye.zoom,1,4);
    hand.near=pickSong(frame,hand.x,hand.y,hand.near ? wide : wide*.75)>=0;
    hand.rest+=dt;
    // (the followed song is not in `hover`, and is a song under the pointer all the same)
    hand.loose=!hand.near || (hand.rest>=LIES && pickSong(frame,hand.x,hand.y,look.pick)<0);
  }

  function advance(dt) {
    if (still) return;
    // The opening keeps its length on a computer that draws slowly: it goes by the true time, up to a quarter second.
    if (intro<1) intro=Math.min(1,intro+clamp(dt,0,.25)*introRate);
    dtF=dt=clamp(dt,0,.05);
    // A press on a song that stays where it is for HOLD seconds becomes a hold (bindMap). Until then a move
    // turns the camera. The seconds are the true clock's, not the pictures': a machine that draws slowly
    // holds a song as soon as a quick one.
    if (hand.maybe>=0) {
      hand.wait=clamp01((env.now-hand.since)/HOLD);
      if (hand.wait>=1) { hand.held=hand.maybe; hand.maybe=-1; frame.dragging=false; }
    }
    // The songs drift while music plays. They hold still while one of them is under the hand, is held or waits
    // to be held, and when the pointer rests among them, so that a song can be pressed: the drift slows
    // down in a fifth of a second and comes back in half a second.
    if (hand.in && !hand.loose && hand.still>.12) lets(dt);
    const hold=frame.hover>=0 || hand.held>=0 || hand.maybe>=0 || (hand.in && hand.still>.12 && !hand.loose);
    calm+=((hold?1:0)-calm)*(1-Math.exp(-dt*(hold?14:5)));
    if (calm<.002) calm=0; else if (calm>.998) calm=1;
    // (look.drift: the look can hold the drift too, while its glass lies on the map)
    if (v.motion) time+=dt*look.drift*(1-calm);
    if (swapT<Math.max(RET,swapDur)) swapT+=dt;
    if (turned && dt) {
      if ((turned.left-=dt/TURNS)<=0) turned=null;
      settle();
      gliding=true;
    }
    if (gliding && dt) {
      travel(dt);
      place();
    }
    hand.still+=dt;
    if (hand.still>.06) { const k=Math.exp(-dt*10); hand.vx*=k; hand.vy*=k; }
    const approach=(value,on,seconds)=>clamp(value+(on?dt:-dt)/seconds,0,1);
    morph=approach(morph,v.mode==='rings',1.4);
    order=approach(order,v.ordered,.85);
  }

  /* Each formation projects a point to the screen: oX, oY, size, alpha and the scale of the perspective. */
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

  /* Where the songs are, for a ground that is to lie under them and nowhere else. Every song adds its
     brightness to its cell of a coarse grid, by its home, and the grid is then made soft. `softness` is how
     wide that is, as a share of the map's width. Gives {sums,w,h,pad,cell,thick}: `sums` is one number for the
     cell that stands for the place ((x-pad)*cell, (y-pad)*cell), and how much of the library is there is
     1-exp(-sums*thick). */
  const CELL=14;
  let sums=new Float32Array(0), spare=sums, shownNow=0;
  // A running mean over 2r+1 cells, along one direction. Three in a row are close to a true soft blur.
  function blur(from,to,lines,length,line,step,r) {
    const share=1/(2*r+1);
    for (let l=0;l<lines;l++) {
      const start=l*line, at=i=>i<0||i>=length?0:from[start+i*step];
      let sum=0;
      for (let i=0;i<r;i++) sum+=at(i);
      for (let i=0;i<length;i++) {
        sum+=at(i+r)-at(i-r-1);
        to[start+i*step]=sum*share;
      }
    }
  }
  function crowd(softness) {
    const sizeNow=lerp(RG,RSe,frame.mE);
    const softN=Math.max(1,Math.min(9,Math.round(sizeNow*softness/CELL))), pad=softN*3;
    const w=Math.ceil(W/CELL)+1+2*pad, h=Math.ceil(H/CELL)+1+2*pad;
    if (sums.length!==w*h) { sums=new Float32Array(w*h); spare=new Float32Array(w*h); }
    sums.fill(0);
    for (let i=0;i<N;i++) {
      if (!pa[i]) continue;
      const x=Math.round(hx[i]/CELL)+pad, y=Math.round(hy[i]/CELL)+pad;
      if (x<0||y<0||x>=w||y>=h) continue;
      sums[y*w+x]+=pa[i];
    }
    for (let pass=0;pass<3;pass++) {
      blur(sums,spare,h,w,w,1,softN);
      blur(spare,sums,w,h,1,w,softN);
    }
    // How thick it is does not change with the zoom: songs move apart as much as the map grows.
    const thick=1.5*(sizeNow/CELL)**2/Math.max(1,shownNow);
    return {sums,w,h,pad,cell:CELL,thick};
  }

  function ringPoint(r, ang) {
    const x = Math.cos(ang) * r * RSe, z = Math.sin(ang) * r * RSe, z2 = z * cA;
    if (z2 > FA * 0.8) return false;
    const s = FA / (FA - z2); oX = cxA + x * s; oY = cyA + z * sA * s; return true;
  }
  // A point of the disc on the screen: r is 0 at the middle and 1 at the rim, ang is on the screen (the turning
  // of the system is not in it; add frame.turn.sysRot for a place that turns with the songs). null if behind.
  // The answer is one list that is used again: read it before the next call.
  const spot=[0,0];
  function ringAt(r,ang) {
    if (!ringPoint(r,ang)) return null;
    spot[0]=oX; spot[1]=oY;
    return spot;
  }
  function ringPath(c, r, steps=160) {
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

  /* The followed song in this picture: where its bracket is (sx, sy), how far a change of song has got, and
     where its tag hangs. The look draws the bracket and the leader from this, and the tag itself is on the
     page (frame.onTag). Worked out once a picture, after the look has moved the songs. */
  const tag={};
  let tagFresh=false;
  function followed() {
    if (tagFresh) return tag;
    tagFresh=true;
    const sp=star;
    const onStage = (X, Y) => X > -20 && X < W + 20 && Y > -20 && Y < H + 20;
    // a change of song under way: how far the bracket has got (tR, eased eR)
    const swapping = swapT < Math.max(RET, swapDur);
    const tR = swapping ? clamp01(swapT / RET) : 1, eR = glide ? easeIO(tR) : easeOut(tR);
    const moving = tR < 1, sx = moving && glide ? lerp(fromX, px[sp], eR) : px[sp], sy = moving && glide ? lerp(fromY, py[sp], eR) : py[sp];
    // (in the opening the bracket and the tag come last)
    const introK = smooth(0.92, 1, intro);
    const vis=pa[sp]>.05 && onStage(sx,sy), retA=vis?introK:0;
    // The tag hangs off the bracket. During a change it keeps the old words, place and side until they have faded
    // (TEXT), then takes the new ones on the side the song will end on, so it never changes sides on the way.
    const old = moving && !glide && tR < TEXT;   // still beside the song before this one
    const tx = old ? px[star0] : sx, ty = old ? py[star0] : sy;
    // (look.sides: right of the first line, counted from the map's right edge, the tag hangs to the left of
    // its song; above the second it hangs under it)
    const [sideX, sideY] = look.sides, lineX = W - Math.min(sideX, W * 0.6);
    let flipX = tx > lineX, flipY = ty < sideY;
    if (swapping && tR < TEXT) { flipX = fl0x; flipY = fl0y; }
    else if (swapping) {
      settled(sp);
      // (look.shrunk: the look has drawn every home nearer to a point of its own, by so much; null: it has not)
      const s = look.shrunk;
      flipX = (s ? s[0] + (oX - s[0]) * s[2] : oX) > lineX; flipY = (s ? s[1] + (oY - s[1]) * s[2] : oY) < sideY;
    }
    const seen = old ? oldShown && pa[star0] > 0.05 && onStage(tx, ty) : vis;
    const tagK = (!moving ? 1 : tR < TEXT ? 1 - tR / TEXT : smooth(glide ? 0.55 : 0.4, 1, tR)) * introK;
    const r = look.reach, dx = flipX ? -1 : 1, dy = flipY ? 1 : -1;
    // gliding, it is one bracket on its way; otherwise a new one closes on the new song while the old one fades where it was
    const inA = moving && !glide ? smooth(0, 0.5, tR) : 1;
    // The page's own words (the count) can be where the tag would go. It moves up or down clear of
    // them, whichever is nearer and still on the screen, and the leader is drawn longer to reach it.
    let liftTo = 0;
    const room=seen?frame.room:null;
    if (room && room.keep) {
      const k = room.keep, m = 12, ax0 = tx + dx * (r + 60), topY = ty + dy * (r + 20) - 14;
      const X0 = Math.max(10, Math.min(W - room.w - 10, flipX ? ax0 - room.w : ax0));
      if (X0 < k[2] && X0 + room.w > k[0] && topY < k[3] + m && topY + room.h > k[1] - m) {
        const up = k[1] - m - room.h - topY, down = k[3] + m - topY;
        const upOk = topY + up > 96, downOk = topY + down + room.h < Math.min(H - 8, room.floor ?? H);
        liftTo = upOk && (!downOk || -up <= down) ? up : downOk ? down : up;
      }
    }
    if (room) {
      const topY=ty+dy*(r+20)-14;
      liftTo=clamp(topY+liftTo,room.ceiling,room.floor-room.h)-topY;
    }
    // it slides there; unseen (or with motion off) it is simply there
    if (still || tagK < 0.03 || Math.abs(liftTo - lift) < 0.5) lift = liftTo;
    else { lift += (liftTo - lift) * (1 - Math.exp(-dtF * 9)); }
    settling = Math.abs(liftTo - lift) >= .5;
    const tagY = ty + dy * (r + 20) + lift, ly = tagY < ty ? -1 : 1;
    retX = sx; retY = sy; retSeen = retA * inA > 0.01; retFx = flipX; retFy = flipY;
    const oldSeen = moving && !glide && oldShown && pa[star0] > 0.05 && onStage(px[star0], py[star0]);
    return Object.assign(tag,{sp,star0,sx,sy,tx,ty,r,dx,dy,ly,flipX,flipY,moving,glide,tR,eR,retA,inA,seen,tagK,tagY,lift,
      // the bracket of the new song closes in from this much further out, and the old one fades by this much
      spread:moving && !glide ? 14 * (1 - eR) : 0, oldSeen, oldA:oldSeen ? 1 - smooth(0, 0.45, tR) : 0,
      old:[px[star0],py[star0]]});
  }

  /* One picture. In order: every song's home for this camera; the look moves the songs (`field`: it gives
     true while anything of its own still moves, and is not asked at all with less motion: every song is at
     home then); the song under the pointer is found, where the look has put it; the look draws its ground
     on the layers (`ground`) and everything else on the top canvas (`draw`). */
  function draw() {
    const c = ctx;
    oE = easeIO(clamp01(order));
    ({sin:sA,cos:cA,RS:RSe}=discAs(frame.cam,eye.disc));
    const rot=.6+time*.045+eye.rotation;
    const sp = star;
    cr = Math.cos(rot); sr = Math.sin(rot);
    const swapping = swapT < Math.max(RET, swapDur);
    const tR = swapping ? clamp01(swapT / RET) : 1, eR = glide ? easeIO(tR) : easeOut(tR);
    // how much of the turn to a newly followed song is still to come
    swingNow = swapping && swapT < swapDur ? swing0 * (1 - easeIO(swapT / swapDur)) : 0;
    // the followed song is held up and to the right; on a tall screen nearer straight up, so it never leaves the side
    sysRot = (H > W * 1.15 ? -1.34 : -0.97) - aa[sp] - time * 0.012 * aw[sp] + eye.rotation * 0.5 + swingNow;

    // where the songs' homes are
    let shown=0;
    for (let i=0;i<N;i++) {
      if (v.genre>=0 && slot[i]!==v.genre) { pa[i]=0; ps[i]=0; hx[i]=px[i]=-99; hy[i]=py[i]=-99; continue; }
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
      hx[i] = px[i] = X; hy[i] = py[i] = Y; pa[i] = a; ps[i] = sz; shown++;
    }
    shownNow=shown;

    busy=still ? false : Boolean(look.field(frame));
    // The song under the pointer. None while the camera glides: a name would stay behind while its dot moves on.
    if (hand.in && !hand.loose && !frame.dragging && hand.held<0 && intro>=1) {
      const i=pickSong(frame,hand.x,hand.y,look.pick);
      const now=!gliding && i!==v.tag ? i : -1;
      if (now!==frame.hover) { frame.hover=now; frame.onHover?.(now); }
    }
    for (const l of layers) if (l.ctx) l.ctx.setTransform(dpr,0,0,dpr,0,0);
    look.ground(frame);
    c.setTransform(dpr, 0, 0, dpr, 0, 0);
    c.globalCompositeOperation = 'source-over';
    c.globalAlpha = 1;
    // (the canvas can be wider than the map: see `measure` in orbits.js)
    const across=Math.max(W,wide/dpr);
    c.clearRect(0,0,across,H);
    tagFresh=false;
    look.draw(frame,c);
    c.setTransform(dpr, 0, 0, dpr, 0, 0);
    c.globalCompositeOperation = 'source-over';
    c.globalAlpha = 1;
    // The player bar lies over the foot of the map. The ground goes on under it, and nothing sharper.
    const deck=frame.room?.deck||0;
    if (deck) c.clearRect(0,H-deck,across,deck);
    const t=followed();
    frame.onTag?.(t.moving && t.tR<TEXT?star0:sp,t.tx+t.dx*(t.r+60),t.tagY,t.flipX,t.seen?t.tagK:0);
    frame.onFrame?.();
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
  if (dy) v.tilt=clamp(cameraTilt(v,cam.upright)+dy,v.mode==='rings' ? Math.PI/30 : -Math.PI/2,Math.PI/2);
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

/* The hand on the map. `pressSong` is a click on a dot. With the right button or Shift it is `selectSong`:
   that only selects it. The song a click means is the one under the pointer when the button goes down, as
   it is drawn at that moment (`aimed`): with the left button, the right one and Shift alike. An empty
   place there means no song, also when a song has come under the pointer by the time the button is up.
   A press alone moves nothing and takes nothing up: the map is dragged (frame.dragging) once the pointer
   has moved further than a click allows. A press on a song that stays put for HOLD seconds holds the song
   (see `advance`): let go where it is, that is a click too; moved and let go over the player bar, it is
   `dropSong`. A finger has no right button: a song that it rests on and lets go where it is, is only selected.
   Where the pointer is and how fast it goes is kept for the look (frame.hand). A press or a key
   during the opening runs the opening out, and does nothing else. */
function bindMap(canvas, frame, selectSong, pressSong, resetMap, play, redraw, hideRest, dropSong) {
  const hand=frame.hand;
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
  const isFinger=event=>event.pointerType==='touch';
  const exact=event=>isFinger(event)?FINGER:MOUSE;
  const hit=event=>{
    const {x,y}=relative(event);
    return pickSong(frame,x,y,isFinger(event)?FINGER.reach:frame.look.pick);
  };
  let drag=false,panning=false,lastMove=0,pressedAt=0,aimed=-1,heldBack=false;
  // Where and when a song was last clicked.
  let picked={x:-99,y:-99,at:-1e9};
  // The press that holds the first click's song back (see pointerdown) is no second click after all: the song
  // plays when its time is up. Said as soon as that is known, and not only when the button comes up: a press
  // that turns the map or carries a song off can last long.
  const freeSong=()=>{ if (heldBack) { heldBack=false; frame.holdBack?.(false); } };
  function track(pos,at) {
    const dt=Math.max(1,at-lastMove)/1000;
    lastMove=at;
    if (hand.in && dt<.12) {
      hand.vx+=((pos.x-hand.x)/dt-hand.vx)*.5;
      hand.vy+=((pos.y-hand.y)/dt-hand.vy)*.5;
    }
    hand.x=pos.x; hand.y=pos.y; hand.in=true; hand.still=0;
    hand.loose=false; hand.rest=0;
  }
  // A finger points at nothing, so nothing of the pointer's goes by it (`hand.in`). Where it is counts for the song that it holds.
  function follow(event,pos) {
    if (!isFinger(event)) track(pos,event.timeStamp);
    else if (pointers.size<2) { hand.x=pos.x; hand.y=pos.y; }
  }
  function leave() {
    hand.in=false;
    if (frame.hover>=0) { frame.hover=-1; frame.onHover?.(-1); }
    redraw();
  }
  canvas.addEventListener('pointerleave',()=>{ if (!pointers.size) leave(); });
  canvas.addEventListener('contextmenu',event=>event.preventDefault());
  // The outline is for someone who got here with Tab. The map fills the window, so after a click and a key
  // press the browser's own rule would draw a frame round everything.
  canvas.addEventListener('keyup',event=>{ if (event.key==='Tab') canvas.classList.add('tabbed-to'); });
  canvas.addEventListener('blur',()=>canvas.classList.remove('tabbed-to'));
  canvas.addEventListener('keydown',event=>{
    if (frame.skipIntro()) { redraw(); return; }
    mapKey(event,frame,resetMap,play,redraw);
  });
  canvas.addEventListener('pointerdown',event=>{
    if (pointers.size>=2 || event.button>2) return;
    event.preventDefault();
    canvas.classList.remove('tabbed-to');
    canvas.focus({preventScroll:true});
    if (frame.skipIntro()) { redraw(); return; }
    canvas.setPointerCapture(event.pointerId);
    const pos=relative(event);
    follow(event,pos);
    hand.down=true;
    hand.held=-1; hand.pulled=false; hand.maybe=-1; hand.wait=0;
    hand.since=performance.now()/1000;
    pressedAt=event.timeStamp;
    aimed=pointers.size===0 ? hit(event) : -1;
    panning=event.shiftKey || event.button!==0;
    // A press that moves at once turns the camera, as it always did. With less motion asked for no song is
    // held at all: a click picks and a drag turns.
    if (!frame.still && !panning && !event.ctrlKey) hand.maybe=aimed;
    // The first of two quick clicks waits a moment before it plays its song (frame.pending). A second press
    // that is about that song has begun: the song waits for what this press turns out to be (see `freeSong`
    // and `end`). A second finger beside the first is no click: two fingers zoom.
    freeSong();
    const waits=frame.pending?.() ?? -1;
    heldBack=waits>=0 && pointers.size===0 && !panning && !event.ctrlKey && (aimed===waits || Math.hypot(pos.x-picked.x,pos.y-picked.y)<exact(event).near);
    if (heldBack) frame.holdBack?.(true);
    frame.grab();
    pointers.set(event.pointerId,pos);
    drag=frame.dragging=pointers.size>1;
    redraw();
  });
  canvas.addEventListener('pointermove',event=>{
    const prev=pointers.get(event.pointerId);
    const pos=relative(event);
    if (!prev) {
      if (pointers.size || isFinger(event)) return;
      track(pos,event.timeStamp);
      redraw();
      return;
    }
    follow(event,pos);
    const dx=pos.x-prev.x,dy=pos.y-prev.y;
    if (!drag && Math.hypot(dx,dy)<exact(event).slip) return;
    drag=true;
    // (a finger on a screen is not followed as a pointer is, but while it drags the map it is a hand that moves)
    hand.still=0;
    freeSong();
    hand.maybe=-1; hand.wait=0;
    if (hand.held<0) frame.dragging=true;
    if (hand.held>=0 && pointers.size===1) {
      hand.pulled=true;
      pointers.set(event.pointerId,pos);
    } else if (pointers.size===2) {
      hand.held=-1; hand.maybe=-1;
      frame.dragging=true;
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
    if (pointers.size===0) { frame.dragging=false; hand.down=false; }
    hand.maybe=-1; hand.wait=0;
    const up=event.type==='pointerup', {x,y}=relative(event);
    // The second of two quick clicks is about the song of the first. The map has begun to turn to that
    // song by then, so another one, or none, may lie under the pointer now. (frame.pending: the song a
    // click still waits on, or -1.)
    const waits=frame.pending?.() ?? -1, second=waits>=0 && Math.hypot(x-picked.x,y-picked.y)<exact(event).near;
    // (by the times of the touch itself: a page that draws slowly hears of both late)
    const rested=isFinger(event) && !second && event.timeStamp-pressedAt>=FINGER.rest*1000;
    let clicked=false;
    const click=i=>{
      clicked=true;
      picked={x,y,at:event.timeStamp};
      (panning || rested || event.ctrlKey ? selectSong : pressSong)(i);
    };
    if (hand.held>=0) {
      const i=hand.held, pulled=hand.pulled;
      hand.held=-1; hand.pulled=false;
      if (up && !pulled) click(isFinger(event) && second ? waits : i);
      // Carried and let go: over the player bar it joins the queue, anywhere else it goes home.
      else if (up && y>frame.H-(frame.room?.deck||0)) dropSong(i);
    } else if (up && drag) {
      if (pointers.size===0) frame.letGo(event.timeStamp);
    } else if (up) {
      const i=second ? waits : aimed;
      if (i>=0) click(i);
    }
    // The press that held the first click's song back was no click after all: the song plays.
    if (clicked) heldBack=false;
    else freeSong();
    redraw();
  }
  for (const type of ['pointerup','pointercancel','lostpointercapture']) canvas.addEventListener(type,end);
  // Twice beside every dot. Twice on a dot is about that song, also when the dot has moved away meanwhile.
  canvas.addEventListener('dblclick',event=>{ if (hit(event)<0 && event.timeStamp-picked.at>80) hideRest(); });
  // Safari delivers native trackpad pinches as GestureEvents. Chromium
  // sends Ctrl+wheel, while touchscreens use the two pointers above.
  let scale;
  canvas.addEventListener('gesturestart',event=>{
    event.preventDefault();
    if (pointers.size>=2) return;
    scale=1;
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
    if (frame.skipIntro()) { redraw(); return; }
    const {x,y}=relative(event);
    const delta=event.deltaY*(event.deltaMode===1?18:event.deltaMode===2?canvas.clientHeight:1);
    const {by,push}=scroll(-delta*(event.ctrlKey ? .009 : .0016),event.timeStamp);
    if (!by) return;
    // (a hand that zooms is at the map, though the pointer does not move)
    hand.loose=false; hand.rest=0;
    frame.zoomBy(by,x,y,push);
    redraw();
  },{passive:false});
}

return {mapModel, createOrbitFrame, bindMap, homeCamera, clamp, genres, webFamilies, pickSong,
  util:{TAU, clamp01, smooth, easeIO, easeOut, lerp, clamp, INK, MONO}};
})();
