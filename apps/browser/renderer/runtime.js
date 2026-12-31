// The page, Chase field and Settings have separate Rust clocks. No page code,
// remote resources or platform calls are imported by the WebAssembly module.
(() => {
  'use strict';
  const data = globalThis.OwlData;
  const source = document.currentScript?.src;
  const acts = ['','Proud','Whew','Stalk','Grumble','Hello','Letter'];
  const labels = ['','A proud wink','Catching her breath','Ready to pounce','Five more minutes','Hello!','Runaway letter'];
  const names = data.tracks.map(row => row[0]);
  const lengths = Object.fromEntries(data.tracks.map(row => [row[0], row[2] / data.fps]));
  function bytes(value) {
    if (value instanceof Uint8Array) return value;
    if (Uint8Array.fromBase64) return Uint8Array.fromBase64(value);
    const raw = atob(value);
    const a = new Uint8Array(raw.length);
    for (let i=0; i<a.length; ++i) a[i] = raw.charCodeAt(i);
    return a;
  }
  // The standalone authoring tools have their own scrubbable GLB player.
  // Normal tabs only load these small renderer helpers and the shared engine.
  globalThis.OwlIso ??= {sin:Math.sqrt(1/3), cos:Math.sqrt(2/3), floor:Math.sqrt(1/6)};
  globalThis.OwlRig ??= {
    bytes, names, period:1/data.fps, duration:name=>lengths[name],
    strike:c=>c==='Kick'||c==='Tap', rolling:c=>c==='Curl'||c==='Rise'||c==='Roll',
    diameter:h=>Math.min(41,Math.max(11.2,6.3+.126*h)),
    effectIndex:s=>s.effect, atlas:s=>s.cell,
  };

  const assets = ['mesh','albedo','fx','props','motion','support'];
  let boot, api, index, slots;
  async function loadModule() {
    let binary;
    if (globalThis.OwlBinary) {
      binary = bytes(globalThis.OwlBinary);
      delete globalThis.OwlBinary;
    } else {
      const url = globalThis.chrome?.runtime?.getURL?.('engine.wasm') ??
        new URL('engine.wasm',source).href;
      const response = await fetch(url,{credentials:'omit'});
      if (!response.ok) throw new Error('The local owl engine is missing.');
      binary = await response.arrayBuffer();
    }
    const {instance} = await WebAssembly.instantiate(binary,{});
    const e = instance.exports;
    const raw = (start,count) => new Uint8Array(e.memory.buffer,start,count);
    const keys = new TextDecoder().decode(raw(e.fields(),e.count())).trim().split(' ');
    index = Object.fromEntries(keys.map((key,i)=>[key,i]));
    slots = keys.length;
    for (const [i,name] of assets.entries()) data[name] = raw(e.asset(i),e.length(i));
    if (data.mesh.length !== data.vertices*32+data.indices*2 ||
        data.props.length%96 || data.motion.length !== data.stride*data.half*8 ||
        keys.length !== new Set(keys).size || index.menu === undefined)
      throw new Error('Incompatible Sovushka assets.');
    api = e;
    return api;
  }
  function load() {
    return boot ??= loadModule().catch(err=>{boot=null;throw err;});
  }
  // Only the isolated content script owns a single surface. The standalone
  // player keeps its shared instance across studio and field transitions.
  function unload() {
    if (!api) return;
    for (const name of assets) delete data[name];
    boot=api=index=slots=undefined;
  }
  class Motion {
    constructor(id=0,wall=0) {
      if (!api) throw new Error('Await OwlEngine.load() before creating a scene.');
      this.id = id;
      this.size = 96;
      this.ballDiameter = 18;
      this.reactions = this.stories = true;
      this.commands = this.hideMarble = this.anchor = false;
      this.walker = {};
      this.reset(wall);
    }
    reset(wall=0) {
      api.reset(this.id,wall);
      this.height = this.flags = this.diameter = -1;
      this.frame = {rig:this, spin:new Float32Array(4), form:new Float32Array(4)};
      this.hotX = this.hotY = this.x = this.y = 0;
      this.held = false;
      this.configure();
    }
    configure() {
      const flags = Number(this.commands) | (this.hideMarble?0:2) |
        (this.reactions?4:0) | (this.stories?8:0) | (this.anchor?16:0);
      if (this.flags===flags && this.size===this.height && this.diameter===this.ballDiameter) return;
      this.flags=flags;this.height=this.size;this.diameter=this.ballDiameter;
      api.configure(this.id,this.size,this.diameter,flags);
    }
    input(kind,x,y,t) {
      this.configure();
      const flags=api.event(this.id,kind,x,y,t);
      this.held=!!(flags&2);
      this.hotX=x;this.hotY=y;
      if (!this.commands || kind===1 || kind===3 || kind===10 || this.held) {
        this.x=x;this.y=y;
      }
      return !!(flags&1);
    }
    noteTyping(t) { api.event(this.id,-1,0,0,t); }
    cursorShape(shape,t) { api.event(this.id,-2,shape,0,t); }
    textPress() { api.event(this.id,-3,0,0,0); }
    clearObstacles() { api.event(this.id,-4,0,0,0); }
    nextAct(t) { api.event(this.id,-3,0,0,t); }
    slow(on,t) { api.event(this.id,-2,+on,0,t); }
    reserveText(rect,x=0,y=0,t=0) {
      if (rect) api.reserve(this.id,1,rect[0],rect[1],rect[2],rect[3],x,y,t);
      else api.reserve(this.id,0,0,0,0,0,0,0,t);
      return true;
    }
    popup(rect,t) {
      if (rect) api.reserve(this.id,2,rect.left,rect.top,rect.right,rect.bottom,0,0,t);
      else api.reserve(this.id,3,0,0,0,0,0,0,t);
    }
    sample(t,size,width,height) {
      this.size=size;
      this.configure();
      const ptr=api.sample(this.id,t,width,height);
      const buf=api.memory.buffer;
      if (ptr!==this.address || this.values?.buffer!==buf) {
        this.address=ptr;
        this.values=new Float64Array(buf,ptr,slots);
      }
      const a=this.values, k=index, s=this.frame, w=this.walker;
      s.x=a[k.left];s.y=a[k.top];s.next=a[k.deadline];s.cell=a[k.cell];
      s.clip=names[a[k.clip]];s.age=a[k.age];s.heading=a[k.heading];
      s.side=a[k.side];s.actor=a[k.actor];s.below=!!a[k.below];
      s.tx=a[k.target_x];s.ty=a[k.target_y];
      this.hotX=a[k.pointer_x];this.hotY=a[k.pointer_y];
      this.x=a[k.goal_x];this.y=a[k.goal_y];
      s.height=a[k.height];s.diameter=a[k.diameter];
      // Reuse the exact target at contact. This also keeps zero-delta depth
      // tests stable through fractional CSS pixels and viewport changes.
      s.hotX=this.hotX===this.x?s.tx:(this.hotX-s.x)/s.height-.75;
      s.hotY=this.hotY===this.y?s.ty:(this.hotY-s.y)/s.height-.75;
      s.gx=a[k.gaze_x];s.gy=a[k.gaze_y];s.reading=!!a[k.reading];
      s.effect=a[k.effect];s.advance=!!a[k.advance];s.guide=a[k.guide];
      s.pulse=a[k.pulse];s.trail=a[k.trail];s.hidden=a[k.hidden];
      s.ballX=a[k.ball_x];s.ballY=a[k.ball_y];s.squash=a[k.squash];s.radius=a[k.radius];
      s.opacity=a[k.opacity];s.echoX=a[k.echo_x];s.echoY=a[k.echo_y];
      s.echo=a[k.echo];s.echoYaw=a[k.echo_yaw];
      s.spin[0]=a[k.spin_x];s.spin[1]=a[k.spin_y];s.spin[2]=a[k.spin_z];s.spin[3]=a[k.spin_w];
      s.form[0]=a[k.stretch];s.form[1]=a[k.shear];s.form[2]=a[k.waist];s.form[3]=a[k.inflation];
      s.performance=a[k.performance];s.act=acts[s.performance];s.phase=a[k.phase];
      s.pillow=!!a[k.pillow];s.cuddle=!!a[k.cuddle];s.menu=!!a[k.menu];
      s.lead=a[k.lead];s.time=a[k.time];s.delay=a[k.delay];s.coasting=!!a[k.coasting];
      w.travel=!!a[k.travel];w.speed=a[k.speed];w.yaw=a[k.yaw];
      return s;
    }
    solve() {
      const ptr=api.solve(this.id),buf=api.memory.buffer;
      if (this.poseAddress!==ptr || this.pose?.buffer!==buf) {
        this.poseAddress=ptr;
        this.camera=new Float32Array(buf,ptr,4);
        this.pose=new Float32Array(buf,ptr+16,data.stride);
        this.rows=this.pose.subarray(4);
      }
      return this.pose;
    }
  }
  globalThis.OwlEngine = {load,unload,Motion,acts,labels,get ready(){return !!api;}};
})();
