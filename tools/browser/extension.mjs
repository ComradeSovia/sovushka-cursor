// End-to-end test of the extracted ZIP on a disposable loopback page.
// The browser has an empty profile. Input stays in the test target.
import {createServer} from 'node:http';
import {mkdir,rm,writeFile} from 'node:fs/promises';
import {resolve} from 'node:path';
import assert from 'node:assert/strict';
import {launch,unpack,wait} from './chromium.mjs';

const fallback=process.argv.includes('--atlas');
const fast=process.argv.includes('--fast');
const mode=fallback?'Atlas':'WebGL2';
const {dir,project,id,ext}=await unpack();
const shots=resolve('work/mv3-'+mode);
await mkdir(shots,{recursive:true});
const server=createServer((req,res)=>{
  res.writeHead(200,{'Content-Type':'text/html;charset=utf-8',
    'Content-Security-Policy':"default-src 'none'; style-src 'unsafe-inline'; img-src data:; connect-src 'none'"});
  res.end(`<!doctype html><meta charset="UTF-8"><title>Letter paper</title>
  <style>body{margin:0;background:#f5f8fc;font:18px system-ui}
  #pad{position:fixed;inset:0;cursor:default}
  #text,#ink,#link{position:fixed;top:24px;padding:8px;left:40px}
  #ink{left:340px;cursor:text}#link{left:710px}#panel{position:fixed;left:465px;top:312px;width:210px;height:176px;background:#fff}</style>
  <div id="pad"></div><input id="text" aria-label="Address">
  <div contenteditable id="ink">One short line to select</div><a id="link" href="#test">Link</a>
  <div id="panel" role="menu" hidden>Menu</div>`);
});
await new Promise(r=>server.listen(0,'127.0.0.1',r));
const url='http://127.0.0.1:'+server.address().port+'/';
let browser,page,context,settings;
const status=()=>page.evaluate('Sovushka.status()',context);
const idle=async(name,test,ms=5500)=>{
  try{return await page.until(async()=>{const s=await status();return test(s)&&s;},ms);}
  catch(e){throw Error(name+' '+e+' '+JSON.stringify(await status()));}
};
const prefs=async values=>settings.evaluate('chrome.storage.local.set('+JSON.stringify(values)+')');
const click=(tab,selector)=>tab.evaluate('document.querySelector('+JSON.stringify(selector)+').click()');
const mouse=(type,x,y,button='none',buttons=0)=>page.send('Input.dispatchMouseEvent',
  {type,x,y,button,buttons,clickCount:type==='mouseMoved'?0:1,pointerType:'mouse'});
