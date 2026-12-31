// A passive companion. No event is cancelled and no global cursor is hidden.
(() => {
  'use strict';
  const rig = globalThis.OwlRig;
  if (globalThis.Sovushka?.version >= 2 && typeof globalThis.Sovushka.destroy === "function") globalThis.Sovushka.destroy();
  const controller = new AbortController();
  const listen = (target, type, fn) => target.addEventListener(type, fn,
    {capture:true, passive:true, signal:controller.signal});
  const host = document.createElement('div');
  host.setAttribute('aria-hidden', 'true');
  host.style.cssText = 'all:initial!important;pointer-events:none!important;position:fixed!important;top:0!important;left:0!important;width:0!important;height:0!important;z-index:2147483647!important';
  const shadow = host.attachShadow({mode:'closed'});
  const owl = document.createElement('div');
  owl.style.cssText = 'position:fixed;top:0;left:0;pointer-events:none';
  shadow.append(owl);
  document.documentElement.append(host);
  const extension=!!(globalThis.chrome?.storage?.local && chrome.runtime?.id && /^https?:$/.test(location.protocol));
  let state, view, size = 96, ballDiameter = 18;
  let enabled=!extension, manual=false, blocked=false, quietFullscreen=false;
  let reactions=true, stories=true, pendingMenu=null, openMenu=null;
  let commands = false, visible = false, paused = false, raf = 0, timer = 0;
  let dirty = true, due = -1, lastClip, lastSide, lastBelow, draws = 0;
  let redDot = true, effects = true, replacement = false, target, oldCursor, oldPriority, applied;
  let lastGestureX, lastActor, pendingPointer=null, currentPointer=null;
  let inspectAfter=-Infinity,inspectUntil=-Infinity;
  let loading, failure='';
  // Only collect a small, short-lived queue while the local engine loads.
  // Coalesce adjacent moves. Never retain a keyboard or composition event.
  const cold=[];
  function configure(){
    if(!state)return;
    state.commands=commands;state.size=size;state.ballDiameter=ballDiameter;
    state.reactions=reactions;state.stories=stories;
    // The CSS sphere is still a toy. Keep play and cuddling enabled, pin
    // its contact point and suppress only the second, painted ball below.
    state.hideMarble=!redDot;
    state.anchor=!!target;
    state.configure();
  }
  function start(){
    if(paused||!enabled||state||controller.signal.aborted)return;
    if(!OwlEngine.ready){
      loading??=OwlEngine.load().then(()=>{
        loading=null;
        if(extension&&!cold.length){OwlEngine.unload();return;}
        start();
      }).catch(error=>{
        loading=null;failure=String(error.message||error);manual=true;gate();
      });
      return;
    }
    state=new OwlEngine.Motion();
    configure();
    for (const item of cold) {
      input(item,item.at);
      if(item.type!=='pointermove' && visible)state.sample(item.at,size,innerWidth,innerHeight);
    }
    cold.length=0;
  }
  function defer(e,t){
    if(e.type==='keydown')return;
    const last=cold.at(-1),move=e.type==='pointermove';
    const same=move&&last?.type===e.type&&last.buttons===e.buttons;
    if(!same&&cold.length>=128){
      const i=cold.findIndex(item=>item.type==='pointermove');
      cold.splice(i<0?0:i,1);
    }
    const item=same?last:{};
    item.type=e.type;item.target=e.target;item.at=t;
    item.clientX=e.clientX;item.clientY=e.clientY;
    item.button=e.button;item.buttons=e.buttons;
    if(e.type==='wheel'){
      item.deltaX=e.deltaX;item.deltaY=e.deltaY;
      item.ctrlKey=e.ctrlKey;item.shiftKey=e.shiftKey;
    }
    if(!same)cold.push(item);
    start();
  }
  function gate(){
    const off=manual||blocked||!!document.pointerLockElement||
      (quietFullscreen&&!!document.fullscreenElement);
    if(off&&!paused)release();
    paused=off;
    if(!off&&cold.length)start();
  }
  function pointerShape(el){
    if(!(el instanceof Element))return 0;
    const c=getComputedStyle(el).cursor.split(',').pop().trim();
    switch(c){
      case 'vertical-text':return 10;
      case 'text':return 1;
      case 'pointer':case 'alias':return 2;
      case 'e-resize':case 'w-resize':case 'ew-resize':case 'col-resize':return 3;
      case 'n-resize':case 's-resize':case 'ns-resize':case 'row-resize':return 4;
      case 'nw-resize':case 'se-resize':case 'nwse-resize':return 5;
      case 'ne-resize':case 'sw-resize':case 'nesw-resize':return 6;
      case 'grab':return state.held?8:7;
      case 'zoom-in':return 7;
      case 'grabbing':case 'move':return 8;
      case 'crosshair':case 'cell':case 'zoom-out':return 9;
      case 'auto':
        if(el.isContentEditable||el.matches('textarea,input:not([type]),input[type=text],input[type=search]'))return 1;
        if(el.closest('a[href],button,[role=button]'))return 2;
    }
    return 0;
  }
  // A native CSS cursor keeps the hotspot under OS control and always has a
  // visible fallback. Never use cursor:none on the page, even temporarily.
  let cursor = 'url("data:image/png;base64,' + OwlData.cursor + '") 10 10, auto';
  // Match the native 3D sphere, including the painted ribbon and floor shadow.
  // An odd CSS extent keeps the centre pixel at the exact click hotspot. The
  // optional 2x representation also stays below Chromium's 128-pixel limit.
  let cursorImage, cursorDiameter = 0;
  function sizeCursor(){
    if(!replacement||cursorDiameter===ballDiameter)return;
    if(!cursorImage){
      cursorImage=new Image();
      cursorImage.onload=sizeCursor;
      cursorImage.src='data:image/png;base64,'+OwlData.ball;
      return;
    }
    if(!cursorImage.complete||!cursorImage.naturalWidth||controller.signal.aborted)return;
    const middle=Math.min(63,ballDiameter), edge=2*middle+1;
    const c=document.createElement('canvas'),pen=c.getContext('2d');
    if(!pen)return;
    const paint=scale=>{
      c.width=c.height=edge*scale;
      const span=2.7*ballDiameter*scale, offset=(c.width-span)*.5;
      pen.imageSmoothingEnabled=true;
      pen.imageSmoothingQuality='high';
      pen.drawImage(cursorImage,offset,offset,span,span);
      return 'url("'+c.toDataURL()+'")';
    };
    const hotspot=' '+middle+' '+middle+', auto', image=paint(1);
    cursor=image+hotspot;
    if(edge*2<=128){
      const sharp='image-set('+image+' 1x, '+paint(2)+' 2x)'+hotspot;
      if(CSS.supports('cursor',sharp))cursor=sharp;
    }
    cursorDiameter=ballDiameter;
    if(target&&ownsCursor()){
      target.style.setProperty('cursor',cursor,'important');applied=target.style.cursor;
    }
  }
  function ownsCursor(){
    return target && target.style.cursor===applied && target.style.getPropertyPriority('cursor')==='important';
  }
  // Watch only the current hit element. In-place draggable, editor and resize
  // transitions can happen without a second mouse event. No polling at rest.
  let watched=null;
  const cursorWatch=new MutationObserver(records=>{
    if(!watched||!visible||paused||!redDot||!replacement)return;
    if(ownsCursor()&&records.every(r=>r.attributeName==='style'))return;
    if(!target&&records.every(r=>r.attributeName==='style')&&watched.style.cursor===watchedCursor)return;
    restore();
    pendingPointer=currentPointer;
    dirty=true;
    schedule();
  });
  let watchedCursor='';
  function restore() {
    cursorWatch.disconnect();
    watched=null;
    if (ownsCursor()) {
      if (oldCursor) target.style.setProperty('cursor', oldCursor, oldPriority);
      else target.style.removeProperty('cursor');
    }
    target = null;
  }
  function hasInlineText(el){
    // Ignore indentation between blocks. Ask layout only for geometry, never
    // read the page's text. Bail out conservatively on large DOM containers.
    if(el.childNodes.length>100)return true;
    let range;
    for(const n of el.childNodes){
      if(n.nodeType!==3||!n.length)continue;
      range??=document.createRange();
      range.selectNodeContents(n);
      if(range.getBoundingClientRect().width>0)return true;
    }
    return false;
  }
  function pointer(el) {
    if (watched === el && (!target || ownsCursor()) && el?.isConnected) return;
    restore();
    if (paused || !redDot || (editing&&avoidInput) || openMenu || !replacement || !(el instanceof HTMLElement) || !el.isConnected) return;
    watched=el;watchedCursor=el.style.cursor;
    cursorWatch.observe(el,{attributes:true,attributeFilter:['class','style','role','contenteditable','draggable','type']});
    if (el.isContentEditable ||
        el.closest('a,button,input,textarea,select,label,[draggable=true],[role=button],iframe,video,canvas,summary')) return;
    const style = getComputedStyle(el).cursor;
    if (style !== 'auto' && style !== 'default') return;
    if (style === 'auto' && hasInlineText(el)) return;
    oldCursor = el.style.cursor;
    oldPriority = el.style.getPropertyPriority('cursor');
    el.style.setProperty('cursor', cursor, 'important');
    applied = el.style.cursor;
    if(applied.includes('url('))target=el;
  }
  let avoidInput=true, editing=null, measure=false, composing=false;
  let anchorX=0,anchorY=0,lastField=null,clickX=0,clickY=0;
  function textControl(e){
    const node=e.composedPath?.()[0]||e.target;
    if(!(node instanceof HTMLElement))return null;
    if(node.isContentEditable)return node.closest('[contenteditable]')||node;
    if(node.disabled||node.readOnly)return null;
    if(node instanceof HTMLTextAreaElement)return node;
    if(node instanceof HTMLInputElement && /^(text|search|email|url|tel|number)$/.test(node.type))return node;
    return null;
  }
  // Composition events signal only the lifecycle. Read one geometry snapshot
  // on the next display callback, never the entered text or any key value.
  function updateComposition(e){
    if(paused||!visible||!state)return;
    const node=textControl(e);
    if(!node||state.held)return;
    if(!editing||editing!==node){
      anchorX=state.hotX;anchorY=state.hotY;
    }
    editing=node;
    composing=e.type.startsWith('composition')||!!e.isComposing;
    measure=true;
    state.noteTyping(performance.now()/1000);
    if(avoidInput)restore();
    schedule();
  }
  function finishComposition(){
    if(!editing)return;
    editing=null;measure=composing=false;
    if(currentPointer&&visible&&replacement&&redDot)pendingPointer=currentPointer;
    if(state.reserveText(null)){dirty=true;schedule();}
  }
  function queueBounds(){
    if(editing&&avoidInput){measure=true;schedule();}
  }
  function protectInput(){
    measure=false;
    if(!editing||!avoidInput||!editing.isConnected){
      if(state.reserveText(null))dirty=true;
      return;
    }
    const box=editing.getBoundingClientRect();
    let line=null;
    if(editing.isContentEditable){
      const selection=document.getSelection();
      if(selection?.rangeCount && editing.contains(selection.focusNode)){
        const range=document.createRange();
        range.setStart(selection.focusNode,selection.focusOffset);
        range.collapse(true);
        const rect=range.getBoundingClientRect();
        if(rect.height>0&&rect.height<=220)line=rect;
      }
    }
    if(!line){
      // Inputs do not expose a DOM caret rectangle. Protect the text field
      // itself when short and a line near the pointer in a large editor.
      const x=Math.max(box.left,Math.min(box.right,lastField===editing?clickX:box.left+14));
      const y=Math.max(box.top,Math.min(box.bottom,lastField===editing?clickY:box.top+16));
      line=box.width<=480&&box.height<=84?box:{left:x,right:x+1,top:y-16,bottom:y+16};
    }
    if(line.bottom<0||line.top>innerHeight||line.right<0||line.left>innerWidth){
      if(state.reserveText(null))dirty=true;
      return;
    }
    const w=Math.min(innerWidth,Math.max(436,line.right-line.left+124));
    const left=Math.max(0,Math.min(innerWidth-w,line.left-82));
    const above=innerHeight-line.bottom<150&&line.top>150;
    const top=Math.max(0,line.top-(above?144:27));
    const bottom=Math.min(innerHeight,line.bottom+(above?27:144));
    const gazeX=lastField===editing&&line===box?Math.max(box.left,Math.min(box.right,clickX)):(line.left+line.right)*.5;
    if(state.reserveText([left,top,left+w,bottom],gazeX,(line.top+line.bottom)*.5,performance.now()/1000))dirty=true;
  }
  function hide() {
    pendingMenu=openMenu=null;
    cold.length=0;
    editing=null;measure=composing=false;
    lastField=currentPointer=pendingPointer=null;
    visible = false;
    cancelAnimationFrame(raf); clearTimeout(timer);
    raf = timer = 0;
    owl.hidden = true;
    restore();
    if(state){state.reset();configure();}
    view?.reset(); dirty = true; due = -1;
  }
  hide();
  function release() {
    hide();
    view?.destroy();
    view = null;
    // A background page should not pin a separate Wasm heap and set of
    // textures. Restore on demand, preserving only its local preferences.
    if(extension){
      state=null;
      OwlSparks.unload();
      OwlEngine.unload();
    }
  }
  // A contextmenu signal can arrive before an app has attached its menu.
  // Read geometry on the next display callback, never item labels or text.
  function protectMenu(t){
    const pending=pendingMenu;
    pendingMenu=null;
    if(!avoidInput)return;
    const menus=document.querySelectorAll('[role=menu], [popover]:popover-open');
    let best=null, nearest=Infinity;
    for(const node of menus){
      if(node.matches('[aria-hidden=true]'))continue;
      const b=node.getBoundingClientRect();
      if(b.width<5||b.height<5||getComputedStyle(node).visibility!=='visible')continue;
      const d=Math.hypot(Math.max(0,b.left-state.hotX,state.hotX-b.right),
        Math.max(0,b.top-state.hotY,state.hotY-b.bottom));
      if(d<nearest&&d<80){nearest=d;best=node;}
    }
    if(best){
      openMenu=best;
      state.popup(best.getBoundingClientRect(),t);
    }else if(!pending.defaultPrevented&&pending.isTrusted){
      const x=state.hotX, y=state.hotY;
      const left=x+266<innerWidth?x-8:Math.max(0,x-266);
      const top=y+322<innerHeight?y-8:Math.max(0,y-322);
      state.popup({left,top,right:left+274,bottom:top+330},t);
      openMenu=true;
    }
  }
  function schedule() {
    if (!visible || paused || raf) return;
    clearTimeout(timer); timer = 0;
    raf = requestAnimationFrame(render);
  }
  function render() {
    raf = 0;
    if (paused || !visible) return;
    if (!view) {
      view = OwlViewport(owl);
      view.size(size,ballDiameter);
    }
    const t = performance.now() / 1000;
    if(measure)protectInput();
    if(pendingMenu)protectMenu(t);
    if(openMenu && openMenu!==true && (!openMenu.isConnected || !openMenu.getClientRects().length)){
      state.popup(null,t);openMenu=null;
    }
    if(pendingPointer||(currentPointer&&t<inspectUntil&&t>=inspectAfter)){
      if(pendingPointer&&replacement&&redDot){
        const previous=!!target;
        pointer(currentPointer);
        if(previous!==!!target)dirty=true;
      }
      state.cursorShape(pointerShape(currentPointer),t);
      inspectAfter=t+.035;
      pendingPointer=null;
    }
    configure();
    const s = state.sample(t, size, innerWidth, innerHeight);
    if(openMenu&&!s.menu)openMenu=null;
    owl.style.transform = 'translate3d(' + s.x + 'px,' + s.y + 'px,0)';
    s.livePointer=true;
    s.dot=redDot&&!target&&!(s.hidden&4);
    s.fx=effects&&(!(s.hidden&3)||(s.reading&&s.clip==='Blink'&&s.age>=rig.duration('Blink')*.375));
    s.showEcho=effects;
    if(view.bodyHidden!==!!(s.hidden&1)){view.hideBody(!!(s.hidden&1));dirty=true;}
    const changed = dirty || view.last.act!==s.act || view.last.dot!==s.dot || view.last.fx!==s.fx || s.clip !== lastClip || s.side !== lastSide || s.below !== lastBelow || s.actor!==lastActor;
    view.position(s);
    if (changed || (due >= 0 && t >= due - .0005)) {
      view.draw(s, t); draws++;
      owl.hidden = false;
      dirty = false; lastClip = s.clip; lastSide = s.side; lastBelow = s.below; lastActor=s.actor;
      if (s.next < 0) due = -1;
      else if (changed || s.next !== rig.period || t - due >= rig.period) due = t + s.next;
      else due += rig.period;
    }
    // Continue chasing the last goal on display callbacks, even when the
    // mouse has stopped. Only the lightweight transforms run at this rate.
    if (s.advance) schedule();
    else if (due >= 0) timer = setTimeout(schedule, Math.max(0, (due - performance.now() / 1000) * 1000 - 4));
  }
  function input(e, at) {
    if (paused || document.hidden || e.pointerType === 'touch' || e.isPrimary === false) return;
    const t = at ?? performance.now() / 1000;
    if(!state){defer(e,t);return;}
    if (e.type === 'keydown') {
      if (!visible) return;
      if(textControl(e)){
        updateComposition(e);
        if(due<0||lastClip==='Sleep')dirty=true;
      }else {
        state.input(5, state.hotX, state.hotY, t);
        dirty=true;
      }
    } else {
      const x = e.clientX, y = e.clientY;
      // Read the latest CSS cursor in the render pass, including changes
      // made in-place by splitter handles and drawing applications.
      inspectUntil=t+.21;
      if(currentPointer!==e.target||t>=inspectAfter||e.type==='pointerdown'||e.type==='pointerup'){
        currentPointer=pendingPointer=e.target;
      }
      if(editing&&(e.type==='pointerdown'||(e.type==='pointermove'&&(x-anchorX)**2+(y-anchorY)**2>=9)))finishComposition();
      if(e.type==='pointerdown'){
        pendingMenu=openMenu=null;
        lastField=textControl(e);clickX=x;clickY=y;
      }
      let kind=0;
      if(e.type==='wheel'){
        const lateral=Math.abs(e.deltaX)>Math.abs(e.deltaY);
        const delta=lateral ? e.deltaX : e.deltaY;
        if(!delta)return;
        // A browser has no portable finger-count signal for a trackpad wheel.
        // Pinches and lateral gestures wobble, a vertical wheel starts a roll.
        kind=(e.ctrlKey || (lateral&&!e.shiftKey)) ? (delta>0?8:9) : (delta>0?4:7);
      }else if(e.type==='pointerup'){
        kind=e.button===0?2:e.button===1?11:-1;
      }else if(e.type==='pointerdown'){
        kind=e.button===0?1:e.button===2?3:e.button===1?10:-1;
      }
      if (kind < 0) return;
      if (kind === 0 && !(e.buttons & 1) && state.held) {
        state.input(2, state.hotX, state.hotY, t); dirty = true;
      }
      visible = true;
      if (!state.input(kind, x, y, t) && !dirty && !pendingPointer) return;
      if(kind===1&&avoidInput){
        const el=e.composedPath?.()[0]||e.target;
        const c=pointerShape(el);
        if(lastField||c===1||c===10||isSelectableText(el,x,y))state.textPress();
      }
      if (kind && kind !== 2 && kind!==11) dirty = true;
    }
    schedule();
  }
  function isSelectableText(el,x,y){
    if(!(el instanceof HTMLElement) || el.closest('a,button,[draggable=true],[role=button],input,canvas'))return false;
    const style=getComputedStyle(el);
    if(style.cursor!=='auto'||style.userSelect==='none')return false;
    const hit=document.caretPositionFromPoint?.(x,y);
    const node=hit?.offsetNode;
    if(node?.nodeType!==Node.TEXT_NODE||!el.contains(node)||!node.length)return false;
    const range=document.createRange(), offset=hit.offset;
    range.setStart(node,Math.max(0,offset-1));range.setEnd(node,Math.min(node.length,offset+1));
    for(const rect of range.getClientRects()){
      if(rect.left<=x&&rect.right>=x&&rect.top<=y&&rect.bottom>=y)return true;
    }
    return false;
  }
  for (const type of ['pointermove','pointerdown','pointerup','wheel','keydown']) listen(window, type, input);
  for(const name of ['compositionstart','compositionupdate','beforeinput','input'])listen(window,name,updateComposition);
  listen(window,'compositionend',finishComposition);
  listen(window,'focusout',()=>{lastField=null;finishComposition();});
  listen(document,'selectionchange',queueBounds);
  listen(window,'scroll',queueBounds);
  listen(window, 'blur', e => { if (e.target === window) hide(); });
  listen(window, 'pagehide', release);
  listen(document, 'pointerleave', e => { if (e.target === document.documentElement) hide(); });
  listen(window, 'pointercancel', e=>{if(e.pointerType!=='touch')hide();});
  function gesture(e){
    if(paused||document.hidden)return;
    const touches=e.touches;
    if(touches && touches.length<2){lastGestureX=undefined;return;}
    const x=touches?(touches[0].clientX+touches[1].clientX)*.5:e.clientX;
    const y=touches?(touches[0].clientY+touches[1].clientY)*.5:e.clientY;
    if(!Number.isFinite(x)||!Number.isFinite(y))return;
    if(!state){defer({type:'wheel',target:e.target,clientX:x,clientY:y,deltaX:1,deltaY:0},performance.now()/1000);return;}
    const dir=lastGestureX!=null && x<lastGestureX ? 9:8;
    lastGestureX=x;
    const emit=state.input(dir,visible?state.hotX:x,visible?state.hotY:y,performance.now()/1000);
    visible=true;
    if(emit){dirty=true;schedule();}
  }
  for(const name of ['touchstart','touchmove','gesturestart','gesturechange'])listen(window,name,gesture);
  listen(window,'touchend',()=>{lastGestureX=undefined;});
  listen(window,'touchcancel',()=>{lastGestureX=undefined;});
  listen(window, 'contextmenu', e => {
    if(paused||!visible)return;
    pendingPointer=null;
    if(avoidInput)pendingMenu=e;
    restore(); dirty=true; schedule();
  });
  listen(document,'fullscreenchange',gate);
  listen(document,'pointerlockchange',gate);
  listen(matchMedia('(prefers-color-scheme: dark)'),'change',()=>{dirty=true;schedule();});
  listen(document, 'visibilitychange', () => { if (document.hidden) release(); });
  listen(window, 'resize', () => { queueBounds(); view?.size(size,ballDiameter); dirty = true; schedule(); });
  let sync,siteRequest;
  const api = globalThis.Sovushka = {
    version: 9,
    behavior(playful=true,idle=true) {
      reactions=!!playful;stories=!!idle;configure();dirty=true;schedule();
    },
    quietFullscreen(on){quietFullscreen=!!on;gate();},
    avoidInput(enabled) {
      avoidInput=!!enabled;
      if(!avoidInput){
        pendingMenu=openMenu=null;
        state?.clearObstacles();state?.reserveText(null);
        if(visible&&currentPointer&&redDot&&replacement)pendingPointer=currentPointer;
      }
      else if(editing){restore();measure=true;}
      dirty=true;schedule();
    },
    size(n) {
      if (!Number.isFinite(n)) return;
      size = Math.min(320, Math.max(32, Math.round(n)));
      configure();
      view?.size(size,ballDiameter); dirty = true; schedule();
    },
    ballSize(n) {
      if(!Number.isFinite(n))return;
      ballDiameter=Math.min(64,Math.max(8,Math.round(n)));
      configure();
      view?.size(size,ballDiameter);sizeCursor();dirty=true;schedule();
    },
    clickToMove(enabled) {
      const previous=commands;
      commands=!!enabled;configure();
      if(previous&&!commands && visible)state.input(0,state.hotX,state.hotY,performance.now()/1000);
      dirty=true;schedule();
    },
    redDot(enabled) {
      restore();redDot=!!enabled;
      if(visible&&currentPointer&&redDot&&replacement)pointer(currentPointer);
      dirty=true;schedule();
    },
    effects(enabled) { effects=!!enabled; dirty=true; schedule(); },
    replaceArrow(enabled) {
      restore();replacement=!!enabled;sizeCursor();
      if(visible&&currentPointer&&redDot&&replacement)pointer(currentPointer);
      dirty=true;schedule();
    },
    pause() { manual = true;gate(); },
    resume() { manual = false;gate(); },
    status() {
      const frame=state?.frame||{};
      return {size, ballDiameter, paused, manual, blocked, quietFullscreen, visible, draws, renderer:view?.mode || 'Idle', action:visible ? lastClip : null,
        act:frame.act||null, reactions, stories, phase:frame.phase, pillow:!!frame.pillow,
        cuddle:!!frame.cuddle,cell:frame.cell,menu:!!frame.menu,failure,engine:state?'Rust':'Idle',
        composing, reading:!!frame.reading, avoidInput, hidden:frame.hidden||0,
        scheduled:!!(raf || timer), redDot, effects, replacement, side:lastSide, actor:lastActor,
        hotspotX:state?.hotX, hotspotY:state?.hotY, goalX:state?.x, goalY:state?.y, clickToMove:commands,
        centerX:(frame.x??0)+size*.75, centerY:(frame.y??0)+size*.75,
        ballX:frame.ballX, ballY:frame.ballY, squash:frame.squash,
        chasing:state?.walker.travel, speed:state?.walker.speed, heading:state?.walker.yaw};
    },
    destroy() {
      release(); controller.abort();
      host.remove();
      if (sync) chrome.storage.onChanged.removeListener(sync);
      if(siteRequest)chrome.runtime.onMessage.removeListener(siteRequest);
      if (globalThis.Sovushka === api) delete globalThis.Sovushka;
    }
  };
  if (extension) {
    let revision=0;
    sync = (_,area) => {
      if(area&&area!=='local')return;
      const stamp=++revision;
      chrome.storage.local.get(OwlPrefs.keys,prefs=>{
        if (stamp!==revision||controller.signal.aborted) return;
        if(chrome.runtime.lastError){api.pause();return;}
        const p=OwlPrefs.normalize(prefs);
        blocked=p.quietSites.includes(location.hostname);
        quietFullscreen=p.quietFullscreen;manual=p.paused;
        if(blocked||manual||quietFullscreen)gate();
        if(size!==p.size)api.size(p.size);
        if(ballDiameter!==p.ballSize)api.ballSize(p.ballSize);
        if(avoidInput!==p.avoidInput)api.avoidInput(p.avoidInput);
        if(redDot!==p.pinpoint)api.redDot(p.pinpoint);
        if(effects!==p.effects)api.effects(p.effects);
        if(replacement!==p.redDot)api.replaceArrow(p.redDot);
        if(commands!==p.clickToMove)api.clickToMove(p.clickToMove);
        if(reactions!==p.reactions||stories!==p.stories)api.behavior(p.reactions,p.stories);
        enabled=true;gate();
      });
    };
    siteRequest=(message,sender,reply)=>{
      if(sender.id===chrome.runtime.id&&message?.type==='owl-site')reply({site:location.hostname});
    };
    chrome.runtime.onMessage.addListener(siteRequest);
    chrome.storage.onChanged.addListener(sync);
    sync();
  }
})();
