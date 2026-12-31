// The same 264-unit snowfield and half-speed clock used in both native panels.
// Only this rehearsal captures clicks and scrolls inside its own play area.
(() => {
  'use strict';
  globalThis.OwlRehearsal = prefs => {
    const $=id=>document.getElementById(id);
    const field=$('snowfield'),stage=$('stage'),body=$('performer'),caption=$('actual');
    const play=$('play'), next=$('nextAct'), speed=$('speed');
    const now=()=>performance.now()/1000;
    let active=false,slow=true,timer=0,raf=0,epoch=0,still='',view,motion;
    let down=-1,previousX=136,previousY=386,scale=1,originX=0,originY=0;
    const label=value=>{if(caption.textContent!==value)caption.textContent=value;};
    function cancel(){
      cancelAnimationFrame(raf);clearTimeout(timer);raf=timer=0;
    }
    function request(){
      if(!active||!motion||document.hidden||raf)return;
      clearTimeout(timer);timer=0;
      raf=requestAnimationFrame(draw);
    }
    function layout(){
      const w=field.clientWidth,h=field.clientHeight;
      scale=Math.min(1.38,w/264,h/365);
      originX=(w-264*scale)/2;
      originY=(h-365*scale)*.65-105*scale;
      stage.style.transform='translate('+originX+'px,'+originY+'px) scale('+scale+')';
    }
    function configure(){
      if(!motion)return;
      motion.size=prefs.size;motion.ballDiameter=prefs.ballSize;
      motion.commands=prefs.clickToMove;motion.hideMarble=!prefs.pinpoint;
      motion.reactions=prefs.reactions;motion.stories=prefs.stories;
      motion.configure();
      layout();
    }
    function draw(){
      raf=0;
      if(!active||!motion||document.hidden)return;
      const s=motion.sample(now(),prefs.size,264,470);
      if(view.pixels!==s.height||view.diameter!==s.diameter)view.size(s.height,s.diameter);
      body.style.transform='translate3d('+s.x+'px,'+s.y+'px,0)';
      s.dot=prefs.pinpoint;s.fx=prefs.effects;s.livePointer=false;
      view.draw(s,s.time);
      field.dataset.act=s.act||s.clip;
      field.dataset.renderer=view.mode;
      label(OwlEngine.labels[s.performance]||({
        Rest:'Move, click or roll',Hold:'Hang on!',Kick:'Kick!',Tap:'Wing tap',Sleep:'Sweet dreams',
        Run:'Running',Walk:'Little steps',Roll:'Rolling',Curl:'Lying down',Rise:'Getting up',
        Stumble:'Steady…',Wake:'Waking up',Tug:'Playing catch'
      }[s.clip]||s.clip));
      if(s.delay>=0)timer=setTimeout(request,Math.max(0,s.delay*1000-6));
    }
    function stop(){
      active=false;epoch++;
      if(down!==-1&&field.hasPointerCapture(down))field.releasePointerCapture(down);
      down=-1;cancel();
      motion=null;
      view?.destroy();view=null;
      $('preview').hidden=false;
      stage.hidden=true;field.dataset.active='false';
      play.textContent='Play';play.setAttribute('aria-pressed','false');
      next.disabled=false;label(still);
      delete field.dataset.act;
    }
    async function begin(showAct){
      const token=++epoch;
      active=true;play.textContent='Stop';play.setAttribute('aria-pressed','true');
      if(!motion){
        next.disabled=true;label('Waking up…');
        try {
          await OwlEngine.load();
          if(!active||epoch!==token)return;
          view=OwlViewport(body);
          await view.ready;
          if(!active||epoch!==token)return;
          motion=new OwlEngine.Motion(2,now());
          motion.slow(slow,now());
          previousX=136;previousY=386;
          $('preview').hidden=true;stage.hidden=false;field.dataset.active='true';
          next.disabled=false;
        }catch(error){
          if(epoch===token){
            stop();label('Reload the extension to try again.');
            console.warn('Sovushka rehearsal is unavailable.',error);
          }
          return;
        }
      }
      configure();
      if(showAct){
        previousX=136;previousY=386;
        motion.nextAct(now());
      }
      request();
    }
    function send(kind,x,y){
      if(!motion)return;
      previousX=Math.min(258,Math.max(6,x));
      previousY=Math.min(459,Math.max(122,y));
      motion.input(kind,previousX,previousY,now());
      request();
    }
    function pointer(e){
      if(!e.isPrimary || (e.type==='pointermove'&&!motion))return;
      if(!motion){if(e.type==='pointerdown')begin(false);return;}
      const rect=field.getBoundingClientRect();
      const x=(e.clientX-rect.left-originX)/scale,y=(e.clientY-rect.top-originY)/scale;
      if(e.type==='pointerdown'){
        if(e.button===0){
          down=e.pointerId;
          if(e.isTrusted)field.setPointerCapture(down);
        }
        send(e.button===0?1:e.button===2?3:10,x,y);
      }else if(e.type==='pointermove')send(0,x,y);
      else if(e.button===0||e.type==='pointercancel'){
        if(down!==-1)send(2,x,y);
        down=-1;
      }else if(e.button===1)send(11,x,y);
    }
    for(const name of ['pointermove','pointerdown','pointerup','pointercancel'])field.addEventListener(name,pointer);
    field.addEventListener('lostpointercapture',()=>{
      if(down!==-1){down=-1;send(2,previousX,previousY);}
    });
    field.addEventListener('contextmenu',e=>{if(active)e.preventDefault();});
    field.addEventListener('wheel',e=>{
      if(!motion||(!e.deltaX&&!e.deltaY))return;
      e.preventDefault();
      const rect=field.getBoundingClientRect();
      const lateral=Math.abs(e.deltaX)>Math.abs(e.deltaY);
      const positive=(lateral?e.deltaX:e.deltaY)>0;
      send((lateral||e.ctrlKey)?(positive?8:9):(positive?4:7),
        (e.clientX-rect.left-originX)/scale,(e.clientY-rect.top-originY)/scale);
    },{passive:false});
    field.addEventListener('keydown',e=>{
      if(!motion){
        if(e.key===' '||e.key==='Enter'){e.preventDefault();begin(false);}
        return;
      }
      if(e.key==='Escape'){stop();return;}
      const offset={ArrowLeft:[-28,0],ArrowRight:[28,0],ArrowUp:[0,-22],ArrowDown:[0,22]}[e.key];
      if(offset)send(0,previousX+offset[0],previousY+offset[1]);
      else if(e.key===' '){send(1,previousX,previousY);send(2,previousX,previousY);}
      else if(e.key==='Enter')send(3,previousX,previousY);
      else return;
      e.preventDefault();
    });
    play.onclick=()=>active?stop():begin(false);
    next.onclick=()=>begin(true);
    speed.onclick=()=>{
      slow=!slow;
      speed.textContent=slow?'0.5×':'1×';
      speed.setAttribute('aria-pressed',String(slow));
      motion?.slow(slow,now());request();
    };
    document.addEventListener('visibilitychange',()=>document.hidden?cancel():request());
    matchMedia('(prefers-color-scheme: dark)').addEventListener('change',request);
    window.addEventListener('pagehide',stop);
    new ResizeObserver(()=>{if(active){layout();request();}}).observe(field);
    stop();
    return {update(text){
      still=text;
      if(!active)label(still);
      else{configure();request();}
    }};
  };
})();
