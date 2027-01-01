// Record the actual extension Settings view in a disposable browser. Only its
// local clock is stepped. No desktop capture, page content or user profile.
import {spawn} from 'node:child_process';
import {once} from 'node:events';
import {mkdir,rename,rm,writeFile} from 'node:fs/promises';
import assert from 'node:assert/strict';
import {launch,unpack} from './chromium.mjs';

const width=1056,height=792,scale=1.5,rate=25;
const scenes=[
  ['Proud',92,39], ['Whew',124,50], ['Stalk',80,25],
  ['Grumble',86,37], ['Hello',96,42], ['Letter',164,63]
];
const frames=scenes.reduce((n,[,length])=>n+length+6,0)+2;
const {dir,project,ext}=await unpack();
const clip=dir+'/browser.mp4';
const output='work/browser-film';
let browser,encoder;
try {
  await mkdir(output,{recursive:true});
  browser=await launch({extension:project});
  const tab=await browser.tab(ext+'/options.html',{width,height,scale});
  const run=code=>tab.evaluate(code);
  await tab.until(()=>run("!!document.querySelector('#sizeNumber')"));
  await run("chrome.storage.local.set({size:139,ballSize:19,clickToMove:false,pinpoint:true})");
  await tab.until(()=>run("document.querySelector('#sizeNumber').value==='139'"));
  await run("Promise.all([document.fonts.ready,OwlEngine.load()]).then(()=>true)");
  // Prevent a slow capture host from advancing the rehearsal past a key pose.
  // The driver dispatches the same timers and RAF callbacks as the panel.
  await run(`(()=>{
    let clock=1000,serial=0;
    const queue=new Map(),raf=new Map();
    performance.now=()=>clock;
    window.setTimeout=(fn,ms=0)=>{queue.set(++serial,[clock+ms,fn]);return serial;};
    window.clearTimeout=id=>queue.delete(id);
    window.requestAnimationFrame=fn=>{raf.set(++serial,fn);return serial;};
    window.cancelAnimationFrame=id=>raf.delete(id);
    window.next=()=>document.getElementById('nextAct').click();
    window.step=frame=>{
      clock=1000+frame*40;
      for(const [id,[due,fn]] of [...queue])if(due<=clock){queue.delete(id);fn();}
      for(const [id,fn] of [...raf]){raf.delete(id);fn(clock);}
      const scene=document.getElementById('snowfield');
      return [scene.dataset.act,scene.dataset.renderer];
    };
    next();
  })()`);
  await tab.until(()=>run("document.getElementById('snowfield').dataset.active==='true'"));
  encoder=spawn('work/rig/movie',[clip,width*scale,rate,frames,height*scale].map(String),
    {stdio:['pipe','inherit','inherit'],env:{...process.env,OWL_PNG_STREAM:'1'}});
  const done=once(encoder,'exit');
  let error;
  encoder.stdin.on('error',e=>{error=e;});
  let frame=0;
  for(const [index,[act,length,poster]] of scenes.entries()){
    if(index){
      await run('step('+frame+')');
      if(index===3)await run("document.getElementById('behavior').click();document.activeElement.blur()");
      await run('next()');
    }
    for(let i=0;i<length+6+(index===5?2:0);i++,frame++){
      const [name,mode]=await run('step('+frame+')');
      if(i<length)assert.equal(name,act,act+' at frame '+frame);
      assert.equal(mode,'WebGL2');
      assert.deepEqual(tab.errors,[]);
      if(error)throw error;
      const shot=await tab.send('Page.captureScreenshot',{format:'png',fromSurface:true,captureBeyondViewport:false});
      const png=Buffer.from(shot.data,'base64');
      assert.equal(png.readUInt32BE(16),width*scale);
      assert.equal(png.readUInt32BE(20),height*scale);
      if(i===poster)await writeFile(output+'/'+act+'.png',png);
      const header=Buffer.alloc(4);
      header.writeUInt32LE(png.length,0);
      encoder.stdin.write(header);
      if(!encoder.stdin.write(png))await once(encoder.stdin,'drain');
    }
    console.log('Captured',act,frame,'of',frames);
  }
  encoder.stdin.end();
  assert.equal((await done)[0],0);
  assert.equal(frame,frames);
  await rename(clip,'dist/Sovushka-Browser.mp4');
}finally{
  if(encoder?.exitCode===null)encoder.kill();
  await browser?.close();
  await rm(dir,{recursive:true,force:true});
}
