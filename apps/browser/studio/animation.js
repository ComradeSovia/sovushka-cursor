// The same timeline, camera convention, and row-major joint data as packages/core/src/lib.rs.
// Positions use CSS pixels with +Y down. All times are monotonic seconds.
(() => {
  'use strict';
  const data = globalThis.OwlData;
  const names = data.tracks.map(track => track[0]);
  const tracks = Object.fromEntries(data.tracks.map(t => [t[0], t]));
  const duration = clip => tracks[clip][2] / data.fps;
  const period = 1 / data.fps;
  const clamp = (x, lo, hi) => Math.min(hi, Math.max(x, lo));
  function ease(t) {
    t = clamp(t, 0, 1);
    return t * t * (3 - 2 * t);
  }
  function bytes(s) {
    if (s instanceof Uint8Array) return s;
    if (Uint8Array.fromBase64) return Uint8Array.fromBase64(s);
    const raw = atob(s);
    const dst = new Uint8Array(raw.length);
    for (let i = 0; i < raw.length; ++i) dst[i] = raw.charCodeAt(i);
    return dst;
  }
  const moving = clip => clip === 'Hop' || clip === 'Glide' || clip === 'Run' || clip === 'Walk' || clip === 'Slide' || clip === 'Blink';
  const strike=clip=>clip==='Kick'||clip==='Tap';
  const rolling=clip=>clip==='Curl'||clip==='Roll'||clip==='Rise';
  const napping=c=>c==='Sleep'||c==='Wake';
  function recline(clip,age){
    const f=age/duration(clip);
    return clip==='Sleep'?ease((f-.35)/.54):clip==='Wake'?1-ease((f-.095)/.67):0;
  }
  const pulse=(t,a,b,c)=>ease((t-a)/(b-a))*(1-ease((t-b)/(c-b)));
  const reach=(t,a,b,c,d)=>ease((t-a)/(b-a))*(1-ease((t-c)/(d-c)));
  const diameter=h=>2*OwlIso.radius(h);
  function tug(s,t,h,size=h){
    const pull=pulse(t,.276,.416,.504)+.86*pulse(t,.672,.759,.843);
    const rebound=pulse(t,.47,.519,.602)+pulse(t,.82,.87,.932);
    const contact=pulse(t,.233,.277,.336)+pulse(t,.638,.68,.72);
    const radius=Math.min(.58*(s.radius?size*s.radius:OwlIso.radius(h)),h*.048,6.96);
    s.ballX=-s.side*radius*(.82*pull-.38*rebound);
    s.ballY=-radius*(.55*pull+.28*rebound-.15*contact);
    s.squash=.155*contact-.071*pull+.064*rebound;
    s.contactX=s.ballX/size;s.contactY=s.ballY/size;
    s.grip=reach(t,.126,.252,.432,.555)+reach(t,.556,.661,.779,.904);
    s.step=Math.max(reach(t,.06,.245,.437,.599),reach(t,.483,.657,.78,.985));
  }
  const idleStart=[.58,2.76,5.18,7.02,9.63,12.50,15.10,17.88];
  const idleRight=['Peek','Preen','Tilt','Shuffle','Watch','Shuffle','Stretch','Watch'];
  const idleLeft=['Watch','Shuffle','Tilt','Preen','Peek','Shuffle','Stretch','Watch'];

  // One short transition onto a shoulder, as many full revolutions as the
  // wheel sustains, then one recovery. Never enqueue a turn for each delta.
  const drop=.16, pause=.50;
  // Solve the trailing displacement once per display update in ground space.
  const turnAngle=a=>{
    a=(a+Math.PI)%(Math.PI*2);
    a=(a<0?a+2*Math.PI:a)-Math.PI;
    return a < -Math.PI+1e-8 ? Math.PI : a;
  };
  // Match the native damped spring, including interrupted transitions.
  const shapes=[[0,0,0,0],[-.39,0,.63,-.035],[.038,0,-.86,.095],
    [.46,0,.08,.056],[-.46,0,.08,.056],[0,.445,0,.048],[0,-.445,0,.048],
    [.08,0,0,.18],[.19,0,0,-.11],[0,0,0,-.33],[.39,0,.63,-.035]];
  class Liquid {
    constructor(){
      this.source=new Float64Array(4);this.form=new Float32Array(4);
      this.target=shapes[0];this.start=-Infinity;
    }
    at(t){
      const dt=clamp(t-this.start,0,.36);
      const k=dt>=.36?0:Math.exp(-18*dt)*(Math.cos(23*dt)+18/23*Math.sin(23*dt));
      for(let i=0;i<4;i++)this.form[i]=this.target[i]+(this.source[i]-this.target[i])*k;
      return this.form;
    }
    change(kind,t){
      const goal=shapes[kind]||shapes[0];
      if(this.target===goal)return;
      this.source.set(this.at(t));this.target=goal;this.start=t;
    }
  }
  class Tow {
    constructor(){this.begin(0,0,0,0);}
    begin(t,x,y,heading){
      this.time=t;this.x=x;this.y=y;this.heading=heading;
      this.lagX=this.lagZ=this.pull=this.phase=this.bank=this.sx=this.sy=0;
    }
    moving(){return this.pull>.003 || Math.abs(this.lagX)+Math.abs(this.lagZ)>.0007;}
    step(t,px,py,h,s){
      const dt=Math.max(0,t-this.time),decay=Math.exp(-13*dt),k=dt>1e-7?(1-decay)/(13*dt):1;
      this.time=t;
      const x=this.lagX*decay+(px-this.x)/h*k,z=this.lagZ*decay+(py-this.y)/(h*OwlIso.sin)*k;
      this.x=px;this.y=py;
      const length=Math.hypot(x,z),limit=.26+Math.min(s.radius*.38,.094);
      const scale=limit/Math.max(length,limit);
      this.lagX=x*scale;this.lagZ=z*scale;
      const effort=ease((length-.012)/.118);
      this.pull+=(effort-this.pull)*(1-Math.exp(-dt*(effort>this.pull?26:10.5)));
      const target=length>.018?Math.atan2(x,z):this.pull>.18?this.heading:s.side*Math.PI/4;
      const error=turnAngle(target-this.heading);
      this.heading=turnAngle(this.heading+clamp(error*(1-Math.exp(-dt*19)),-14*dt,14*dt));
      this.bank+=(clamp(error,-1,1)-this.bank)*(1-Math.exp(-dt*12));
      this.phase=(this.phase+dt*(1.25+2.45*this.pull)*Math.min(1,length/.115+this.pull))%1;
      s.pull=this.pull;s.dash=this.phase;s.heading=Math.fround(this.heading);
      s.lead=clamp(error,-.88,.88)*this.pull;
      s.bank=(this.bank*1.36+.47*Math.sin(2*Math.PI*this.phase))*this.pull;
      const idle=1-this.pull,taut=(.057+s.radius*.41)*this.pull;
      this.sx=this.lagX+Math.sin(this.heading)*taut+s.side*.01*idle;
      const sz=this.lagZ+Math.cos(this.heading)*taut+(.125+.47*s.radius)*idle;
      this.sy=s.below?-.35:OwlIso.floor+OwlIso.sin*sz-OwlIso.cos*s.radius;
    }
  }

  class Tumble {
    constructor(){
      this.side=this.direction=this.phase=this.tick=this.down=this.end=this.last=this.rate=0;
    }
    turns(t){
      return this.phase+Math.max(0,Math.min(t,this.end)-this.tick)*this.direction*this.rate;
    }
    active(t){return !!this.side && t<this.end+pause+duration('Rise');}
    pauseLeft(t){return t>=this.end?Math.max(0,this.end+pause-t):0;}
    push(t,dir,continuing,lyingOn){
      const turn=duration('Roll'),gap=Math.max(0,t-this.last);
      this.last=t;
      if(!continuing||!this.active(t)){
        this.side=lyingOn||dir;
        this.tick=this.down=lyingOn?t:t+.75*drop;
        this.phase=0;this.direction=dir*this.side;this.end=this.down+turn;this.rate=1/turn;
        return true;
      }
      const sign=dir*this.side;
      if(t<this.down){const changed=this.direction!==sign;this.direction=sign;return changed;}
      if(t>=this.end){
        const up=Math.max(0,t-this.end-pause)/duration('Rise');
        this.phase=Math.round(this.turns(t));
        this.tick=this.down=t+up*drop;
        this.direction=sign;
        const span=gap<.94?Math.max(turn,gap+.08):turn;
        this.end=this.down+span;this.rate=1/span;
        return true;
      }
      if(this.direction===sign){
        const coast=clamp(gap*1.24+.055,turn*.10,.98);
        if(this.end-t<coast){
          this.phase=this.turns(t);this.tick=t;
          const signed=this.phase*sign,left=Math.ceil(signed+1e-8)-signed;
          const turns=left*turn<coast?left+1:left,span=clamp(turns*turn,coast,1.22);
          this.rate=turns/span;this.end=t+span;
        }
      }else{
        this.phase=this.turns(t);this.tick=t;
        this.direction=sign;
        const signed=this.phase*sign;
        this.rate=1/turn;this.end=t+(Math.ceil(signed+.125)-signed)*turn;
        return true;
      }
      return false;
    }
    pose(t,m){
      if(!this.active(t))return false;
      if(t<this.down)m.choose('Curl',duration('Curl')*(1-(this.down-t)/drop));
      else if(t<this.end){
        const f=this.turns(t)%1;
        m.choose('Roll',(f<0?f+1:f)*duration('Roll'));
      }else if(this.pauseLeft(t)>0)m.choose('Roll',0,this.pauseLeft(t));
      else m.choose('Rise',t-this.end-pause);
      return true;
    }
    lying(t){
      return t<this.down?ease(1-(this.down-t)/drop):1-ease((t-this.end-pause)/duration('Rise'));
    }
    drift(t){
      const u=this.turns(t);
      return this.side*(.09+.285*Math.tanh(1.36*u)+.108*Math.sin(Math.PI*u)-.019*Math.sin(Math.PI*2*u))*this.lying(t);
    }
  }

  // Distances are CSS pixels. The solver receives only rectangles, never text.
  class Reservation {
    constructor(){this.active=false;this.changed=false;}
    set(rect){
      const active=!!(rect && rect.length===4 && rect.every(Number.isFinite) && rect[0]<rect[2] && rect[1]<rect[3]);
      if(this.active===active&&(!active||this.l===rect[0]&&this.t===rect[1]&&this.r===rect[2]&&this.b===rect[3]))return false;
      if(active)[this.l,this.t,this.r,this.b]=rect;
      this.changed=true;this.active=active;
      return true;
    }
    covers(x,y,pad){
      return this.active&&x+pad>this.l&&x-pad<this.r&&y+pad>this.t&&y-pad<this.b;
    }
    tryPoint(x,y){
      if(x<.5*this.h||x>this.w-.5*this.h||y<this.h*1.11||y>this.height-.08*this.h)return;
      const d=(x-this.x)**2+(y-this.y)**2;
      if(d<this.best){this.best=d;this.ax=x;this.ay=y;}
    }
    station(px,py,h,width,height){
      const foot=OwlIso.floor*h,left=Math.min(.62*h,width*.5),right=Math.max(left,width-.62*h);
      const top=1.012*h-foot,bottom=Math.max(top,height-.134*h-foot);
      const lastY=this.ay-foot;
      if(this.standing && this.ax>=left && this.ax<=right && lastY>=top && lastY<=bottom &&
         !this.covers(this.ax,lastY,.70*h) && Math.abs(this.ax-px)<=Math.max(4.4*h,820) &&
         Math.abs(lastY-py)<=Math.max(2.65*h,218))return;
      const y=clamp(py-.455*h-9,top,bottom);
      this.ax=clamp(px,left,right);this.ay=y+foot;
      this.standing=true;
      let best=Infinity;
      for(let j=0;j<2;j++){
        const gap=(j?.71:.86)*h;
        for(let i=0;i<6;i++){
          const cx=i===0?this.l-gap:i===1?this.r+gap:clamp(px+(i%2?.48:-.48)*h,left,right);
          const cy=i<2?y:i<4?this.t-gap:this.b+gap;
          if(cx<left||cx>right||cy<top||cy>bottom)continue;
          const score=Math.hypot(cx-px,(cy-py)*1.72)+Math.max(0,.40*h-Math.abs(cx-px))+j*.30*h;
          if(score<best){best=score;this.ax=cx;this.ay=cy+foot;}
        }
      }
    }
    berth(px,py,h,width,height){
      this.standing=false;
      this.ax=px;this.ay=py;
      if(width<=this.l||this.r<=0||height<=this.t||this.b<=0||!this.covers(px,py-h*.5,h*1.03))return;
      this.x=px;this.y=py;this.best=Infinity;this.w=width;this.height=height;this.h=h;
      const x=clamp(px,.52*h,width-.52*h),y=clamp(py,1.11*h,height-.08*h);
      this.tryPoint(this.l-1.04*h,y);this.tryPoint(this.r+1.04*h,y);
      this.tryPoint(x,this.t-.54*h);this.tryPoint(x,this.b+1.54*h);
    }
  }
  function effectIndex(s) {
    const track=tracks[s.clip], n=track[2];
    let f=Math.max(s.age,0)*data.fps;
    f=track[3] ? f%n : Math.min(n,f);
    const k=Math.floor(f);
    return track[1]+((s.actor||s.side)>0? data.half : 0)+k+(Math.fround(f-k)>=.5?1:0);
  }
  function octant(heading){
    const oct=Math.fround(Math.fround(heading)/Math.fround(Math.PI/4));
    return (Math.sign(oct)*Math.round(Math.abs(oct))%8+8)%8;
  }
  const stops=[156,18,157,158,159,160,161,0];
  function atlas(s, heading = s.heading) {
    const t = s.age / duration(s.clip), actor = s.actor || s.side;
    if(s.coasting&&(s.clip!=='Glance'||s.age<.68))return stops[octant(heading)];
    let id = 0;
    switch (s.clip) {
      case 'Glance': return 162+Number(s.side>0);
      case 'Tug':
        if(s.step>=.22)return 164+2*Number(actor>0)+Number(s.grip>=.78);
        break;
      case 'Watch': id = t < .07 ? 0 : t < .15 ? 1 : t < .82 ? 2 : 0; break;
      case 'Tap': id = t < .16 ? 4 : t < .43 ? 5 : t < .65 ? 6 : 7; break;
      case 'Tilt': id = t < .65 ? 8 : 9; break;
      case 'Hold': id = t % 1 < .5 ? 10 : 11; break;
      case 'Flutter': id = t <= .52 ? 12 : 13; break;
      case 'Land': id = t <= .51 ? 14 : 15; break;
      case 'Sleep':
        if(t < .49)return (t < .225?140:142)+(s.side>0?1:0);
        id = t <= .74 ? 16 : 17; break;
      case 'Wake': id = t<.18?17:t<.49?16:t<.83?3:0; break;

      case 'Kick': return 132+(actor>0?4:0)+(t<.205?0:t<.425?1:t<.65?2:3);
      case 'Curl':
      case 'Rise': {
        const f=s.clip==='Curl'?t:1-t;
        if(f<.16)return s.side>0?18:0;
        if(f>.87)return 112+(actor>0?6:0);
        return 144+(actor>0?2:0)+Number(f>=.55);
      }
      case 'Shuffle':
      case 'Preen':
      case 'Peek':
      case 'Stretch':
        if(t>=.20&&t<.83&&!(s.clip==='Shuffle'&&t>=.46&&t<.57))
          return 148+(actor>0?4:0)+names.indexOf(s.clip)-names.indexOf('Shuffle');
        break;
      case 'Roll': return 112 + (actor>0?6:0) + Math.min(Math.floor(t*6),5);
      case 'Stumble': return 124 + (actor>0?4:0) + Math.min(Math.floor(t*4),3);
      case 'Blink': return 176+2*Number(s.side>0)+Number(t>=.375);
      case 'Slide': return 168+octant(heading);
      case 'Walk':
      case 'Run':
      case 'Hop':
      case 'Glide': {
        const dir = octant(heading);
        if(s.clip==='Hop')return 36+3*dir+Math.floor(t*6)%3;
        if(s.clip==='Glide')return 60+2*dir+Math.floor(t*2)%2;
        const n=dir===2||dir===6?6:4;
        return 76+4*dir+2*(Number(dir>2)+Number(dir>6))+Math.floor(t*n)%n;
      }
    }
    return id + (actor > 0 ? 18 : 0);
  }

  // Target relative to the body, measured in character heights, before
  // viewport limits and lag. Keep the studio and live solver in lockstep.
  function targetOffset(s){
    const r=s.radius||0;
    let dx=-OwlIso.stanceX(0,1,1,r),dy=OwlIso.floor-OwlIso.stanceY(0,1,r);
    const f=s.age/duration(s.clip);
    if(!s.below&&s.clip==='Hold'){
      dx=.01;
      dy=OwlIso.floor+.125*OwlIso.sin+(.47*OwlIso.sin-OwlIso.cos)*r;
    }else if(s.clip==='Tug'){
      dx-=.026*s.step;dy-=.012*s.step;
    }else if(napping(s.clip)){
      dy+=(.65-dy)*recline(s.clip,s.age);
    }else if(s.clip==='Roll'){
      dx-=s.side*s.actor*.18*Math.sin(2*Math.PI*f);
    }
    s.tx=s.side*dx;
    s.ty=s.below ? -dy : dy;
    return s;
  }

  class Motion {
    constructor(){
      this.x=this.y=this.active=this.action=this.kind=0;
      this.pressed=this.awake=this.stirred=-Infinity;
      this.rushAt=Infinity;
      this.ballDiameter=0;
      this.blanketX=this.blanketY=this.sleepingSide=0;
      this.hideMarble=false;
      this.known=this.held=this.drag=this.waiting=this.delayed=false;
      this.ox=-.4;this.oy=.4;
      this.walker=new OwlWalker();
      this.liquid=new Liquid();this.tumble=new Tumble();this.tow=new Tow();this.zone=new Reservation();
      this.hotX=this.hotY=0;this.commands=false;
      this.orbX=this.orbY=NaN;
      this.frame={spin:new Float64Array([0,0,0,1]),clip:'Rest',age:0,heading:0,side:-1,actor:-1,below:false,x:0,y:0,
        tx:0,ty:0,vx:0,vy:0,bodyX:0,bodyY:0,next:0,guided:true,advance:false};
    }
    cursorShape(kind,t){this.liquid.change(kind,t);}
    reserveText(rect,x=NaN,y=NaN,t=0){
      const z=this.zone,changed=z.set(rect);
      const read=z.active&&Number.isFinite(x)&&Number.isFinite(y)&&z.covers(x,y,.5);
      if(read&&!z.read)this.readingStart=t;
      const moved=read!==!!z.read||read&&(x!==z.cx||y!==z.cy);
      z.read=read;z.cx=x;z.cy=y;
      if(!read)z.standing=false;
      z.changed=z.changed||moved;
      return changed||moved;
    }
    noteTyping(t){
      if(this.known&&t-this.active>=20&&!this.drag){
        const tilt=clamp(((t-this.active-20)/duration('Sleep')-.35)/.54,0,1);
        this.awake=t-(tilt>=1?0:.095+.67*(1-tilt))*duration('Wake');
        this.stirred=t;this.rushAt=Infinity;this.sleepingSide=this.frame.actor||this.frame.side;
      }
      this.active=Math.max(this.active,t);
    }
    nearer(kick){
      const w=this.walker,dx=(this.x-w.x)/w.height,dy=(this.y-w.y+w.height*OwlIso.floor)/w.height;
      const x=kick?.002+w.side*.058:.003-w.side*.009;
      const along=(dx-x)*(kick?.026:.047)-(dy-(kick?.493:.041))*(kick?.004:.009)*w.side;
      return Math.abs(along)<.0004?w.side:along>0?1:-1;
    }
    gripOrigin(){
      const s=this.frame;
      if(s.clip==='Hold'){this.ox=s.tx;this.oy=s.ty;return;}
      this.ox=s.below || !this.sampled ? -.4 : clamp(s.tx,-.56,.56);
      this.oy=s.below || !this.sampled ? .4 : clamp(s.ty,-.56,.56);
    }
    input(kind,x,y,t){
      const moved=this.hotX!==x || this.hotY!==y;
      if(kind===0&&this.known&&!moved&&(this.commands||this.x===x&&this.y===y))return false;
      if(this.known && t-this.active>=20 && !this.drag){
        const phase=(t-this.active-20)/duration('Sleep');
        const tilt=clamp((phase-.35)/.54,0,1);
        this.awake=t-(tilt>=1?0:.095+.67*(1-tilt))*duration('Wake');
        this.rushAt=Infinity;
        this.sleepingSide=this.frame.actor||this.frame.side;
        this.stirred=t;
      }
      this.hotX=x; this.hotY=y;
      const keep=this.commands&&this.known&&kind!==1&&kind!==3&&kind!==10&&!(this.held&&(kind===0||kind===2));
      if(keep && kind===0){this.active=t;return true;}
      if(keep){x=this.x;y=this.y;}
      if(!this.zone.read)this.walker.redirect(x,y,t);
      let immediate=true;
      if(kind===0){
        if(this.held&&!this.drag&&Math.hypot(x-this.downX,y-this.downY)>=3) {
          this.gripOrigin(); this.tow.begin(t,x,y,this.walker.yaw); this.drag=true; this.dragAt=t;
        }
        if(!this.drag && (this.kind===1||this.kind===3) &&
          Math.hypot(x-this.orderX,y-this.orderY)>Math.max(this.walker.height,32)*.40){
          this.kind=0;this.waiting=false;this.pressed=-Infinity;
        }
      } else {
        if(kind===1){
          this.held=true;this.drag=false;this.downX=x;this.downY=y;
        }else if(kind===2){
          this.held=false;
          if(this.drag){
            if((this.kind===4||this.kind===7)&&this.tumble.active(t)){
              // The wheel still owns the visual gesture.
            }else if(this.waiting)this.kind=0;
            else {this.gripOrigin();this.kind=6;this.action=t;}
            this.drag=this.waiting=false;
          }
        }
        const age=t-this.action, wobble=this.kind===8 || this.kind===9;
        if(kind===4||kind===7){
          const lyingOn=recline(this.frame.clip,this.frame.age)>.8?this.frame.actor:0;
          immediate=this.tumble.push(t,kind===4?1:-1,this.kind===4||this.kind===7,lyingOn);
          this.kind=kind;this.waiting=false;this.pressed=-Infinity;this.action=t;
        }else if(((kind===8||kind===9)&&wobble&&age<duration('Stumble')-.08)||
           (kind===5&&wobble&&age<.8)) immediate=false;
        else if(kind===1||kind===3||kind===5||(kind>=8&&kind<=10)){
          const tap=kind===1||kind===3,combo=tap&&!this.waiting&&this.kind===kind&&age<.175;
          this.kind=kind;
          this.action=combo?t-(kind===1?.102:.067):t;
          const continuing=tap&&this.waiting&&Math.hypot(x-this.orderX,(y-this.orderY)/OwlIso.sin)<=2;
          if(!continuing){this.orderAt=t;this.delayed=false;}
          this.waiting=tap;
          if(tap){this.orderX=x;this.orderY=y;this.pressed=t;}
        }
      }
      this.x=x;this.y=y;this.active=t;this.known=true;
      return immediate||moved;
    }
    wakeAge(t){return t-this.awake+Math.max(0,t-this.rushAt)*1.45;}
    choose(clip,age,next=period){
      this.frame.clip=clip; this.frame.age=Math.max(0,age); this.frame.next=next;
    }
    timeline(t){
      const idle=t-this.active,a=t-this.action,k=this.kind,w=this.walker;
      if((k===4||k===7)&&this.tumble.pose(t,this))return;
      if(this.drag&&!this.waiting)return this.choose('Hold',t-this.dragAt);
      if(w.shortcut&&w.jump.reading)return this.choose('Blink',w.phase);
      const clip=k===1&&!this.waiting?'Kick':k===3&&!this.waiting?'Tap':k===8||k===9?'Stumble':k===10?'Flutter':k===6?'Land':null;
      if(clip && a<duration(clip))return this.choose(clip,a);
      if(w.travel)return this.choose(w.gait(),w.phase);
      const since=t-w.arrived;
      if(since<duration('Land') && (k===0||w.arrived>this.action))return this.choose('Land',since);
      if(this.wakeAge(t)<duration('Wake'))return this.choose('Wake',this.wakeAge(t));
      if(idle>=20)return this.choose('Sleep',idle-20,idle-20+1e-6>=duration('Sleep')?-1:period);
      if(this.zone.read)return this.choose('Rest',Math.max(0,t-this.readingStart),Math.max(.001,Math.min(period,20-idle)));
      const time=Math.max(0,t-Math.max(w.arrived,this.active));
      const beats=w.side>0?idleRight:idleLeft, limit=Math.max(.001,20-idle);
      const ball=!this.hideMarble&&!this.held&&!this.zone.active&&this.x===this.hotX&&this.y===this.hotY&&
        Math.hypot(w.x-this.x,w.y-this.y)<w.height*.47;
      const play=ball?w.trips%3:3;
      for(let i=0;i<beats.length;i++){
        const age=time-idleStart[i];
        if(age<0)return this.choose('Rest',time,Math.max(.001,Math.min(period,-age,limit)));
        const name=play<3&&i===1+2*play?'Tug':i===5&&play<2?beats[1+2*play]:beats[i];
        if(age<duration(name))return this.choose(name,age,Math.min(period,limit));
      }
      this.choose('Rest',time,Math.min(period,limit));
    }
    rollBall(x,y,r){
      const dx=x-this.orbX,dz=(y-this.orbY)/OwlIso.sin,span=Math.hypot(dx,dz);
      this.orbX=x;this.orbY=y;
      if(!(span>1e-8))return;
      const scale=Math.sin(.5*span/r)/span,c=Math.cos(.5*span/r),a=dz*scale,b=-dx*scale;
      const q=this.frame.spin,i=q[0],j=q[1],k=q[2],w=q[3];
      q[0]=c*i+a*w-b*j;q[1]=c*j+b*i-a*k;q[2]=c*k+b*w+a*j;q[3]=c*w-a*i-b*k;
      const inv=1/Math.hypot(q[0],q[1],q[2],q[3]);
      for(let n=0;n<4;n++)q[n]*=inv;
    }
    sample(t,size,width,height){
      const h=Math.min(size,width/1.1,height/1.24);
      const w=this.walker,z=this.zone;
      const radius=this.ballDiameter>0?clamp(this.ballDiameter,8,64)*.5:OwlIso.radius(size);
      w.radius=radius;
      const reading=z.read&&!this.drag;
      if(reading)z.station(z.cx,z.cy,h,width,height);
      else z.berth(this.x,this.y,h,width,height);
      const parked=reading||z.ax!==this.x||z.ay!==this.y;
      if(z.changed){w.redirect(z.ax,z.ay,t);z.changed=false;}
      if(parked&&!this.drag&&(this.kind===1||this.kind===3||this.kind===10)){
        this.waiting=false;this.kind=0;this.pressed=-Infinity;
      }
      const rollingNow=(this.kind===4||this.kind===7)&&this.tumble.active(t);
      if(this.drag)this.waiting=false;
      const order=this.waiting?this.orderAt:null;
      if(order!==null&&!this.delayed&&(napping(this.frame.clip)||rolling(this.frame.clip))&&
         Math.hypot(w.x-OwlIso.stanceX(z.ax,h,w.side,radius),(w.y-OwlIso.stanceY(z.ay,h,radius))/OwlIso.sin)>.16*h){
        w.x=this.frame.bodyX*size;w.y=this.frame.bodyY*size+OwlIso.floor*h;
        this.blanketX=this.blanketY=0;
      }
      const rising=order===null&&!reading&&!rollingNow&&!this.drag&&!this.held&&this.wakeAge(t)<duration('Wake')*.84;
      if(rising&&!Number.isFinite(this.rushAt)&&
         Math.hypot(w.x-(reading?z.ax:OwlIso.stanceX(z.ax,h,w.side,radius)),
                    (w.y-(reading?z.ay:OwlIso.stanceY(z.ay,h,radius)))/OwlIso.sin)>.16*h)
        this.rushAt=t;
      w.advance(t,h,width,height,z.ax,z.ay,order,rollingNow||this.drag||rising,reading?z:null);
      if(order!==null&&w.shortcut)this.awake=-Infinity;
      if(parked&&!reading&&Math.abs(this.x-w.x)>.05*h)w.side=this.x>w.x?1:-1;
      if(this.waiting){
        if(!w.travel){
          this.limb=this.nearer(this.kind===1);
          if(this.delayed||w.arrived>this.action){this.action=this.dragAt=Math.max(this.action,Number.isFinite(w.arrived)?w.arrived:t);this.gripOrigin();}
          this.waiting=false;
        }else this.delayed=true;
      }
      this.timeline(t);
      const s=this.frame;
      s.reading=!!reading;
      const ordinary=s.clip==='Rest'||s.clip==='Land'||s.clip==='Watch'||s.clip==='Peek';
      const settle=w.settle(t,this.active,ordinary&&!parked&&!this.held);
      s.coasting=settle!==null;
      const turn=s.coasting&&settle>=0;
      if(turn)this.choose('Glance',settle);
      const travel=moving(s.clip),hit=strike(s.clip),roll=rolling(s.clip);
      s.side=turn?w.returnSide:s.clip==='Wake'&&this.sleepingSide?this.sleepingSide:hit?this.limb:w.side;
      s.ballX=s.ballY=s.squash=s.contactX=s.contactY=s.step=s.grip=0;
      s.heading=Math.fround(w.yaw);
      s.actor=hit?this.limb:roll?this.tumble.side:s.clip==='Stumble'?(this.kind===8?1:-1):travel&&s.clip!=='Blink'?w.facing:s.side;
      s.radius=radius/size;
      let cx=w.x,cy=w.y-h*OwlIso.floor;
      s.below=w.top && (reading?z.cy:this.y)<cy+.08*h;
      s.vx=clamp(w.vx,-8,8); s.vy=clamp(w.vy,-8,8);
      s.lead=w.lead;s.bank=w.bank;s.carry=s.pull=s.dash=0;
      const released=s.clip==='Land' && this.kind===6 && t-this.action<.24;
      const ox=this.ox,oy=this.oy;
      let easeIntoStrike=false;
      if(hit&&!s.below){
        const f=s.age/duration(s.clip),k=ease(f/.22)*(1-ease((f-.42)/.5));
        const dx=OwlIso.stanceX(this.orderX,h,s.side,radius)-cx,dy=OwlIso.stanceY(this.orderY,h,radius)-OwlIso.floor*h-cy;
        easeIntoStrike=Math.max(Math.abs(dx),Math.abs(dy))>.125&&f<.92;
        cx+=clamp(dx,-.15*h,.15*h)*k;
        cy+=clamp(dy,-.09*h,.09*h)*k;
      }else if(s.clip==='Tug'){
        tug(s,s.age/duration(s.clip),h,size);
        cx+=(OwlIso.stanceX(this.x,h,s.side,radius)+.026*h*s.side-cx)*s.step;
        cy+=(OwlIso.stanceY(this.y,h,radius)+(.012-OwlIso.floor)*h-cy)*s.step;
      }else if(roll){
        cx+=h*this.tumble.drift(t);
        const gap=this.y-cy,room=s.below?-.22*h:.654*h;
        cy+=clamp(gap-room,-.385*h,.385*h)*ease((1.42*h-w.distance)/(.72*h))*this.tumble.lying(t);
      }else if(s.clip==='Hold'){
        const k=ease(s.age/.145);
        this.tow.step(t,this.x,this.y,h,s);
        cx=this.x-h*(ox+(this.tow.sx-ox)*k);
        cy=this.y-h*(oy+(this.tow.sy-oy)*k);
        s.carry=ease((.5-Math.abs(ox))/.31)*(1-k);
        w.hold();
      }else if(released){
        const k=ease(s.age/.24);
        cx+=(this.x-h*ox-cx)*(1-k);
        cy+=(this.y-h*oy-cy)*(1-k)-.15*h*k*(1-k);
        const skid=1.84*h*k*(1-k);
        cx+=this.tow.lagX*skid;cy+=this.tow.lagZ*OwlIso.sin*skid;
        s.carry=ease((.5-Math.abs(ox))/.31)*(1-ease(s.age/.14));
      }
      if(s.clip==='Sleep'&&!this.hideMarble&&!parked){
        const k=ease((s.age/duration(s.clip)-.18)/.64),gap=this.y-cy;
        if(gap>-.07*h&&gap<.65*h&&Math.abs(this.x-cx)<.63*h){
          const up=this.y-h*.65;
          cy+=((up>=.585*h?up:this.y+h*.165)-cy)*k;
        }
      }else if(Number.isFinite(this.awake)&&!roll){
        const fade=s.clip==='Wake'?Math.max(.001,this.awake+duration(s.clip)-this.stirred)*.88:hit?.075:.21;
        const elapsed=s.clip==='Wake'?this.wakeAge(t)-(this.stirred-this.awake):t-this.stirred;
        const weight=1-ease(elapsed/fade);
        cx+=this.blanketX*weight;cy+=this.blanketY*weight;
      }
      if(!w.travel||hit||s.clip==='Hold'){
        const pad=napping(s.clip)?.382+.231*recline(s.clip,s.age):roll?.541:hit||s.clip==='Hold'?.302:.382;
        cx=2*h*pad>=width?width*.5:clamp(cx,h*pad,width-h*pad);cy=clamp(cy,h*(1.012-OwlIso.floor),height-h*(.134+OwlIso.floor));
      }
      if(s.clip==='Sleep'){this.blanketX=cx-w.x;this.blanketY=cy-(w.y-h*OwlIso.floor);}
      this.sampled=true;
      s.tx=(this.x-cx)/size;s.ty=(this.y-cy)/size;
      s.bodyX=cx/size;s.bodyY=cy/size;
      s.hotX=(this.hotX-cx)/size;s.hotY=(this.hotY-cy)/size;
      const watch=this.commands&&!hit&&s.clip!=='Hold';
      s.gx=reading?(z.cx-cx)/size:watch?s.hotX:s.tx;
      s.gy=reading?(z.cy-cy)/size:watch?s.hotY:s.ty;
      s.hidden=Number(!(w.shortcut&&w.jump.reading)&&z.covers(cx,cy,size*.625))|(Number(z.covers(this.x,this.y,size*.32))<<1)|
        (Number(z.covers(this.hotX,this.hotY,10))<<2);
      s.x=cx-size*.75;s.y=cy-size*.75;
      s.guide=!parked&&w.travel&&travel?ease((w.distance/h-.42)/.74):0;
      s.pulse=clamp(1-(t-this.pressed)/.31,0,1);
      s.opacity=1;s.echo=s.echoX=s.echoY=s.echoYaw=0;
      const m=w.jump;
      if(w.shortcut&&!m.slide){
        const f=(t-m.at)/m.duration;
        s.opacity=f<.375?1-ease((f-.06)/.3):ease((f-.375)/.24);
        s.echo=ease(f/.28)*(1-ease((f-.32)/.68));
        s.echoX=m.x;s.echoY=m.y-h*OwlIso.floor;s.echoYaw=m.initial;
        if(m.reading){
          s.opacity=f<.375?1-.83*ease(f/.375):.34+.66*ease((f-.375)/.40);
          s.echo*=.65;
        }
      }
      s.form=this.liquid.at(t);
      if(t-this.liquid.start<.36&&!this.hideMarble&&(s.next<0||s.next>period))s.next=period;
      this.rollBall(this.hotX+s.ballX,this.hotY+s.ballY,s.radius*size);
      const dir=w.shortcut?m.yaw:w.yaw;
      s.trail=s.clip==='Run'||s.clip==='Walk'||s.clip==='Slide'?Math.atan2(Math.cos(dir),Math.max(.001,Math.abs(Math.sin(dir))))*s.actor:0;
      s.advance=w.travel||easeIntoStrike||(roll&&this.tumble.pauseLeft(t)===0)||released||(s.clip==='Hold'&&(s.age<.15||this.tow.moving()));
      return s;
    }
  }

  let frames,support;
  // The compact height envelope is generated from every vertex of the
  // weighted mesh. Both renderers use the same subframe ground correction.
  function groundGap(frame,f){
    if(f<=0||f>=1)return 0;
    const base=2*(data.half*2+1);
    let gap=Infinity;
    const begin=support.getUint16(frame*2,true),end=support.getUint16(frame*2+2,true);
    for(let i=begin;i<end;i++){
      const a=support.getFloat32(base+8*i,true),b=support.getFloat32(base+8*i+4,true);
      gap=Math.min(gap,a+f*(b-a));
    }
    return Number.isFinite(gap)?Math.max(0,gap):0;
  }
  // Match the f32 operations of the Rust animation tracks. Near a straight
  // knee even a tiny rounding difference is amplified by the IK solve.
  function skinMix(a,b,t){
    return Math.fround(a + Math.fround(Math.fround(b-a)*t));
  }
  class Player {
    constructor() {
      if (!frames) {
        const samples=bytes(data.motion), table=bytes(data.support);
        frames = new Float32Array(samples.buffer,samples.byteOffset,samples.length/4);
        support = new DataView(table.buffer,table.byteOffset,table.byteLength);
      }
      this.pose = new Float32Array(data.stride);
      this.curve = new Float32Array(data.stride);
      this.rows = this.pose.subarray(4);
      this.previous = new Float32Array(data.stride);
      this.camera = new Float32Array(4);
      this.solver = new OwlKinematics(this.pose,this.camera);
      this.reset();
    }
    reset() {
      this.solver.reset(); this.previous.fill(0); this.last = -Infinity; this.clip = null;
      this.yaw = this.pitch = this.transition = this.length = 0;
    }
    sample(s, t, yaw, elevation, snap = false) {
      const dt = Math.max(0, t - this.last);
      const compass=moving(s.clip)||s.coasting||(s.guided&&s.clip==='Hold'), down=recline(s.clip,s.age);
      const goal = compass ? s.heading : napping(s.clip)?(s.actor||s.side)*((s.reading?.49:Math.PI/4)*(1-down)+.09*down)
        : rolling(s.clip)?(s.actor||0)*.16:s.reading?s.side*.49:s.clip==='Kick'?(s.actor||s.side)*1.01:
          s.side*(s.clip==='Stumble'?.41:s.clip==='Tap'&&s.actor&&s.actor!==s.side?.4:Math.PI/4);
      const delta = goal - this.yaw;
      const rate = dt > .3 || strike(s.clip) || snap || napping(s.clip) || (s.guided&&compass) ? 1 : 1 - Math.exp(-dt * 23);
      this.yaw = yaw ?? (this.yaw + Math.atan2(Math.sin(delta), Math.cos(delta)) * rate);
      this.yaw = Math.atan2(Math.sin(this.yaw), Math.cos(this.yaw));
      this.pitch=elevation??OwlIso.pitch;
      elevation=this.pitch;
      this.camera[0] = Math.cos(this.yaw); this.camera[1] = Math.sin(this.yaw);
      this.camera[2] = Math.cos(elevation); this.camera[3] = Math.sin(elevation);
      if (s.clip !== this.clip || snap) {
        this.previous.set(this.curve);
        this.transition = t;
        this.length = !this.clip || snap || strike(s.clip) || rolling(s.clip) || s.clip==='Slide' || s.clip==='Blink' || (s.clip==='Wake'&&this.clip==='Sleep'&&s.age<.04) || (s.clip === 'Sleep' && s.age >= duration(s.clip))
          ? 0 : s.clip === 'Land' ? .105 : .12;
      }
      const mix = this.length ? ease((t - this.transition) / this.length) : 1;
      const tr = tracks[s.clip], n = tr[2], f = Math.max(s.age, 0) * data.fps;
      const k = tr[3] ? f % n : Math.min(n, f), i = Math.floor(k), fract = k - i;
      const base = tr[1] + ((s.actor||s.side) > 0 ? data.half : 0);
      const a = (base + i) * data.stride, b = (base + Math.min(n, i + 1)) * data.stride;
      let floor=groundGap(base+i,Math.fround(fract));
      let face=frames[(Math.fround(fract) >= .5 ? b : a) + 1];
      if(s.pull>.001){
        const run=tracks.Run, phase=s.dash*run[2],leg=Math.floor(phase),g=phase-leg;
        const row=run[1]+((s.actor||s.side)>0?data.half:0)+leg;
        const c=row*data.stride,d=c+data.stride;
        const f32=Math.fround(fract),g32=Math.fround(g),pull=Math.fround(s.pull),weight=Math.fround(mix);
        for(let j=0;j<data.stride;j++){
          const grip=skinMix(frames[a+j],frames[b+j],f32);
          const step=skinMix(frames[c+j],frames[d+j],g32);
          const target=skinMix(grip,step,pull);
          this.curve[j]=skinMix(this.previous[j],target,weight);
        }
        floor=skinMix(floor,groundGap(row,g32),pull);
        if(s.pull>.41)face=Math.abs(s.bank)>.96?32:s.pull>.75?16:4;
      }else for (let j = 0; j < data.stride; ++j) {
        const target = frames[a + j] + (frames[b + j] - frames[a + j]) * fract;
        this.curve[j] = this.previous[j] + (target - this.previous[j]) * mix;
      }
      {
        const gap=floor*mix;
        if(gap>0)for(let j=11;j<data.stride;j+=12)this.curve[j]-=gap;
      }
      this.curve[1]=face;
      this.pose.set(this.curve);
      if (s.below && !moving(s.clip) && this.pose[1] === 0) {
        const h = 4 + data.head * 12, v = this.pose;
        const norm = Math.max(1e-8, v[h+1]**2 + v[h+5]**2 + v[h+9]**2);
        for (let eye=0; eye<2; ++eye) {
          const j = 4 + data.gaze[eye] * 12;
          let local = 0;
          for (let k=0; k<12; k+=4) local += v[h+k+1] * (v[j+k+3] - v[h+k+3]);
          for (let k=0; k<12; k+=4) v[j+k+3] -= v[h+k+1] * (2 * local / norm);
        }
      }
      this.solver.eyelids();
      this.solver.solve(s, snap?1:dt);
      this.last = t; this.clip = s.clip;
      return this.pose;
    }
  }
  globalThis.OwlRig = {names, tracks, duration, period, bytes, strike, rolling, recline, tug, diameter, targetOffset, effectIndex, atlas, Motion, Player};
})();
