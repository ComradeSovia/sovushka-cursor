'use strict';
(async()=>{
  const button=document.getElementById('paused');
  const paint=paused=>{
    button.textContent=paused?'Resume':'Pause';
    button.setAttribute('aria-pressed',String(paused));
  };
  paint((await chrome.storage.local.get({paused:false})).paused);
  button.onclick=async()=>{
    const paused=button.getAttribute('aria-pressed')!=='true';
    await chrome.storage.local.set({paused});
    paint(paused);
  };
  document.getElementById('open').onclick=async()=>{
    await chrome.runtime.openOptionsPage();
    window.close();
  };
  // The content script returns just its hostname. No tabs permission,
  // browsing history, URL, path, title or document text is requested.
  try{
    const [active]=await chrome.tabs.query({currentWindow:true,active:true});
    const {site}=await chrome.tabs.sendMessage(active.id,{type:'owl-site'},{frameId:0});
    if(!site)return;
    const toggle=document.getElementById('site');
    const read=async()=>OwlPrefs.normalize(await chrome.storage.local.get(['quietSites'])).quietSites;
    const refresh=async()=>{
      const on=(await read()).includes(site);
      toggle.textContent=on?'Resume on this site':'Pause on this site';
      toggle.setAttribute('aria-pressed',String(on));
    };
    document.getElementById('host').textContent=site;
    toggle.onclick=async()=>{
      const list=await read();
      const next=list.includes(site)?list.filter(s=>s!==site):[...list,site];
      await chrome.storage.local.set({quietSites:next});
      await refresh();
    };
    await refresh();
    document.getElementById('siteRule').hidden=false;
  }catch{
    // Browser-owned pages and tabs opened before install have no companion.
  }
})();
