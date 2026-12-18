'use strict';

// Large nameplates should still work before an artist has provided a banner.
// Two original landscapes use the scanned texture of 9b at poster scale.
// Generate each once, independent of the small release thumbnails.
const landscapes = new Map();
function poster(artist) {
  if (landscapes.has(artist)) return landscapes.get(artist);
  const canvas=document.createElement('canvas');
  canvas.width=1840;
  canvas.height=760;
  const g=canvas.getContext('2d');
  const mountains=artist==='Radiohead';
  const rand=randomSource(mountains?132:517);
  const clamped=val=>Math.max(0,Math.min(1,val));
  const noise=Array.from({length:8192},rand);
  function field(x,y) {
    const ix=Math.floor(x), iy=Math.floor(y);
    const n=(ix+iy*131)&8191;
    const t=x-ix, u=y-iy;
    return (noise[n]*(1-t)+noise[(n+1)&8191]*t)*(1-u) +
      (noise[(n+131)&8191]*(1-t)+noise[(n+132)&8191]*t)*u;
  }
  const ink=mountains ? '#ebeef1' : '#a8d7f2';
  const dark=mountains ? '#171a20' : '#13212f';
  const sky=g.createLinearGradient(0,0,0,canvas.height);
  sky.addColorStop(0,'#060709');
  sky.addColorStop(.7,dark);
  sky.addColorStop(1,'#060709');
  g.fillStyle=sky;
  g.fillRect(0,0,canvas.width,canvas.height);
  g.fillStyle=ink;
  for (let i=0;i<3600;i++) {
    g.globalAlpha=rand()*.35;
    g.fillRect(rand()*canvas.width,rand()*canvas.height,rand()*2,1);
  }
  function height(x,y) {
    if (!mountains) {
      const phase=8*x+2*Math.sin(4*y+5*x);
      return .59*Math.sin(phase)**6*Math.exp(-5*(.44-y)**2)+.13*Math.sin(phase*1.5)+.13*field(x*20,y*13);
    }
    const roughness=.45*field(x*13,y*7)+.26*field(x*38,y*24)+.17*field(x*93,y*51)+.06*field(x*237,y*85);
    const ridge = Math.max(0,1-Math.abs(y-.33-.1*Math.sin(x*21))*2.3);
    const peaks = .6*Math.exp(-80*(x-.53)**2) + Math.exp(-83*(x-.755)**2) + .63*Math.exp(-160*(x-.93)**2);
    return (.37*roughness+.8*peaks*(.38+roughness))*ridge;
  }
  // Work from front to back with a skyline for each column. Compositing
  // the grains in one image avoids hundreds of thousands of canvas calls.
  const {width,height:rows}=canvas;
  const image=g.getImageData(0,0,width,rows);
  const rgb=mountains?[235,238,241]:[168,215,242];
  const profile=new Float32Array(width/2+1);
  const horizon=new Float32Array(profile.length).fill(rows);
  function speck(x,y,light) {
    if (x<0 || x>=width || y<0 || y>=rows) return;
    const off=(y*width+x)*4;
    for (let c=0;c<3;c++) {
      const old=image.data[off+c];
      image.data[off+c]=old+(rgb[c]-old)*light;
    }
  }
  for (let row=209;row>=0;row--) {
    const depth=row/210;
    for (let i=0;i<=920;i++) {
      const x=i/920;
      const z=height(x,depth);
      const screenY=canvas.height*(.52+.62*depth-(mountains ? .49 : .62)*z);
      profile[i]=screenY;
    }
    for (let i=1;i<profile.length;i++) {
      if (profile[i]>horizon[i]+20) continue;
      const slope=profile[i-1]-profile[i];
      const weight=clamped(.13+slope*.34+.53*field(i/86,depth*15));
      const count=mountains ? (2 + weight*5) : 3;
      for (let j=0;j<count;j++) {
        const x=i*2+rand()*3;
        const y=profile[i]+(rand()+rand()+rand()-1.5)*(mountains?16:3.5);
        const fade=clamped(1-(y-horizon[i]+3)*.09);
        const light=fade*weight*(.22+.78*rand())*(1-depth*.72);
        const ix=Math.floor(x), iy=Math.floor(y);
        speck(ix,iy,light);
        speck(ix+1,iy,light*.8);
        speck(ix,iy+1,light*.5);
      }
      horizon[i]=Math.min(horizon[i],profile[i]);
    }
  }
  g.putImageData(image,0,0);
  landscapes.set(artist,canvas);
  return canvas;
}
function drawPoster(scene,v) {
  const canvas=scene.querySelector('canvas.landscape');
  if (!canvas) return;
  const source=poster(v.artist);
  canvas.width=source.width;
  canvas.height=source.height;
  canvas.getContext('2d').drawImage(source,0,0);
}
