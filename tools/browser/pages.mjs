// Run real page scripts under their own deterministic display clocks. Wait
// for asynchronous Wasm compilation and the first actual texture upload.
import assert from 'node:assert/strict';
import {launch,file} from './chromium.mjs';
import {execFileSync} from 'node:child_process';
import {writeFile,copyFile,mkdir,stat} from 'node:fs/promises';

const out='work';
await mkdir(out,{recursive:true});
for (const fixture of ['options-check','studio-check'])execFileSync('python3',['-B','tools/'+fixture+'.py']);
const browser=await launch();
let failures=0;
async function check(path,width,height,scale,test,pass,key,shot){
  const [base,query]=path.split('?');
  const tab=await browser.tab(file(base)+(query?'?'+query:''),{width,height,scale});
  try {
    let result;
    await tab.until(async()=>{
      result=await tab.evaluate(test);
      return result&&result!=='running';
    },40000);
    const reason=await tab.evaluate("document.documentElement.dataset.failure || ''");
    assert.equal(result,pass,reason||String(result));
    assert.deepEqual(tab.errors,[]);
    if(shot)await tab.capture(out+'/'+shot+'.png');
    console.log('PASS',key);
  }catch(e){
    ++failures;
    console.error('FAIL',key,String(e).slice(0,480),tab.errors);
    await writeFile(out+'/'+key+'.html',await tab.evaluate('document.documentElement.outerHTML'));
  }finally{await tab.close();}
}

try{
  for(const factor of [1,2])for(const mode of ['gpu','atlas']){
    await check('tools/browser-check.html?'+mode+'&scale='+factor,900,740,factor,
      "document.getElementById('result').textContent",'PASS',mode+'-'+factor+'-check');
  }
  for(const mode of ['gpu','atlas'])await check('work/field-test.html?'+mode,1280,850,1,
    'document.documentElement.dataset.fieldCheck','passed','field-'+mode);
  await check('work/studio-test.html?still&size=288',1100,900,1,
    'document.documentElement.dataset.check','passed','studio-check');
  for(const width of [1060,390]) await check('work/options-check.html',width,970,1,
    'document.documentElement.dataset.options','passed','options-'+width);
  if(!failures&&!process.argv.includes('--fast')){
    for(const [w,h,key,path] of [
      [1290,870,'field','work/field-test.html?poster=38'],
      [1100,900,'demo','dist/Sovushka.html?still&clip=Rest&size=288'],
      [1240,880,'tap-demo','dist/Sovushka.html?still&clip=Tap&frame=2&dark&size=320'],
      [390,920,'mobile','dist/Sovushka.html?still&clip=Sleep&size=240'],
      [1140,890,'roll-demo','dist/Sovushka.html?still&clip=Roll&frame=1&size=278'],
      [1140,890,'kick-demo','dist/Sovushka.html?still&clip=Kick&frame=3&size=288'],
      [1140,890,'wobble-demo','dist/Sovushka.html?still&clip=Stumble&frame=6&size=288'],
      [1100,840,'fallback-demo','dist/Sovushka.html?atlas&still&clip=Glide&size=192'],
      [1060,792,'preferences','work/options-check.html'],
      [1140,890,'liquid-page','dist/Sovushka-liquid.html'],
    ]){
      const [base,query]=path.split('?');
      const tab=await browser.tab(file(base)+(query?'?'+query:''),{width:w,height:h});
      try{
        await tab.until(()=>tab.evaluate(key==='preferences'?
          "document.documentElement.dataset.options==='passed'":
          key==='field'?"document.documentElement.dataset.fieldCheck==='passed'":
          "OwlStudioReady.then(()=>OwlEngine.ready && !!document.querySelector('#owl canvas,#owl div'))"));
        await tab.capture(out+'/'+key+'.png');
        assert.ok((await stat(out+'/'+key+'.png')).size>30000,key);
        assert.deepEqual(tab.errors,[]);
      }finally{await tab.close();}
    }
    await copyFile(out+'/field.png','reports/field.png');
    console.log('PASS 10 local preview captures');
  }
}finally{await browser.close();}
if(failures)process.exitCode=1;
