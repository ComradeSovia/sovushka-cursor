'use strict';
(async()=>{
  const text={
    size:'Character height',ballSize:'Ball diameter',pinpoint:'Show red ball',
    effects:'Action effects',redDot:'Use the ball instead of the arrow',
    special:'Keeps text, link and resize cursors.',
    avoidInput:'Make room for typing',privacy:'Uses the text cursor position without reading what you type.',
    paused:'Pause Sovushka', reactions:'Playful reactions', stories:'Idle stories',
    quietFullscreen:'Pause in full screen'
  };
  const hints={
    redDot:text.special,avoidInput:'Steps aside for text, selections and menus.',
    reactions:'Try three quick kicks or a long drag.',
    stories:'A little wave and the occasional runaway letter.',
    quietFullscreen:'Hide her while a page or video is in full screen.'
  };
  const byId=id=>document.getElementById(id);
  const savedMessage=byId('saved').textContent;
  const {defaults,dimensions,number:normalize}=OwlPrefs;
  const prefs=await chrome.storage.local.get(Object.keys(defaults));
  const state=OwlPrefs.normalize(prefs);
  const toggles=['pinpoint','redDot','effects','avoidInput','paused','reactions','stories','quietFullscreen'];
  const show=OwlRehearsal(state);
  async function save(values){
    try{
      await chrome.storage.local.set(values);
      byId('saved').textContent=savedMessage;
    }catch{byId('saved').textContent='Could not save. Check extension permissions.';}
  }
  function preview(){
    const scene=byId('scene'),h=state.size,d=state.ballSize;
    const available=scene.clientHeight*.54;
    const fit=Math.min(1,available/h,(scene.clientWidth-48)/(h*.96+d*1.35));
    const scale=fit*h,gap=Math.max(scale*.35,d*fit*.63+scale*.23);
    const owl=byId('courier'),orb=byId('orb');
    owl.style.width=1.5*scale+'px';
    owl.style.left=-gap*.28+'px';
    owl.style.top=-scale*.439+'px';
    orb.style.width=d*fit*2.7+'px';
    orb.style.left=gap*.78+'px';
    orb.style.top=-.36*d*fit+'px';
    orb.hidden=!state.pinpoint;
    show.update(fit<.999?'Preview at '+Math.round(fit*100)+'%':'Actual size');
  }
  function sync(){
    for(const key of Object.keys(dimensions)){
      byId(key).value=byId(key+'Number').value=state[key];
    }
    for(const key of toggles)byId(key).checked=!!state[key];
    byId('redDot').disabled=!state.pinpoint;
    byId('follow').setAttribute('aria-pressed',String(!state.clickToMove));
    byId('orders').setAttribute('aria-pressed',String(!!state.clickToMove));
    syncSites();
    preview();
  }
  function create(tag,parent,cls,value){
    const node=document.createElement(tag);
    if(cls)node.className=cls;
    if(value)node.textContent=value;
    parent.append(node);return node;
  }
  for(const [key,[min,max]] of Object.entries(dimensions)){
    const section=byId('dimensions'),row=create('div',section,'size-top');
    create('label',row,null,text[key]).htmlFor=key;
    const box=create('span',row);
    const exact=create('input',box),range=create('input',section);
    box.append('px');
    range.type='range';range.id=key;
    exact.type='number';exact.id=key+'Number';
    for(const input of [range,exact]){
      input.min=min;input.max=max;input.step=1;
      input.setAttribute('aria-label',text[key]+' (px)');
      input.onchange=()=>{
        state[key]=normalize(key,input.valueAsNumber);
        range.value=exact.value=state[key];
        preview();
        save({size:state.size,ballSize:state.ballSize});
      };
    }
    range.oninput=()=>{
      state[key]=normalize(key,range.valueAsNumber);exact.value=state[key];preview();
    };
    exact.onkeydown=e=>{if(e.key==='Enter')exact.blur();};
  }
  for(const key of toggles){
    const section=key==='quietFullscreen'?'automatic':key==='reactions'||key==='stories'?'personality':'toggles';
    const label=create('label',byId(section),'toggle'),name=create('span',label,null,text[key]);
    if(hints[key])create('span',name,'hint',hints[key]);
    const input=create('input',label);input.type='checkbox';input.id=key;
    input.setAttribute('role','switch');
    input.onchange=()=>{
      state[key]=input.checked;
      if(key==='pinpoint')byId('redDot').disabled=!state.pinpoint;
      preview();save({[key]:input.checked});
    };
  }
  for(const key of ['follow','orders']){
    byId(key).onclick=()=>{state.clickToMove=key==='orders';sync();save({clickToMove:state.clickToMove});};
  }
  function syncSites(){
    const list=byId('siteList');
    list.replaceChildren();
    byId('none').hidden=state.quietSites.length>0;
    byId('clear').disabled=!state.quietSites.length;
    for (const host of state.quietSites) {
      const row=create('li',list);
      create('span',row,null,host);
      const remove=create('button',row,null,'Remove');
      remove.type='button';remove.setAttribute('aria-label','Remove '+host);
      remove.onclick=()=>save({quietSites:state.quietSites.filter(s=>s!==host)});
    }
  }
  function behavior(on){
    byId('appearance').hidden=on;
    byId('behaviorPage').hidden=!on;
    byId(on?'back':'behavior').focus({preventScroll:true});
  }
  byId('behavior').onclick=()=>behavior(true);
  byId('back').onclick=()=>behavior(false);
  byId('clear').onclick=()=>save({quietSites:[]});
  byId('reset').onclick=()=>{
    const next={...defaults,quietSites:state.quietSites};
    Object.assign(state,next);sync();save(next);
  };
  chrome.storage.onChanged.addListener((changes,area)=>{
    if(area!=='local')return;
    for(const key of Object.keys(defaults))if(changes[key])state[key]=changes[key].newValue??defaults[key];
    Object.assign(state,OwlPrefs.normalize(state));
    sync();
  });
  new ResizeObserver(preview).observe(byId('scene'));
  sync();
  if(prefs.ballSize===undefined)await save({ballSize:state.ballSize});
})();
