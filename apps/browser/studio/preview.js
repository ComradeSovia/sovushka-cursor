globalThis.OwlStudioReady = (async () => {
  'use strict';
  await OwlEngine.load();
  const $ = id => document.getElementById(id);
  const rig = OwlRig, stage = $('stage'), size = $('size'), angle = $('angle');
  const params = new URLSearchParams(location.search);
  const view = OwlViewport($('owl'), params.has('atlas'));
  const sequence = ['Rest','Watch','Tilt','Walk','Run','Slide','Blink','Hop','Glide','Land','Glance','Kick','Kick','Tap','Tap','Hold',
    'Flutter','Curl','Roll','Roll','Rise','Stumble','Shuffle','Preen','Peek','Tug','Stretch','Sleep','Wake'];
  const all = ['Showcase',...new Set(sequence)];
  const labels = {Walk:'Little steps', Slide:'Sliding tackle', Blink:'Blink step', Rest:'At rest', Watch:'Looking around', Hop:'Little hops', Run:'Quick steps', Glide:'In flight',
    Land:'Touchdown', Tap:'Wing tap', Tilt:'Head tilt', Hold:'Holding on', Flutter:'Middle button',
    Kick:'Boot kick', Curl:'Lying down', Roll:'Rolling over', Rise:'Getting up', Shuffle:'Happy feet',
    Glance:'Looking up', Tug:'Playing catch', Preen:'Preening', Peek:'Peeking', Stretch:'Stretching', Stumble:'Off balance', Sleep:'Sweet dreams', Wake:'Waking up'};
  const help = $('help').textContent;
  let onField=false;
  let live = false, running = !matchMedia('(prefers-reduced-motion: reduce)').matches && !params.has('still');
  let action = 'Showcase', clip = 'Rest', elapsed = 0, index = 0, age = 0;
  let pitch = OwlIso.pitch, grab = null, last = 0, lastDraw = 0, raf = 0;
  let hand = params.has('right') ? -1 : 1, manual = params.has('yaw'), aim = null;
  const sample = {clip, age:0, heading:0, side:-1, actor:-1, below:false, vx:0, vy:0, bodyX:0,bodyY:0,guided:false,hotX:null,hotY:null,guide:0,pulse:0,trail:0};
  const traveling = () => rig.rolling(clip) || ['Walk','Run','Slide','Blink','Stumble','Hop','Glide'].includes(clip);
  const reach = () => rig.strike(clip) || clip === 'Hold';
  const directed = () => traveling() || rig.strike(clip);
  function direction() {
    if (!directed()) return -1;
    if (action !== 'Showcase') return rig.strike(clip) ? hand : -hand;
    if (rig.strike(clip)) return sequence[index-1] === clip ? -1 : 1;
    return -1;
  }
  function stand() {
    let x = 0, y = 0;
    if(clip==='Tug'){
      x=sample.side*.026*sample.step;y=.012*sample.step;
    }
    if(clip==='Sleep'||clip==='Wake')y=(.446-sample.ty)*.66;
    if (rig.rolling(clip)) {
      const t=age/rig.duration(clip);
      const u=clip==='Curl'?0:clip==='Rise'?2:t+Number(action==='Showcase'&&sequence[index-1]==='Roll');
      const f=clip==='Curl'?t:clip==='Rise'?1-t:1;
      const bias=action==='Showcase'?.09+.235*Math.tanh(1.36*u):.083;
      x=sample.actor*f*(bias+.071*Math.sin(2*Math.PI*u));
      const down=f*f*(3-2*f);
      y=-.148*down;
      sample.ty=.318+.336*down;
      sample.tx=-.318-x;
    }
    const px = +size.value;
    $('owl').style.transform='translate(-50%,-50%) translate('+x*px+'px,'+y*px+'px)';
    if (aim && reach()) { sample.tx=aim.x; sample.ty=aim.y; }
    sample.bodyX=x;sample.bodyY=y;
  }
  const paint = input => input.style.setProperty('--progress', (input.value - input.min) / (input.max - input.min) * 100 + '%');
  const icon = (id, name) => $(id).querySelector('use').setAttribute('href', '#i-' + name);
  const norm = n => ((n + 180) % 360 + 360) % 360 - 180;
  const sizeDefault = () => Math.min(288, Math.floor(stage.clientWidth * .76));
  Sovushka.pause();
  const marble=$('ballSize');
  function diameter(value){
    marble.value=Math.min(64,Math.max(8,Math.round(value||18)));
    $('ballExact').value=$('fieldBall').value=marble.value;
    paint(marble);
    if(!onField)view.size(+size.value,+marble.value);
    Sovushka.ballSize(+marble.value);
    try { localStorage.setItem('owlStudioBall',marble.value); } catch {}
  }
  marble.oninput=()=>{diameter(+marble.value);show();};
  $('ballExact').onchange=()=>{diameter(+$('ballExact').value);show();};
  function resize(value) {
    size.value = Math.max(32, Math.min(320, Math.round(value || 96)));
    $('exact').value = size.value;
    paint(size); view.size(+size.value,+marble.value); Sovushka.size(+size.value);
    try { localStorage.setItem('owlStudioSize2', size.value); } catch {}
  }
  function show(snap = true) {
    if (live||onField) return;
    age = Math.min(elapsed, rig.duration(clip));
    sample.clip = clip; sample.age = age; sample.actor = direction();
    sample.side=rig.strike(clip)?sample.actor:-1;
    if (!manual && !$('orbit').checked) {
      const down=rig.recline(clip,age),f=Math.min(1,age/.74);
      pitch=OwlIso.pitch;
      const yaw = clip==='Kick'?1.01*sample.actor:clip==='Tap'?sample.actor*Math.PI/4:rig.rolling(clip)?.16*sample.actor:
        clip==='Glance'?-Math.PI*.75+Math.PI*.5*f*f*(3-2*f):
        clip === 'Stumble' ? -.41 : traveling() ? sample.actor * Math.PI*.75 : -Math.PI/4+(Math.PI/4-.09)*down;
      angle.value = yaw * 180/Math.PI;
    }
    const yaw = +angle.value * Math.PI / 180;
    sample.heading = yaw;
    sample.dot=$('dot').checked; sample.fx=$('effects').checked;
    sample.vx=traveling()?sample.actor*.9:0; sample.vy=traveling()?-.68:0;
    sample.radius=+marble.value*.5/+size.value;
    sample.ballX=sample.ballY=sample.squash=sample.contactX=sample.contactY=sample.grip=sample.step=0;
    sample.trail=clip==='Walk'||clip==='Run'||clip==='Slide'?
      Math.atan2(Math.cos(yaw),Math.max(.001,Math.abs(Math.sin(yaw))))*sample.actor:0;
    sample.opacity=1;sample.echo=0;sample.spin=null;
    if(clip==='Tug')rig.tug(sample,age/rig.duration(clip),+size.value);
    rig.targetOffset(sample);
    stand();
    view.draw(sample, performance.now() / 1000, yaw, pitch, snap);
    const n = rig.tracks[clip][2], k = Math.round(age * OwlData.fps);
    $('seek').max = n; $('seek').value = k;
    $('frame').value = String(k).padStart(2, '0') + ' / ' + n;
    const side = sample.actor>0 ? 'Left' : 'Right';
    $('caption').textContent = clip==='Kick'?side+' kick':clip==='Tap' ? side+' tap' : labels[clip];
    $('wing').textContent = traveling() ? (sample.actor>0?'To the right':'To the left') :
      (clip==='Kick'?side+' boot':clip==='Tap'?side+' wing':'Try a kick');
    $('wing').title = traveling() ? 'Reverse direction' : clip==='Kick'?'Switch boot':clip==='Tap' ? 'Switch wing' : 'Preview a kick';
    $('wing').setAttribute('aria-label',$('wing').title);
    $('hint').textContent = view.mode==='Atlas' ? 'Baked poses' :
      sample.dot && reach() ? 'Drag the red dot' : 'Drag to rotate';
    $('deg').value = Math.round(angle.value) + '°';
    paint($('seek')); paint(angle);
    $('mode').textContent = view.mode === 'WebGL2' ? '3D preview' : view.mode;
    document.documentElement.dataset.renderer = view.mode;
    document.documentElement.dataset.action = clip;
  }
  function choose(name) {
    aim=null;
    action = name;
    index = 0; elapsed = 0; clip = action === 'Showcase' ? sequence[0] : action;
    for (const btn of $('actions').children) btn.setAttribute('aria-pressed', btn.value === action);
    if (!running && action !== 'Showcase') elapsed = rig.duration(clip) * (clip === 'Sleep' ? 1 : clip === 'Kick' ? .29 : clip === 'Tap' ? .25 : clip === 'Roll' ? .075 : .42);
    show();
  }
  for (const name of all) {
    const btn = document.createElement('button');
    btn.value = name;
    btn.textContent = name==='Showcase'?'All':name==='Blink'?'Warp':name;
    btn.onclick = () => choose(name);
    $('actions').append(btn);
  }
  function tick(t) {
    raf = 0;
    if (!running || live || onField || document.hidden) return;
    const dt = Math.min(.08, Math.max(0, (t - last) / 1000));
    last = t;
    elapsed += dt * Number($('speed').value);
    const pause = clip==='Roll'&&action==='Showcase'&&sequence[index+1]==='Rise'?.50:
      rig.tracks[clip][3] || clip==='Curl' ? 0 : clip === 'Sleep' ? .64 : .20;
    if (elapsed >= rig.duration(clip) + pause) {
      elapsed -= rig.duration(clip) + pause;
      if (action === 'Showcase') {
        index = (index + 1) % sequence.length; clip = sequence[index];
      }
    }
    if ($('orbit').checked) angle.value = norm(+angle.value + dt * 13);
    if (t >= lastDraw + 1000 * rig.period - .8) {
      show(false);
      lastDraw = Math.max(t - 15, lastDraw + 1000 * rig.period);
    }
    raf = requestAnimationFrame(tick);
  }
  function play(flag) {
    if (flag) aim=null;
    running = flag;
    icon('play', running ? 'pause' : 'play');
    $('play').title = running ? 'Pause' : 'Play';
    $('play').setAttribute('aria-label', $('play').title);
    cancelAnimationFrame(raf);
    if (flag && !live && !onField && !document.hidden) {
      last = lastDraw = performance.now(); raf = requestAnimationFrame(tick);
    }
  }
  function seek(frame) {
    aim=null;
    play(false);
    elapsed = Math.max(0, Math.min(frame / OwlData.fps, rig.duration(clip)));
    show();
  }
  $('play').onclick = () => play(!running);
  $('prev').onclick = () => seek(+$('seek').value - 1);
  $('next').onclick = () => seek(+$('seek').value + 1);
  $('seek').oninput = () => seek(+$('seek').value);
  size.oninput = () => { resize(+size.value); show(); };
  $('exact').onchange = () => { resize(+$('exact').value); show(); };
  $('exact').onkeydown = e => { if (e.key === 'Enter') e.target.blur(); };
  angle.oninput = () => { manual=true; $('orbit').checked = false; show(); };
  $('orbit').onchange = () => { manual=true; if ($('orbit').checked) play(true); };
  $('wing').onclick = () => {
    hand = rig.strike(clip) ? -sample.actor : traveling() ? sample.actor : 1;
    $('orbit').checked = false;
    manual=false; aim=null;
    if (!directed()) choose('Kick');
    else if (action==='Showcase') choose(clip);
    else show();
  };
  $('theme').onclick = () => { icon('theme', stage.classList.toggle('dark') ? 'sun' : 'moon'); };
  $('replaceArrow').onchange=()=>Sovushka.replaceArrow(live&&$('replaceArrow').checked);
  $('dot').onchange = () => {
    $('replaceArrow').disabled=!$('dot').checked;
    Sovushka.redDot($('dot').checked);show();
  };
  $('effects').onchange = () => { Sovushka.effects($('effects').checked); show(); };
  $('reset').onclick = () => {
    manual=false; pitch=OwlIso.pitch; hand=1;
    $('orbit').checked=false;
    $('dot').checked=$('effects').checked=true;
    Sovushka.redDot(true); Sovushka.effects(true); $('help').textContent=help;
    $('speed').value='.4'; resize(sizeDefault()); diameter(18); choose('Showcase'); play(true);
  };
  function onDot(e) {
    if(!reach() || !sample.dot || view.mode!=='WebGL2')return false;
    const r=view.effects.marker.getBoundingClientRect();
    return Math.hypot(e.clientX-r.left-r.width/2,e.clientY-r.top-r.height/2)<20;
  }
  function point(e){
    const r=$('owl').getBoundingClientRect(), px=+size.value;
    const dx=(e.clientX-r.left-r.width*.5)/px,dy=(e.clientY-r.top-r.height*.5)/px;
    const kick=clip==='Kick',anchor=clip==='Hold'?0:-OwlIso.stanceX(0,1,sample.actor,sample.radius);
    const line=OwlIso.floor-OwlIso.stanceY(0,1,sample.radius);
    const scale=Math.max(1,Math.hypot((dx-anchor)/(kick?.105:.225),(dy-line)/(kick?.092:.145)));
    aim={x:anchor+(dx-anchor)/scale,y:line+(dy-line)/scale};
    show();
  }
  stage.onpointerdown = e => {
    if (live || view.mode === 'Atlas' || e.target.closest('button')) return;
    if(onDot(e)){
      if(!aim)seek(clip==='Kick'?3:clip==='Tap' ? 2 : 8);
      grab='aim';point(e);
    }else{
      manual=true;
      grab = [e.clientX, e.clientY, +angle.value, pitch];
    }
    stage.setPointerCapture(e.pointerId);
    $('orbit').checked = false;
  };
  stage.onpointermove = e => {
    if(live)return;
    if (!grab) {stage.classList.toggle('aim',onDot(e)); return;}
    if(grab==='aim'){point(e); return;}
    angle.value = norm(grab[2] + (e.clientX - grab[0]) * .60);
    pitch = Math.max(-.52, Math.min(.86, grab[3] + (e.clientY - grab[1]) * .006));
    show();
  };
  stage.onlostpointercapture = () => { grab = null; stage.classList.remove('aim'); };
  $('dropSky').onclick=()=>$('theme').click();
  $('live').onclick = () => {
    live = !live;
    stage.classList.toggle('live', live);
    stage.closest('.studio').classList.toggle('trying',live);
    $('owl').hidden = live;
    icon('live', live ? 'back' : 'pointer');
    $('live').querySelector('span').textContent = live ? 'Back to studio' : 'Try my pointer';
    for (const el of document.querySelectorAll('.transport :is(button,input,select), #actions button, #reset, #orbit, #angle, #wing')) el.disabled = live;
    if (view.mode === 'Atlas') $('angle').disabled = $('orbit').disabled = true;
    if (live) {
      $('caption').textContent = 'Follow me';
      $('hint').textContent = 'Move, tap or drag';
      $('mode').textContent = 'Live pointer';
      $('help').textContent = 'Left click to kick, right click to tap. Scroll to roll over, pinch to wobble, middle click to locate.';
      $('replaceArrow').disabled=!$('dot').checked;
      Sovushka.replaceArrow($('replaceArrow').checked);
      Sovushka.resume();
    } else {
      Sovushka.pause();
      Sovushka.replaceArrow(false);
      if (view.mode === 'Atlas') $('hint').textContent = 'Baked poses';
      else $('hint').innerHTML = '<svg><use href="#i-rotate"/></svg>Drag to rotate';
      $('help').textContent = help; show();
    }
    play(running);
  };
  document.addEventListener('visibilitychange', () => play(running));
  let saved,ball;
  try { saved=+localStorage.getItem('owlStudioSize2');ball=+localStorage.getItem('owlStudioBall'); } catch {}
  const liquid=params.has('liquid')||document.documentElement.dataset.initial==='liquid';
  diameter(+params.get('ball')||ball||(liquid?19:18));
  resize(+params.get('size') || saved || (liquid?113:sizeDefault()));
  angle.step = '.01';
  if (params.has('yaw')) angle.value = norm(+params.get('yaw'));
  if (params.has('dark')) $('theme').click();
  choose(all.includes(params.get('clip')) ? params.get('clip') : 'Showcase');
  if (params.has('frame')) seek(+params.get('frame'));
  if (params.has('orbit')) {manual=true; $('orbit').checked = true;}
  const field=FlightField(view,{
    diameter,
    open(){
      if(live)$('live').click();
      onField=true;
      cancelAnimationFrame(raf);raf=0;
    },
    close(){
      onField=false;
      $('help').textContent=help;
      view.size(+size.value,+marble.value);
      show();play(running);
    }
  });
  if(liquid)$('live').click();
  else if(!['studio','clip','still','frame','yaw','orbit'].some(key=>params.has(key)))field.enter();
  view.ready.then(() => {
    const atlas = view.mode === 'Atlas';
    $('angle').disabled = $('orbit').disabled = atlas||live;
    if (atlas) $('hint').textContent = 'Baked poses';
    show();
    play(running);
  });
})();
