// A self-contained game. No global pointer control and no outgoing requests.
(() => {
  'use strict';
  const $=id=>document.getElementById(id);
  const clip=(x,l,h)=>Math.max(l,Math.min(h,x));
  const ease=f=>{f=clip(f,0,1);return f*f*(3-2*f);};
  const mix=(a,b,f)=>a+(b-a)*f;
  const place=(el,x,y,extra='')=>{
    el.style.transform='translate3d('+x+'px,'+y+'px,0) translate(-50%,-50%) '+extra;
  };
  const page=document.documentElement;
  const text=StarText;
  const stage=new PostStage($('owl'),new URLSearchParams(location.search).has('atlas'));
  const world=$('globe'),box=$('box'),mail=$('mail'),orb=$('ball');
  const speeds=[.7,1,.4],reduced=matchMedia('(prefers-reduced-motion: reduce)').matches;
  const custom={clip:'Rest',actor:-1,side:-1,guided:false,below:false,fx:false,dot:false,
    tx:0,ty:0,hotX:0,hotY:0,vx:0,vy:0,bodyX:0,bodyY:0,guide:0,pulse:0,trail:0,carry:0};
  const sprites=['spin','pet','send'].map($);
  const duration=name=>StarData.tracks[name][1]/OwlData.fps;
  let m,w,h,unit,cx,cy,head,baseY,groundY,letterX,letterY,postX,postY,slotX,slotY;
  let px=0,py=0,mouse=false,held=false,ready=false,paused=false,rate=reduced?2:0;
  let frames=0,timer=0,last=0,clock=0,story='',at=0,originX=0,originY=0;
  let busy='',note='',sent=0,lastSend=-10,posted=false,lastActive=0,trail=[];
  let angle=null,winding=0,turnStart=0,lastMove=-10,strokeAt=0,strokeX=null,strokeDir=0,changes=0,path=0;
  let tapOnHead=false;
  const cursorMotion=new OwlRig.Motion(),screenPose={};
  // Keep the sphere depth-tested against the live rig while its hit point
  // follows the pointer independently of the pre-scripted mail delivery.
  orb.append(stage.view.effects.orb);
  stage.view.effects.marker.style.display='none';
  const ballY=y=>y+unit*OwlIso.floor-OwlIso.stanceY(0,unit);
  function cue(key){
    if(note!==key){$('hint').textContent=text[key];note=key;}
  }
  function mark(id){
    if(id===busy)return;
    busy=id;
    for(const node of sprites)node.classList.toggle('current',node.id===id);
  }
  function release(){
    held=tapOnHead=false;
    angle=strokeX=null;winding=changes=path=strokeDir=0;trail.length=0;
  }
  function rest(x,y){
    cx=x;cy=y;
    m=new OwlRig.Motion();
    m.hideMarble=true;
    const offset=OwlIso.stanceX(0,unit,-1);
    m.input(5,cx-offset>w-1.10*unit?cx+offset:cx-offset,ballY(cy),clock);
    m.sample(clock,unit,w,groundY);
    m.commands=true;
    story='';mark('');release();
    mail.classList.remove('carrying');
    lastActive=clock;head=[cx,cy-unit*.28];
  }
  function layout(){
    const oldW=w,oldH=h;
    w=innerWidth;h=innerHeight;
    const portrait=w/h<.94;
    const low=h<560;
    unit=Math.round(Math.min(w*(portrait?.465:.354),h*(low?.407:.436),604));
    page.style.setProperty('--unit',unit+'px');
    baseY=h*(portrait?.555:low?.485:.505);
    groundY=Math.max(1.34*unit,Math.min(h*.89,$('hint').getBoundingClientRect().top+.045*unit));
    postX=w*(portrait?.839:.776);postY=h*(portrait?.685:.700);
    letterX=w*(portrait?.147:.231);letterY=h*(portrait?.556:.583);
    const b=box.offsetWidth;
    const c=b*259/190;
    place(box,postX,postY-.38*c);
    slotX=postX-b*.058;slotY=postY-.576*c;
    stage.size(unit);
    Village.resize(w,h);
    orb.style.width=orb.style.height=OwlRig.diameter(unit)+'px';
    if(!oldW)rest(w*.5,baseY);
    else{
      const kx=w/oldW,ky=h/oldH;
      cx*=kx;cy*=ky;originX*=kx;originY*=ky;
      if(!story){
        const moving=busy==='send';
        rest(cx,cy);
        if(moving){mark('send');walking(0,letterX-.043*unit,ballY(baseY));}
      }
    }
    if(!mouse){px=.43*w;py=.58*h;}
  }
  function clockStep(now){
    if(last&&!paused&&!document.hidden)clock+=Math.min(.11,Math.max(0,now-last)/1000)*speeds[rate];
    last=now;
  }
  function schedule(fast=true){
    if(!ready||document.hidden||frames||paused&&!fast)return;
    if(timer){clearTimeout(timer);timer=0;}
    frames=requestAnimationFrame(render);
  }
  function setPause(flag){
    paused=flag;last=performance.now();
    document.body.classList.toggle('paused',flag);
    const el=$('pause');
    el.setAttribute('aria-pressed',String(flag));el.title=flag?text.resume:text.pause;
    el.setAttribute('aria-label',el.title);
    $('symbol').setAttribute('d',flag?'M7 4L20 12 7 20Z':'M6 5H10V19H6ZM14 5H18V19H14Z');
    if(flag){
      if(timer)clearTimeout(timer);
      if(frames)cancelAnimationFrame(frames);
      frames=timer=0;cue('pauseHint');
    }else schedule();
  }
  function begin(name){
    release();at=clock;originX=cx;originY=cy;story=name;
    mark(name==='Dizzy'?'spin':name==='Nuzzle'||name==='Comfort'?'pet':'send');
    mail.classList.toggle('carrying',busy==='send');
    schedule();
  }
  function walking(kind,x,y){
    m.commands=false;
    m.input(kind,x,y,clock);
    m.commands=!held;
  }
  function play(action){
    if(!ready)return;
    if(paused)setPause(false);
    if(action==='pet'){
      const sitting=story==='Dizzy'&&clock-at>.96&&clock-at<3.41;
      begin(sitting?'Comfort':'Nuzzle');
    }else if(action==='spin')begin('Dizzy');
    else if(action==='send'){
      if(busy==='send')return;
      rest(cx,cy);posted=false;
      box.classList.remove('posted');
      mark('send');
      const target=letterX-.043*unit;
      walking(0,target,ballY(baseY));
      at=clock;
    }
    schedule();
  }
  function envelope(x,y,a,k=1,opacity=1){
    place(mail,x,y,'rotate('+a+'deg) scale('+k+')');
    mail.style.opacity=opacity;
    mail.style.visibility=opacity<=0?'hidden':'visible';
  }
  function fly(f){
    const Lift=unit*(.16+.63*Math.min(1,Math.abs(slotX-cx)/w));
    const k=ease((f-.294)/.37);
    const x=mix(cx+unit*.128,slotX,k);
    const y=mix(cy+unit*.103,slotY,k)-4*k*(1-k)*Lift;
    envelope(x,y,-14*Math.sin(Math.PI*k),mix(.78,.38,k)*(1-ease((f-.627)/.075)),1-ease((f-.637)/.058));
    if(f>.657&&!posted){
      posted=true;sent++;lastSend=clock;
      $('sent').textContent=String(sent);
      box.classList.add('posted');
      Village.shine(slotX,slotY,clock,1,unit);
      Village.send(sent);
    }
  }
  function render(now){
    frames=0;
    if(document.hidden||!ready)return;
    clockStep(now);
    if(w!==innerWidth||h!==innerHeight)layout();
    let age=clock-at;
    let s, label='hint';
    const end=story&&age>=duration(story);
    if(end){
      if(story==='Collect')begin('Dash');
      else if(story==='Dash')begin('Deliver');
      else rest(cx,cy);
      age=0;
    }
    if(!story){
      s=m.sample(clock,unit,w,groundY);
      cx=s.x+unit*.75;cy=s.y+unit*.75;
      if(busy==='send'){
        label='walk';
        if(!m.walker.travel&&age>.08){begin('Collect');age=0;}
      }else if(s.clip==='Sleep')label='nap';
      else if(OwlRig.rolling(s.clip))label=m.tumble.pauseLeft(clock)>0?'lying':'roll';
      else if(clock-lastActive>4)label=(Math.floor(clock/6)%3===1)?'tap':(Math.floor(clock/6)%3===2)?'snow':'hint';
      s.dot=false;s.fx=true;s.story='';
      if(mouse&&!OwlRig.strike(s.clip)&&s.clip!=='Hold'){
        s.gx=(px-cx)/unit;s.gy=(py-cy)/unit;
      }
    }
    const bob=Math.sin(clock*2.88);
    if(story){
      label=story;
      const f=clip(age/duration(story),0,1);
      custom.story=story;custom.age=age;custom.f=f;custom.grip=custom.mx=custom.my=0;
      if(story==='Dizzy'&&age>1.17&&age<3.12)label='wobble';
      if(story==='Collect'){
        const k=ease((f-.12)/.65);
        const x=mix(letterX,cx+unit*.07,k),y=mix(letterY+bob*unit*.029,cy+unit*.16,k);
        Object.assign(custom,{mx:(x-cx)/unit,my:(y-cy)/unit,grip:ease((f-.03)/.32)});
        envelope(x,y,mix(-13+4*bob,-4,k),mix(1,.78,k));
      }else if(story==='Dash'){
        const k=ease(f);
        const away=clip(postX-.51*unit,unit*.5,w-.37*unit);
        cx=mix(originX,away,k);
        cy=mix(originY,baseY,k);
        custom.mx=.07+.076*Math.sin(Math.PI*f);
        custom.my=.16-.078*(Math.sin(Math.PI*f)**2);
        custom.grip=1;
        envelope(cx+custom.mx*unit,cy+custom.my*unit,-4+6*Math.sin(f*12),.78);
      }else if(story==='Deliver'){
        custom.mx=.07+.058*ease(f/.294);custom.my=.16-.057*ease(f/.294);
        custom.grip=1-ease((f-.224)/.12);
        if(f<.294)envelope(cx+unit*custom.mx,cy+unit*custom.my,-4*(1-f/.294),.78);
        else fly(f);
      }
      s=custom;
    }
    const heldLetter=story==='Collect'||story==='Dash'||story==='Deliver';
    if(!heldLetter){
      const pop=ease((clock-lastSend-.59)/.53);
      envelope(letterX,letterY+unit*.029*bob,-13+4*bob,pop,pop);
    }
    const elapsed=clock-lastSend;
    if(elapsed<1.6)label=sent===3?'third':'sent';
    const boxTilt=elapsed<.82?Math.sin(22*elapsed)*6*Math.exp(-4.3*elapsed):0;
    $('pole').style.transform='rotate('+boxTilt+'deg)';
    place($('mailShadow'),letterX,letterY+.182*unit,'scaleX('+(.92+.094*bob)+')');
    $('mailShadow').style.opacity=heldLetter?0:.83;
    place($('halo'),cx,cy+.14*unit);
    place($('paw'),cx,cy+OwlIso.floor*unit);
    $('paw').style.opacity=stage.view.mode==='Atlas'?.12:0;
    const action=story||s.clip;
    if(world.dataset.action!==action)world.dataset.action=action;
    Object.assign(screenPose,s);
    screenPose.dot=mouse;
    if(mouse){
      cursorMotion.rollBall(px,py,OwlIso.radius(unit));
      screenPose.hotX=(px-cx)/unit;screenPose.hotY=(py-cy)/unit;
      screenPose.spin=cursorMotion.frame.spin;
      screenPose.ballX=screenPose.ballY=0;
    }
    if(story){
      screenPose.x=cx-unit*.75;screenPose.y=cy-unit*.75;
      screenPose.opacity=1;screenPose.echo=screenPose.squash=screenPose.hidden=0;
    }
    stage.draw(screenPose,clock,cx,cy);
    head=stage.head(cx,cy,unit,story==='Dizzy'&&age>1&&age<3.4||story==='Comfort'&&age<2.1);
    while(trail.length&&clock-trail[0].at>.68)trail.shift();
    Village.render(clock,w,h,unit,head,story,age,trail);
    if(!story&&busy!=='send'&&clock-lastMove<.68){
      if(Math.abs(winding)>1.4)label='circle';
      else if(path>.10)label='again';
    }
    cue(paused?'pauseHint':label);
    if(!paused&&(story||s.next>=0||trail.length||elapsed<1.6)){
      timer=setTimeout(()=>{timer=0;schedule(false);}, Math.max(4,1000/30-10));
    }
  }
  function point(e){
    px=e.clientX;py=e.clientY;
    mouse=true;orb.style.display='block';place(orb,px,py);
  }
  function onHead(){
    const x=(px-head[0])/unit,y=(py-head[1])/unit;
    return (x/.345)**2+(y/.225)**2<1;
  }
  function gesture(){
    if(busy==='send'||(story&&story!=='Dizzy'))return;
    if(clock-lastMove>.76){strokeX=angle=null;path=winding=changes=strokeDir=0;}
    lastMove=clock;
    if(onHead()){
      if(strokeX===null||clock-strokeAt>1.73){
        strokeAt=clock;strokeX=px;path=changes=strokeDir=0;
      }
      const dx=(px-strokeX)/unit;
      if(Math.abs(dx)>.022){
        const d=Math.sign(dx);
        path+=Math.abs(dx);
        if(strokeDir!==0&&d!==strokeDir)changes++;
        strokeX=px;strokeDir=d;
        if(changes>=1&&path>.415){play('pet');return;}
      }
    }else if(clock-strokeAt>.61)strokeX=null;
    const x=(px-cx)/unit,y=(py-cy)/unit;
    const r=Math.hypot(x,y);
    if(story||r<.344||r>1.75){angle=null;winding=0;return;}
    const a=Math.atan2(y,x);
    if(angle===null||clock-turnStart>4.7){turnStart=clock;winding=0;}
    else {
      const dt=Math.atan2(Math.sin(a-angle),Math.cos(a-angle));
      if(Math.abs(dt)<1.17)winding+=dt;
      else winding=0;
      if(Math.abs(winding)>5.47){play('spin');return;}
    }
    angle=a;
  }
  function cancelAct(){
    if(story||busy)rest(cx,cy);
  }
  world.addEventListener('pointermove',e=>{
    if(!ready||paused||!e.isPrimary)return;
    point(e);
    if(held)walking(0,px,py);
    else {
      if(!story&&busy!=='send')m.input(0,px,py,clock);
      gesture();
    }
    if(!story||story==='Dizzy'){
      const prev=trail[trail.length-1];
      if(!prev||Math.hypot(px-prev.x,py-prev.y)>6){
        if(trail.length===36)trail.shift();
        trail.push({x:px,y:py,at:clock});
      }
    }
    if(!timer)schedule();
  },{passive:true});
  world.addEventListener('pointerdown',e=>{
    if(!ready||paused||!e.isPrimary||e.target.closest('button'))return;
    point(e);lastActive=clock;
    if(onHead()&&e.button===0){
      tapOnHead=true;return;
    }
    if(e.pointerType==='touch')return;
    cancelAct();release();
    held=e.button===0;
    if(held)world.setPointerCapture(e.pointerId);
    walking(e.button===0?1:e.button===2?3:10,px,py);
    schedule();
  });
  const up=e=>{
    if(!ready||paused||!e.isPrimary)return;
    if(tapOnHead&&onHead()){tapOnHead=false;play('pet');return;}
    tapOnHead=false;
    if(held){
      held=false;
      walking(2,e.clientX,e.clientY);
      schedule();
    }else if(e.pointerType==='touch'&&!story&&!busy&&!e.target.closest('button')){
      walking(1,e.clientX,e.clientY);walking(2,e.clientX,e.clientY);schedule();
    }
    if(e.pointerType==='touch'){mouse=false;orb.style.display='none';}
  };
  world.addEventListener('pointerup',up);
  world.addEventListener('pointercancel',()=>{if(held)walking(2,px,py);release();schedule();});
  world.addEventListener('pointerleave',()=>{mouse=false;orb.style.display='none';});
  world.addEventListener('contextmenu',e=>e.preventDefault());
  world.addEventListener('wheel',e=>{
    const d=Math.abs(e.deltaY)>=Math.abs(e.deltaX)?e.deltaY:e.deltaX;
    if(!ready||paused||!d)return;
    point(e);cancelAct();lastActive=clock;
    const kind=e.ctrlKey?(d>0?8:9):(d>0?4:7);
    if(m.input(kind,px,py,clock))schedule();
  },{passive:true});
  for(const el of [mail,box,...sprites])el.addEventListener('click',()=>play(el===mail||el===box?'send':el.id));
  $('pause').onclick=()=>setPause(!paused);
  function speed(){
    $('speed').textContent=String(speeds[rate])+'×';
    world.dataset.speed=String(speeds[rate]);
  }
  $('speed').onclick=()=>{rate=(rate+1)%speeds.length;speed();};
  addEventListener('keydown',e=>{
    if(!ready||e.metaKey||e.altKey||e.ctrlKey||e.repeat)return;
    if(e.key==='Escape'){setPause(false);rest(w*.5,baseY);schedule();}
    else if(['1','2','3'].includes(e.key))play(sprites[Number(e.key)-1].id);
    else if(e.code==='Space'&&document.activeElement?.tagName!=='BUTTON'){e.preventDefault();setPause(!paused);}
  });
  // Resizing a WebGL surface clears its pixels. Size and paint together,
  // and preserve the current performance across window transitions.
  addEventListener('resize',()=>{
    if(!ready||document.hidden||w===innerWidth&&h===innerHeight)return;
    if(timer)clearTimeout(timer);
    if(frames)cancelAnimationFrame(frames);
    frames=timer=0;
    render(performance.now());
  });
  document.addEventListener('visibilitychange',()=>{
    if(timer)clearTimeout(timer);
    if(frames)cancelAnimationFrame(frames);
    frames=timer=0;last=0;
    if(!document.hidden)schedule();
  });
  stage.ready.then(mode=>{
    ready=true;world.dataset.mode=mode;last=performance.now();
    orb.style.display='none';speed();layout();schedule();
    document.body.classList.add('ready');
  }).catch(()=>{$('cover').textContent=text.error;});
})();
