// The playground extends the live rig only inside this document.
(() => {
  'use strict';
  const rig=OwlRig, data=StarData, stride=OwlData.stride;
  const poses=new Float32Array(rig.bytes(data.motion).buffer);
  const tilt=a=>Math.min(1,Math.max(0,a));
  const ease=a=>{a=tilt(a);return a*a*(3-2*a);};
  class LetterPlayer extends rig.Player{
    sample(s,t,yaw,pitch,snap=false){
      if(!s.story)return super.sample(s,t,yaw,pitch,snap);
      const [base,count]=data.tracks[s.story];
      const f=tilt(s.f)*count;
      const i=Math.floor(f),p=(i+base)*stride,q=(Math.min(i+1,count)+base)*stride;
      if(s.story!==this.clip || snap){
        this.previous.set(this.curve);
        this.transition=t;
        this.length=!this.clip||snap||s.story==='Dash'||s.story==='Deliver'?0:.135;
        this.startYaw=this.yaw;this.startPitch=this.pitch;
        this.clip=s.story;
      }
      const k=this.length?ease((t-this.transition)/this.length):1;
      for(let j=0;j<stride;j++){
        const to=poses[p+j]+(poses[q+j]-poses[p+j])*(f-i);
        this.curve[j]=this.previous[j]+(to-this.previous[j])*k;
      }
      this.curve[1]=poses[(f-i<.5?p:q)+1];
      const a=poses[p+2]+(poses[q+2]-poses[p+2])*(f-i);
      const b=poses[p+3]+(poses[q+3]-poses[p+3])*(f-i);
      const d=a-this.startYaw;
      this.yaw=this.startYaw+k*Math.atan2(Math.sin(d),Math.cos(d));
      this.pitch=(1-k)*this.startPitch+k*b;
      this.curve[2]=s.story==='Dizzy'?.29*ease((s.f-.235)*12)*(1-ease((s.f-.76)*9)):0;
      this.curve[3]=0;
      this.camera[0]=Math.cos(this.yaw); this.camera[1]=Math.sin(this.yaw);
      this.camera[2]=Math.cos(this.pitch); this.camera[3]=Math.sin(this.pitch);
      this.pose.set(this.curve);this.solver.eyelids();
      this.solver.radius=0;
      if(s.grip>0){
        this.solver.reach(-1,s.mx-.078,s.my+.024,s.grip,true);
        this.solver.reach(1,s.mx+.078,s.my+.024,s.grip,true);
      }
      this.last=t;
      return this.pose;
    }
  }
  rig.Player=LetterPlayer;

  class Stage {
    constructor(el,atlas){
      this.view=OwlViewport(el,atlas);
      this.ready=this.view.ready;
      this.extra=document.createElement('div');
      this.extra.style.cssText='position:absolute;inset:0;background-size:1100% 1100%;pointer-events:none';
      this.extra.hidden=true;el.append(this.extra);
      this.el=el;this.cell=-1;
    }
    size(unit){this.view.size(unit);}
    draw(s,t,x,y){
      this.el.style.transform='translate3d('+x+'px,'+y+'px,0) translate(-50%,-50%)';
      const fallback=this.view.mode==='Atlas'&&!!s.story;
      this.extra.hidden=!fallback;
      if(this.view.atlas)this.view.atlas.hidden=fallback;
      if(fallback){
        this.view.effects.draw(s);
        const tr=data.tracks[s.story],n=data.columns;
        const id=tr[2]+Math.round(tr[3]*tilt(s.f));
        if(this.cell!==id){
          if(this.cell===-1)this.extra.style.backgroundImage='url("data:image/png;base64,'+data.atlas+'")';
          this.extra.style.backgroundPosition=((id%n)*100/(n-1))+'% '+(Math.floor(id/n)*100/(n-1))+'%';
          this.cell=id;
        }
      }else this.view.draw(s,t);
    }
    // Project the head pivot into scene coordinates to follow a bowed or
    // seated hood with both the animated stars and the stroke recognizer.
    head(x,y,unit,seated){
      if(!this.view.gpu)return [x,y-unit*(seated?-.008:.246)];
      const {pose,camera}=this.view.gpu.player,h=4+OwlData.head*12;
      const dot=j=>pose[h+j]*.006+pose[h+j+1]*.288+pose[h+j+2]*.115+pose[h+j+3];
      const a=dot(0),b=dot(4),c=dot(8)-.064;
      const d=c*camera[0]-a*camera[1];
      const k=unit;
      return [x+k*(a*camera[0]+c*camera[1]),y-k*(b*camera[2]-d*camera[3])];
    }
  }
  globalThis.PostStage=Stage;
})();
