// The file fixture has no extension privileges. Exercise the real options
// controller with local storage and change events in memory.
'use strict';
const values={size:113,ballSize:19,clickToMove:false,paused:false};
const watch=[];
window.fetch=async()=>{throw Error('Unexpected request from settings');};
window.chrome.storage={
  local:{
    get:async()=>({...values}),
    set:async changes=>{
      const delta={};
      for(const [key,value] of Object.entries(changes)){
        if(values[key]===value)continue;
        delta[key]={oldValue:values[key],newValue:value};
        values[key]=value;
      }
      if(Object.keys(delta).length)for(const handle of watch)handle(delta,'local');
    }
  },
  onChanged:{addListener:fn=>watch.push(fn)}
};
window.addEventListener('load',async()=>{
  const status=document.documentElement.dataset;
  const byId=id=>document.getElementById(id);
  const check=(test,msg)=>{if(!test)throw Error(msg);};
  const set=(id,value)=>{
    byId(id).value=value;
    byId(id).dispatchEvent(new Event('change'));
  };
  try{
    check(document.documentElement.lang==='en'&&document.querySelector('h1').textContent==='Settings','Wrong language');
    check(!/\p{Script=Han}/u.test(document.body.innerText),'Non-English label');
    check(byId('orders').textContent==='Click to move'&&byId('size').getAttribute('aria-label')==='Character height (px)','Wrong control label');
    check(byId('preview').getAttribute('aria-label')==='Character and ball preview','Preview label');
    check(byId('sizeNumber').value==='113'&&byId('ballSizeNumber').value==='19','Lost preferences');
    check(byId('orb').naturalWidth&&byId('courier').naturalWidth,'Missing assets');
    check(document.documentElement.scrollWidth<=innerWidth+1,'Page clips horizontally');
    const before=byId('orb').getBoundingClientRect().width;
    set('sizeNumber',120);check(values.size===120&&values.ballSize===19,'Coupled size');
    check(Math.abs(before-byId('orb').getBoundingClientRect().width)<.01,'Changed displayed ball');
    set('ballSize',54);check(values.size===120&&values.ballSize===54,'Coupled diameter');
    set('sizeNumber',401);set('ballSizeNumber',2);
    check(values.size===320&&values.ballSize===8,'Range');
    byId('orders').click();check(values.clickToMove,'Movement');
    byId('pinpoint').click();check(byId('orb').hidden,'Hidden marker');
    byId('paused').click();check(values.paused,'Pause');
    byId('reset').click();check(values.size===96&&values.ballSize===18&&!values.paused,'Reset');
    await chrome.storage.local.set({size:113,ballSize:19});
    check(byId('sizeNumber').value==='113'&&byId('ballSizeNumber').value==='19','Local refresh');
    status.options='passed';
  }catch(error){status.options='failed';status.failure=error.message;}
});
