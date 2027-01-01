// Compare the shipping Wasm, native Rust and archived desktop input reel.
'use strict';
const fs = require('node:fs');
const {execFileSync} = require('node:child_process');
const assert = require('node:assert/strict');
require('../../web/model.js');
globalThis.document={};
globalThis.OwlBinary=fs.readFileSync('web/engine.wasm');
require('../../web/runtime.js');
const logs=[],gold=new Map();
function row(t,kind=-1,x=900,y=540,size=139,w=1920,h=1080) {
  logs.push([t,kind,x,y,size,w,h]);
}
function begin(size,diameter,x=900,y=540){
  row(0,diameter*100+5,x,y,size);
}
// The fixture is synthetic. Use a fresh cross-renderer comparison when available.
const report='reports/0.9.0/gesture-comparison.csv';
const saved=fs.existsSync(report)?report:'tools/browser/desktop-replay.csv';
{
  const input=fs.readFileSync(saved,'utf8').trim().split('\n').slice(1);
  assert.equal(input.length,840,'Incomplete desktop replay');
  for(const record of input) {
    const [chapter,frame,ms,kind,x,y,cx,cy,cell,face,act]=record.split(',').map(Number);
    if(frame===0)begin(139,22);
    if(frame>0 || chapter===4)row(ms*.001,frame===0?-1:kind,x,y);
    gold.set(logs.length-1,{cx,cy,cell,face,act,chapter});
  }
}
for(const [size,diameter] of [[32,8],[48,14],[64,17],[96,18],[139,19],[320,64],[32,64],[320,8]]){
  const emit=(t,k,x,y)=>row(t,k,x,y,size);
  begin(size,diameter);
  for(let i=1;i<=580;i++)emit(i*.04);
  emit(23.3,0,903,540);
  for(let i=1;i<=85;i++)emit(23.3+i*.036);
  for(const t of [27,27.28,27.55]){emit(t,1);emit(t+.04,2);}
  for(let i=1;i<=64;i++)emit(27.6+i*.04);
  emit(31,1);
  for(let i=1;i<=75;i++)emit(31+i*.014,0,900-9*i,540+Math.round(Math.sin(i*.08)*58));
  emit(32.06,2,225,524);
  for(let i=1;i<=90;i++)emit(32.06+i*.04);
  for(let i=0;i<115;i++)emit(36+i*.04,i%11===0?(i<52?4:7):-1,225,524);
  for(let i=0;i<40;i++)emit(41+i*.03,-7,i%11,0);
  emit(43,3,1024,728);emit(43.11,-11,1024,728);
  for(let i=1;i<=26;i++)emit(43.11+i*.04);
  emit(44.3,-12);
  emit(44.32,1,1024,728);emit(44.33,-10);emit(44.51,0,354,565);emit(44.67,2,354,565);
  for(let i=1;i<23;i++)emit(44.67+i*.04);
  emit(45.65,0,366,566);emit(45.69,-6,350,450);
  for(let i=1;i<42;i++)emit(45.69+i*.04,i===20?-6:-1,429,485);
  emit(47.6,-5);emit(47.75,-2);emit(47.76,0,1670,100);
  emit(48,3,1670,100);
  for(let i=1;i<=35;i++)emit(48+i*.04);
  emit(50,-3);emit(50.2,0,3,20);
  for(let i=1;i<=122;i++)emit(50.2+i*.024);
  emit(54,-13,1);emit(54.1,-9,0,0);
  for(let i=1;i<=98;i++)emit(54.1+i*.24);
}

