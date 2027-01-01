// Extension storage resolves in the browser process, independently of page timers.
import {strict as assert} from 'node:assert';
import {writeFile} from 'node:fs/promises';
import {launch} from './chromium.mjs';

const [extension,id]=process.argv.slice(2);
const browser=await launch({extension,language:'zh-CN'});
try{
  for(const [page,ready] of [
    ['popup', 'document.querySelector("#paused[aria-pressed]")'],
    ['options', 'document.querySelector("#sizeNumber") && document.querySelector("#actual").textContent'],
  ]){
    const tab=await browser.tab('chrome-extension://'+id+'/'+page+'.html',{width:1060,height:792});
    await tab.until(()=>tab.evaluate('Boolean('+ready+')'));
    assert.deepEqual(tab.errors,[]);
    await writeFile('work/extension-'+page+'.html',await tab.evaluate('document.documentElement.outerHTML'));
    await tab.close();
  }
}finally{
  await browser.close();
}
