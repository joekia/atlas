'use strict';

// The five swatches always run from light to dark. Selection is marked by
// shape as well as colour so the same map works without any hue at all.
const palettes = {
  genre: ['#f3f5f7','#c6d2dc','#98acbf','#7a899f','#606e80'],
  mono:  ['#f8f8f8','#d1d1d1','#acacac','#898989','#666666'],
  mist:  ['#ebf5f4','#c1d8d5','#96b5b2','#779090','#546a6e'],
};
const paletteNames = {genre:'Silver', mono:'Graphite', mist:'Glacier'};
const genres = ['Alternative', 'Electronic', 'Ambient', 'Pop', 'Jazz'];
const TAU = Math.PI * 2;
function randomSource(seed) {
  return () => {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
    return seed / 4294967296;
  };
}

// Grain and small changes in latitude on the shaded disc echo the Saturn
// poster. Reuse one texture while dragging, resizing and comparing.
let planet;
function sphere() {
  if (planet) return planet;
  planet = document.createElement('canvas');
  const size = 700;
  planet.width = planet.height = size;
  const g = planet.getContext('2d');
  const pixels = g.createImageData(size,size);
  const random = randomSource(1997);
  const grain = Array.from({length:size*2},()=>random()-.5);
  for (let y=0; y<size; y++) for (let x=0; x<size; x++) {
    const u = (x+.5)*2/size-1;
    const v = (y+.5)*2/size-1;
    const z2 = 1-u*u-v*v;
    if (z2<0) continue;
    const z = Math.sqrt(z2);
    const latitude = v*.94 - .34*z;
    const bands = .07*Math.cos(25*latitude) + .045*Math.sin(73*latitude) +
      .02*Math.cos(218*latitude) + .10*grain[Math.floor((latitude+1)*size)];
    const light = Math.max(0,-.38*u-.88*v-.28*z);
    const rim = (1-z)**3;
    const lit = Math.pow(light,1.1)*(.88+bands);
    const brightness = .027 + lit + rim*.36 + .09*Math.max(0,v)*rim +
      (random()-.5)*(.07+.40*Math.sqrt(lit));
    const i = (y*size+x)*4;
    pixels.data[i] = 227*brightness;
    pixels.data[i+1] = 239*brightness;
    pixels.data[i+2] = 250*brightness;
    pixels.data[i+3] = Math.min(255, z2*51000);
  }
  g.putImageData(pixels,0,0);
  return planet;
}

const levels = [.345,.515,.72,.957];
const phases = [.32,1.71,.78,-1.4];
function decadeSongs(band) {
  return mix.filter(t=>Math.floor((t.year-1990)/10)===band);
}
function songAngle(song) {
  const band=Math.floor((song.year-1990)/10);
  const songs=decadeSongs(band);
  return phases[band]+TAU*songs.indexOf(song)/songs.length;
}

// Sample the plane once. Rotating the rings must not change a point's genre,
// regenerate the dust or move songs from one band to another.
let dust;
function sampleDust() {
  if (dust) return dust;
  const random=randomSource(8127);
  const bell=()=>random()+random()+random()+random()-2;
  dust=Array.from({length:47500},(_,i)=>{
    const band=i%4;
    const a=random()*TAU;
    const haze=random()<.1;
    const offset=bell()*(haze ? .17 : .06);
    const r=levels[band]+offset*(random()<.58 ? .22 : 1);
    const x=Math.cos(a)*r + bell()*(haze ? .021 : .002);
    const y=Math.sin(a)*r + bell()*(haze ? .066 : .008);
    const genre=Math.floor((a/TAU*5+9+bell()*.55+band*1.3)%5);
    const size=.42+random()**4*1.36;
    const weight=.65+.25*Math.sin(a*3-band*2)+.1*Math.sin(a*13);
    const alpha=(.25+random()*.75)*(haze ? .43 : 1)*weight;
    return {x,y,genre,size,alpha};
  });
  return dust;
}