async function check(){
  const engine=await OwlEngine.load();
  const native=execFileSync('cargo',['run','--locked','--quiet','--release','-p','sovushka','--example','trace','--','--live'],{
    encoding:'utf8',input:logs.map(r=>r.join(' ')).join('\n')+'\n',maxBuffer:110*1024*1024
  }).trimEnd().split('\n');
  assert.equal(native.length,logs.length);
  const m=new OwlEngine.Motion();
  const seen=new Set(),mask=new Set();
  let worst=0,body=0,comparisons=0,worstAt='',poses=0;
  function near(x,y,eps,i,name){
    const err=Math.abs(x-y);
    if(err>worst){worst=err;worstAt=i+' '+name;}
    ++comparisons;
    if(!(err<eps))throw Error('Row '+i+' '+name+': '+x+' vs '+y+' (error '+err+')');
  }
  for(const [i,[t,kind,x,y,size,w,h]] of logs.entries()){
    if(kind>=100){
      m.hideMarble=m.commands=false;m.reactions=m.stories=true;m.size=size;m.ballDiameter=Math.floor(kind/100);
      m.reset();
    }
    if(kind>=0)m.input(kind%100,x,y,t);
    if(kind===-2||kind===-3)m.commands=kind===-2;
    if(kind===-5)m.reserveText(null);
    if(kind===-6){m.reserveText([x-82,y-37,x+354,y+154],x,y,t);m.noteTyping(t);}
    if(kind===-7)m.cursorShape(x,t);
    if(kind===-8)m.ballDiameter=x;
    if(kind===-9){m.reactions=!!x;m.stories=!!y;}
    if(kind===-10)m.textPress();
    if(kind===-11)m.popup({left:x,right:x+224,top:y,bottom:y+224},t);
    if(kind===-12)m.popup(null,t);
    if(kind===-13)m.hideMarble=!!x;
    const s=m.sample(t,size,w,h),pose=m.solve(),ref=JSON.parse(native[i]);
    if(s.act)seen.add(s.act);
    mask.add(pose[1]);
    const scalar=[s.x,s.y,s.next,s.cell,OwlRig.names.indexOf(s.clip),s.side,s.actor,s.effect,s.hidden,
      s.performance,s.reading,s.pillow,s.cuddle,m.hotX,m.hotY,m.x,m.y,s.squash,s.ballX,s.ballY];
    for(let n=0;n<scalar.length;n++){
      if(n>=3&&n<17)assert.equal(scalar[n],ref[n],'Row '+i+' field '+n+' '+s.clip);
      else near(scalar[n],ref[n],.00012,i,'field '+n);
    }
    for(const [a,b] of [s.spin,s.form,m.camera,pose].entries()){
      assert.equal(b.length,ref[20+a].length);
      for(let j=0;j<b.length;j++)near(b[j],ref[20+a][j],.00012,i,'vector '+a+' component '+j);
    }
    if(gold.has(i)){
      const g=gold.get(i);
      assert.equal(s.cell,g.cell,'Desktop cell at '+i);
      assert.equal(s.performance,g.act,'Desktop act at '+i);
      assert.equal(pose[1],g.face,'Desktop face at '+i);
      body=Math.max(body,Math.hypot(s.x+.75*size-g.cx,s.y+.75*size-g.cy));
      ++poses;
    }
  }
  assert.equal(seen.size,6);
  assert.ok([...mask].some(n=>n&512)&&[...mask].some(n=>n&256));
  assert.ok(body<.002,body);
  const memory=engine.memory.buffer;
  const before=m.sample(100,139,1450,900).next;
  assert.equal(before,-1);
  for(let i=0;i<24000;i++){
    const t=101+i*.001;
    m.input(0,920+Math.sin(t*2)*272,400+Math.cos(t*2)*131,t);
    if(i%8===0){m.sample(t,139,1450,900);if(i%40===0)m.solve();}
  }
  assert.equal(engine.memory.buffer,memory);
  console.log('PASS',logs.length,'Wasm vs native frames,',seen.size,'acts,',comparisons,
    'numeric comparisons. Max delta',worst,'at',worstAt);
  console.log('PASS',poses,'desktop replay frames. Max center displacement',body,'CSS px');
  console.log('PASS fixed',memory.byteLength,'byte memory across 24000 pointer updates.');
}
check().catch(error=>{console.error(error);process.exitCode=1;});
