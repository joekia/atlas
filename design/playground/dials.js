'use strict';

// One set of controls follows the player everywhere. These values drive the
// silent study's readouts and response plot, never a real output device.
const frequencies=[60,250,1000,4000,12000];
const curves={
  Flat:  [0,0,0,0,0],
  Warm:  [3,1.5,0,-1,-2],
  Voice: [-3,-1,2,2.5,0],
  Bright:[-1,0,0,1.5,3],
};
const sound={volume:0,muted:false,bypass:false,gains:[...curves.Flat]};
function signalMode() {
  return sound.muted || sound.volume!==0 || (!sound.bypass && sound.gains.some(gain=>gain!==0))
    ? 'Audio Lab' : 'Bit-perfect';
}
function readDial(value,unit) {
  return unit==='dB' ? (value>0?'+':'')+value.toFixed(1)+' dB' : value+unit;
}
function angleOf(value,min,max) {
  return -135+270*(value-min)/(max-min);
}

// A transparent native range supplies the keyboard and accessibility
// behaviour. Only the pointer gesture and the visible face are custom.
function dial({key,label,value,min,max,step=1,unit='%',reset=0,audio=false,small=false}) {
  const text=readDial(value,unit);
  const angle=angleOf(value,min,max);
  const hint=label+' · Drag up or right to increase · Shift for fine control · Double-click to reset';
  return `<label class="dial${small?' compact-dial':''}" style="--angle:${angle}deg">
    <span class="dial-name">${label}</span>
    <span class="dial-wheel" title="${hint}">
      <span class="dial-scale"></span>
      <span class="socket"><span class="dial-grip">
        <span class="dial-face"><i></i><i></i><i></i></span>
        <span class="needle"></span>
      </span></span>
      <input type="range" data-${audio?'audio':'setting'}="${key}" aria-label="${label}" aria-valuetext="${text}"
        min="${min}" max="${max}" step="${step}" value="${value}" data-unit="${unit}" data-reset="${reset}">
    </span>
    <output>${text}</output>
  </label>`;
}
function volumeDial(small=false) {
  return dial({key:'volume',label:'Volume',min:-60,max:0,value:sound.volume,step:.5,unit:'dB',audio:true,small});
}
function paintDial(input) {
  const row=input.closest('.dial');
  const value=Number(input.value);
  row.style.setProperty('--angle',angleOf(value,Number(input.min),Number(input.max))+'deg');
  const muted=input.dataset.audio==='volume' && sound.muted;
  const text=muted?'Muted':readDial(value,input.dataset.unit);
  row.classList.toggle('muted',muted);
  $('output',row).textContent=text;
  input.setAttribute('aria-valuetext',text);
}
function moveDial(input,value) {
  const before=input.value;
  // Clamp and round to the range step using the browser's native semantics.
  input.value=String(value);
  if (input.value!==before) input.dispatchEvent(new Event('input',{bubbles:true}));
}
function bindDials() {
  let grip;
  document.addEventListener('pointerdown',event=>{
    const input=event.target.closest('.dial input');
    if (!input || event.button!==0 || grip) return;
    event.preventDefault();
    input.focus({preventScroll:true});
    input.setPointerCapture(event.pointerId);
    const face=input.closest('.dial-wheel');
    const box=face.getBoundingClientRect();
    const x=event.clientX,y=event.clientY;
    const cx=box.left+box.width/2,cy=box.top+box.height/2;
    // The fluted rim follows an arc. Dragging the centre gives a long,
    // precise throw without requiring the pointer to stay over the dial.
    const radial=Math.hypot(x-cx,y-cy)>box.width*.36;
    grip={input,face,x,y,cx,cy,radial,lastX:x,lastY:y,value:Number(input.value),id:event.pointerId};
    face.classList.add('held');
  });
  document.addEventListener('pointermove',event=>{
    if (!grip || grip.id!==event.pointerId) return;
    const {input,face,x,y,cx,cy,radial,lastX,lastY}=grip;
    const dx=event.clientX-x,dy=event.clientY-y;
    const span=input.max-input.min;
    let change;
    if (radial) {
      // Measure incremental turns across the bottom seam. At an end stop,
      // continuing to turn must never jump from minimum to maximum.
      const before=Math.atan2(lastY-cy,lastX-cx);
      const after=Math.atan2(event.clientY-cy,event.clientX-cx);
      const arc=Math.atan2(Math.sin(after-before),Math.cos(after-before));
      change=arc/(Math.PI*1.5);
    } else {
      change=(event.clientX-lastX-event.clientY+lastY)/176;
    }
    grip.lastX=event.clientX;
    grip.lastY=event.clientY;
    grip.value=Math.max(+input.min,Math.min(+input.max,grip.value+span*change*(event.shiftKey ? .2 : 1)));
    moveDial(input,grip.value);
    const length=Math.max(18,Math.hypot(dx,dy));
    face.style.setProperty('--lean-x',6*dx/length+'%');
    face.style.setProperty('--lean-y',6*dy/length+'%');
  });
  function release(event) {
    if (!grip || grip.id!==event.pointerId) return;
    const {face}=grip;
    grip=null;
    face.classList.remove('held');
    face.style.removeProperty('--lean-x');
    face.style.removeProperty('--lean-y');
  }
  for (const event of ['pointerup','pointercancel','lostpointercapture']) document.addEventListener(event,release);
  document.addEventListener('dblclick',event=>{
    const input=event.target.closest('.dial input');
    if (input) moveDial(input,Number(input.dataset.reset));
  });
  document.addEventListener('wheel',event=>{
    const input=event.target.closest('.dial input');
    if (!input || event.ctrlKey || !event.deltaY) return;
    event.preventDefault();
    const n=event.shiftKey?1:2;
    moveDial(input,Number(input.value)-Math.sign(event.deltaY)*Number(input.step)*n);
  },{passive:false});
}

