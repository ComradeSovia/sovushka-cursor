// Isometric floor steering, mirrored by src/pursuit.rs. Retain one
// command, never an event trail. All times are seconds and +Y points down.
(() => {
  'use strict';
  const clamp=(n,lo,hi)=>Math.min(hi,Math.max(lo,n));
  const ease=t=>{ t=clamp(t,0,1); return t*t*(3-2*t); };
  const pi=Math.PI;
  const turn=a=>{
    a=(a+pi)%(pi*2);
    a=(a<0?a+2*pi:a)-pi;
    return a < -pi+1e-8 ? pi : a;
  };
  const iso=globalThis.OwlIso={
    sin:1/Math.sqrt(3),cos:Math.sqrt(2/3),floor:Math.sqrt(1/6),pitch:Math.asin(1/Math.sqrt(3)),
    radius:h=>clamp(3.15+.063*h,5.6,20.5),
    stanceX:(x,h,side,r=iso.radius(h))=>x-side*(.208*h+.69*r-1.7*Math.max(0,.064*h-r)-.27*Math.max(0,r-.40*h)),
    stanceY:(y,h,r=iso.radius(h))=>y+iso.cos*r-iso.sin*(.123*h+.70*r-Math.max(0,.064*h-r)-.20*Math.max(0,r-.40*h))
  };
  class Walker {
    constructor(){
      this.x=this.y=this.vx=this.vy=this.speed=this.height=0;
      this.yaw=this.lead=this.bank=this.distance=this.stride=this.phase=0;
      this.right=this.top=this.running=this.shortcut=this.travel=false;
      this.arrived=-Infinity;
      this.born=this.last=this.pending=null;
      this.jump={};this.trips=0;this.bearing=this.returnAt=null;
      this.w=this.b=0;
    }
    redirect(x,y,t){
      if(this.born===null){
        this.born=t; this.tx=x; this.ty=y;
      }else if(this.pending===null && (x!==this.tx || y!==this.ty))this.pending=t;
    }
    gait(){
      return this.shortcut?(this.jump.slide?'Slide':'Blink'):this.running?'Run':'Walk';
    }
    stop(at){
      this.travel=this.running=false;
      this.speed=this.vx=this.vy=this.lead=this.bank=0;
      this.arrived=at;
      this.bearing=Number.isFinite(at)?this.yaw:null;
      this.returnAt=null;
    }
    settle(t,active,ordinary){
      if(this.travel)return null;
      if(ordinary&&this.bearing!==null){
        const threshold=Math.max(this.arrived,active)+1.02;
        if(this.returnAt===null&&t>=threshold){this.returnAt=threshold;this.returnSide=this.side;}
        if(this.returnAt===null){this.yaw=this.bearing;return -1;}
        const elapsed=t-this.returnAt;
        if(elapsed<OwlRig.duration('Glance')){
          this.yaw=turn(this.bearing+turn(this.returnSide*pi/4-this.bearing)*ease(elapsed/.74));
          return elapsed;
        }
      }
      this.bearing=this.returnAt=null;
      this.yaw=this.side*pi/4;
      return null;
    }
    hold(){
      this.x=this.dockX(this.tx);this.y=this.dockY(this.ty);
      this.shortcut=false;
      this.stop(-Infinity);
      this.distance=0;
    }
    dockX(x){
      const h=this.height;
      return clamp(iso.stanceX(x,h,this.side,this.radius),h*.382,this.w-h*.382);
    }
    dockY(y){
      const h=this.height;
      return clamp(iso.stanceY(y,h,this.radius),h*1.012,this.b-h*.134);
    }
    lane(x,y){
      const h=this.height,dx=x-this.x;
      this.right=this.w-x<h*(this.right?1.30:1.10);
      this.top=y<h*(this.top?1.30:1.10);
      if(this.right)this.side=1;
      else if(x<h*.84)this.side=-1;
      else if(Math.abs(dx)>h*.155)this.side=Math.sign(dx);
    }
    intercept(x,y,at){
      const m=this.jump;
      m.toX=this.dockX(x);m.toY=this.dockY(y);
      const dx=m.toX-this.x,dz=(m.toY-this.y)/iso.sin,d=Math.hypot(dx,dz)/this.height;
      this.shortcut=false;
      this.stop(-Infinity);
      if(d<=.16){this.distance=d*this.height;return;}
      m.reading=false;m.slide=d<=1.45;
      m.duration=m.slide?.165+.125*ease(d/1.45):.24;
      m.at=at;m.x=this.x;m.y=this.y;m.side=this.side;
      m.initial=this.yaw;m.yaw=Math.atan2(dx,dz);
      if(Math.abs(Math.sin(m.yaw))>.08)this.facing=Math.sign(Math.sin(m.yaw));
      this.shortcut=this.travel=true;
      this.trips++;
    }
    advanceOrder(time){
      const m=this.jump,f=clamp((time-m.at)/m.duration,0,1);
      const k=m.slide?1-(1-f)**3:Number(f>=.375);
      this.side=m.side;
      this.x=m.x+(m.toX-m.x)*k;
      this.y=m.y+(m.toY-m.y)*k;
      this.distance=Math.hypot(this.x-m.toX,(this.y-m.toY)/iso.sin);
      const bearing=m.reading?m.yaw:m.side*pi/4;
      if(m.slide){
        const skid=m.initial+turn(m.yaw-m.initial)*ease(f/.21);
        this.yaw=turn(skid+turn(bearing-skid)*ease((f-.72)/.28));
        this.vx=(m.toX-m.x)*3*(1-f)**2/m.duration/this.height;
        this.vy=(m.toY-m.y)*3*(1-f)**2/m.duration/this.height;
      }else{
        this.yaw=f<.375?m.initial:bearing;
        this.vx=this.vy=0;
      }
      this.phase=f*OwlRig.duration(this.gait());
      if(f>=1){this.shortcut=false;this.stop(m.at+m.duration);}
    }
    advance(time,h,width,height,x,y,order,suspended,caret=null){
      const old=this.last!==null&&this.x>=0&&this.y>=0&&this.x<=this.w&&this.y<=this.b;
      this.height=h;this.w=width;this.b=height;
      if(this.last===null){
        this.right=width-this.tx<h*1.1;
        this.side=this.facing=this.right?1:-1;
        this.yaw=this.side*pi/4;
        this.x=this.dockX(this.tx);this.y=this.dockY(this.ty);
        this.last=this.born;
      }
      const last=Math.min(time,this.last??time);
      this.leftEdge=h*.382; this.rightEdge=width-h*.382;
      this.topEdge=h*1.012;this.bottomEdge=height-h*.134;
      if(old||this.travel){
        this.leftEdge=Math.min(this.leftEdge,this.x);
        this.rightEdge=Math.max(this.rightEdge,this.x);
        this.topEdge=Math.min(this.topEdge,this.y);
        this.bottomEdge=Math.max(this.bottomEdge,this.y);
      }
      const changed=clamp(this.pending??last,last,time);
      this.pending=null;
      if(!caret&&!this.shortcut&&changed>last&&this.travel&&!suspended)
        this.integrate(last,changed,this.reading?this.tx:this.dockX(this.tx),this.reading?this.ty:this.dockY(this.ty));
      this.reading=!!caret;
      this.tx=x;this.ty=y;this.last=time;
      if(suspended){
        this.shortcut=false;
        this.stop(-Infinity);
        this.distance=Math.hypot(this.x-this.dockX(x),(this.y-this.dockY(y))/iso.sin);
        return;
      }
      if(order!==null){
        if(!this.shortcut||this.jump.at!==order){
          this.lane(x,y);
          this.intercept(x,y,order);
          if(!this.shortcut)return;
        }
        this.advanceOrder(time);
        return;
      }
      if(caret){
        const m=this.jump,tx=clamp(x,.382*h,width-.382*h),ty=clamp(y,1.012*h,height-.134*h);
        const side=caret.cx>tx?1:-1;
        this.top=caret.cy<ty-iso.floor*h;
        if(this.shortcut&&m.reading){
          m.toX=tx;m.toY=ty;m.side=side;
          this.advanceOrder(time);
          return;
        }
        this.shortcut=false;this.side=side;
        this.distance=Math.hypot(tx-this.x,(ty-this.y)/iso.sin);
        if(this.distance>.14*h){
          m.initial=this.yaw;this.stop(-Infinity);
          m.toX=tx;m.toY=ty;m.x=this.x;m.y=this.y;m.side=side;m.yaw=.49*side;
          m.duration=.30;m.at=time;m.slide=false;m.reading=true;
          this.shortcut=this.travel=true;this.phase=0;
        }else if(this.travel)this.stop(time);
        return;
      }
      if(this.shortcut){this.shortcut=false;this.stop(-Infinity);}
      this.lane(x,y);
      this.integrate(changed,time,this.dockX(x),this.dockY(y));
    }
    integrate(from,to,gx,gy){
      const h=this.height;
      this.distance=Math.hypot(gx-this.x,(gy-this.y)/iso.sin);
      if(!this.travel){
        if(this.distance<=h*.16)return;
        this.travel=true;this.bearing=this.returnAt=null;
        this.trips++;
        this.arrived=-Infinity;
        this.phase=this.stride=this.quiet=0;
        this.running=this.distance>h*.87;
      }
      const span=clamp(to-from,0,2);
      const steps=Math.max(1,Math.ceil(span*120-1e-8)),dt=span/steps;
      for(let i=1;i<=steps&&this.travel;i++)this.step(gx,gy,dt,from+i*dt);
    }
    step(gx,gy,dt,t){
      const h=this.height,dx=gx-this.x,dz=(gy-this.y)/iso.sin;
      const gap=Math.hypot(dx,dz);
      if(gap<=h*.009){this.stop(t);return;}
      const error=turn(Math.atan2(dx,dz)-this.yaw);
      const pivot=Math.sign(error)*Math.min(Math.abs(error)*(1-Math.exp(-28*dt)),dt*15.4);
      this.yaw=turn(this.yaw+pivot);
      const correction=error-pivot;
      this.lead+=(clamp(correction,-.74,.74)-this.lead)*(1-Math.exp(-28*dt));
      this.bank+=(clamp(correction,-1,1)-this.bank)*(1-Math.exp(-12*dt));
      const agreement=ease((Math.cos(correction)-.06)/.92),g=gap/h;
      const accel=h*(13+14*Math.tanh(g*.51)),cruise=h*(.57+2.67*Math.tanh(g*.55));
      const wanted=Math.min(cruise,gap*8.6+h*.16)*agreement;
      this.speed+=clamp(wanted-this.speed,-dt*(accel*1.6+this.speed*8),dt*accel);
      const sx=Math.sin(this.yaw),cz=Math.cos(this.yaw),delta=Math.min(this.speed*dt,gap);
      const x=clamp(this.x+sx*delta,this.leftEdge,this.rightEdge);
      const y=clamp(this.y+cz*delta*iso.sin,this.topEdge,this.bottomEdge);
      const mx=x-this.x,my=y-this.y,moved=Math.hypot(mx,my/iso.sin);
      this.x=x;this.y=y;this.distance=Math.hypot(gx-x,(gy-y)/iso.sin);
      if(dt>1e-8){this.vx=mx/dt/h;this.vy=my/dt/h;}
      if(Math.abs(sx)>.19)this.facing=Math.sign(sx);
      const before=this.gait();
      this.quiet=this.speed<h*.91&&g<.35?this.quiet+dt:0;
      this.running=this.running?this.quiet<.15:this.speed>h*1.33||g>.87;
      const stride=moved/h+Math.abs(pivot)*.053;
      this.stride+=stride;
      if(this.gait()!==before)this.phase=this.phase/OwlRig.duration(before)*OwlRig.duration(this.gait());
      this.phase+=stride/(this.running?.648:.376)*OwlRig.duration(this.gait());
      if(this.distance<=h*.009||(dt>1e-5&&moved<h*.000001&&agreement>.93))this.stop(t);
    }
  }
  globalThis.OwlWalker=Walker;
})();