// A single pixel pass is quicker during drags than tens of thousands of
// individual canvas fills. Each grain contributes light in proportion to the
// area it covers on a pixel, including at fractional display scales.
function addDust(g,v,projection,halo,points=sampleDust()) {
  const {cx,cy,radius,round,angle,sin,dpr,body}=projection;
  const {width,height}=g.canvas;
  const frame=g.getImageData(0,0,width,height);
  const rgb=palettes[v.palette].map(hex=>hex.slice(1).match(/../g).map(pair=>parseInt(pair,16)));
  const total=Math.round(points.length*v.density/100*Math.min(1,width/dpr/850));
  const u=Math.cos(v.rotation), t=Math.sin(v.rotation);
  const scale=Math.min(1.4,Math.max(.88,width/dpr/1350))*Math.sqrt(v.zoom);
  const flares=[];
  for (let i=0;i<total;i++) {
    const p=points[i];
    if (v.genre>=0 && p.genre!==v.genre) continue;
    const dx=(p.x*u-p.y*t)*radius;
    const dy=(p.x*t+p.y*u)*radius*round;
    if (dy<0 && dx*dx+dy*dy<body*body) continue;
    const x=(cx+dx*angle-dy*sin)*dpr;
    const y=(cy+dx*sin+dy*angle)*dpr;
    if (x<0 || y<0 || x>=width || y>=height) continue;
    const s=p.size*scale*dpr;
    const colour=rgb[p.genre];
    for (let py=Math.floor(y);py<y+s && py<height;py++) {
      const opacity=p.alpha*(Math.min(y+s,py+1)-Math.max(y,py));
      for (let px=Math.floor(x);px<x+s && px<width;px++) {
        const light=opacity*(Math.min(x+s,px+1)-Math.max(x,px));
        const off=(py*width+px)*4;
        frame.data[off]+=light*colour[0];
        frame.data[off+1]+=light*colour[1];
        frame.data[off+2]+=light*colour[2];
      }
    }
    if (i%47===0 && v.glow) flares.push({x:x/dpr,y:y/dpr,c:palettes[v.palette][p.genre],a:v.glow*p.alpha/100});
  }
  g.putImageData(frame,0,0);
  g.globalCompositeOperation='lighter';
  for (const {x,y,c,a} of flares) {
    halo(x,y,28*scale,c,a*.12);
    halo(x,y,6*scale,c,a*.62);
  }
  g.globalCompositeOperation='source-over';
}


// A1b groups the same songs by genre. These are overlapping point clouds,
// with a small gap at each label and a common monochrome scale.
const groups = [
  [-.21,-.13,.25,.30,-.55], [.06,.14,.32,.19,-.61], [.23,-.31,.20,.22,.7],
  [-.24,.29,.23,.15,-.6], [.40,.015,.16,.16,.4],
];
let clusters;
function genreClouds() {
  if (clusters) return clusters;
  const random=randomSource(1979);
  const spread=()=>random()+random()+random()-1.5;
  clusters=Array.from({length:47500},(_,i)=>{
    const genre=mix[i%mix.length].genre;
    const [cx,cy,rx,ry,tilt]=groups[genre];
    const haze=random()<.23;
    const a=TAU*random();
    const r=Math.abs(spread())*(haze?1.7:.78)+.16;
    const u=rx*Math.cos(a)*r;
    const w=ry*Math.sin(a)*r;
    const x=cx+u*Math.cos(tilt)-w*Math.sin(tilt)+.021*Math.cos(46*w+genre);
    const y=cy+u*Math.sin(tilt)+w*Math.cos(tilt)+.026*Math.cos(31*u+genre);
    const size=.49+random()**5*1.62;
    const alpha=(.17+random()**2*.77)*(haze ? .54 : 1)*(.69+.31*Math.cos(r*25));
    return {x,y,size,alpha,genre};
  });
  return clusters;
}

