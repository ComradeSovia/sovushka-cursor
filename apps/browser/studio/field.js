// A stationary field for watching actual movement, shared by the standalone
// preview and the extension. No keyframed character positions or camera pans.
(() => {
  'use strict';
  const $=id=>document.getElementById(id);
  const scene=$('ground'), root=document.documentElement;
  const speed=$('fieldRate'), scale=$('fieldSize'), route=$('route');
  const line=$('guideLine'), feet=$('selection'), actor=$('owl');
  const slow=matchMedia('(prefers-reduced-motion: reduce)').matches;
  const plan=[
    [0,5,.175,.55], [.47,0,.81,.56],
    [3.15,0,.81,.56,-1.42], [3.23,1,.81,.56,-1.42], [3.30,2,.81,.56,-1.42],
    [4.96,0,.155,.765], [5.14,3,.155,.765],
    [6.9,0,.78,.785], [7.28,1,.86,.54], [7.33,2,.86,.54],
    [8.98,0,.86,.38], [11.35,0,.54,.78], [13.2,10,.54,.78], [13.27,11,.54,.78],
    [14.03,4,.54,.78], [14.86,4,.54,.78], [16.77,8,.54,.78]
  ];
  const clamp=(n,lo,hi)=>Math.max(lo,Math.min(hi,n));
  globalThis.FlightField=(view,callbacks)=>{
    let m,active=false,mode='demo',frozen=slow,raf=0,timer=0;
    let now=0,stamp=0,drawAt=0,action='',sign=0,cue=0,dirty=true;
    let width=0,height=0,unit=0,captured=-1;
    const clock=()=>{
      const real=performance.now()/1000;
      if(stamp>0 && !frozen && !document.hidden)now+=Math.max(0,real-stamp)*Number(speed.value);
      stamp=real;
    };
    function cancel(){
      cancelAnimationFrame(raf);clearTimeout(timer);
      raf=timer=0;
    }
    function request(){
      if(raf||!active||document.hidden)return;
      clearTimeout(timer);timer=0;
      raf=requestAnimationFrame(paint);
    }
    function resize(){
      width=scene.clientWidth;height=scene.clientHeight;
      if(!scale.dataset.set){
        scale.value=clamp(Math.round(Math.min(width*.158,height*.33)),92,196);
      }
      unit=+scale.value;
      $('fieldRead').textContent=unit+' px';
      scale.style.setProperty('--progress',((unit-32)/288*100)+'%');
      view.size(unit,+$('fieldBall').value);
      dirty=true;
    }
    function send(kind,x,y){
      if(m.input(kind,x,y,now) && kind!==0 && kind!==2 && kind!==11)dirty=true;
      request();
    }
    function demo(){
      if(now>18.22){ now=0; cue=0; m=new OwlEngine.Motion(1); view.reset(); drawAt=0; }
      while(cue<plan.length && now>=plan[cue][0]){
        const row=plan[cue++];
        const x=clamp(row[2]*width+(row[4]||0)*unit,unit*.43,width-unit*.43);
        const y=clamp(row[3]*height,unit*1.14,height-unit*.13);
        m.input(row[1],x,y,row[0]);
        if(row[1]>0)dirty=true;
      }
    }
    function setRoute(s) {
      const shown=$('fieldGuide').checked;
      route.style.display=shown?'block':'none';
      if(!shown)return;
      const x=s.x+unit*.75, y=s.y+unit*(.75+OwlIso.floor);
      const rx=unit*.289;
      feet.setAttribute('cx',x);
      feet.setAttribute('cy',y);
      feet.setAttribute('rx',rx);
      feet.setAttribute('ry',rx*OwlIso.sin);
      feet.style.opacity=OwlRig.strike(s.clip)||OwlRig.rolling(s.clip)?'0':'.71';
      const targetY=m.y+OwlIso.cos*m.ballDiameter*.5;
      const dx=m.x-x,dy=targetY-y,r=Math.hypot(dx,dy/OwlIso.sin);
      if(!s.guide || r<unit*.6){line.style.display='none';return;}
      line.style.display='inline';
      const k=Math.min(.45,1.14*rx/r);
      line.setAttribute('x1',x+dx*k);
      line.setAttribute('y1',y+dy*k);
      line.setAttribute('x2',m.x-dx*unit*.19/r);
      line.setAttribute('y2',targetY-dy*unit*.19/r);
    }
    function paint(){
      raf=0;
      if(!active||document.hidden)return;
      clock();
      if(mode==='demo')demo();
      m.ballDiameter=clamp(+$('fieldBall').value||18,8,64);
      const s=m.sample(now,unit,width,height);
      s.fx=s.dot=true;
      s.livePointer=mode==='follow';
      if(mode==='orders'){s.hotX=s.tx;s.hotY=s.ty;}
      actor.style.transform='translate3d('+s.x+'px,'+s.y+'px,0)';
      view.position(s);
      setRoute(s);
      const change=action!==s.clip || sign!==s.actor || view.last.act!==s.act;
      if(dirty||change||now>=drawAt-.0005){
        view.draw(s,now);
        drawAt=now+(s.next<0?Infinity:s.next);
        action=s.clip;sign=s.actor;dirty=false;
        scene.dataset.action=s.clip;
        scene.dataset.pursuit=String(m.walker.travel);
        $('stateLabel').textContent=s.act ? OwlEngine.labels[s.performance] :
          s.clip==='Kick'?(s.actor===1?'Left kick':'Right kick'):
          s.clip==='Curl'?'Lying down':s.clip==='Roll'?'Rolling':s.clip==='Rise'?'Getting up':
          s.clip==='Tap'?(s.actor===1?'Left wing':'Right wing'):
          s.clip==='Run'?(Math.abs(s.lead)>.56?'Turning':'Running'):s.clip==='Hop'?'Hopping':
          s.clip==='Walk'?'Walking':s.clip==='Blink'?'Warping':s.clip==='Slide'?'Sliding tackle':s.clip==='Land'?'Stopping':s.clip==='Rest'?'Ready':s.clip==='Watch'?'Watching':s.clip;
      }
      if(frozen)return;
      if(mode==='demo'||s.advance)request();
      else if(Number.isFinite(drawAt))timer=setTimeout(request,Math.max(0,(drawAt-now)*1000/+speed.value-6));
    }
    function freeze(flag){
      clock();
      frozen=flag;
      const name=flag?'Play':'Pause';
      $('freeze').title=name;
      $('freeze').setAttribute('aria-label',name);
      $('freeze').querySelector('use').setAttribute('href',flag?'#i-play':'#i-pause');
      cancel();dirty=true;request();
    }
    function choose(next){
      mode=next;
      if(m)m.commands=next==='orders';
      scene.dataset.control=next;
      $('followBtn').setAttribute('aria-pressed',mode==='follow');
      $('orderBtn').setAttribute('aria-pressed',mode==='orders');
      $('demoBtn').setAttribute('aria-pressed',mode==='demo');
      $('fieldNote').textContent=mode==='demo'?'Click near to slide, far to warp':
        mode==='follow'?'Move to lead her. Click to catch up.':'Click near to slide, far to warp.';
      if(next==='demo'){
        view.reset();
        m=new OwlEngine.Motion(1);
        now=0;stamp=performance.now()/1000;cue=0;drawAt=0;action='';
        demo();
      }
      dirty=true;request();
    }
    function enter(){
      active=true;callbacks.open();
      root.dataset.page='field';
      $('sectionName').textContent='Chase';
      $('help').textContent='Left click to kick, right click to tap. Drag to hold, scroll to tumble.';
      scene.insertBefore(actor,$('field-label'));
      actor.hidden=false;
      resize();
      choose('demo');
      freeze(slow);
      actor.style.transform='translate3d('+(m.x-unit*.35)+'px,'+(m.y-unit*1.15)+'px,0)';
      view.ready.then(()=>{if(active){dirty=true;request();}});
    }
    function leave(){
      active=false;cancel();
      if($('field').classList.contains('expanded'))setExpanded(false);
      if(captured>=0 && scene.hasPointerCapture(captured))scene.releasePointerCapture(captured);
      captured=-1;
      root.dataset.page='studio';
      $('sectionName').textContent='Flight studio';
      $('stage').insertBefore(actor,$('stage').querySelector('.stage-head'));
      view.reset();
      callbacks.close();
    }
    function input(e){
      if(!active||e.target.closest('button'))return;
      const down=e.type==='pointerdown',up=e.type==='pointerup',scroll=e.type==='wheel';
      if(e.type==='pointermove' && frozen && captured===-1)return;
      if(e.isPrimary===false)return;
      if(e.pointerType==='touch' && !down && captured===-1)return;
      if(mode==='demo')choose(down?'orders':'follow');
      if(frozen)freeze(false);
      clock();
      const r=scene.getBoundingClientRect();
      let x=clamp(e.clientX-r.left,0,width), y=clamp(e.clientY-r.top,0,height);
      if(scroll){
        e.preventDefault();
        const lateral=Math.abs(e.deltaX)>Math.abs(e.deltaY);
        const delta=lateral?e.deltaX:e.deltaY;
        if(!delta)return;
        // A wheel gesture can trigger a roll while the pointer is over the
        // next destination. Keep the last explicit order until a click.
        const kind=e.ctrlKey||lateral&&!e.shiftKey?(delta>0?8:9):(delta>0?4:7);
        send(kind,x,y);
      }else if(down){
        captured=e.pointerId;
        if(scene.isConnected && e.isTrusted)scene.setPointerCapture(captured);
        send(e.button===1?10:e.button===2?3:1,x,y);
      }else if(up){
        captured=-1;
        if(e.button===0)send(2,x,y);
        if(e.button===1)send(11,x,y);
      }else{
        send(0,x,y);
      }
    }
    function release(){
      if(captured===-1||!active)return;
      captured=-1;clock();
      if(m.held)send(2,m.x,m.y);
    }
    scene.onpointermove=scene.onpointerdown=scene.onpointerup=input;
    scene.onpointercancel=scene.onlostpointercapture=release;
    scene.addEventListener('wheel',input,{passive:false});
    // Only the explicit practice field consumes its own context menu.
    scene.oncontextmenu=e=>{if(!e.target.closest('button'))e.preventDefault();};
    scene.onkeydown=e=>{
      if(e.target!==scene)return;
      if(e.key===' '){e.preventDefault();freeze(!frozen);return;}
      const dx=e.key==='ArrowRight'?1:e.key==='ArrowLeft'?-1:0;
      const dy=e.key==='ArrowDown'?1:e.key==='ArrowUp'?-1:0;
      if(dx||dy||e.key==='Enter'){
        e.preventDefault();choose('orders');freeze(false);
        const x=clamp(m.x+dx*unit,0,width), y=clamp(m.y+dy*unit,0,height);
        if(dx||dy){m.commands=false;send(0,x,y);m.commands=true;}else {send(1,x,y);send(2,x,y);}
      }
    };
    $('freeze').onclick=()=>freeze(!frozen);
    const setExpanded=on=>{
      $('field').classList.toggle('expanded',on);
      document.body.classList.toggle('wide-play',on);
      $('fullField').setAttribute('aria-pressed',String(on));
      $('fullField').title=on?'Exit full field (Esc)':'Expand field';
      $('fullField').querySelector('use').setAttribute('href',on?'#i-reduce':'#i-expand');
      if(active){resize();request();}
    };
    $('fullField').onclick=()=>setExpanded(!$('field').classList.contains('expanded'));
    document.addEventListener('keydown',e=>{
      if(active&&e.key==='Escape'&&$('field').classList.contains('expanded'))setExpanded(false);
    });
    $('fieldTheme').onclick=()=>{
      const night=scene.classList.toggle('dark');
      $('fieldTheme').querySelector('use').setAttribute('href',night?'#i-sun':'#i-moon');
    };
    $('enterField').onclick=enter;
    $('enterStudio').onclick=leave;
    $('fieldGuide').onchange=request;
    $('followBtn').onclick=()=>{choose('follow');freeze(false);};
    $('orderBtn').onclick=()=>{choose('orders');freeze(false);};
    $('demoBtn').onclick=()=>{choose('demo');freeze(false);};
    speed.onchange=()=>{stamp=performance.now()/1000;request();};
    $('fieldBall').onchange=()=>{callbacks.diameter(+$('fieldBall').value);resize();request();};
    scale.oninput=()=>{scale.dataset.set='1';resize();request();};
    window.addEventListener('resize',()=>{if(active){resize();request();}});
    document.addEventListener('visibilitychange',()=>{
      if(!active)return;
      if(document.hidden)cancel();
      else {stamp=performance.now()/1000;request();}
    });
    return {enter,leave};
  };
})();
