// Drive only local DOM events. No testing hooks are included in the exported scene.
(() => {
  'use strict';
  let id=0,now=100;
  const defer=window.setTimeout.bind(window);
  const ticks=new Map(),waits=new Map();
  Object.defineProperty(performance,'now',{value:()=>now});
  window.requestAnimationFrame=fn=>{ticks.set(++id,fn);return id;};
  window.cancelAnimationFrame=key=>ticks.delete(key);
  window.setTimeout=(fn,ms)=>{waits.set(++id,[now+ms,fn]);return id;};
  window.clearTimeout=key=>waits.delete(key);
  const state=document.documentElement.dataset;
  const $=id=>document.getElementById(id);
  const check=(test,msg)=>{if(!test)throw Error(msg);};
  function advance(n,step=40){
    for(let i=0;i<n;++i){
      now+=step;
      for(const [key,[due,fn]] of [...waits])if(now>=due){waits.delete(key);fn();}
      for(const [key,fn] of [...ticks]){ticks.delete(key);fn(now);}
      check(waits.size<=1&&ticks.size<=1,'Animation backlogged');
    }
  }
  window.addEventListener('error',e=>state.failure=e.message);
  addEventListener('load',async()=>{
    try{
      const opt=new URLSearchParams(location.search);
      const root=$('globe'), label=()=>root.dataset.action;
      const click=n=>$(n).click();
      const act=k=>check(label()===k,'Expected '+k+' got '+label());
      const point=(x,y)=>root.dispatchEvent(new PointerEvent('pointermove',{clientX:x,clientY:y,isPrimary:true,pointerType:'mouse',bubbles:true}));
      const wheel=()=>{const ev=new WheelEvent('wheel',{clientX:240,clientY:240,deltaY:-26,cancelable:true,bubbles:true});check(root.dispatchEvent(ev)&&!ev.defaultPrevented,'Wheel intercepted');};
      const reset=()=>{window.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape'}));advance(2);};
      const ready=()=>new Promise(resolve=>{
        if(root.dataset.mode)resolve();
        else {
          const obs=new MutationObserver(()=>{if(root.dataset.mode){obs.disconnect();resolve();}});
          obs.observe(root,{attributes:true});
        }
      });
      await ready();
      // Chrome may apply its final --window-size after the first page load.
      await new Promise(resolve=>defer(resolve,240));
      function visible(){
        if(opt.has('atlas'))return;
        const el=$('owl').querySelector('canvas:not([hidden]):last-of-type');
        const image=document.createElement('canvas');
        image.width=image.height=52;
        const ctx=image.getContext('2d');
        ctx.drawImage(el,0,0,52,52);
        let coverage=0;
        const rgba=ctx.getImageData(0,0,52,52).data;
        for(let i=3;i<rgba.length;i+=4) if(rgba[i]>128)coverage++;
        check(coverage>109,'Blank model in '+label()+' '+coverage);
      }
      const box=$('box'), unit=$('owl').offsetWidth/1.5;
      advance(2);
      check(root.dataset.mode===(opt.has('atlas')?'Atlas':'WebGL2'),'Wrong renderer');
      check(unit>100,'Model is too small');
      for(const id of ['spin','pet','send','box','mail','pause','speed']){
        const b=$(id).getBoundingClientRect();
        check(b.bottom<=innerHeight+.1 && b.left>=0 && b.right<=innerWidth+.1 && b.top>=0,'Off screen '+id);
      }
      if(opt.has('movie')){
        const x=innerWidth*.5,y=innerHeight*.505;
        const trace=(a,r)=>point(x+unit*r*Math.cos(a),y+unit*r*Math.sin(a));
        window.postFrame=i=>{
          if(i>=19&&i<=103)trace((i-19)/84*Math.PI*2-Math.PI*.75,.67);
          if(i===104)root.dispatchEvent(new PointerEvent('pointerleave'));
          if(i===158)click('pet');
          if(i>=268&&i<=297){
            const q=(i-268)/29;
            point(x+unit*.20*Math.sin(q*Math.PI*2-Math.PI/2),y-unit*(.26+.034*Math.sin(q*Math.PI*2)));
          }
          if(i===298)root.dispatchEvent(new PointerEvent('pointerleave'));
          if(i===395)click('mail');
          if(i===605)wheel();
          if(i===606)root.dispatchEvent(new PointerEvent('pointerleave'));
          advance(1);
          if(i%25===0)visible();
          return label();
        };
        return;
      }
      if(opt.has('pose')){
        if(opt.get('pose')!=='rest')click(opt.get('pose'));
        advance(+opt.get('ticks')||1);
        visible();
        state.poster=label();
        state.check='pass';
        return;
      }
      act('Rest');visible();
      const b=$('owl').getBoundingClientRect(),x=b.left+b.width*.5,y=b.top+b.height*.5;
      for(let i=0;i<=40;i++){
        const a=i/40*Math.PI*2;
        point(x+unit*.625*Math.cos(a),y+unit*.625*Math.sin(a));advance(1);
      }
      act('Dizzy');advance(57);act('Dizzy');visible();
      click('pet');advance(3);act('Comfort');visible();advance(99);
      reset();
      for(const k of [-.176,-.04,.148,.026,-.197]){
        point(x+unit*k,y-.262*unit);advance(1);
      }
      act('Nuzzle');visible();wheel();advance(1);act('Curl');advance(5);act('Roll');
      advance(27);act('Roll');wheel();advance(1);act('Roll');
      reset();click('mail');advance(14);
      check(['Walk','Run','Land','Collect'].includes(label()),'No approach '+label());
      wheel();advance(1);act('Curl');advance(65);
      check($('sent').textContent==='0','A cancelled letter was counted');
      reset();click('send');
      const seen=new Set();
      for(let i=0;i<241;i++){advance(1);if(!seen.has(label()))visible();seen.add(label());}
      for(const name of ['Collect','Dash','Deliver'])check(seen.has(name),'Missing '+name+' '+[...seen].join(','));
      check($('sent').textContent==='1'&&box.classList.contains('posted'),'Wrong post state');
      click('speed');check(root.dataset.speed==='1','Speed not updated');
      for(const id of ['box','send']){click(id);advance(149);}
      check($('skyStars').children.length===3&&document.body.classList.contains('delivered'),'No aurora');
      click('pause');check(ticks.size===0&&waits.size===0,'Pause kept running');
      click('pause');advance(1);
      check($('pause').getAttribute('aria-pressed')==='false','Resume failed');
      reset();advance(235,100);
      act('Sleep');check(ticks.size===0&&waits.size===0,'Sleeping animator woke itself');
      wheel();advance(1);act('Roll');
      state.check='pass';
    }catch(error){state.failure=error.message;state.check='fail';$('hint').textContent=error.message;}
    finally{for(const element of [...document.scripts])element.remove();}
  });
})();
