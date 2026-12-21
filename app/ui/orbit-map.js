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
const INK = [237, 237, 237], GROUND = '#0A0A0A';
const MONO = '"IBM Plex Mono", ui-monospace, "SF Mono", monospace';

const minZoom=.45, maxZoom=12;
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
  const model={songs,groups,colours,points:soundMap(songs),layouts:new Map()};
  fanDuplicates(model.points);
  return model;
}
function mapColours(model,palette) {
  return palette==='genre'?model.colours:palettes[palette];
}

function orbitLayout(model,small) {
  if (model.layouts.has(small)) return model.layouts.get(small);
  const tracks=model.songs, N=tracks.length, DUST=genres.length;
  // DG dust points draw the constellation's arms; the rest only light up once the system forms (its orbits)
  const DG = small ? 1300 : 2400, D = small ? 2600 : 5600, M = N + D, NG = N + DG;
  let s0 = 977;
  const rnd = () => ((s0 = Math.imul(s0 ^ (s0 >>> 15), 2246822507) ^ Math.imul(s0 ^ (s0 >>> 13), 3266489909), (s0 ^= s0 >>> 16) >>> 0) / 4294967296);
  const gauss = () => { let u = 0, v = 0; while (!u) u = rnd(); while (!v) v = rnd(); return Math.sqrt(-2 * Math.log(u)) * Math.cos(TAU * v); };
  const F = (n = M) => new Float32Array(n);
  const gx = F(), gy = F(), gz = F();               // the constellation (the sound map)
  const ar = F(), ar2 = F(), aa = F(), aw = F();    // the system: orbit radius (loose, then exact), angle, speed
  const delay = F(), size = F(), base = F();
  const slot = new Uint8Array(M);
  const pl=Float32Array.from(tracks,t=>t.plays||0);
  let maxPlays = 1; for (let i = 0; i < N; i++) if (pl[i] > maxPlays) maxPlays = pl[i];
  // Most songs have a few plays and a handful have hundreds, so sizes go by the logarithm.
  const heat = (i) => Math.log1p(pl[i]) / Math.log1p(maxPlays);

  // the constellation: songs where the sound map puts them, then dust for the arms and the halo
  for (let i = 0; i < N; i++) {
    const t = tracks[i], g = model.points[i], q = Math.pow(heat(i), 1.6);
    gx[i] = g[0]; gy[i] = g[1] * 0.8; gz[i] = g[2];
    size[i] = 1.3 + 2.4 * q; base[i] = 0.66 + 0.34 * q; slot[i] = Math.min(DUST - 1, t.genre);
  }
  for (let i = N; i < M; i++) {
    if (rnd() < 0.22) {
      const r = 0.9 + rnd() * 0.75, th = rnd() * TAU, p = Math.acos(2 * rnd() - 1);
      gx[i] = r * Math.sin(p) * Math.cos(th); gy[i] = r * Math.cos(p) * 0.5; gz[i] = r * Math.sin(p) * Math.sin(th);
    } else {
      const arm = i % 2, r = Math.pow(rnd(), 0.7) * 1.25 + 0.04, th = arm * Math.PI + r * 2.7 + gauss() * 0.32;
      gx[i] = Math.cos(th) * r + gauss() * 0.03; gz[i] = Math.sin(th) * r + gauss() * 0.03; gy[i] = gauss() * 0.045 * (1.3 - r);
    }
    size[i] = 0.6 + rnd() * 0.7; base[i] = 0.2 + rnd() * 0.3; slot[i] = DUST;
  }
  for (let i = 0; i < M; i++) {
    delay[i] = clamp01(0.7 * Math.min(1, Math.hypot(gx[i], gz[i]) / 1.3) + 0.3 * rnd());
    rnd(); // Preserve the seed sequence past the web wordmark's phase roll.
  }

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
  for (let i = N; i < M; i++) { ar[i] = 0.1 + Math.floor(rnd() * 84) / 84 * 1.22 + gauss() * 0.0012; ar2[i] = ar[i]; aa[i] = rnd() * TAU; }
  for (let i = 0; i < M; i++) aw[i] = Math.min(9, Math.pow(Math.max(0.08, ar[i]), -1.5));

  // The most played songs are marked sites on the system.
  const sites = Array.from({ length: N }, (_, i) => i).sort((p, q) => pl[q] - pl[p]).slice(0, 7).filter((i) => pl[i] > 0);
  const BG = Array.from({ length: 130 }, () => [rnd(), rnd(), 0.5 + rnd() * 0.8, 0.1 + rnd() * 0.3, rnd() * TAU]);

  const layout={N,M,NG,D,DG,gx,gy,gz,delay,ar,ar2,aa,aw,slot,size,base,sites,BG,K,rings,edge,yearR};
  model.layouts.set(small,layout);
  return layout;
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

// Project and bucket into reusable arrays. Only genuine tracks have
// pick coordinates (px, py, pa). Dust and stars have no song identity.
function createOrbitFrame(ctx,model,v,small) {
  const {N,M,NG,gx,gy,gz,delay,ar,ar2,aa,aw,slot,size,base,sites,BG,K,rings,edge,yearR}=orbitLayout(model,small);
  const tracks=model.songs;
  const F=(n=M)=>new Float32Array(n);
  const px=F(N), py=F(N), pa=F(N);
  const ALEV=10, KMAX=(genres.length+1)*ALEV;
  const keyOf=new Int32Array(M), xs=F(), ys=F(), ss=F();
  const counts=new Int32Array(KMAX+1), orderBuf=new Int32Array(M);
  const ink=a=>`rgba(${INK.join(',')},${a.toFixed(3)})`;
  let styles,palette;
  function updateStyles() {
    palette=v.palette;
    const rgb=mapColours(model,palette).map(hexRgb).concat([[205,205,205]]);
    styles=rgb.flatMap(c=>Array.from({length:ALEV},(_,i)=>`rgba(${c.join(',')},${(i+1)/ALEV})`));
  }

  let W,H,dpr,RG,cxG,cyG,ct,st,FG,RS,cxA,cyA,FA;
  let time=0,dtF=.016,still=true,star=v.tag,lift=0;
  let morph=Number(v.mode==='rings'),order=Number(v.ordered);
  const frame={model,v,small,px,py,pa,update,advance,draw,hover:-1,velocity:0,dragging:false,
    get active(){
      return !still && (settling || v.motion || swapT<Math.max(RET,swapDur) || (!frame.dragging && Math.abs(frame.velocity)>.00005) ||
        morph!==Number(v.mode==='rings') || order!==Number(v.ordered));
    },get time(){return time;},get morph(){return morph;},get order(){return order;},get still(){return still;}};
  // Following another song is a move, not a cut (swapT counts the seconds since; RET is how long the bracket takes).
  // Where the map stays as it is (the constellation), the bracket glides over to the new song. Where the map turns
  // to hold the song (the system), the bracket closes on the song where you clicked it, the old one fades, and the
  // system turns the short way round to bring it to where it held the last one (swapDur, longer the further it is).
  const RET = 0.55, TEXT = 0.3;   // TEXT: how far through RET the tag changes its words, unseen
  let star0 = star, swapT = 9, swapDur = 0, swing0 = 0, swingNow = 0, glide = false, oldShown = false, fromX = 0, fromY = 0, fl0x = false, fl0y = false;
  let settling = false;
  let retX = 0, retY = 0, retSeen = false, retFx = false, retFy = false;
  let oE = 0, sA = 0.4, cA = Math.sqrt(1 - sA * sA), RSe = 0;   // how ordered the system is this frame, and its tilt
  function update(w,h,ratio,hold) {
    still=hold;
    const cam=frame.cam=camera(v,w,h);
    ({w:W,h:H,RG,cxG,cyG,RS,cxA,cyA}=cam);
    dpr=ratio;
    FG=RG*3.4;
    FA=RS*2.6;
    const tilt=v.mode==='genres'?cameraTilt(v,cam.portrait):homeTilt('genres',false,cam.portrait);
    ct=Math.cos(tilt);
    st=Math.sin(tilt);
    if (v.palette!==palette) updateStyles();
    if (v.tag!==star) setStar(v.tag);
    if (still) {
      frame.velocity=0;
      swapT=9;
      morph=Number(v.mode==='rings');
      order=Number(v.ordered);
    }
  }

  function setStar(i) {
    // Include any manual turn in the departure angle, then let the system
    // settle on its home bearing. Genres keeps its manual yaw.
    const turn=v.mode==='rings'?v.rotation*.5:0;
    if (v.mode==='rings') v.rotation=0;
    frame.velocity=0;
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
    if (!frame.dragging && Math.abs(frame.velocity)>.00005) {
      v.rotation=wrapDrag(v.rotation+frame.velocity);
      frame.velocity*=.94;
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
    // once the system is in order every song is a clear mark on its year, the unplayed ones too
    const b0 = i < N ? (base[i] < 0.6 ? base[i] + (0.6 - base[i]) * 0.6 * oE : base[i]) : 0.42 * (1 - 0.4 * oE);
    oA = b0 * (0.5 + 0.5 * smooth(-RSe, RSe * 0.4, z2));
  }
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

  function draw() {
    const c = ctx;
    c.setTransform(dpr, 0, 0, dpr, 0, 0);
    c.globalCompositeOperation = 'source-over';
    c.fillStyle = GROUND; c.fillRect(0, 0, W, H);
    const mE = easeIO(clamp01(morph));
    oE = easeIO(clamp01(order));
    const pitch=Math.asin(lerp(.4,.68,oE))+(v.mode==='rings'?v.tilt-homeTilt('rings',v.ordered):0);
    sA=Math.sin(clamp(pitch,.09,Math.PI/2));
    cA=Math.sqrt(1-sA*sA);
    RSe=RS*lerp(1,frame.cam.portrait ? .72 : .9,oE);
    const rot=.6+time*.045+v.rotation;
    const sp = star;
    cr = Math.cos(rot); sr = Math.sin(rot);
    // a change of song under way: how far the bracket has got (tR, eased eR) and how much of the turn is still to come
    const swapping = swapT < Math.max(RET, swapDur);
    const tR = swapping ? clamp01(swapT / RET) : 1, eR = glide ? easeIO(tR) : easeOut(tR);
    swingNow = swapping && swapT < swapDur ? swing0 * (1 - easeIO(swapT / swapDur)) : 0;
    // the followed song is held up and to the right; on a tall screen nearer straight up, so it never leaves the side
    sysRot = (H > W * 1.15 ? -1.34 : -0.97) - aa[sp] - time * 0.012 * aw[sp] + v.rotation * 0.5 + swingNow;

    // a few fixed stars
    c.fillStyle = ink(1);
    for (const [u, v, s, a, p] of BG) {
      c.globalAlpha = a * (still && !time ? 1 : 0.75 + 0.25 * Math.sin(time * 0.8 + p));
      c.fillRect(u * W, v * H, s, s);
    }
    c.globalAlpha = 1;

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
      c.font = `10.5px ${MONO}`; c.textBaseline = 'middle'; c.textAlign = 'right';
      try { c.letterSpacing = '0.08em'; } catch (e) { /* older browsers draw it unspaced */ }
      for (let k = 0; k < K; k++) {
        if (!ringPoint(edge[k], TAU / 4)) continue;
        if (oX < 70 || oX > W - 20 || oY < 100 || oY > H - 96 || inKeep(oX, oY)) continue;
        c.fillStyle = ink(lerp(0.62, 0.8, oE) * al); c.fillText(rings[k].toUpperCase(), oX - 12, oY);
        c.fillStyle = ink(0.5 * al); c.fillRect(oX - 7, oY, 7, 1);
      }
      if (ringPoint(0, 0)) { c.fillStyle = ink(0.5 * al); c.fillRect(oX - 6, oY, 13, 1); c.fillRect(oX, oY - 6, 1, 13); }
    }

    // the points
    counts.fill(0);
    let n=0;
    const limit=morph>0?M:NG;
    for (let i=0;i<limit;i++) {
      if (i<N && v.genre>=0 && slot[i]!==v.genre) { pa[i]=0; continue; }
      let X = 0, Y = 0, sz = 0, a = 0;
      const eM = morph <= 0 ? 0 : morph >= 1 ? 1 : easeIO(clamp01((morph - delay[i] * 0.42) / 0.58));
      if (eM < 1) {
        pGal(i); X = oX; Y = oY; sz = oS; a = i < NG ? oA : 0;
      }
      if (eM > 0) {
        pSys(i);
        if (eM < 1) {
          const dx = oX - X, dy = oY - Y, k = Math.sin(Math.PI * eM) * 0.2;
          X += dx * eM - dy * k; Y += dy * eM + dx * k; sz = lerp(sz, oS, eM); a = lerp(a, oA, eM);
        } else { X = oX; Y = oY; sz = oS; a = oA; }
      }
      if (i < N) {
        // the followed song is a bigger, brighter dot; the one before it gives that up as the bracket leaves
        if (i === sp) { sz = lerp(sz, Math.max(sz, 3.6), eR); a = lerp(a, Math.max(a, 0.95), eR); }
        else if (i === star0 && eR < 1) { sz = lerp(sz, Math.max(sz, 3.6), 1 - eR); a = lerp(a, Math.max(a, 0.95), 1 - eR); }
        px[i] = X; py[i] = Y; pa[i] = a;
      }
      if (a < 0.03 || X < -8 || Y < -8 || X > W + 8 || Y > H + 8) continue;
      const k = slot[i] * ALEV + Math.max(0, Math.min(ALEV - 1, Math.round(a * ALEV) - 1));
      keyOf[n] = k; xs[n] = X; ys[n] = Y; ss[n] = sz; counts[k + 1]++; n++;
    }
    c.globalCompositeOperation = small ? 'source-over' : 'lighter';
    for (let k = 1; k <= KMAX; k++) counts[k] += counts[k - 1];
    for (let j = 0; j < n; j++) orderBuf[counts[keyOf[j]]++] = j;
    let cur = -1;
    for (let q = 0; q < n; q++) {
      const j = orderBuf[q], k = keyOf[j];
      if (k !== cur) { c.fillStyle = styles[k]; cur = k; }
      const h = ss[j];
      c.fillRect(xs[j] - h / 2, ys[j] - h / 2, h, h);
    }
    c.globalCompositeOperation = 'source-over';

    if (!v.labels) return;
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
    const sa = smooth(0.85, 1, mE);
    if (sa > 0.02) {
      c.font = `10.5px ${MONO}`; c.textBaseline = 'middle'; c.textAlign = 'left';
      const placed = [{ X: tx + dx * 160, Y: ty + dy * 40 + lift, w: 380, h: 110 }];
      for (const i of sites) {
        if (i === sp || pa[i] < 0.3) continue;
        const X = px[i], Y = py[i];
        if (X < 40 || X > W - 260 || Y < 120 || Y > H - 110 || inKeep(X, Y) || inKeep(X + 200, Y)) continue;
        if (placed.some((p) => Math.abs(p.X - X) < p.w && Math.abs(p.Y - Y) < p.h)) continue;
        placed.push({ X, Y, w: 240, h: 22 });
        const title = tracks[i].name.length > 26 ? tracks[i].name.slice(0, 25) + '…' : tracks[i].name;
        const k = sa * (i === star0 && moving ? eR : 1);   // the song just left gets its site mark back as the bracket goes
        c.strokeStyle = ink(0.7 * k); c.beginPath(); c.arc(X, Y, 5.5, 0, TAU); c.stroke();
        c.fillStyle = ink(0.32 * k); c.fillRect(X + 8, Y, 34, 1);
        c.fillStyle = ink(0.72 * k); c.fillText(title.toUpperCase(), X + 48, Y);
      }
    }
    const hover=frame.hover;
    if (hover >= 0 && hover !== sp && pa[hover] > 0.05) { c.strokeStyle = ink(0.8); c.beginPath(); c.arc(px[hover], py[hover], 8, 0, TAU); c.stroke(); }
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
function mapKey(event,frame,view,resetMap,play,redraw) {
  const {key,shiftKey}=event;
  const {cam}=frame;
  frame.velocity=0;
  if (event.ctrlKey||event.metaKey||event.altKey) return;
  const dx=Number(key==='ArrowRight')-Number(key==='ArrowLeft');
  const dy=Number(key==='ArrowDown')-Number(key==='ArrowUp');
  if (dx||dy) {
    if (shiftKey) panCamera(view,cam,40*dx,40*dy);
    else turnCamera(view,cam,.12*dx,.08*dy);
  } else if (['+','=','-'].includes(key)) {
    zoomAround(view,cam,view.zoom*(key==='-' ? .8 : 1.25));
  } else if (key==='0'||key==='Home') resetMap();
  else if (key==='Enter') play();
  // Space is the player's, here as everywhere: it pauses and goes on.
  else return;
  event.preventDefault();
  event.stopPropagation();
  redraw();
}

function bindMap(canvas, frame, selectSong, resetMap, play, redraw) {
  const view=frame.v, skyModel=frame.model;
  const pointers=new Map();
  const cameraNow=()=>camera(view,canvas.clientWidth,canvas.clientHeight);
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
    mapKey(event,frame,view,resetMap,play,redraw);
  });
  canvas.addEventListener('pointerdown',event=>{
    if (pointers.size>=2 || event.button>2) return;
    event.preventDefault();
    canvas.classList.remove('tabbed-to');
    canvas.focus({preventScroll:true});
    canvas.setPointerCapture(event.pointerId);
    clearHover();
    frame.dragging=true;
    frame.velocity=0;
    pointers.set(event.pointerId,relative(event));
    panning=event.shiftKey || event.button!==0;
    drag=pointers.size>1;
  });
  canvas.addEventListener('pointermove',event=>{
    const prev=pointers.get(event.pointerId);
    if (!prev) {
      if (pointers.size || event.pointerType==='touch') return;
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
      const cam=cameraNow();
      const a=midpoint();
      pointers.set(event.pointerId,pos);
      const b=midpoint();
      zoomAround(view,cam,view.zoom*b.d/a.d,a.x,a.y);
      panCamera(view,cam,b.x-a.x,b.y-a.y);
    } else {
      pointers.set(event.pointerId,pos);
      const {cam}=frame;
      if (panning || event.shiftKey) panCamera(view,cam,dx,dy);
      else {
        turnCamera(view,cam,dx*.006,dy*Math.PI/(2*cam.h));
        frame.velocity=frame.still?0:dx*.006;
      }
    }
    redraw();
  });
  function end(event) {
    if (!pointers.delete(event.pointerId)) return;
    if (pointers.size===0) frame.dragging=false;
    if (event.type!=='pointerup') frame.velocity=0;
    if (event.type==='pointerup' && !panning && !drag) {
      const i=hit(event);
      if (i>=0) selectSong(i);
    }
    redraw();
  }
  for (const type of ['pointerup','pointercancel','lostpointercapture']) canvas.addEventListener(type,end);
  // Safari delivers native trackpad pinches as GestureEvents. Chromium
  // sends Ctrl+wheel, while touchscreens use the two pointers above.
  let startZoom;
  canvas.addEventListener('gesturestart',event=>{
    event.preventDefault();
    if (pointers.size>=2) return;
    startZoom=view.zoom;
    clearHover();
  });
  canvas.addEventListener('gesturechange',event=>{
    if (!startZoom || pointers.size>=2 || !Number.isFinite(event.scale)) return;
    event.preventDefault();
    const {x,y}=relative(event);
    zoomAround(view,cameraNow(),startZoom*event.scale,x,y);
    redraw();
  });
  canvas.addEventListener('gestureend',()=>{startZoom=null;});
  canvas.addEventListener('wheel',event=>{
    event.preventDefault();
    clearHover();
    const cam=cameraNow();
    const {x,y}=relative(event);
    const delta=event.deltaY*(event.deltaMode===1?18:event.deltaMode===2?cam.h:1);
    zoomAround(view,cam,view.zoom*Math.exp(-delta*(event.ctrlKey ? .009 : .0016)),x,y);
    redraw();
  },{passive:false});
}

return {mapModel, createOrbitFrame, bindMap, homeCamera, homeTilt, zoomAround, panCamera, clamp, genres, webFamilies};
})();
