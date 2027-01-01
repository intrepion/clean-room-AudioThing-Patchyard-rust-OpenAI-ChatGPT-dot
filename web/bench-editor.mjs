// Exact served editor workload; no device acquisition or audible output.
// Run after npm run build, with a free local port and existing Chromium.
import {spawn} from 'node:child_process';
import {readFile} from 'node:fs/promises';
import {chromium} from '@playwright/test';
import assert from 'node:assert/strict';
import {catalog} from './public/rack-bridge.js';
const baseline=process.argv.includes('--baseline'),prefix=(process.env.SIGNALWEFT_BASE||'/').replace(/^\/+|\/+$/g,'');
const url='http://127.0.0.1:4173/'+(prefix?prefix+'/':'');
const dsp=(await WebAssembly.instantiate(await readFile(new URL('./public/generated/dsp.wasm',import.meta.url)))).instance.exports;
const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
function fixture(count){
 const half=count/2,nodes=[],cables=[];
 for(let id=1;id<=count;id++)nodes.push({id,code:code(id<=half?'Constant control':id===count?'Stereo monitor':'Gain / mute'),x:32+((id-1)%16)*248,y:64+Math.floor((id-1)/16)*400});
 for(let dest=half+1;dest<=count;dest++)for(let slot=0;slot<8;slot++)cables.push({from:1+((dest-half-1+slot)%half),out:0,to:dest,in:0,gain:.125,label:'Group '+(dest%8)});
 return {schema:'signalweft.patch',version:1,metadata:{name:'Synthetic rack '+count,tags:['benchmark']},patch:{next:count+1,nodes,cables,macros:Array.from({length:4},()=>({value:0,mappings:[]})),automation:[]}};
}
if(await fetch(url).then(()=>true).catch(()=>false))throw Error('Port 4173 already serves HTTP; stop only the dedicated benchmark server or choose a free test session.');
const server=spawn('python3',['serve-test.py'],{stdio:['ignore','ignore','ignore'],env:process.env});
let browser;
const delay=ms=>new Promise(r=>setTimeout(r,ms));
const stats=values=>{const a=[...values].sort((a,b)=>a-b),p=q=>a[Math.ceil(q*a.length)-1];return {p50:p(.5),p95:p(.95),p99:p(.99),max:a.at(-1)};};
try{
 for(let i=0;i<100;i++){
  if(server.exitCode!==null)throw Error('Dedicated HTTP server exited');
  if(await fetch(url).then(r=>r.ok).catch(()=>false))break;
  if(i===99)throw Error('Dedicated HTTP server not ready');
  await delay(50);
 }
 browser=await chromium.launch({executablePath:process.env.SIGNALWEFT_CHROMIUM||undefined,args:['--mute-audio']});
 for(const size of [128,256]){
  const doc=fixture(size),ctx=await browser.newContext({viewport:{width:1280,height:900}}),page=await ctx.newPage();
  await page.goto(url);
  await page.waitForFunction(()=>document.getElementById('status')?.textContent==='Silent',null,{timeout:15000});
  assert.equal(await page.locator('#status').textContent(),'Silent');
  await page.locator('#patch-file summary').click();
  await page.getByLabel('Choose patch file').setInputFiles({name:'synthetic-rack.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(doc))});
  const start=performance.now();await page.getByRole('button',{name:'Import patch',exact:true}).click();
  await page.waitForFunction(([n,c])=>document.getElementById('summary').textContent===n+' modules · '+c+' cables',[size,doc.patch.cables.length],{timeout:60000});
  const importMs=performance.now()-start;
  await page.locator('.wire-list summary').click();
  const counts=await page.locator('#cables').evaluate(el=>({rows:el.querySelectorAll(':scope > li').length,elements:el.querySelectorAll('*').length,options:el.querySelectorAll('option').length}));
  assert.equal(counts.rows,baseline?doc.patch.cables.length:24);
  const measurements={size,cables:doc.patch.cables.length,importMs,counts};
  if(!baseline){
   const ms=await page.locator('#cable-search').evaluate(el=>{
    const queries=['Group 1','Group 5','Gain stage impossible','Constant control','Group 2',''];
    const timings=[];
    for(let i=0;i<60;i++){
     const start=performance.now();el.value=queries[i%queries.length];el.dispatchEvent(new Event('input',{bubbles:true}));
     document.getElementById('cables').offsetHeight;const elapsed=performance.now()-start;
     if(i>=12)timings.push(elapsed);
    }
    return timings;
   });
   measurements.searchMs=stats(ms);
  }
  assert.equal(await page.locator('#status').textContent(),'Silent');
  console.log(JSON.stringify(measurements));await ctx.close();
 }
}finally{if(browser)await browser.close();server.kill('SIGTERM');}
