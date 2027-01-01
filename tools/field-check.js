// Run the shipping inline controller with a controlled browser display clock.
// Pointer dispatch is local to the test page and never moves the system mouse.
(() => {
  let view,now=100,id=0;
  const frames=new Map(), queue=new Map();
  Object.defineProperty(performance,'now',{value:()=>now});
  window.requestAnimationFrame=fn=>{frames.set(++id,fn);return id;};
  window.cancelAnimationFrame=key=>frames.delete(key);
  window.setTimeout=(fn,dt)=>{queue.set(++id,[now+dt,fn]);return id;};
  window.clearTimeout=key=>queue.delete(key);
  function step(ms,n=1){
    for(let i=0;i<n;i++){
      now+=ms;
      for(const [k,[due,f]] of [...queue])if(due<=now){queue.delete(k);f();}
      for(const [k,f] of [...frames]){frames.delete(k);f(now);}
    }
  }
  const create=OwlViewport;
  window.OwlViewport=(host,atlas)=>{const v=create(host,atlas);if(host.id==='owl')view=v;return v;};
  addEventListener('load',async()=>{
    const $=id=>document.getElementById(id);
    const assert=(test,why)=>{if(!test)throw Error(why);};
    const data=document.documentElement.dataset;
    const floor=$('ground'), actor=$('owl');
    const here=()=>actor.getBoundingClientRect().left+view.pixels*.75;
    const hot=()=>{const r=view.effects.marker.getBoundingClientRect();return r.x+r.width/2;};
    function input(type,x,y,button=0){
      floor.dispatchEvent(new PointerEvent(type,{clientX:x,clientY:y,pointerId:1,isPrimary:true,pointerType:'mouse',button}));
    }
    try{
      await OwlStudioReady;
      await view.ready;
      assert(data.page==='field','Wrong initial screen');
      assert(view.mode===(location.search.includes('atlas')?'Atlas':'WebGL2'),'Wrong renderer');
      step(0);
      assert($('fieldRate').value==='.5','Slow replay speed');
      const probe = new URLSearchParams(location.search);
      if (probe.has('poster')) {
        // Use the real scene and a single pointer order. Step display time
        // explicitly so the screenshot is stable on fast and slow hosts.
        const area = floor.getBoundingClientRect();
        const scale = $('fieldSize');
        scale.value = probe.get('size') || '235';
        scale.dispatchEvent(new Event('input'));
        $('followBtn').click();
        const x = area.left + .795 * area.width;
        const target = area.top + .825 * area.height;
        input('pointermove', x, target);
        step(0);
        step(16, Math.min(120, Number(probe.get('poster')) || 38));
        assert(floor.dataset.action === 'Run', 'Expected a running pose');
        data.fieldCheck = 'passed';
        return;
      }
      const rect=floor.getBoundingClientRect(),initial=here(),y=rect.top+rect.height*.71;
      step(20,50);
      assert(hot()-here()>rect.width*.31 && Math.abs(initial-here())<20,'Missing head start');
      step(22,25);
      assert(here()>initial+60 && floor.dataset.action==='Run','Replay did not advance');
      $('freeze').click();step(0);
      const frozen=here();step(300);
      assert(Math.abs(frozen-here())<.01 && frames.size===0 && queue.size===0,'Pause scheduled frames');
      $('orderBtn').click();
      const left=Math.round(rect.left+rect.width*.13),right=Math.round(rect.left+rect.width*.86);
      input('pointerdown',left,y);input('pointerup',left,y);step(1);
      assert(Math.abs(hot()-left)<.06 && Math.abs(here()-frozen)<5,'Unit warped on an order');
      input('pointermove',right,y);step(20,4);
      assert(Math.abs(hot()-left)<.06,'Pointer displaced an explicit order');
      const held=here();
      input('pointerdown',right,y,2);input('pointerup',right,y,2);step(2);
      assert(Math.abs(hot()-right)<.06 && Math.abs(here()-held)<5,'Could not redirect');
      let strike=false,advance=false;
      for(let i=0;i<116;i++){
        step(32);
        if(here()>held+55)advance=true;
        if(floor.dataset.action==='Tap'&&view.last.actor===1){
          assert(Math.abs(here()-right)<view.pixels*.56,'Struck while too far away');
          strike=true;
        }
      }
      assert(advance&&strike,'Remote order did not land');
      floor.dispatchEvent(new WheelEvent('wheel', {
        clientX: left, clientY: y, deltaY: 30, cancelable: true
      }));
      step(2);
      assert(Math.abs(hot()-right)<.06 && floor.dataset.action==='Curl','Wheel changed the destination');
      step(32,28);
      assert(Math.abs(hot()-right)<.06&&floor.dataset.action==='Roll','Did not roll by the order');
      step(32,36);
      assert(floor.dataset.action==='Roll','Missing shoulder pause');
      step(32,24);
      assert(floor.dataset.action==='Rise','No roll recovery');
      step(32,32);
      $('followBtn').click();input('pointermove',left,y);step(2);
      assert(Math.abs(hot()-left)<.06 && floor.dataset.pursuit==='true','Follow mode missing');
      const x=here();step(16,54);
      assert(here()<x-55,'No autonomous follow');
      $('fieldGuide').click();step(20);
      assert($('route').style.display==='none','Route toggle');
      $('fieldSize').value='141';$('fieldSize').dispatchEvent(new Event('input'));step(20);
      assert(view.pixels===141,'Custom field size');
      $('fieldTheme').click();assert(floor.classList.contains('dark'),'Night mode');
      $('enterStudio').click();step(20);
      assert(data.page==='studio' && actor.parentNode===$('stage'),'Studio navigation');
      $('enterField').click();step(20);
      assert(data.page==='field' && actor.parentNode===floor,'Field navigation');
      $('fullField').click();step(40);
      assert($('field').getBoundingClientRect().width===innerWidth,'Full field does not fill page');
      document.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape'}));step(40);
      assert(!$('field').classList.contains('expanded'),'Full field did not close');
      const demo=new Set();
      for(let i=0;i<925;i++){step(40);demo.add(view.last.clip);}
      for(const name of ['Walk','Run','Slide','Blink','Kick','Tap','Roll'])
        assert(demo.has(name),'Missing demo action '+name+' from '+[...demo].join(','));
      assert(!demo.has('Glide')&&!demo.has('Hop'),'Off floor');
      assert(view.last.clip && frames.size===1,'Replay could not loop');
      data.fieldCheck='passed';
    }catch(error){data.fieldCheck='failed';data.failure=error.message;}
  });
})();