function plotGenres(g,v,projection,halo,marker,labelsDrawn) {
  const {cx,cy,radius}=projection;
  const colours=palettes[v.palette];
  const cos=Math.cos(v.rotation), sin=Math.sin(v.rotation);
  function project(x,y) {
    return [cx+(x*cos-y*sin)*radius,cy+(x*sin+y*cos)*radius];
  }
  const labels=[];
  const songs=[];
  for (const [index,[x,y]] of groups.entries()) {
    if (v.genre>=0 && index!==v.genre) continue;
    const [px,py]=project(x,y);
    halo(px,py,radius*.4,colours[index],v.glow*.0023);
    labels.push({index,px,py});
    const list=mix.filter(t=>t.genre===index);
    for (const [i,t] of list.entries()) {
      const phase=i/list.length*TAU-.94;
      const r=.128+(i%3)*.027;
      const [sx,sy]=project(x+Math.cos(phase)*r,y+Math.sin(phase)*r);
      songs.push({index:mix.indexOf(t),x:sx,y:sy});
    }
  }
  addDust(g,v,{...projection,body:0,angle:1,sin:0,round:1},halo,genreClouds());
  if (v.labels) {
    g.font='12px "DM Mono", monospace';
    g.textAlign='center';
    g.globalAlpha=.94;
    g.shadowColor='#050607';
    g.shadowBlur=5;
    for (const {index,px,py} of labels) {
      if (songs.some(t=>Math.abs(t.x-px)<43 && Math.abs(t.y-py)<15)) continue;
      g.fillStyle=colours[0];
      g.lineWidth=3;
      g.strokeStyle='#060709ba';
      g.strokeText(genres[index],px,py+4);
      g.fillText(genres[index],px,py+4);
      labelsDrawn.push({x:px,y:py,r:36});
    }
    g.shadowBlur=0;
  }
  for (const {index,x,y} of songs) marker(index,x,y);
}