const move=(x=436,y=372,drag=false)=>mouse('mouseMoved',x,y,drag?'left':'none',Number(drag));
const press=(x=436,y=372)=>mouse('mousePressed',x,y,'left',1);
const release=(x=436,y=372)=>mouse('mouseReleased',x,y,'left',0);
const snap=(tab,name)=>tab.capture(shots+'/'+name+'.png');
const wheel=(x,y)=>page.send('Input.dispatchMouseEvent',{type:'mouseWheel',x,y,deltaX:0,deltaY:46});
function errors(...tabs){
  for(const tab of tabs)assert.deepEqual(tab.errors,[]);
}
async function documentContext(){
  return page.until(async()=>{
    for(const c of page.contexts.values()){
      if(c.auxData?.type!=='isolated')continue;
      if(await page.evaluate("typeof Sovushka==='object' && chrome.runtime.id==='"+id+"'",c.id))return c.id;
    }
  });
}
async function options(){
  settings=await browser.tab(ext+'/options.html',{width:1060,height:792});
  const get=code=>settings.evaluate(code);
  const el=key=>'document.getElementById("'+key+'")';
  await settings.until(()=>get('!!'+el('sizeNumber')));
  // Pre-update preferences. A missing site list or behavior switch must not
  // override either user-selected dimension or a saved click-to-move mode.
  await prefs({size:139,ballSize:19,clickToMove:true,redDot:false,paused:false});
  await settings.navigate(ext+'/options.html');
  await settings.until(()=>get(el('sizeNumber')+'?.value==="139"'));
  for(const id of ['orders','reactions','stories']){
    assert.ok(await get(el(id)+(id==='orders'?'.getAttribute("aria-pressed")==="true"':'.checked')),id);
  }
  assert.equal(await get(el('ballSizeNumber')+'.value'),'19');
  assert.equal(await get("document.documentElement.lang"),'en');
  assert.ok(await get("document.fonts.ready.then(()=>document.querySelector('#courier').decode()).then(()=>true)"));
  await click(settings,'#follow');
  await snap(settings,'settings');
  assert.ok(await get('!OwlEngine.ready'));
  for(const [i,act] of ['Proud','Whew','Stalk','Grumble','Hello','Letter'].entries()){
    await click(settings,'#nextAct');
    await settings.until(()=>get(el('snowfield')+'.dataset.act==="'+act+'"'));
    if(i===0)await settings.until(()=>get(el('snowfield')+'.dataset.renderer==="'+mode+'"'));
    await wait(fast?80:[1650,1350,980,1100,1580,2580][i]);
    await snap(settings,'act-'+(i+1));
  }
  await click(settings,'#speed');
  assert.equal(await get(el('speed')+'.textContent'),'1×');
  const box=await get(el('snowfield')+'.getBoundingClientRect().toJSON()');
  await settings.send('Input.dispatchMouseEvent',{type:'mouseWheel',x:box.x+.42*box.width,y:box.y+.72*box.height,deltaX:0,deltaY:-25});
  await settings.until(()=>get('["Curl","Roll"].includes('+el('snowfield')+'.dataset.act)'));
  await click(settings,'#play');
  assert.ok(await get('!'+el('preview')+'.hidden && !'+el('performer')+'.childElementCount'));
  await click(settings,'#behavior');
  await click(settings,'#quietFullscreen');await click(settings,'#stories');
  await click(settings,'#reactions');
  await settings.theme(true);await wait(160);
  await snap(settings,'behavior-dark');
  await settings.metrics(390,885,2);
  assert.ok(await get('document.documentElement.scrollWidth<=innerWidth'));
  await snap(settings,'mobile');
  await settings.metrics(1060,792);
  await click(settings,'#stories');await click(settings,'#reactions');
  await click(settings,'#back');
  await settings.theme(false);
  await settings.until(()=>get('chrome.storage.local.get(null).then(p=>p.reactions&&p.stories&&p.quietFullscreen&&!p.clickToMove)'));
  errors(settings);
  console.log('PASS',mode,'Settings update, 6 acts, wheel interrupt, half speed, English, dark and narrow panels.');
}
async function live(){
  page=await browser.tab(url,{width:920,height:720});
  context=await documentContext();
  await idle('storage',s=>s.size===139&&s.ballDiameter===19&&s.quietFullscreen);
  assert.ok(!await page.evaluate('OwlEngine.ready',context));
  assert.equal(await page.evaluate('typeof Sovushka'),'undefined');
  await page.evaluate(`window.presses=[];window.releases=[];
    document.addEventListener('pointerdown',e=>presses.push([e.clientX,e.clientY,e.defaultPrevented]));
    document.addEventListener('pointerup',e=>releases.push([e.clientX,e.clientY,e.defaultPrevented]));`);
  const start=Date.now();
  await move();
  await idle('first frame',s=>s.renderer===mode&&s.visible);
  console.log('First visible controller submission observed after',Date.now()-start,'ms, including the test round trip.');
  await wait(215);
  await snap(page,'page');
  assert.equal(await page.evaluate("document.elementFromPoint(436,372).id"),'pad');
  for(let i=0;i<3;i++){await press();await wait(50);await release();await wait(200);}
  await idle('triple kick',s=>s.act==='Proud'&&s.phase>.38);
  await snap(page,'wink');
  const events=Array(3).fill([436,372,false]);
  assert.deepEqual(await page.evaluate('presses'),events);
  assert.deepEqual(await page.evaluate('releases'),events);
  await press();
  for(let i=1;i<=38;i++){
    const angle=Math.PI*2*i/38;
    await move(Math.round(436+105*(1-Math.cos(angle))),Math.round(372+50*Math.sin(angle)),true);
    await wait(26);
  }
  await idle('drag',s=>s.action==='Hold');
  await release();
  await idle('rest after drag',s=>s.act==='Whew');
  await wheel(436,372);
  await idle('interrupt',s=>!s.act&&['Roll','Curl'].includes(s.action));
  await wait(245);
  await wheel(436,372);
  await idle('slow wheel',s=>s.action==='Roll');
  await wait(1680);
  await idle('rise',s=>!['Curl','Roll','Rise'].includes(s.action));
  await prefs({redDot:true});
  await idle('replace',s=>s.replacement);
  await move(516,492);
  await page.until(()=>page.evaluate('document.querySelector("#pad").style.cursor.includes("url(")'));
  await move(732,42);
  await page.until(()=>page.evaluate("!document.querySelector('#pad').style.cursor && getComputedStyle(document.querySelector('#link')).cursor==='pointer'"));
  await move(358,41);await press(358,41);await move(469,41,true);
  await idle('selection',s=>s.reading&&s.action!=='Hold');
  await release(469,41);
  assert.ok(await page.evaluate('!getSelection().isCollapsed'));
  await move(555,360);
  await idle('selection over',s=>!s.reading);
  await move(380,42);await press(380,42);await release(380,42);
  await move(685,568);
  await page.send('Input.insertText',{text:'a'});
  await idle('typing',s=>s.reading&&s.hotspotX===685&&s.hotspotY===568);
  await move(690,568);
  await idle('pointer return',s=>!s.reading);
  await page.send('Input.insertText',{text:'b'});
  await idle('typing again',s=>s.reading&&s.hotspotX===690);
  await page.evaluate("document.getElementById('ink').blur()");
  await move(462,310);
  await page.evaluate(`const panel=document.getElementById('panel');
    const pad=document.getElementById('pad');
    pad.addEventListener('contextmenu',e=>{e.preventDefault();panel.hidden=false;});
    pad.dispatchEvent(new MouseEvent('contextmenu',{bubbles:true,cancelable:true,clientX:462,clientY:310}));`);
  await idle('popup',s=>s.reading&&s.menu&&!!(s.hidden&4));
  await page.evaluate("document.querySelector('#panel').hidden=true");
  await move(165,598);
  await idle('popup closed',s=>!s.menu&&!s.reading);
  await prefs({reactions:false,stories:false});
  await idle('preferences',s=>!s.reactions&&!s.stories);
  await move(436,372);
  await wait(520);
  for(let i=0;i<3;i++){await press();await wait(45);await release();await wait(180);}
  await wait(620);
  assert.ok(!(await status()).act);
  await prefs({reactions:true,stories:true,redDot:false});
  await idle('settings return',s=>s.reactions&&s.stories&&!s.replacement);
  assert.ok(await page.evaluate("!document.getElementById('pad').style.cursor"));
  console.log('PASS',mode,'page hit tests, click coordinates, wink, long drag, roll, selection, caret re-entry, menu and cursor restoration.');
}
async function rules(){
  const popup=await browser.tab(ext+'/popup.html',{width:276,height:262,background:true});
  await popup.until(()=>popup.evaluate("!document.querySelector('#siteRule').hidden"));
  assert.equal(await popup.evaluate("document.querySelector('#host').textContent"),'127.0.0.1');
  await snap(popup,'popup');
  await click(popup,'#site');
  await idle('block site',s=>s.paused&&s.blocked&&!s.visible&&!s.scheduled);
  assert.ok(await page.evaluate('!OwlEngine.ready && !OwlData.mesh',context));
  const entries=await settings.evaluate('chrome.storage.local.get(null)');
  assert.deepEqual(entries.quietSites,['127.0.0.1']);
  assert.ok(!JSON.stringify(entries).includes(url));
  await page.navigate(url+'new-document');
  context=await documentContext();
  await idle('new document',s=>s.blocked&&s.paused);
  await move(472,501);
  assert.ok(!await page.evaluate('OwlEngine.ready',context));
  await click(popup,'#paused');
  await idle('manual pause',s=>s.manual);
  await click(popup,'#site');
  await idle('manual survives',s=>s.paused&&!s.blocked&&s.manual);
  await click(popup,'#paused');
  await idle('manual resume',s=>!s.paused);
  errors(popup);await popup.close();
  await page.activate();
  await move(428,464);await idle('resume on page',s=>s.visible&&s.renderer===mode);
  const fs=await page.send('Runtime.evaluate',{expression:'document.documentElement.requestFullscreen().then(()=>true)',awaitPromise:true,userGesture:true,returnByValue:true});
  assert.equal(fs.result?.value,true);
  await idle('quiet full screen',s=>s.paused&&!s.manual&&!s.scheduled);
  assert.ok(await page.evaluate('!OwlEngine.ready && !OwlData.motion',context));
  await page.evaluate('document.exitFullscreen()');
  await idle('leave full screen',s=>!s.paused);
  await move(429,464);
  await idle('after full screen',s=>s.visible);
  await prefs({quietSites:['127.0.0.1']});
  await idle('reapply site',s=>s.blocked);
  await click(settings,'#behavior');
  await settings.until(()=>settings.evaluate("!!document.querySelector('#siteList li')"));
  await click(settings,'#clear');
  await idle('clear sites',s=>!s.blocked);
  assert.deepEqual(await settings.evaluate("chrome.storage.local.get('quietSites').then(o=>o.quietSites)"),[]);
  await move(435,469);
  await idle('return',s=>s.visible&&s.renderer===mode);
  console.log('PASS popup domain rule, blocked cold start, manual pause precedence, full-screen resume and clear list.');
}
async function switchTabs(){
  // Browser backing-store counters exclude WebAssembly on some builds.
  // Test reachability of the actual instance's linear memory instead.
  const bytes=await page.evaluate(`OwlEngine.load().then(e=>{
    globalThis.previousHeap=new WeakRef(e.memory);
    globalThis.previousBuffer=new WeakRef(e.memory.buffer);
    return e.memory.buffer.byteLength;
  })`,context);
  await settings.activate();
  await idle('background',s=>s.engine==='Idle'&&!s.visible&&!s.scheduled);
  assert.ok(await page.evaluate('document.hidden && !OwlEngine.ready && !OwlData.mesh && !OwlData.motion',context));
  await page.send('HeapProfiler.collectGarbage');
  assert.ok(await page.evaluate('!previousHeap.deref() && !previousBuffer.deref()',context),'Hidden page retained the old Wasm heap');
  await page.activate();
  await page.until(()=>page.evaluate('!document.hidden'));
  await move(433,470);
  await idle('new view',s=>s.visible&&s.hotspotX===433&&s.renderer===mode&&s.size===139);
  await press(433,470);await release(433,470);
  await idle('kick after switch',s=>s.action==='Kick');
  assert.equal(await page.evaluate('OwlData.mesh.buffer.byteLength',context),bytes);
  console.log('PASS',bytes,'byte Wasm heap collectible while hidden, new view and kick on return.');
  // Reset the local visit counter for the two idle performances below.
  await prefs({paused:true});
  await idle('paused between visits',s=>s.paused&&s.engine==='Idle');
  await prefs({paused:false});
  await idle('idle visit',s=>!s.paused);
  await move(435,469);
  await idle('visit ready',s=>s.visible&&s.renderer===mode);
}
async function nap(){
  const acts=new Set();
  await idle('idle stories',s=>{if(s.act)acts.add(s.act);return s.action==='Sleep'&&!s.scheduled;},26500);
  const a=await status();
  assert.ok(acts.has('Hello')&&acts.has('Letter'),JSON.stringify([...acts]));
  assert.ok(a.pillow&&a.cuddle);
  await snap(page,'nap');
  await wait(1150);
  const b=await status();
  assert.equal(b.draws,a.draws);assert.equal(b.scheduled,false);
  await move(440,469);
  await idle('sleepy wake',s=>s.act==='Grumble');
  await wait(420);await snap(page,'grumble');
  console.log('PASS wait, wave, escaped letter, pillow, cuddle, zero scheduled frames in settled sleep and sleepy wake.');
}
try{
  browser=await launch({extension:project,software:fallback});
  console.log((await browser.call('Browser.getVersion')).product,'packed',mode);
  await options();
  await live();
  await rules();
  await switchTabs();
  if(!fast)await nap();
  errors(settings,page);
  const remote=[...settings.requests,...page.requests].filter(u=>!u.startsWith(url)&&!u.startsWith(ext+'/')&&!u.startsWith('blob:'));
  assert.deepEqual(remote,[]);
  console.log('PASS no requests outside the extension and the local fixture.');
  await writeFile(shots+'/result.json',JSON.stringify({mode,version:await settings.evaluate('chrome.runtime.getManifest().version'),checked:true},null,2));
}catch(error){
  if(page&&context)console.error('State',await status().catch(()=>null));
  console.error(error);
  process.exitCode=1;
}finally{
  await browser?.close();
  server.close();
  await rm(dir,{recursive:true,force:true});
}
