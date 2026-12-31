// The same glyphs and bounded record layout used by the macOS layer pool.
(() => {
  'use strict';
  let table, sheet;
  function load() {
    const records=OwlRig.bytes(OwlData.fx);
    table = new DataView(records.buffer,records.byteOffset,records.byteLength);
    if (location.protocol==='file:' || typeof createImageBitmap!=='function') {
      return new Promise((resolve,reject) => {
        const image=new Image();
        image.onload=()=>resolve(image);
        image.onerror=reject;
        image.src='data:image/png;base64,'+OwlData.effects;
      });
    }
    return createImageBitmap(new Blob([OwlRig.bytes(OwlData.effects)],{type:'image/png'}));
  }
  class Sparks {
    static unload(){
      const previous=sheet;
      table=sheet=undefined;
      previous?.then(image=>image.close?.(),()=>{});
    }
    constructor(host) {
      this.canvas = document.createElement('canvas');
      this.canvas.style.cssText='position:absolute;z-index:2;pointer-events:none';
      this.ctx = this.canvas.getContext('2d',{alpha:true});
      this.marker=document.createElement('div');
      this.marker.style.cssText='position:absolute;left:50%;top:50%;pointer-events:none;z-index:3';
      this.orb=document.createElement('canvas');
      this.orb.style.cssText='position:absolute;left:50%;top:50%;transform:translate(-50%,-50%);width:270%;height:270%;pointer-events:none';
      this.orbCtx=this.orb.getContext('2d',{alpha:true});
      // Keep an unmasked, decoded fallback for a move between two pose draws.
      this.plain=document.createElement('span');
      this.plain.style.cssText=this.orb.style.cssText+';background:center/100% no-repeat url("data:image/png;base64,'+OwlData.ball+'")';
      this.marker.append(this.plain,this.orb);
      this.echo=document.createElement('div');
      this.echo.style.cssText='position:absolute;inset:0;pointer-events:none;background-size:400% 200%;background-repeat:no-repeat;background-image:url("data:image/png;base64,'+OwlData.echo+'")';
      this.echo.hidden=true;
      host.append(this.echo);
      this.lit(false);
      this.marker.hidden=true;
      const ring=color=>{
        const el=document.createElement('div');
        el.style.cssText='position:absolute;left:50%;top:50%;border-radius:50%;pointer-events:none;z-index:2;box-sizing:border-box;border:1.75px solid '+color+';box-shadow:0 0 0 1px #fff9,inset 0 0 0 1px #fff9';
        el.hidden=true;host.append(el);
        return el;
      };
      this.guide=ring('#f4445c');
      this.pulse=ring('#ffac2f');
      host.append(this.canvas,this.marker);
      this.ready=(sheet??=load()).then(image=>{
        this.image=image;
        if(!this.dead && this.last)this.draw(this.last,true);
      }).catch(()=>{this.canvas.hidden=true;});
    }
    lit(on){
      this.real=!!this.orbCtx&&on;
      this.masked=false;
      this.showSurface(false);
    }
    showSurface(useLive){
      if(this.orb.hidden===useLive)this.orb.hidden=!useLive;
      if(this.plain.hidden!==useLive)this.plain.hidden=useLive;
    }
    painted(s,masked){
      this.masked=masked;
      this.maskX=s.x+(s.hotX??s.tx)*this.pixels;
      this.maskY=s.y+(s.hotY??s.ty)*this.pixels;
      this.showSurface(true);
    }
    size(pixels,diameter=OwlRig.diameter(pixels)) {
      if(pixels===this.pixels && this.diameter===diameter && this.scale===devicePixelRatio)return;
      this.diameter=diameter;
      this.pixels=pixels;
      this.scale=devicePixelRatio;
      this.margin=Math.ceil(Math.max(12,pixels*.14));
      this.edge=pixels*1.5+this.margin*2;
      const n = Math.round(this.edge*Math.min(devicePixelRatio,2));
      this.canvas.width=this.canvas.height=n;
      this.canvas.style.width=this.canvas.style.height=this.edge+'px';
      this.canvas.style.top=this.canvas.style.left=-this.margin+'px';
      this.orb.width=this.orb.height=Math.ceil(2.7*diameter*Math.min(3,Math.max(2,devicePixelRatio*1.5)));
      this.marker.style.width=this.marker.style.height=diameter+'px';
      const size=diameter*1.81;
      this.guide.style.width=this.guide.style.height=size+'px';
      this.pulse.style.width=this.pulse.style.height=Math.max(33,pixels*.59)*.84+'px';
      this.prior=-1;
    }
    position(s){
      this.marker.hidden=!s.dot;
      const x=s.tx*this.pixels, y=s.ty*this.pixels;
      const base=y+OwlIso.cos*this.diameter*.5;
      const form='translate3d('+x+'px,'+base+'px,0) translate(-50%,-50%) scaleY('+OwlIso.sin+')';
      this.echo.hidden=!((s.showEcho??s.fx)!==false && s.echo>0 && !(s.hidden&1));
      if(!this.echo.hidden){
        const index=(Math.round(s.echoYaw*4/Math.PI)%8+8)%8;
        this.echo.style.backgroundPosition=((index%4)*100/3)+'% '+(index>>2)*100+'%';
        this.echo.style.opacity=.56*s.echo;
        this.echo.style.transform='translate3d('+(s.echoX-s.x-this.pixels*.75)+'px,'+(s.echoY-s.y-this.pixels*.75)+'px,0)';
      }
      if(s.dot){
        const hx=(s.hotX??s.tx)*this.pixels,hy=(s.hotY??s.ty)*this.pixels;
        const bx=hx+(s.ballX||0),by=hy+(s.ballY||0),k=this.real?0:(s.squash||0)*.52;
        if(this.real&&this.masked) {
          this.showSurface(Math.abs(s.x+hx-this.maskX)<.001 && Math.abs(s.y+hy-this.maskY)<.001);
        }
        const f=!this.real&&s.form, stretch=f?f[0]:0,shear=f?f[1]:0,w=f?1+f[3]:1;
        this.marker.style.transform='translate3d('+bx+'px,'+by+'px,0) translate(-50%,-50%) matrix('+
          (w*(1+k+stretch))+','+w*shear+','+w*shear+','+(w*(1-k-stretch))+',0,0)';
      }
      const guide=s.dot&&s.fx!==false&&(!this.real||s.hotX!==s.tx||s.hotY!==s.ty)&&s.guide;
      this.guide.hidden=!guide;
      if(guide){
        this.guide.style.transform=form+' scale('+(.8+.2*guide)+')';
        this.guide.style.opacity=.68*guide;
      }
      const pulse=s.fx!==false && s.pulse;
      this.pulse.hidden=!pulse;
      if(pulse){
        this.pulse.style.transform=form+' scale('+(1-.78*pulse*pulse)+')';
        this.pulse.style.opacity=pulse;
      }
      const anchored=OwlRig.strike(s.clip)||s.clip==='Flutter';
      this.canvas.style.transform=anchored?'translate3d('+x+'px,'+y+'px,0)':'';
    }
    draw(s,force=false,positioned=false) {
      if(!positioned)this.position(s);
      this.last=s;
      const show=s.fx!==false && !!s.actor;
      const frame=show?(s.rig?s.effect:OwlRig.effectIndex(s)):-1;
      if(!this.ctx || !this.image || frame<0 || !table.getUint8(frame*144+1)){
        this.canvas.hidden=true;
        this.prior=-1;
        return;
      }
      if(!force && frame===this.prior && s.tx===this.tx && s.ty===this.ty&&s.trail===this.trail)return;
      this.prior=frame;this.tx=s.tx;this.ty=s.ty;this.trail=s.trail;
      const ctx=this.ctx,n=this.canvas.width;
      const unit=n/this.edge*this.pixels;
      this.canvas.hidden=false;
      ctx.resetTransform();ctx.clearRect(0,0,n,n);
      for(let i=0;i<12;++i){
        const p=frame*144+i*12,opacity=table.getUint8(p+1);
        if(!opacity)break;
        const id=table.getUint8(p), anchored=id>=32;
        const mixed=anchored&&!OwlRig.strike(s.clip)&&s.clip!=='Flutter';
        let x=(mixed?s.tx:0)+table.getInt16(p+2,true)/1000;
        let y=(mixed?s.ty:0)+table.getInt16(p+4,true)/1000;
        const trail=s.trail||0;
        let w=unit*table.getUint16(p+6,true)/1000,angle=table.getInt16(p+10,true)/1000;
        if(trail&&!anchored){
          const right=Math.cos(trail),down=Math.sin(trail)*OwlIso.sin;
          y+=x*down;
          x*=right;
          if(id===21){w*=Math.hypot(right,down);angle+=Math.atan2(down,right);}
        }
        const h=unit*table.getUint16(p+8,true)/1000,c=Math.cos(angle),a=Math.sin(angle);
        ctx.setTransform(c,a,-a,c,n*.5+unit*x,n*.5+unit*y);
        ctx.globalAlpha=opacity/255;
        ctx.drawImage(this.image,(id&7)*96,((id&31)>>3)*96,96,96,-w*.5,-h*.5,w,h);
      }
    }
    destroy(){
      this.dead=true;this.last=null;
      this.canvas.remove();this.marker.remove();this.echo.remove();this.pulse.remove();this.guide.remove();
    }
  }
  globalThis.OwlSparks=Sparks;
})();