function drawMap(canvas,v) {
  const w = canvas.clientWidth, h = canvas.clientHeight;
  if (!w || !h) return {dots:[],annotations:[]};
  const g = canvas.getContext('2d',{alpha:false,willReadFrequently:true});
  const dpr = Math.min(devicePixelRatio || 1,2);
  const width = Math.round(w*dpr), height = Math.round(h*dpr);
  if (canvas.width!==width || canvas.height!==height) {
    canvas.width=width;
    canvas.height=height;
  }
  g.setTransform(dpr,0,0,dpr,0,0);
  g.globalAlpha=1;
  g.fillStyle='#060709';
  g.fillRect(0,0,w,h);
  const random = randomSource(1209);
  const compact = w<710;
  const cx = w*(compact ? .53 : .628), cy = h*(compact ? .565 : .473);
  const radius = (compact ? Math.min(w*.54,h*.62) : Math.min(w*.436,h*(h<620 ? .79 : .836)))*v.zoom;
  const tilt = -.39, angle = Math.cos(tilt), sin = Math.sin(tilt);
  const round = .365;
  const body = radius*.206;
  const intensity = v.glow/100;
  const colours = palettes[v.palette];
  const dots = [], annotations = [];
  const globe = v.pair==='6';
  const projection={cx,cy,radius,round,angle,sin,dpr,body};

  function halo(x,y,r,tint,opacity) {
    if (!opacity) return;
    const glow = g.createRadialGradient(x,y,0,x,y,r);
    glow.addColorStop(0,tint);
    glow.addColorStop(1,'transparent');
    g.globalAlpha=opacity;
    g.fillStyle=glow;
    g.fillRect(x-r,y-r,r*2,r*2);
  }
  function project(distance,t) {
    const u = Math.cos(t)*radius*distance;
    const v = Math.sin(t)*radius*distance*round;
    return [cx+u*angle-v*sin, cy+u*sin+v*angle];
  }
  function orbit(r,opacity,pattern=[]) {
    g.globalAlpha=opacity;
    g.lineWidth=.75;
    g.strokeStyle=colours[1];
    g.setLineDash(pattern);
    g.beginPath();
    g.ellipse(cx,cy,r*radius,r*radius*round,tilt,0,TAU);
    g.stroke();
    g.setLineDash([]);
  }

  function marker(index,x,y) {
    const song=mix[index];
    const colour=colours[song.genre];
    const usable = x>12 && x<w-12 && y>19 && y<h-58 &&
      !(compact ? y<h*.28 : (x<w*.353 && y>h*.18 && y<h*.70));
    halo(x,y,index===v.tag?23:14,colour,.1+intensity*.75);
    g.globalAlpha=1;
    g.fillStyle=colour;
    g.beginPath();
    g.arc(x,y,index===v.tag?3.9:2.65,0,TAU);
    g.fill();
    if (usable) dots.push({x,y,index});
  }

  // A quiet background, including a pair of fiducials past the marked rings.
  const skyCount = Math.min(w*h/370,4200);
  g.fillStyle=colours[0];
  for (let i=0; i<skyCount; i++) {
    g.globalAlpha=.05 + random()**3*.34;
    const s=.4+random();
    g.fillRect(w*random(),h*random(),s,s);
  }
  if (v.pair==='7') {
    plotGenres(g,v,projection,halo,marker,annotations);
    return {dots,annotations};
  }
  halo(cx,cy,body*3.3,colours[3],intensity*.25);
  halo(cx,cy,body*1.4,colours[0],intensity*.43);
  for (const r of levels) orbit(r,.4);
  orbit(.257,.15,[2,5]);
  orbit(.627,.14);
  orbit(.864,.18);
  orbit(1.056,.25,[1,5]);
  orbit(1.185,.12);
  for (let i=0;i<180;i++) {
    const t=i*TAU/180;
    const major=i%15===0;
    const [px,py]=project(1.056,t);
    const [qx,qy]=project(major?1.086:1.065,t);
    g.globalAlpha=major ? .54 : .17;
    g.beginPath();
    g.moveTo(px,py);
    g.lineTo(qx,qy);
    g.stroke();
  }

  // Occlude the far arcs, then draw the near arcs over the disc.
  g.save();
  g.translate(cx,cy);
  g.rotate(tilt);
  g.globalAlpha=1;
  if (globe) {
    g.fillStyle='#090a0c';
    g.beginPath();
    g.arc(0,0,body,0,TAU);
    g.fill();
    g.lineWidth=.65;
    for (let j=0;j<10;j++) {
      g.globalAlpha=.68;
      g.beginPath();
      g.ellipse(0,0,body*Math.cos(j*.15),body,0,0,TAU);
      g.stroke();
      const y=(j-5)/5*body;
      g.beginPath();
      g.ellipse(0,y,Math.sqrt(body*body-y*y),body*.025,0,0,TAU);
      g.stroke();
    }
  } else g.drawImage(sphere(),-body,-body,2*body,2*body);
  g.restore();
  g.save();
  g.beginPath();
  g.arc(cx,cy,body+.7,0,TAU);
  g.clip();
  for (const r of levels.slice(0,2)) {
    g.beginPath();
    g.globalAlpha=.52;
    g.ellipse(cx,cy,r*radius,r*radius*round,tilt,0,Math.PI);
    g.stroke();
  }
  g.restore();
  addDust(g,v,projection,halo);

  const songsPerBand=levels.map((_,i)=>decadeSongs(i));
  for (const [band,songs] of songsPerBand.entries()) {
    for (const [i,song] of songs.entries()) {
      if (v.genre>=0 && song.genre!==v.genre) continue;
      const phase=phases[band]+TAU*i/songs.length+v.rotation;
      const [x,y]=project(levels[band],phase);
      if (Math.sin(phase)<0 && Math.hypot(x-cx,y-cy)<body) continue;
      marker(mix.indexOf(song),x,y);
    }
  }
  if (v.labels && w>525) {
    g.font='11px "DM Mono", monospace';
    g.textAlign='left';
    g.fillStyle=colours[0];
    g.globalAlpha=.83;
    // Move the four dates as a group to keep a readable axis between
    // markers. Prefer the near arc, where the rings are furthest apart.
    const axes = [1.65,1.56,1.75,1.44,1.86,1.34,1.23,1.12,1.02,.92,.82,.72,.62];
    const dates = axes.map(a=>levels.map(r=>project(r,a)));
    function clearance(labels) {
      return Math.min(...labels.map(([x,y])=>Math.min(y-15,h-y-74,w-x-50,
        ...dots.map(t=>Math.hypot(t.x-x-16,t.y-y-10)))));
    }
    const positions = dates.find(set=>clearance(set)>22) ||
      dates.reduce((a,b)=>clearance(a)>clearance(b)?a:b);
    g.shadowColor='#060709';
    g.shadowBlur=3;
    for (const [i,[x,y]] of positions.entries()) {
      if (y>h-54 || x>w-42) continue;
      g.fillText((1990+i*10)+'s',x+3,y+14);
      annotations.push({x:x+18,y:y+10,r:21});
    }
    g.shadowBlur=0;
  }
  g.globalAlpha=1;
  return {dots,annotations};
}
