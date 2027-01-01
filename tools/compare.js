// Feed the same offline trace to the Rust desktop controller and browser player.
'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const {execFileSync} = require('node:child_process');
require('../art/runtime/mesh.js');
require('../apps/browser/studio/kinematics.js');
require('../apps/browser/studio/pursuit.js');
require('../apps/browser/studio/animation.js');
const {Motion, Player, names, atlas, duration} = OwlRig;
const lines = [];
function row(t, kind = -1, x = 340, y = 500, size = 96) {
  lines.push([t, kind, x, y, size, 1440, 900]);
}
row(0,5);
for (let i=1; i<=80; i++) row(i/25);
for (let i=1; i<=270; i++) {
  const phase = i / 55;
  row(3.2+i/125, 0, 333 + 120*Math.sin(phase), 440 + 105*Math.cos(phase));
}
row(5.41,0,1240,515);
row(5.43,0,1380,466);
row(5.46,0,1390,416);
row(5.49,0,1390,403);
for (let i=0; i<17; i++) row(5.51+i*.04);
for (let i=0; i<15; ++i) {
  const t=6.3+i*.073;
  row(t,1,1355,555);
  row(t+.01,2,1355,555);
  row(t+.051);
}
row(7.5,1,1000,458);
row(7.55,0,1001,456);
row(7.59,0,1008,435);
for (let i=1; i<=110; ++i) row(7.59+i/50,0,995-i*3,440-i*.6);
row(10,2,665,375);
row(10.3,3,1210,680);
for (let i=1; i<25; i++) row(10.3+i*.04);
row(11.5,4,1254,63);
for (let i=1; i<=25; i++) row(11.5+i*.04);
for (let i=0; i<65; ++i) row(31.3+i*.04);
row(42);
row(43,5,1254,63);
row(43.120);
row(44);
row(49.6);
row(50, 10); row(50.15,11); row(50.27);
for (const [j,key] of [7,4,8,9,3,1].entries()){
  const time=51+j*1.6;
  row(time,key,400,400);
  for(let i=1;i<=35;i++)row(time+i*.04,i<3?0:-1,400+(i%3)*.65,400);
  if(key===1) row(time+1.5,2,400,400);
}
for (const size of [32,48,64,96,110,136,188,267,320]) {
  const t = lines.at(-1)[0] + 1;
  row(t, 1, 1400, 874, size);
  row(t+.089, 2, 1400, 874, size);
  row(t+.121, 0, 1040, 38, size);
}
for (const size of [32,96,192,320]){
  const t = lines.at(-1)[0] + 1;
  row(t,1,550,480,size);
  row(t+.09,-1,550,480,size);
  row(t+.09,0,555,480,size);
  for(let i=1;i<=27;++i)row(t+.09+i*.009,0,555+i*.75,480,size);
  row(t+.44,2,576,480,size);
  for(let i=1;i<=34;++i)row(t+.44+i/120,-1,576,480,size);
  for(let j=0;j<4;++j){
    const start=t+1+j;
    row(start,4,570,480,size);
    row(start+.09+j*.12,-1,570,480,size);
    row(start+.09+j*.12,7,570,480,size);
    for(let i=1;i<=11;++i)row(start+.09+j*.12+i*.04,-1,570,480,size);
  }
}
// Distinct single orders, an early reversal and a screen-length sprint.
// There must be a complete arrival even with no events between commands.
const base = lines.at(-1)[0] + 1;
row(base,0,100,620,64);
for(let i=1;i<=320;i++)row(base+i/120,-1,100,620,64);
row(base+3,0,1375,368,64);
for(let i=1;i<=350;i++)row(base+3+i/120,-1,1375,368,64);
row(base+6,3,200,430,64);
for(let i=1;i<=198;i++)row(base+6+i/60,-1,200,430,64);
row(base+10,0,950,138,128);
for(let i=1;i<=120;i++)row(base+10+i/120,i===54?0:-1,120,742,128);
for(let i=1;i<=192;i++)row(base+11+i/120,-1,120,742,128);
row(base+14,-2);
row(base+14.02,3,1210,350,128);
for(let i=1;i<=180;i++)row(base+14.02+i/72,0,320+i*.075,582-60*Math.sin(i/15),128);
row(base+17,-3);
for(let i=0;i<=200;i++)row(base+17.01+i/80,i===0?0:-1,411,610,128);
const extra=lines.at(-1)[0]+1;
row(extra,5,411,610,128);
for(let i=1;i<=550;i++)row(extra+i/25,-1,411,610,128);
for(let i=0;i<320;i++)row(extra+23+i/60,i<172?(i<70||i>=124?4:7):-1,411,610,128);
row(extra+29,-4,411,610,128);
for(let i=1;i<138;i++)row(extra+29+i/50,i===51?-4:-1,371,592,128);
row(extra+32,-5,411,610,128);
for(let i=1;i<148;i++)row(extra+32+i/50,-1,411,610,128);
// A burst at the same target must keep its original travel clock.
for(const dx of [92, 475]){
  const t=lines.at(-1)[0]+1;
  row(t,5,1040,480,96);
  for(let i=1;i<=88;i++)row(t+i/30,-1,1040,480,96);
  for(let i=0;i<132;i++){
    const when=t+3+i/240;
    const k=i===40?3:(i<40&&i%8===0)?1:(i<40&&i%8===1)?2:-1;
    row(when,k,1040-dx,480,96);
  }
}
// Scrub interrupted shape changes, independent diameters and fresh typing
// after moving back to the ball. Also compare the skinned eyes on line wrap.
for(const [size,diameter] of [[113,19],[288,18],[32,64],[320,8]]){
  const t=lines.at(-1)[0]+1;
  row(t,-3,620,470,size);row(t+.01,-8,diameter,0,size);row(t+.02,0,620,470,size);
  for(let i=0;i<45;i++)row(t+.05+i/90,-7,(i*7)%11,0,size);
  row(t+.61,-7,0,0,size);
  row(t+.94,1,620,470,size);row(t+.95,2,620,470,size);
  for(let i=1;i<=27;i++)row(t+.95+i/60,-1,620,470,size);
  row(t+1.5,3,620,470,size);
  for(let i=1;i<=27;i++)row(t+1.5+i/60,-1,620,470,size);
  for(let j=0;j<2;j++){
    const a=t+2+2*j;
    row(a,-6,620,470,size);
    for(let i=1;i<=30;i++)row(a+i/60,-1,620,470,size);
    row(a+.55,-6,698,470,size);row(a+.61,-6,546,492,size);
    for(let i=1;i<=25;i++)row(a+.61+i/60,-1,620,470,size);
    row(a+1.12,-5,620,470,size);row(a+1.13,0,776,442,size);
    for(let i=1;i<=38;i++)row(a+1.13+i/60,-1,776,442,size);
  }
}
const result = execFileSync('cargo',['run','--quiet','--example','trace'],{
  input:lines.map(v => v.join(' ')).join('\n') + '\n',encoding:'utf8',maxBuffer:48*1024*1024
}).trim().split('\n').map(s=>JSON.parse(s));
assert.equal(result.length,lines.length);
const m = new Motion(), player = new Player(), seen = new Set();
let worst=0;
function near(actual, expected, tolerance, i) {
  const err = Math.abs(expected-actual);
  worst = Math.max(worst, err);
  assert(err < tolerance, 'Step ' + i + ': ' + actual + ' != ' + expected);
}
for (const [i,[t,kind,x,y,size,w,h]] of lines.entries()) {
  if(kind===-2||kind===-3)m.commands=kind===-2;
  if(kind===-4)m.reserveText([x-82,y-37,x+354,y+154]);
  else if(kind===-5)m.reserveText(null);
  else if(kind===-6){ m.reserveText([x-82,y-37,x+354,y+154],x,y,t);m.noteTyping(t); }
  else if(kind===-7)m.cursorShape(x,t);
  else if(kind===-8)m.ballDiameter=x;
  if (kind >= 0) m.input(kind,x,y,t);
  const s = m.sample(t,size,w,h);
  const [left, top, next, frame, clip, side, below, view, expected,actor,effect,target] = result[i];
  const pose = player.sample(s,t);
  seen.add(s.clip);
  assert.equal(s.hidden,result[i][25],'reserved area '+i);
  assert.equal(s.clip,names[clip], 'clip at ' + i);
  assert.equal(s.side,side); assert.equal(s.below,below);
  assert.equal(s.actor,actor);
  assert.equal(OwlRig.effectIndex(s),effect,'effect at '+i);
  near(s.ballX,result[i][26][0],.000003,i); near(s.ballY,result[i][26][1],.000003,i);
  near(s.squash,result[i][26][2],.000003,i);
  near(s.heading,result[i][27],.000003,i);
  for(let n=0;n<4;n++)near(s.spin[n],result[i][29][n],.000003,i+' spin '+n);
  near(s.radius*size,result[i][30],.000003,i+' radius');
  for(let n=0;n<4;n++)near(s.form[n],result[i][32][n],.000003,i+' fluid '+n);
  const echo=result[i][31];
  near(s.opacity,echo[0],.000003,i+' opacity');
  near(s.echo,echo[3],.000003,i+' fade');
  if(s.echo>0){
    near(s.echoX,echo[1],.00012,i+' echo X');near(s.echoY,echo[2],.00012,i+' echo Y');
    near(s.echoYaw,echo[4],.000003,i+' bearing');
  }
  assert.equal(s.coasting,result[i][28],'coasting '+i);
  near(s.tx,target[0],.000003,i);near(s.ty,target[1],.000003,i);
  assert.equal(Number(s.advance), result[i][15], 'position clock '+i);
  near(s.guide,result[i][16],.000003,i);
  near(s.pulse,result[i][17],.000003,i);
  near(s.trail,result[i][18],.000003,i);
  near(m.hotX,result[i][19],.000003,i); near(m.hotY,result[i][20],.000003,i);
  near(m.x,result[i][21],.000003,i); near(m.y,result[i][22],.000003,i);
  assert.equal(atlas(s),frame, 'atlas at ' + i);
  near(s.x,left,.0003,i);near(s.y,top,.0003,i);near(s.next,next,.00001,i);
  for (let j=0; j<4; ++j) near(player.camera[j],view[j],.00001,i);
  for (let j=0; j<pose.length; ++j) near(pose[j],expected[j],.00001,i+' '+s.clip+' '+j);
}
// Airborne loops are available only in the manual animation inspector.
assert.deepEqual(names.filter(name=>!seen.has(name)),['Hop','Glide']);
const bytes = fs.readFileSync('art/runtime/assets/motion.bin');
for (const [name,start,count,loop] of OwlData.tracks) {
  near(duration(name)*OwlData.fps, count, 1e-12, name);
  for (const side of [-1,1]) {
    for (let i=0; i<=count; ++i) {
      const pose = player.sample({clip:name,age:i/OwlData.fps,side,heading:0,below:false},100+i,0,0,true);
      const f = start+(side===1?OwlData.half:0)+(i===count&&loop?0:i);
      for (let j=0; j<pose.length; ++j) near(pose[j],bytes.readFloatLE((f*pose.length+j)*4),.00001,i);
    }
  }
}
console.log('PASS:',lines.length,'shared desktop / browser states,',seen.size,'actions,',OwlData.half*2,'poses. Max delta',worst);
