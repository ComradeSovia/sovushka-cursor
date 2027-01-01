// Minimal CDP client for a child browser owned by this test. Only a pair of
// inherited pipes connect to the temporary profile. No debug TCP listener.
import {execFileSync,spawn} from 'node:child_process';
import {createHash} from 'node:crypto';
import {mkdtemp, mkdir, writeFile, rm} from 'node:fs/promises';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {setTimeout as delay} from 'node:timers/promises';
import {once} from 'node:events';

export const file = path => pathToFileURL(resolve(path)).href;
export const wait = delay;

// Use the packed artifact, including spaces in its install path. Chromium
// derives unpacked extension IDs from the absolute directory name.
export async function unpack() {
  await mkdir('work',{recursive:true});
  const dir=await mkdtemp(resolve('work/mv3-'));
  const project=dir+'/Owl Companion';
  try {
    execFileSync('python3',['-m','zipfile','-e','dist/Sovushka-browser.zip',project]);
    const id=createHash('sha256').update(project).digest('hex').slice(0,32)
      .replace(/./g,n=>String.fromCharCode(97+parseInt(n,16)));
    return {dir,project,id,ext:'chrome-extension://'+id};
  }catch(error){
    await rm(dir,{recursive:true,force:true});
    throw error;
  }
}

export async function launch({extension,software=false,language}={}) {
  await mkdir('work',{recursive:true});
  const profile=await mkdtemp(resolve('work/chrome-test-'));
  const child=spawn(process.env.BROWSER_BIN || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',[
    '--headless','--remote-debugging-pipe','--no-first-run','--disable-sync',
    '--disable-background-networking','--disable-component-update','--no-default-browser-check',
    '--disable-default-apps','--no-service-autorun','--mute-audio','--window-size=1280,920',
    '--user-data-dir='+profile,
    ...(language?['--lang='+language]:[]),
    ...(software?['--disable-webgl']:[]),
    ...(extension?['--disable-extensions-except='+extension,'--load-extension='+extension]:[]),
    'about:blank'
  ],{stdio:['ignore','ignore','pipe','pipe','pipe']});
  let id=0,stream='',stderr='';
  const pending=new Map(), listeners=new Map();
  function fail(error){
    for(const entry of pending.values())entry.reject(error);
    pending.clear();
  }
  child.stderr.setEncoding('utf8');
  child.stderr.on('data',s=>{stderr=(stderr+s).slice(-2000);});
  child.on('error',fail);
  child.on('exit',()=>fail(Error('Chrome exited. '+stderr)));
  child.stdio[4].setEncoding('utf8');
  child.stdio[4].on('data',data=>{
    stream+=data;
    let end;
    while((end=stream.indexOf('\0'))!==-1){
      const packet=JSON.parse(stream.slice(0,end));
      stream=stream.slice(end+1);
      const entry=pending.get(packet.id);
      if(!entry)listeners.get(packet.sessionId)?.(packet);
      else {
        pending.delete(packet.id);
        if(packet.error)entry.reject(Error(entry.method+' '+packet.error.message));
        else entry.resolve(packet.result);
      }
    }
  });
  const call=(method,params={},sessionId)=>new Promise((resolve,reject)=>{
    const seq=++id;
    const timeout=setTimeout(()=>{pending.delete(seq);reject(Error('Timeout: '+method));},45000);
    const finish=fn=>v=>{clearTimeout(timeout);fn(v);};
    pending.set(seq,{method,resolve:finish(resolve),reject:finish(reject)});
    child.stdio[3].write(JSON.stringify({id:seq,method,params,sessionId})+'\0');
  });
  async function tab(url,{width=1100,height=850,scale=1,dark=false,background=false}={}){
    const {targetId}=await call('Target.createTarget',{url:'about:blank',background});
    const {sessionId}=await call('Target.attachToTarget',{targetId,flatten:true});
    const send=(name,params)=>call(name,params,sessionId);
    const errors=[],contexts=new Map(),requests=[];
    let loaded=false;
    listeners.set(sessionId,({method,params:p})=>{
      if(method==='Runtime.executionContextCreated')contexts.set(p.context.id,p.context);
      if(method==='Runtime.executionContextDestroyed')contexts.delete(p.executionContextId);
      if(method==='Runtime.executionContextsCleared')contexts.clear();
      if(method==='Page.loadEventFired')loaded=true;
      if(method==='Runtime.exceptionThrown')errors.push(p.exceptionDetails.exception?.description||p.exceptionDetails.text);
      if(method==='Runtime.consoleAPICalled'&&p.type==='error')errors.push(p.args.map(a=>a.value||a.description).join(' '));
      if(method==='Network.requestWillBeSent'&&!p.request.url.startsWith('data:'))requests.push(p.request.url.slice(0,200));
    });
    async function metrics(w,h,dpr=1) {
      await send('Emulation.setDeviceMetricsOverride',{width:w,height:h,deviceScaleFactor:dpr,mobile:false});
    }
    const theme=dark=>send('Emulation.setEmulatedMedia',{features:[{name:'prefers-color-scheme',value:dark?'dark':'light'}]});
    for(const method of ['Page.enable','Runtime.enable','Network.enable'])await send(method);
    await metrics(width,height,scale);
    await theme(dark);
    async function evaluate(expression,contextId){
      const {result,exceptionDetails}=await send('Runtime.evaluate',{expression,contextId,awaitPromise:true,returnByValue:true});
      if(exceptionDetails)throw Error(exceptionDetails.exception?.description||exceptionDetails.text);
      return result.value;
    }
    async function until(predicate,timeout=14000){
      const start=Date.now();
      while(Date.now()-start<timeout){
        const result=await predicate();
        if(result)return result;
        if(errors.length)throw Error(errors.join('\n'));
        await delay(35);
      }
      throw Error('Timed out on '+url+' '+String(predicate)+' '+errors.join('\n'));
    }
    async function navigate(next){
      loaded=false;
      const result=await send('Page.navigate',{url:next});
      if(result.errorText)throw Error(result.errorText);
      await until(()=>loaded);
    }
    async function capture(path,clip){
      const {data}=await send('Page.captureScreenshot',{format:'png',clip,fromSurface:true,captureBeyondViewport:false});
      await writeFile(path,Buffer.from(data,'base64'));
    }
    await navigate(url);
    return {send,evaluate,capture,until,theme,metrics,navigate,errors,contexts,requests,targetId,
      activate:()=>call('Target.activateTarget',{targetId}),
      close:async()=>{listeners.delete(sessionId);await call('Target.closeTarget',{targetId});}};
  }
  return {tab,call,async close(){
    if(child.exitCode===null&&child.signalCode===null){
      const done=once(child,'exit').catch(()=>{});
      const emergency=setTimeout(()=>child.kill('SIGTERM'),4000);
      try{await call('Browser.close');}catch{}
      await done;
      clearTimeout(emergency);
    }
    await rm(profile,{recursive:true,force:true,maxRetries:3});
  }};
}
