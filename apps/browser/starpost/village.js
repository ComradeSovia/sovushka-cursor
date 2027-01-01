// Deterministic postcard layers. Keep the sky and winter forest off the pose clock.
(() => {
  'use strict';
  const $=id=>document.getElementById(id);
  let seed=127;
  const random=()=>{seed=(Math.imul(seed,1664525)+1013904223)>>>0;return seed/4294967296;};
  const fixed=x=>Math.round(x*100)/100;
  const svg=(host,tag,properties)=>{
    const node=document.createElementNS('http://www.w3.org/2000/svg',tag);
    for(const key in properties)node.setAttribute(key,properties[key]);
    host.append(node);return node;
  };
  const stars=$('constellations');
  for(let i=0;i<298;i++){
    const x=fixed(1600*random()), y=fixed(391*random());
    const alpha=fixed((.24+.74*random())*(1-Math.max(0,(y-205)/271)));
    const big=i<32 && (x>404||y>143);
    if(big){
      const size=fixed(.30+random()*.62);
      svg(stars,'use',{href:'#spark',transform:'translate('+x+' '+y+') scale('+size+')',opacity:alpha,fill:i%4?'#fff9e2':'#ffe6b4'});
    }else svg(stars,'circle',{cx:x,cy:y,r:fixed(.47+1.4*random()),opacity:alpha,fill:'#fff9f4'});
  }
  for(const [id,count,base,dy,paint] of [
    ['farWood',191,505,31,['#617ba6','#768eb5','#839bbf']],
    ['closeWood',154,539,30,['#435e88','#536994','#5976a0']]
  ]){
    const target=$(id);
    for(let i=0;i<count;i++){
      const x=1600*(i+random())/count;
      const y=base+Math.cos((x-725)*.0057)*dy;
      const h=(.21+.85*random())*(id==='closeWood'?.91:.84);
      svg(target,'use',{href:'#thorn',fill:paint[i%3],transform:'translate('+fixed(x)+' '+fixed(y)+') scale('+fixed(h*(.5+.45*random()))+' '+fixed(h)+')'});
    }
  }
  const flakes=$('flakes');
  for(let i=0;i<46;i++){
    const f=document.createElement('i'), d=1.2+random()*3.8;
    f.style.cssText='left:'+fixed(random()*102)+'%;width:'+d+'px;height:'+d+'px;opacity:'+fixed(.18+random()*.56)+';animation-duration:'+fixed(26-d*3)+'s;animation-delay:-'+fixed(random()*27)+'s';
    flakes.append(f);
  }
  for(let i=0;i<146;i++){
    const x=fixed(random()*1600),y=fixed(553+random()*403);
    svg($('powder'),'ellipse',{cx:x,cy:y,rx:fixed(.55+random()*3.3),ry:fixed(.5+random()*1.8),fill:i%5?'#fff':'#86a5c9',opacity:fixed(.23+random()*.72)});
  }
  for(let i=0;i<17;i++){
    const t=i/16,px=291+432*t,py=551+146*t;
    const dx=Math.cos(t*7.7)*70+(i%2?-1:1)*9;
    const deg=-54+16*Math.sin(7*t);
    const p=svg($('footprints'),'g',{transform:'translate('+fixed(px+dx)+' '+fixed(py)+') rotate('+fixed(deg)+') scale('+fixed(.38+t*.68)+')'});
    svg(p,'ellipse',{rx:7,ry:11,fill:'#849ec7',opacity:.29});
    svg(p,'ellipse',{cx:-2,cy:1,rx:6.5,ry:11,fill:'#fdfcff',opacity:.58});
  }
  const rain=$('dust');
  const g=rain.getContext('2d');
  const TAU=Math.PI*2;
  const spark=(x,y,r,angle,paint,opacity)=>{
    if(r<=0||opacity<=0)return;
    g.save();g.translate(x,y);g.rotate(angle);g.scale(r,r);
    g.globalAlpha=opacity;g.fillStyle=paint;
    g.strokeStyle='#c77743';g.lineWidth=.09;g.lineJoin='round';
    g.beginPath();
    for(let i=0;i<10;i++){
      const a=i/10*TAU-Math.PI/2,b=i%2?.51:1;
      g.lineTo(Math.cos(a)*b,Math.sin(a)*b);
    }
    g.closePath();g.stroke();g.fill();
    g.beginPath();g.arc(-.16,-.28,.13,0,TAU);g.fillStyle='white';g.fill();
    g.restore();
  };
  const heart=(x,y,size,angle,opacity)=>{
    g.save();g.translate(x,y);g.rotate(angle);g.scale(size,size);
    g.globalAlpha=opacity;
    g.fillStyle='#ff696f';g.strokeStyle='#c13e5f';g.lineWidth=.07;
    g.beginPath();g.moveTo(0,.93);g.bezierCurveTo(-2,-.26,-.59,-1.47,0,-.55);
    g.bezierCurveTo(.59,-1.47,2,-.26,0,.93);g.fill();g.stroke();
    g.beginPath();g.arc(-.44,-.38,.14,0,TAU);g.fillStyle='#fff0d6';g.fill();
    g.restore();
  };
  const dots=new Array(48).fill(0).map(()=>({at:-10}));
  let tick=0;
  const shine=(x,y,t,kind,unit)=>{
    for(let i=0;i<12;i++){
      const p=dots[tick++%dots.length],a=TAU*(i+.33)/12;
      p.x=x;p.y=y;p.at=t;p.kind=kind;p.unit=unit;
      p.vx=Math.cos(a)*(.22+.39*random());
      p.vy=Math.sin(a)*.37-.24;
      p.radius=.018+random()*.026;
    }
  };
  function render(t,width,height,unit,head,story,age,trace){
    g.clearRect(0,0,width,height);
    if(trace.length>1){
      g.lineWidth=2.2;g.lineCap='round';
      let last=trace[0];
      for(const q of trace){
        g.strokeStyle='rgba(255,195,99,'+Math.max(0,.97-(t-q.at)*1.62)+')';
        g.beginPath();g.moveTo(last.x,last.y);g.lineTo(q.x,q.y);g.stroke();
        last=q;
      }
    }
    const [hx,hy]=head;
    if(story==='Dizzy'&&age>.92&&age<3.36){
      const k=Math.min(1,(age-.92)*5,(3.36-age)*4);
      const cy=hy-unit*.34;
      g.strokeStyle='rgba(226,147,73,'+(.66*k)+')';g.lineWidth=1.6;
      g.beginPath();g.ellipse(hx,cy,unit*.31,unit*.052,-.15,0,TAU);g.stroke();
      for(let i=0;i<5;i++){
        const a=t*3.67+i*TAU/5,x=hx+Math.cos(a)*unit*.31;
        const y=cy+Math.sin(a)*unit*.052-Math.cos(a)*unit*.045;
        spark(x,y,unit*(.035+.015*Math.sin(a))*k,t*4+i,'#ffda67',k);
      }
    }
    if(story==='Nuzzle'||story==='Comfort'){
      for(let i=0;i<7;i++){
        const q=(age-.14-i*.225)/.84;
        if(q<=0||q>=1)continue;
        const x=hx+(i%2?1:-1)*unit*(.333+.106*q+.041*Math.sin(i+q*7));
        const y=hy-unit*(.016+.327*q);
        heart(x,y,unit*.052*Math.sin(Math.PI*q)**.62,Math.sin(t*7+i)*.3,1-q*q);
      }
    }
    for(const p of dots){
      const q=t-p.at;
      if(q>1||q<0)continue;
      const x=p.x+p.vx*p.unit*q,y=p.y+p.unit*(p.vy*q+.37*q*q);
      spark(x,y,p.unit*p.radius*(1-q*q),q*6,p.kind?'#ffe280':'#ffb876',1-q*q);
    }
  }
  function resize(w,h){
    const scale=Math.min(2,devicePixelRatio);
    rain.width=Math.round(w*scale);rain.height=Math.round(h*scale);
    g.setTransform(scale,0,0,scale,0,0);
  }
  function send(n){
    const node=document.createElement('i'),root=$('skyStars');
    node.style.left=(29+(n*17)%38)+'%';
    node.style.top=(5+(n*31)%23)+'%';
    root.append(node);
    if(root.children.length>24)root.firstElementChild.remove();
    document.body.classList.toggle('delivered',n>=3);
  }
  globalThis.Village={resize,render,shine,send};
})();
