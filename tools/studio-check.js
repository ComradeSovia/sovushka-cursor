// Executed only in a local test copy of the actual offline page.
(() => {
  'use strict';
  let scene;
  const create = OwlViewport;
  globalThis.OwlViewport = (host, atlas) => {
    const view = create(host, atlas);
    if (host.id === 'owl') scene = view;
    return view;
  };
  addEventListener('load',async () => {
    const $ = id => document.getElementById(id);
    const assert = (ok,why) => {if(!ok) throw Error(why);};
    const state = document.documentElement.dataset;
    const action = name => document.querySelector('#actions button[value="'+name+'"]').click();
    const focus = name => { action(name); assert(state.action===name,name); };
    function contact(sign) {
      const q=scene.gpu.player.solver, s=scene.last;
      const p=s.clip==='Kick'?(sign===1?q.at(24,.041949663,-.495544702,.157178730):q.at(14,-.034538943,-.495743632,.157434687)):
        sign===1?q.at(20,.2334829,-.367306,-.0683608):q.at(10,-.2357277,-.3671972,.0041448);
      p.z-=.064;
      const point=q.camera(p),v=q.view,boot=s.clip==='Kick';
      const x=boot?-.71*sign:-.355*sign,y=boot?.28:.83,z=boot?-.64:-.4;
      const k=s.radius/Math.hypot(x,y,z);
      const error=scene.pixels*Math.hypot(s.tx+k*x-point.x,s.ty+k*(v[3]*z-v[2]*y)+point.y);
      assert(error<.001,s.clip+' contact error '+error);
      const box=scene.effects.canvas.getBoundingClientRect(),dot=marker();
      assert(Math.hypot(box.x+box.width*.5-dot.clientX,box.y+box.height*.5-dot.clientY)<.06,'Impact detached from target');
    }
    function marker() {
      const rect=scene.effects.marker.getBoundingClientRect();
      return {clientX:rect.left+rect.width/2,clientY:rect.top+rect.height/2};
    }
    try {
      await OwlStudioReady;
      await scene.ready;
      assert(scene.mode==='WebGL2','WebGL2 required for IK checks');
      assert($('actions').children.length===OwlRig.names.length+1,'Missing buttons');
      assert($('speed').value==='.4' && $('dot').checked,'Default speed or dot');
      assert($('angle').value==='-45','Default camera');
      for(const name of OwlRig.names) focus(name);
      focus('Kick');contact(1);
      $('wing').click();
      assert(scene.last.actor===-1,'Right boot toggle');contact(-1);
      $('wing').click();
      focus('Tap');contact(1);
      const stage=$('stage'), start=marker(), view=scene.gpu.player;
      // Synthetic pointer events do not register a physical captured pointer.
      stage.setPointerCapture=()=>{};
      const input=(name,p)=>stage.dispatchEvent(new PointerEvent(name,{...p,button:0,pointerId:1,isPrimary:true,pointerType:'mouse'}));
      input('pointerdown',start);
      const next={clientX:start.clientX+19,clientY:start.clientY-14};
      input('pointermove',next);
      const after=marker();
      assert(Math.hypot(after.clientX-next.clientX,after.clientY-next.clientY)<.06,'Draggable hotspot');
      contact(1);
      input('lostpointercapture',next);
      $('wing').click();
      assert(scene.last.actor===-1,'Right wing toggle');
      contact(-1);
      $('next').click(); $('next').click();
      assert(view.pose[1]===2,'Right wink');
      $('wing').click();
      assert(view.pose[1]===8,'Left wink');
      $('dot').click(); $('effects').click();
      assert(scene.effects.canvas.hidden && scene.effects.marker.hidden,'Visual toggles');
      $('exact').value='211';$('exact').dispatchEvent(new Event('change'));
      assert(scene.pixels===211 && Sovushka.status().size===211,'Custom size');
      $('reset').click();$('play').click();
      focus('Roll');const direction=scene.last.actor;
      $('wing').click();assert(scene.last.actor===-direction,'Roll toggle');
      $('live').click();
      assert(!Sovushka.status().paused && $('owl').hidden,'Live preview did not start');
      assert(Sovushka.status().replacement,'Liquid preview should use a single ball');
      $('replaceArrow').click();
      assert(!Sovushka.status().replacement,'Could not switch back to companion');
      assert($('liquidLab').offsetWidth>0&&$('dropNote').isContentEditable,'Missing cursor surface');
      for(const [name,cursor] of [['.sideSample','ew-resize'],['.diagonalSample','nwse-resize'],['#dropNote','text'],['#dropSky','pointer']]){
        assert(getComputedStyle(document.querySelector(name)).cursor===cursor,'Missing sample '+name);
      }
      $('live').click();
      assert(Sovushka.status().paused && !$('owl').hidden,'Live preview did not stop');
      state.check='passed';
    }catch(error){ state.check='failed';state.failure=error.message; }
  });
})();
