(async () => {
  const sheet = new URLSearchParams(location.search).get('sheet') || 'sizes';
  const holder = document.createElement('div'), gpu = OwlViewport(holder);
  const labels = {expressions:'CLOSE UPS   /   EXPRESSIONS', actions:'FLIGHT LOG   /   MOTIONS', sizes:'ACTUAL SIZE   /   CSS PIXELS', angles:'TURNAROUND   /   8 VIEWS'};
  document.body.dataset.sheet = sheet;
  document.getElementById('label').textContent = labels[sheet];
  await gpu.ready;
  if (gpu.mode !== 'WebGL2') throw Error('WebGL2 required for runtime capture');
  function row(night = false) {
    const main = document.createElement('main');
    if (night) main.className = 'night';
    document.body.append(main);
    return main;
  }
  // Capture an actual pull from the same controller used by the extension.
  // A static Hold pose lacks the trailing stride and the sideways lean.
  function towSample(size,diameter){
    const motion=new OwlRig.Motion();
    motion.ballDiameter=diameter;
    motion.input(5,820,460,0);
    motion.sample(0,size,1440,900);
    motion.input(1,820,460,.1);
    let sample=motion.sample(.1,size,1440,900);
    for(let i=1;i<=48;i++){
      const t=i/120;
      motion.input(0,820-700*t,460+310*t,.1+t);
      sample=motion.sample(.1+t,size,1440,900);
    }
    if(sample.clip!=='Hold'||sample.pull<.9)throw Error('Missing tug in drag capture');
    sample.dot=sample.fx=true;
    return sample;
  }
  function draw(main, size, label, name, phase, yaw = -45, pitch = .49, actor = -1) {
    const fig = document.createElement('figure'), box = document.createElement('div');
    const out = document.createElement('canvas'), cap = document.createElement('figcaption');
    const res = Math.round(1.5 * size);
    out.width = out.height = res;
    const diameter=sheet==='sizes' ? ({113:19,139:24}[size]||Math.round(OwlRig.diameter(size))) : OwlRig.diameter(size);
    gpu.size(size,diameter);
    const marker=sheet!=='angles', side=sheet==='sizes'||OwlRig.strike(name)?actor:-1;
    const s=name==='Hold'?towSample(size,diameter):OwlRig.targetOffset({clip:name, age:OwlRig.duration(name)*phase, heading:yaw*Math.PI/180,
      side, actor, radius:diameter*.5/size, below:false, vx:.55*actor, vy:-.56, bodyX:0, dot:marker, fx:marker});
    if(name==='Tug'){
      OwlRig.tug(s,phase,size);OwlRig.targetOffset(s);
    }
    if(OwlRig.rolling(name))s.ty=.654;
    gpu.draw(s,0,s.heading,marker?OwlIso.pitch:pitch,true);
    const ctx = out.getContext('2d');
    ctx.imageSmoothingQuality = 'high';
    ctx.drawImage(gpu.canvas,0,0,res,res);
    const fx=gpu.effects;
    if(!fx.canvas.hidden){
      const offset=OwlRig.strike(name)||name==='Flutter'?size:0;
      ctx.drawImage(fx.canvas,s.tx*offset-fx.margin,s.ty*offset-fx.margin,fx.edge,fx.edge);
    }
    if(marker) {
      const d=2.7*diameter;
      ctx.drawImage(fx.orb,res*.5+s.tx*size+(s.ballX||0)-d*.5,res*.5+s.ty*size+(s.ballY||0)-d*.5,d,d);
    }
    const px = ctx.getImageData(0,0,res,res).data;
    let opaque = 0;
    for (let i=3; i<px.length; i+=4) if (px[i] > 170) opaque++;
    if (opaque < res * res * .035) throw Error('Empty frame ' + name);
    box.className = 'box'; box.append(out);
    cap.textContent = label;
    if(sheet==='sizes'){
      const ball=document.createElement('small');
      ball.textContent=diameter+' px ball';
      cap.append(ball);
    }
    fig.append(box,cap); main.append(fig);
  }
  if (sheet === 'expressions') {
    // Reframe the real GPU geometry around its animated head joint.
    const main=row(), size=720, r=size*1.5;
    gpu.size(size);
    const faces=[
      ['Curiosity','Tilt',.42,-20,-1,0],
      ['Left wink','Tap',.46,-18,1,8],
      ['Right wink','Tap',.46,12,-1,2],
      ['Delight','Tap',.67,-12,1,10],
      ['Surprise','Stumble',.16,-21,1,16],
      ['Brace!','Stumble',.39,4,-1,36],
      ['A little yawn','Sleep',.36,-16,-1,17],
      ['Sweet dreams','Sleep',1,-10,-1,5],
    ];
    for (const [label,clip,f,deg,actor,mask] of faces){
      const fig=document.createElement('figure'), out=document.createElement('canvas'),cap=document.createElement('figcaption');
      out.width=316;out.height=310;
      const s=OwlRig.targetOffset({clip,age:OwlRig.duration(clip)*f,heading:0,side:-1,actor,below:false,vx:0,vy:0,bodyX:0});
      gpu.draw(s,0,deg*Math.PI/180,.06,true);
      const player=gpu.gpu.player, q=player.solver;
      if(player.pose[1]!==mask) throw Error(label+' - unexpected expression '+player.pose[1]);
      const p=q.at(OwlData.head,.006,.178,.128);
      p.z-=.064;
      const center=q.camera(p), span=size;
      const ctx=out.getContext('2d');
      ctx.drawImage(gpu.canvas,out.width/2-r*.5-center.x*span,out.height/2-r*.5+center.y*span,r,r);
      cap.textContent=label;fig.append(out,cap);main.append(fig);
    }
  } else if (sheet === 'actions') {
    const main = row();
    const poses = [
      ['At rest','Rest',.2], ['Curious','Tilt',.42,-27], ['Walk','Walk',.26,-48], ['Run','Run',.22,-61,.57],
      ['Left kick','Kick',.29,58,.16,1], ['Right kick','Kick',.29,-58,.16], ['Left tap','Tap',.29,45,.12,1], ['Right tap','Tap',.32,-45,.12],
      ['Towed along','Hold',.36,-29,.12], ['Middle click','Flutter',.32], ['Slide','Slide',.41,-68], ['Off balance','Stumble',.22,-23],
      ['Lie down','Curl',.61,9,.34,1], ['Roll left','Roll',.06,-9,.34], ['Roll right','Roll',.11,9,.34,1], ['Get up','Rise',.58,9,.34,1],
      ['Shuffle','Shuffle',.35,-31], ['Preen','Preen',.4,-38], ['Peek','Peek',.45,-25], ['Stretch','Stretch',.44,12],
      ['Touchdown','Land',.34,-15], ['Blink','Watch',.107,18], ['Sleep','Sleep',1,-5,.31], ['Wake','Wake',.53,35,.44,1],
      ['Heading north','Run',.34,180,.665], ['Warp','Blink',.586,45,.615,1],
      ['Looking up','Glance',.58,-45,.49], ['My marble!','Tug',.41,-45,.23]
    ];
    for (const pose of poses) draw(main,208,...pose);
  } else if (sheet === 'angles') {
    const main = row();
    for (const yaw of [0,-45,-90,-135,180,135,90,45]) draw(main,210,yaw + '°','Rest',0,yaw,0);
  } else {
    for (const night of [false,true]) {
      const main = row(night);
      for (const n of [32,48,64,96,113,139,192]) draw(main,n,n + ' px','Rest',0,night ? 45 : -45,.49,night ? 1 : -1);
    }
  }
  document.body.dataset.result = 'passed';
  gpu.destroy();
})();
