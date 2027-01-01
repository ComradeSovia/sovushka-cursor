// Export the local scene using an isolated, disposable headless browser.
// No open browser, system pointer, profile or display capture is used.
import {spawn} from 'node:child_process';
import {once} from 'node:events';
import {mkdtempSync,openSync,closeSync,renameSync,rmSync,writeFileSync} from 'node:fs';
import {resolve,join} from 'node:path';
import {pathToFileURL} from 'node:url';
import {setTimeout as delay} from 'node:timers/promises';

const width=1280,height=828,rate=25,frames=675;
const tmp=mkdtempSync(resolve('work/post/export-'));
const log=openSync('work/post/capture.log','w');
const binary=process.env.BROWSER_BIN || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const browser=spawn(binary,[
  '--headless','--disable-background-networking','--disable-sync','--no-first-run',
  '--no-default-browser-check','--disable-extensions','--remote-debugging-pipe',
  '--user-data-dir='+join(tmp,'profile'),'--window-size='+width+','+height,
  '--force-device-scale-factor=1','about:blank'
],{stdio:['ignore','ignore',log,'pipe','pipe']});
closeSync(log);
const recording=join(tmp,'post.mp4');
const jobs=new Map();
let serial=0,partial='',stopped=false,encoder;
function stop(error){
  stopped=true;
  for(const job of jobs.values())job.reject(error);
  jobs.clear();
}
browser.once('error',stop);
browser.once('exit',code=>stop(Error('Chrome exited: '+code)));
browser.stdio[3].on('error',stop);
browser.stdio[4].setEncoding('utf8');
browser.stdio[4].on('data',chunk=>{
  const parts=(partial+chunk).split('\0');
  partial=parts.pop();
  for(const text of parts){
    const reply=JSON.parse(text);
    const job=jobs.get(reply.id);
    if(!job)continue;
    jobs.delete(reply.id);
    if(reply.error)job.reject(Error(reply.error.message));
    else job.resolve(reply.result);
  }
});
function send(method,params={},sessionId){
  if(stopped)throw Error('Local browser unavailable');
  const id=++serial;
  return new Promise((resolve,reject)=>{
    const timer=setTimeout(()=>{jobs.delete(id);reject(Error('Timeout: '+method));},15000);
    jobs.set(id,{resolve:r=>{clearTimeout(timer);resolve(r);},reject:e=>{clearTimeout(timer);reject(e);}});
    browser.stdio[3].write(JSON.stringify({method,id,params,sessionId})+'\0');
  });
}
try{
  const {targetId}=await send('Target.createTarget',{url:'about:blank'});
  const {sessionId}=await send('Target.attachToTarget',{targetId,flatten:true});
  const tab=(method,params)=>send(method,params,sessionId);
  async function run(expression){
    const r=await tab('Runtime.evaluate',{expression,returnByValue:true});
    if(r.exceptionDetails)throw Error(r.exceptionDetails.exception?.description||r.exceptionDetails.text);
    return r.result.value;
  }
  await tab('Emulation.setDeviceMetricsOverride',{width,height,deviceScaleFactor:1,mobile:false});
  await tab('Page.enable');
  await tab('Page.navigate',{url:pathToFileURL(resolve('work/post/probe.html')).href+'?movie'});
  for(let n=0;;n++){
    await delay(100);
    const state=await run('document.documentElement?.dataset.failure || (typeof postFrame==="function"?"ready":"loading")');
    if(state==='ready')break;
    if(state!=='loading'||n>100)throw Error('Scene failed to load: '+state);
  }
  encoder=spawn('work/rig/movie',[recording,width,rate,frames,height].map(String),{
    stdio:['pipe','inherit','inherit'],env:{...process.env,OWL_PNG_STREAM:'1'}
  });
  const result=once(encoder,'exit');
  let error;
  encoder.stdin.on('error',e=>{error=e;});
  let last='';
  const seen=new Set();
  for(let i=0;i<frames;i++){
    const pose=await run('postFrame('+i+')');
    if(pose!==last){console.log((i/rate).toFixed(2),pose);last=pose;seen.add(pose);}
    const shot=await tab('Page.captureScreenshot',{format:'png',fromSurface:true,captureBeyondViewport:false});
    const png=Buffer.from(shot.data,'base64');
    if(png.readUInt32BE(16)!==width||png.readUInt32BE(20)!==height)throw Error('Unexpected image size');
    if([40,145,185,304,475,616].includes(i))writeFileSync('work/post/still-'+i+'.png',png);
    if(error)throw error;
    const len=Buffer.alloc(4);
    len.writeUInt32LE(png.length);
    encoder.stdin.write(len);
    if(!encoder.stdin.write(png))await once(encoder.stdin,'drain');
  }
  encoder.stdin.end();
  const [code]=await result;
  if(code)throw Error('Video export failed: '+code);
  for(const clip of ['Dizzy','Comfort','Nuzzle','Collect','Dash','Deliver','Roll','Rise'])
    if(!seen.has(clip))throw Error('Missing clip: '+clip);
  renameSync(recording,'dist/Sovushka-StarPost.mp4');
}finally{
  if(encoder&&!encoder.stdin.writableEnded)encoder.stdin.end();
  if(!stopped){
    await send('Browser.close').catch(()=>{});
    if(!stopped)await Promise.race([once(browser,'exit'),delay(3000)]);
    if(!stopped)browser.kill();
  }
  rmSync(tmp,{force:true,recursive:true,maxRetries:3});
}
