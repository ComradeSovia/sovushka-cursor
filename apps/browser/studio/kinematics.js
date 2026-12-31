// Screen-space targets are unprojected onto the skinned chain's reach sphere.
// This mirrors src/ik.rs. Scratch vectors are borrowed for one synchronous pose.
(() => {
  'use strict';
  const pool = Array.from({length:512}, () => ({x:0,y:0,z:0}));
  let used = 0;
  function vec(x,y,z) {
    const a=pool[used++];
    a.x=x; a.y=y; a.z=z;
    return a;
  }
  const headParts=[4,7,16,17,26,27,28,29,30,31,32,33,34,35];
  const up = {x:0,y:1,z:0}, forward={x:0,y:0,z:1}, centre={x:0,y:0,z:.064};
  const add=(a,b)=>vec(a.x+b.x,a.y+b.y,a.z+b.z);
  const sub=(a,b)=>vec(a.x-b.x,a.y-b.y,a.z-b.z);
  const mul=(a,k)=>vec(a.x*k,a.y*k,a.z*k);
  const dot=(a,b)=>a.x*b.x+a.y*b.y+a.z*b.z;
  const cross=(a,b)=>vec(a.y*b.z-a.z*b.y,a.z*b.x-a.x*b.z,a.x*b.y-a.y*b.x);
  const length=a=>Math.sqrt(dot(a,a));
  const unit=a=>mul(a,1/Math.max(1e-10,length(a)));
  const mix=(a,b,k)=>add(a,mul(sub(b,a),k));
  const clamp=(a,b,c)=>Math.min(c,Math.max(a,b));
  function ease(t) {t=clamp(t,0,1);return t*t*(3-2*t);}
  function perpendicular(a,d) {
    const v=sub(a,mul(d,dot(a,d)));
    return dot(v,v)>1e-10 ? unit(v) : unit(cross(d,Math.abs(d.x)<.8 ? vec(1,0,0) : up));
  }
  function hinge(a,end,pole,l,m) {
    const v=sub(end,a), r=Math.max(length(v),1e-8), d=mul(v,1/r);
    const x=clamp((r*r+l*l-m*m)/(2*r),-l,l);
    return add(add(a,mul(d,x)),mul(perpendicular(pole,d),Math.sqrt(Math.max(0,l*l-x*x))));
  }
  class Solver {
    constructor(pose,camera) {
      this.pose=pose; this.view=camera;
      this.planted=new Float64Array(4);
      this.reset();
    }
    reset() { this.planted.fill(NaN);this.neckX=this.neckY=NaN; }
    col(j,c) {
      const i=4+j*12+c, m=this.pose;
      return vec(m[i],m[i+4],m[i+8]);
    }
    put(j,c,v) {
      const i=4+j*12+c, m=this.pose;
      m[i]=v.x; m[i+4]=v.y; m[i+8]=v.z;
    }
    at(j,x,y,z) {
      const m=this.pose, i=4+12*j;
      return vec(m[i]*x+m[i+1]*y+m[i+2]*z+m[i+3],
        m[i+4]*x+m[i+5]*y+m[i+6]*z+m[i+7],
        m[i+8]*x+m[i+9]*y+m[i+10]*z+m[i+11]);
    }
    camera(p) {
      const v=this.view, z=p.z*v[0]-p.x*v[1];
      return vec(p.x*v[0]+p.z*v[1],p.y*v[2]-z*v[3],p.y*v[3]+z*v[2]);
    }
    world(p) {
      const v=this.view,z=p.z*v[2]-p.y*v[3];
      return vec(p.x*v[0]-z*v[1],p.y*v[2]+p.z*v[3],p.x*v[1]+z*v[0]);
    }
    align(j,old,dest,u,v) {
      const mark=used, a=unit(u), b=unit(v), axis=cross(a,b), den=1+dot(a,b);
      for(let k=0;k<4;k++){
        const p=k===3 ? sub(this.col(j,k),old) : this.col(j,k);
        let q;
        if(den < 1e-7) {
          const n=perpendicular(forward,a);
          q=sub(mul(n,2*dot(p,n)),p);
        } else {
          const t=cross(axis,p);
          q=add(add(p,t),mul(cross(axis,t),1/den));
        }
        this.put(j,k,k===3?add(q,dest):q);
      }
      used=mark;
    }
    bank(angle) {
      if(Math.abs(angle)<.00001)return;
      const a=this.world(up), b=this.world(vec(-Math.sin(angle),Math.cos(angle),0));
      for(let j=0;j<OwlData.bones;++j)this.align(j,centre,centre,a,b);
    }
    aim(root,x,y,reach,normal) {
      let path;
      if(this.radius>0){
        const v=this.view,r=this.radius,z=(y+(r-.5)*v[2])/Math.max(v[3],.1);
        const delta=sub(add(centre,vec(x*v[0]-z*v[1],r-.5,z*v[0]+x*v[1])),root);
        const q=unit(normal);
        let n=vec(q.x*v[0]-q.z*v[1],q.y,q.z*v[0]+q.x*v[1]);
        if(length(add(delta,mul(n,r)))>reach) {
          const d=length(delta), axis=mul(unit(delta),-1);
          const cap=clamp((d*d+r*r-reach*reach)/Math.max(1e-8,2*d*r),-1,1);
          n=add(mul(axis,cap),mul(perpendicular(n,axis),Math.sqrt(1-cap*cap)));
        }
        path=add(delta,mul(n,r));
      }else{
        const r=this.camera(sub(root,centre)),d=vec(x-r.x,-y-r.y,0);
        const span=Math.sqrt(Math.max(0,reach*reach-dot(d,d)));
        path=this.world(add(d,mul(forward,clamp(.133-r.z,-span,span))));
      }
      return add(root,mul(path,reach/Math.max(length(path),reach)));
    }
    brace(drop,angle) {
      if(drop<1e-6&&angle<1e-6)return;
      const mark=used, offset=mul(up,-drop);
      for(let sign=-1;sign<=1;sign+=2) {
        const j=sign>0?21:11,bx=.003+.046*sign;
        const a=this.at(j,.003+.043*sign,-.195,.078);
        const b=this.at(j+2,bx,-.279,.074),c=this.at(j+3,bx,-.388,.062);
        const hip=add(a,offset),knee=hinge(hip,c,vec(.13*sign,0,1),length(sub(b,a)),length(sub(c,b)));
        this.align(j,a,hip,sub(b,a),sub(knee,hip));
        this.align(j+1,a,hip,sub(b,a),sub(knee,hip));
        this.align(j+2,b,knee,sub(c,b),sub(c,knee));
      }
      const waist=this.at(1,.003,-.195,.078),dest=add(waist,offset),lean=vec(0,Math.cos(angle),Math.sin(angle));
      for(let j=0;j<OwlData.bones;j++) {
        if((j<11||j>14)&&(j<21||j>24))this.align(j,waist,dest,up,lean);
      }
      if(angle>1e-6){
        const neck=this.at(4,.005,.054,.058),nod=vec(0,Math.cos(-.65*angle),Math.sin(-.65*angle));
        for(let i=0;i<headParts.length;i++)this.align(headParts[i],neck,neck,up,nod);
      }
      used=mark;
    }
    reach(sign,x,y,amount,grip) {
      if(amount<=0)return;
      const mark=used, left=sign>0, j=left?18:8;
      const a=left?this.at(j,.076,-.014,.039):this.at(j,-.066,-.014,.071);
      const b=left?this.at(j+1,.157,-.15,.019):this.at(j+1,-.149,-.15,.071);
      const c=left?this.at(j+2,.215,-.257,-.021):this.at(j+2,-.207,-.257,.051);
      const d=left?this.at(j+2,.2334829,-.367306,-.0683608):this.at(j+2,-.2357277,-.3671972,.0041448);
      const l=length(sub(b,a)),m=length(sub(c,b)),n=length(sub(d,c));
      const end=mix(d,this.aim(a,x,y,(l+m+n)*.998,grip?vec(.9*sign,.42,-.1):vec(-.355*sign,.83,-.4)),amount);
      const range=length(sub(end,a));
      if(range<1e-6) {used=mark;return;}
      const pole=this.world(vec(sign*.93,.12,1));
      const fold=clamp(m+n-.24*(l+m+n-range),Math.max(Math.abs(range-l),Math.abs(m-n)),Math.min(m+n,range+l));
      const elbow=hinge(a,end,pole,l,fold), wrist=hinge(elbow,end,pole,m,n), w=ease(amount*1.35);
      const mid=add(a,mul(unit(sub(mix(b,elbow,w),a)),l));
      const tip=add(mid,mul(unit(mix(sub(c,b),sub(wrist,elbow),w)),m));
      const last=add(tip,mul(unit(mix(sub(d,c),sub(end,wrist),w)),n));
      this.align(j,a,a,sub(b,a),sub(mid,a));
      this.align(j+1,b,mid,sub(c,b),sub(tip,mid));
      this.align(j+2,c,tip,sub(d,c),sub(last,tip));
      used=mark;
    }
    // The ankle and knee solve two intersecting spheres. Boot tips are real
    // mesh vertices, so the kick and its impact share a visible contact.
    kick(sign,x,y,amount){
      if(amount<=0)return;
      const mark=used,left=sign>0,j=left?21:11,bx=.003+.046*sign;
      const a=this.at(j,.003+.043*sign,-.195,.078);
      const b=this.at(j+2,bx,-.279,.074),c=this.at(j+3,bx,-.388,.062);
      const d=left?this.at(j+3,.041949663,-.495544702,.157178730):this.at(j+3,-.034538943,-.495743632,.157434687);
      const l=length(sub(b,a)),m=length(sub(c,b)),n=length(sub(d,c));
      const end=mix(d,this.aim(a,x,y,.997*(l+m+n),vec(-.71*sign,.28,-.64)),amount);
      const r=length(sub(end,a));
      if(r<.00001){used=mark;return;}
      const lo=Math.max(Math.abs(r-n),Math.abs(l-m)),hi=Math.max(lo,Math.min(r+n,l+m));
      const span=clamp(length(sub(add(end,sub(c,d)),a)),lo,hi);
      const ankle=hinge(a,end,sub(c,d),span,n);
      const knee=hinge(a,ankle,vec(sign*.19,0,1),l,m),w=ease(amount*1.35);
      const mid=add(a,mul(unit(sub(mix(b,knee,w),a)),l));
      const heel=add(mid,mul(unit(mix(sub(c,b),sub(ankle,knee),w)),m));
      const point=add(heel,mul(unit(mix(sub(d,c),sub(end,ankle),w)),n));
      this.align(j,a,a,sub(b,a),sub(mid,a));
      this.align(j+1,b,mid,sub(b,a),sub(mid,a));
      this.align(j+2,b,mid,sub(c,b),sub(heel,mid));
      this.align(j+3,c,heel,sub(d,c),sub(point,heel));
      used=mark;
    }
    eyelids(){
      used=0;
      const h=OwlData.head;
      for(let i=0;i<2;++i){
        const lash=OwlData.lashes[i], shift=lash[2];
        let end=this.col(h,3);
        if(this.pose[1]&lash[1]){
          this.put(OwlData.gaze[i],3,end);
          for(let k=0;k<3;++k)end=add(end,mul(this.col(h,k),shift[k]));
        }
        this.put(lash[0],3,end);
      }
    }
    guide(s,dt) {
      if(!s.guided||OwlRig.rolling(s.clip)||s.clip==='Sleep'||s.clip==='Stumble'||s.clip==='Wake'||s.clip==='Glance')return;
      const walking=s.coasting||s.clip==='Hop'||s.clip==='Glide'||s.clip==='Run'||s.clip==='Walk'||s.clip==='Slide'||s.clip==='Blink';
      const gentle=s.clip==='Preen'||s.clip==='Stretch'||s.clip==='Tilt'||s.clip==='Peek';
      const attention=gentle?.54:OwlRig.strike(s.clip)?.36:1;
      let gx=s.gx??s.tx,gy=s.gy??s.ty;
      if(s.reading&&!walking){
        if(Number.isFinite(this.neckX)){
          const k=1-Math.exp(-dt*10.8);
          gx=this.neckX+(gx-this.neckX)*k;
          gy=this.neckY+(gy-this.neckY)*k;
        }
        this.neckX=gx;this.neckY=gy;
      }else this.neckX=this.neckY=NaN;
      const angle=s.pull>.001?clamp(s.lead*.58-s.bank*.084,-.49,.49):walking?s.lead*.62:
        s.reading?clamp(Math.atan2(gx,Math.hypot(gy+.15,1.7))*.80-s.side*.41,-.51,.51):clamp(gx*.86-s.side*.21,-.54,.54)*attention;
      const tilt=walking?-.07+.095*Math.tanh(s.vy):
        s.reading?clamp(-.28+.63*Math.atan2(gy+.14,Math.hypot(gx,.62)),-.58,.29):(clamp(gy+.034,-.74,.75)*.328-
        (OwlRig.strike(s.clip)||s.clip==='Hold'||s.clip==='Tug'?0:.235))*attention;
      const neck=this.at(4,.005,.054,.058), ct=Math.cos(tilt);
      const aim=vec(Math.sin(angle)*ct,-Math.sin(tilt),Math.cos(angle)*ct);
      for(let i=0;i<headParts.length;i++)this.align(headParts[i],neck,neck,forward,aim);
      if((walking||s.pull>.001) && Math.abs(s.bank)>.0001){
        const waist=this.at(2,.003,-.105,.061);
        const lean=vec(Math.sin(s.bank*.158),Math.cos(s.bank*.158),0);
        for(let j=2;j<OwlData.bones;j++){
          if((j<11 || j>14)&&(j<21 || j>24))this.align(j,waist,waist,up,lean);
        }
      }
    }
    look(s) {
      if((this.pose[1]&33)||s.clip==='Sleep'||s.clip==='Glance'||s.clip==='Wake'||OwlRig.rolling(s.clip))return;
      const h=OwlData.head;
      let x,y;
      if(s.clip==='Stumble'){
        x=-.003*s.actor*Math.cos(s.age*16);y=.003;
      }else{
        const head=this.camera(sub(this.at(h,.005,.17,.157),centre));
        const dx=(s.gx??s.tx)-head.x,dy=-(s.gy??s.ty)-head.y;
        const r=Math.max(.055,Math.hypot(dx,dy));
        const a=this.camera(this.col(h,0)),b=this.camera(this.col(h,1));
        x=.0114*((a.x*dx+a.y*dy)/Math.max(.30,Math.hypot(a.x,a.y)))/r;
        y=.0084*((b.x*dx+b.y*dy)/Math.max(.30,Math.hypot(b.x,b.y)))/r;
      }
      if(s.reading){x*=1.13;y*=1.13;}
      const shift=add(mul(this.col(h,0),x),mul(this.col(h,1),y));
      for(let i=0;i<2;++i){
        if(this.pose[1]&OwlData.lashes[i][1])continue;
        const j=OwlData.gaze[i];
        this.put(j,3,mix(this.col(j,3),add(this.col(h,3),shift),.84));
      }
    }
    feet(s,cyc) {
      for(let i=0;i<2;i++){
        const sign=i===0?-1:1;
        let contact=0;
        if(s.clip==='Kick'&&sign!==s.actor)contact=ease(cyc/.165)*(1-ease((cyc-.64)/.31));
        else if(s.clip==='Land')contact=ease(s.age/.11)*(1-ease((cyc-.70)/.29));
        else if(s.clip==='Hop')contact=1-ease((this.pose[0]+.005)/.035);
        if(contact<.002){this.planted[i]=NaN; continue;}
        const mark=used, j=11+10*i, x=.003+.046*sign;
        const a=this.at(j,x,-.195,.078), b=this.at(j+2,x,-.279,.074);
        const foot=this.at(j+3,x,-.388,.062);
        const ground=Math.min(this.at(j+3,x,-.50,.123).y,this.at(j+3,x,-.50,.052).y);
        const projected=this.camera(sub(foot,centre));
        const gx=s.bodyX+projected.x,gy=(s.bodyY||0)-projected.y;
        const cp=this.view[2],sp=this.view[3],newStep=Number.isNaN(this.planted[i]);
        const dx=newStep?0:this.planted[i]-gx,dy=(!newStep&&s.guided&&sp>.18)?this.planted[i+2]-gy:0;
        const delta=this.world(vec(dx,-dy,dy*cp/Math.max(sp,.18)));
        const fraction=.074/Math.max(length(delta),.074);
        this.planted[i]=gx+dx*fraction;this.planted[i+2]=gy+dy*fraction;
        const adjust=add(mul(delta,fraction),mul(up,clamp(-.5-ground,-.04,.04)));
        const l=length(sub(b,a)),m=length(sub(foot,b));
        const v=sub(add(foot,mul(adjust,contact)),a);
        const end=add(a,mul(unit(v),clamp(length(v),Math.abs(l-m)+1e-5,l+m-.00001)));
        const knee=hinge(a,end,vec(sign*.18,0,1),l,m);
        this.align(j,a,a,sub(b,a),sub(knee,a));
        this.align(j+1,b,knee,sub(b,a),sub(knee,a));
        this.align(j+2,b,knee,sub(foot,b),sub(end,knee));
        this.put(j+3,3,add(this.col(j+3,3),sub(end,foot)));
        used=mark;
      }
    }
    solve(s,dt) {
      if(!s.actor)return;
      used=0;
      this.radius=s.radius||0;
      if(dt>.14)this.reset();
      const f=s.age/OwlRig.duration(s.clip);
      this.guide(s,dt);
      this.feet(s,f%1);
      if(s.clip==='Glide')this.bank(-(s.guided?Math.sin(s.heading):s.actor)*ease(s.age/.14)*(.17-.055*Math.tanh(s.vy)));
      if(s.clip==='Kick'){
        this.kick(s.actor,s.tx,s.ty,ease((f-.085)/.16)*(1-ease((f-.39)/.22)));
      }else if(s.clip==='Tap'){
        const k=ease((f+.025)/.23)*(1-ease((f-.38)/.4));
        if(this.radius>0)this.brace(.85*Math.max(0,.064-this.radius)*k,0);
        this.reach(s.actor,s.tx,s.ty,k,false);
      }else if(s.clip==='Tug'){
        this.reach(s.actor,s.tx+s.contactX,s.ty+s.contactY,s.grip,false);
      }else if(s.clip==='Hold'||s.carry>0){
        const k=s.clip==='Hold'? ease((s.age+.025)/.14) : s.carry;
        if(this.radius>0) {
          const pull=s.pull||0,dip=clamp(.05+.032*pull-.25*(this.radius-.07),0,.084);
          this.brace(k*dip,k*(.17+.54*pull));
        }
        this.reach(-1,s.tx-(this.radius?0:.024),s.ty-(this.radius?0:.008),k,true);
        this.reach(1,s.tx+(this.radius?0:.024),s.ty-(this.radius?0:.008),Math.max(k,s.carry||0),true);
      }
      this.look(s);
    }
  }
  globalThis.OwlKinematics = Solver;
})();
