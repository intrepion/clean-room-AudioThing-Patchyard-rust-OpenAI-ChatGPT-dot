// Disposable muted browser; measure served startup, not browser launch.
import {spawn} from 'node:child_process';
import {chromium} from '@playwright/test';
import assert from 'node:assert/strict';
const prefix=(process.env.SIGNALWEFT_BASE||'/').replace(/^\/+|\/+$/g,'');
const url='http://127.0.0.1:4173/'+(prefix?prefix+'/':'');
if(await fetch(url).then(()=>true).catch(()=>false))throw Error('Dedicated loopback port already serves HTTP');
const server=spawn('python3',['serve-test.py'],{stdio:'ignore',env:process.env});
const delay=ms=>new Promise(r=>setTimeout(r,ms));
const median=a=>[...a].sort((x,y)=>x-y)[Math.floor(a.length/2)];
let browser;
try {
 for(let i=0;i<100;i++){
  if(server.exitCode!==null)throw Error('Dedicated HTTP server exited');
  if(await fetch(url).then(r=>r.ok).catch(()=>false))break;
  if(i===99)throw Error('Dedicated HTTP server not ready');
  await delay(50);
 }
 browser=await chromium.launch({executablePath:process.env.SIGNALWEFT_CHROMIUM||undefined,args:['--mute-audio']});
 const cold=[],warm=[];
 for(let i=0;i<5;i++){
  const context=await browser.newContext({viewport:{width:1280,height:900}});
  try {
   const page=await context.newPage(),seen=new Set();
   page.on('request',request=>seen.add(request.url()));
   async function measure(reload){
    seen.clear();const before=performance.now();
    if(reload)await page.reload({waitUntil:'domcontentloaded'});
    else await page.goto(url,{waitUntil:'domcontentloaded'});
    await page.waitForFunction(()=>document.getElementById('status')?.textContent==='Silent',null,{timeout:15000});
    const elapsed=performance.now()-before;
    const timing=await page.evaluate(()=>performance.getEntriesByType('resource').map(e=>({name:e.name,encoded:e.encodedBodySize,transfer:e.transferSize})));
    assert([...seen].every(value=>value.startsWith(url)||value.startsWith('blob:')||value.startsWith('data:')),'Unexpected request outside app scope');
    assert(seen.size<=128,'Page request count exceeded');
    return {elapsed,requests:seen.size,encoded:timing.reduce((sum,e)=>sum+e.encoded,0),transfer:timing.reduce((sum,e)=>sum+e.transfer,0)};
   }
   cold.push(await measure(false));
   await page.waitForFunction(()=>navigator.serviceWorker.controller!==null,null,{timeout:15000});
   await context.setOffline(true);
   warm.push(await measure(true));
   assert.equal(await page.locator('#summary').textContent(),'2 modules · 2 cables');
  }finally{await context.close();}
 }
 const report={base:prefix?'/'+prefix+'/':'/',cold,warm,coldMedianMs:median(cold.map(x=>x.elapsed)),warmOfflineMedianMs:median(warm.map(x=>x.elapsed))};
 console.log(JSON.stringify(report,null,2));
}finally{if(browser)await browser.close();server.kill('SIGTERM');}