// Magnitude of five cascaded peaking filters at the sample track's rate.
// 0 dB is a straight line. The master is separate from the EQ response.
function responseAt(hz,gains,rate) {
  const w=TAU*hz/rate;
  return gains.reduce((sum,gain,i)=>{
    if (!gain) return sum;
    const centre=TAU*frequencies[i]/rate;
    const difference=Math.cos(w)-Math.cos(centre);
    const width=Math.sin(centre)*Math.sin(w)/(2*.85);
    const level=10**(gain/40);
    return sum+10*Math.log10((difference**2+(width*level)**2)/(difference**2+(width/level)**2));
  },0);
}
function responsePlot() {
  const rate=Number((player.track.format||'24/44.1').split('/')[1])*1000;
  const gains=sound.bypass?curves.Flat:sound.gains;
  const y=hz=>Math.max(5,Math.min(121,63-responseAt(hz,gains,rate)*4.2));
  const x=hz=>Math.log10(hz/20)*200;
  const line=Array.from({length:201},(_,i)=>`${3*i},${y(20*10**(i*3/200)).toFixed(2)}`).join(' ');
  return `<svg viewBox="0 0 600 126" preserveAspectRatio="none" aria-hidden="true">
    <path class="axis" d="M0 63H600M0 13H600M0 113H600"/>
    ${frequencies.map(f=>`<path class="grid-line" d="M${x(f)} 0v126"/>`).join('')}
    <polygon points="0,63 ${line} 600,63"/>
    <polyline points="${line}"/>
    ${frequencies.map(f=>`<circle cx="${x(f)}" cy="${y(f)}" r="3.5"/>`).join('')}
  </svg>`;
}
function soundDialog() {
  pop('Audio controls',`<div class="rack">
    <div class="rack-info">
      <div><i></i><strong data-mode-label>${signalMode()}</strong></div>
      <span class="monitor-format"></span>
      <span>Silent demo</span>
    </div>
    <div class="master-control">
      ${volumeDial()}
      <button data-do="mute" class="rack-key" aria-pressed="false">Mute</button>
    </div>
    <div class="equalizer">
      <div class="eq-head"><span>Equalizer</span>
        <button data-do="bypass" class="rack-key" aria-pressed="false">Bypass EQ</button>
      </div>
      <div class="response">
        <div class="ordinates"><span>+12</span><span>0 dB</span><span>−12</span></div>
        <div class="trace"></div>
      </div>
      <div class="eq-dials">${frequencies.map((hz,i)=>dial({
        key:String(i),label:hz>=1000?hz/1000+' kHz':hz+' Hz',value:sound.gains[i],min:-12,max:12,step:.5,unit:'dB',audio:true,
      })).join('')}</div>
    </div>
    <div class="curves"><span>EQ preset</span>${Object.keys(curves).map(name=>
      `<button class="rack-key" data-do="curve" data-value="${name}">${name}</button>`).join('')}</div>
  </div>
  <p>Drag a dial or use the arrow keys. Hold Shift while dragging for finer steps. Double-click to reset.</p>`,'sound-dialog');
  syncSound();
}
function changeSound(key,value) {
  if (key==='volume') {sound.volume=value; sound.muted=false;}
  else {sound.gains[Number(key)]=value; sound.bypass=false;}
  syncSound();
}
function syncSound() {
  const mode=signalMode();
  const rack=$('.rack',dialog);
  for (const label of $$('[data-mode-label]')) {
    label.textContent=mode;
    label.classList.toggle('processing',mode==='Audio Lab');
  }
  for (const input of $$('input[data-audio]')) {
    const key=input.dataset.audio;
    input.value=key==='volume'?sound.volume:sound.gains[Number(key)];
    paintDial(input);
  }
  if (!rack) return;
  $('.monitor-format',rack).textContent='FLAC · '+(player.track.format||'24/44.1');
  $('[data-do=mute]',rack).setAttribute('aria-pressed',sound.muted);
  $('[data-do=bypass]',rack).setAttribute('aria-pressed',sound.bypass);
  $('.trace',rack).innerHTML=responsePlot();
  rack.classList.toggle('bypassed',sound.bypass);
  for (const button of $$('[data-do=curve]',rack)) {
    button.setAttribute('aria-pressed',curves[button.dataset.value].every((gain,i)=>sound.gains[i]===gain));
  }
}
