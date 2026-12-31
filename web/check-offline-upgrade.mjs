// Two exact built trees, one isolated loopback origin. Never reads user browser
// profiles, existing drafts, audio devices, or external services.
import {chromium} from '@playwright/test';
import {createServer} from 'node:http';
import {readFile} from 'node:fs/promises';
import {resolve,sep,extname} from 'node:path';
import {createHash} from 'node:crypto';
import assert from 'node:assert/strict';
const [oldDir,newDir,prefix,oldVersion,newVersion]=process.argv.slice(2);
assert.ok(oldDir&&newDir&&prefix?.startsWith('/')&&prefix.endsWith('/')&&oldVersion&&newVersion);
let root=resolve(oldDir);
const types={'.html':'text/html','.js':'text/javascript','.css':'text/css','.wasm':'application/wasm','.svg':'image/svg+xml','.webmanifest':'application/manifest+json'};
const server=createServer(async(req,res)=>{
 try{
  const url=new URL(req.url,'http://127.0.0.1');
  if(!url.pathname.startsWith(prefix))throw Error('outside scope');
  const relative=decodeURIComponent(url.pathname.slice(prefix.length))||'index.html',path=resolve(root,relative);
  if(!path.startsWith(root+sep))throw Error('outside dist');
  const bytes=await readFile(path);
  res.writeHead(200,{'Content-Type':types[extname(path)]||'application/octet-stream','Cache-Control':'no-store'});res.end(bytes);
 }catch{res.writeHead(404);res.end();}
});
await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));
const url='http://127.0.0.1:'+server.address().port+prefix;
const browser=await chromium.launch({executablePath:process.env.SIGNALWEFT_CHROMIUM||undefined,args:['--mute-audio']});
const context=await browser.newContext();
const mediaUpgrade=process.env.SIGNALWEFT_MEDIA_UPGRADE==='1';
const openDetails=async(page,id)=>{if(!await page.locator('#'+id).getAttribute('open').then(v=>v!==null))await page.locator('#'+id+' summary').click();};
const numericWav=(bits)=>{
 const frames=3,b=bits/8,size=frames*b,bytes=Buffer.alloc(44+size+size%2);
 bytes.write('RIFF');bytes.writeUInt32LE(bytes.length-8,4);bytes.write('WAVEfmt ',8);bytes.writeUInt32LE(16,16);
 bytes.writeUInt16LE(1,20);bytes.writeUInt16LE(1,22);bytes.writeUInt32LE(48000,24);bytes.writeUInt32LE(48000*b,28);bytes.writeUInt16LE(b,32);bytes.writeUInt16LE(bits,34);bytes.write('data',36);bytes.writeUInt32LE(size,40);
 [-1,0,1].forEach((v,i)=>bytes.writeIntLE(v,44+i*b,b));return bytes;
};
async function exportMedia(page){
 await openDetails(page,'patch-file');const event=page.waitForEvent('download');await page.getByRole('button',{name:'Export patch and attached WAVs'}).click();
 const stream=await (await event).createReadStream(),parts=[];for await(const p of stream)parts.push(p);return Buffer.concat(parts);
}
async function attachMedia(page,bytes){
 await openDetails(page,'sample-player');const label=await page.locator('label[for="sample-file"]').textContent();assert.ok(['Choose PCM16 WAV','Choose PCM WAV'].includes(label),'Unexpected WAV picker label');await page.locator('#sample-file').setInputFiles({name:'numeric-fixture.wav',mimeType:'audio/wav',buffer:bytes});
 await page.getByRole('button',{name:'Attach sample',exact:true}).click();
 await page.waitForFunction(()=>document.querySelector('#sample-status')?.textContent.includes('Attached numeric-fixture.wav'));
 assert.equal(await page.locator('#status').textContent(),'Silent');
}
async function restoreMedia(page,bytes){
 await openDetails(page,'patch-file');await page.getByLabel('Choose patch bundle',{exact:true}).setInputFiles({name:'offline-fixture.json',mimeType:'application/json',buffer:bytes});
 await page.getByRole('button',{name:'Restore bundle',exact:true}).click();
 await page.waitForFunction(()=>document.querySelector('#bundle-status')?.textContent.includes('1 verified WAVs'));
 assert.equal(await page.locator('#status').textContent(),'Silent');
}
function mediaBytes(bundle){const media=JSON.parse(bundle.toString()).media;assert.equal(media.length,1);return Buffer.from(media[0].wav,'base64');}
let oldBundle;
try{
if(mediaUpgrade){
 const oldContext=await browser.newContext();
 try{
  const oldPage=await oldContext.newPage();await oldPage.goto(url);await oldPage.waitForFunction(()=>document.querySelector('#offline-status')?.textContent==='Offline ready.');
  await oldPage.getByRole('button',{name:'Remove Sine oscillator 1'}).click();await oldPage.getByRole('searchbox',{name:'Search modules'}).fill('WAV sample');
  await oldPage.getByRole('button',{name:'Add WAV sample player',exact:true}).click();
  const bytes=numericWav(16);await attachMedia(oldPage,bytes);oldBundle=await exportMedia(oldPage);assert.deepEqual(mediaBytes(oldBundle),bytes);
 }finally{await oldContext.close();}
}

 let page=await context.newPage();await page.goto(url);
 await page.waitForFunction(v=>document.body.textContent.includes('MODULAR AUDIO / '+v),oldVersion);
 await page.waitForFunction(()=>document.querySelector('#offline-status')?.textContent==='Offline ready.');
 await page.locator('#patch-file summary').click();
 await page.getByLabel('Patch name').fill('Actual prior-version synthetic rack');
 await page.locator('#pitch').fill('440');
 await page.getByRole('searchbox',{name:'Search modules'}).fill('Gain / mute');
 await page.getByRole('button',{name:'Add Gain / mute',exact:true}).click();
 await page.getByRole('button',{name:'Sine oscillator 1 output 1',exact:true}).click();
 await page.getByRole('button',{name:'Gain / mute 3 input 1',exact:true}).click();
 await page.locator('#presets summary').click();
 await page.getByRole('button',{name:'Save current as preset'}).click();
 const snapshot=()=>page.evaluate(()=>Object.fromEntries(['signalweft.draft.v1.a','signalweft.draft.v1.b','signalweft.presets.v1'].map(k=>[k,localStorage.getItem(k)])));
 await page.waitForFunction(()=>document.querySelector('#draft-status')?.textContent==='Draft saved locally.');
 const before=await snapshot();assert.ok(before['signalweft.presets.v1']);
 const latest=Object.values(before).slice(0,2).filter(Boolean).map(JSON.parse).sort((a,b)=>b.revision-a.revision)[0];
 assert.equal(JSON.parse(latest.file).patch.nodes.length,3);
 assert.equal(JSON.parse(latest.file).patch.cables.length,3);
 assert.equal(JSON.parse(latest.file).metadata.name,'Actual prior-version synthetic rack');
 const wasmHash=()=>page.evaluate(async()=>{const b=await(await fetch(document.body.dataset.base+'generated/dsp.wasm')).arrayBuffer();return [...new Uint8Array(await crypto.subtle.digest('SHA-256',b))].map(v=>v.toString(16).padStart(2,'0')).join('');});
 const oldWasm=await wasmHash();
 root=resolve(newDir);
 await page.evaluate(async()=>{const r=await navigator.serviceWorker.getRegistration();await r.update();});
 await page.evaluate(async()=>{
  const r=await navigator.serviceWorker.getRegistration(),deadline=performance.now()+10000;
  while(!r.waiting){if(performance.now()>deadline)throw Error('Updated worker did not finish installation');await new Promise(resolve=>setTimeout(resolve,50));}
 });
 await page.close();await context.setOffline(true);
 // Closing the old controlled client permits automatic worker activation.
 for(let tries=0;tries<5;tries++){
  await new Promise(r=>setTimeout(r,750));
  page=await context.newPage();await page.goto(url);
  const observed=await page.evaluate(()=>document.body.textContent.match(/MODULAR AUDIO \/ 0\.\d+\.0/)?.[0]);
  if(observed==='MODULAR AUDIO / '+newVersion)break;
  await page.close();
 }
 assert.ok(!page.isClosed(),'New worker did not activate for offline reopen');
 await page.waitForFunction(v=>document.body.textContent.includes('MODULAR AUDIO / '+v),newVersion,{timeout:5000});
 await page.waitForFunction(()=>document.querySelector('#offline-status')?.textContent==='Offline ready.');
 await page.waitForFunction(()=>document.querySelector('#pitch')?.value==='440');
 assert.equal(await page.locator('#status').textContent(),'Silent');
 assert.equal(await page.locator('#summary').textContent(),'3 modules · 3 cables');
 assert.deepEqual(await snapshot(),before);
 await page.locator('#patch-file summary').click();await page.locator('#presets summary').click();
 await page.getByRole('button',{name:'Load preset Actual prior-version synthetic rack'}).click();
 await page.waitForFunction(()=>document.querySelector('#pitch')?.value==='440');
 const newWasm=await wasmHash();
 assert.equal(oldWasm,createHash('sha256').update(await readFile(resolve(oldDir,'generated/dsp.wasm'))).digest('hex'));
 assert.equal(newWasm,createHash('sha256').update(await readFile(resolve(newDir,'generated/dsp.wasm'))).digest('hex'));
 if(mediaUpgrade){
  await restoreMedia(page,oldBundle);assert.deepEqual(mediaBytes(await exportMedia(page)),numericWav(16));
  await openDetails(page,'sample-player');await page.getByRole('button',{name:'Forget selected sample reference'}).click();
  await page.waitForFunction(()=>document.querySelector('#asset-reference-status')?.textContent==='No pinned sample reference.');
  const newBytes=numericWav(24);await attachMedia(page,newBytes);
  const newBundle=await exportMedia(page);assert.deepEqual(mediaBytes(newBundle),newBytes);
  await restoreMedia(page,newBundle);assert.deepEqual(mediaBytes(await exportMedia(page)),newBytes);
  assert.equal(await page.locator('#status').textContent(),'Silent');
  console.log(prefix+' old PCM16 and new PCM24 exact private bundle bytes restored while offline');
 }
 console.log(prefix+' actual '+oldVersion+' → '+newVersion+' offline worker upgrade: exact prior draft slots, 3 nodes/3 cables, prior preset replay, and new WASM SHA-256 verified');
}finally{await context.close();await browser.close();await new Promise(resolve=>server.close(resolve));}
