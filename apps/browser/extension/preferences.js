// Persist only explicit choices. Never store pointer traces or page paths.
(() => {
  'use strict';
  const defaults = Object.freeze({
    size:96, ballSize:18, clickToMove:false, pinpoint:true, effects:true,
    redDot:false, avoidInput:true, paused:false, reactions:true, stories:true,
    quietFullscreen:false, quietSites:Object.freeze([])
  });
  const dimensions = {size:[32,320],ballSize:[8,64]};
  const keys = Object.keys(defaults);
  function number(key,value) {
    const [min,max]=dimensions[key];
    return Math.max(min,Math.min(max,Math.round(Number.isFinite(value)?value:defaults[key])));
  }
  function normalize(prefs={}) {
    const merged = {...defaults};
    for (const key of keys) {
      if (typeof defaults[key]==='boolean' && typeof prefs[key]==='boolean') merged[key]=prefs[key];
    }
    merged.size=number('size',prefs.size);
    merged.ballSize=number('ballSize',prefs.ballSize??(6.3+.126*merged.size));
    if (Array.isArray(prefs.quietSites)) {
      merged.quietSites=[...new Set(prefs.quietSites.filter(site=>
        typeof site==='string' && site.length<=255 && /^[a-z0-9._:[\]-]+$/i.test(site)))];
    }
    return merged;
  }
  globalThis.OwlPrefs={defaults,keys,dimensions,number,normalize};
})();
