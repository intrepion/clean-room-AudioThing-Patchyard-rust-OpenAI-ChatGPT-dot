// Original synthetic PCM, local serialization/verification, never playback.
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {performance} from 'node:perf_hooks';
import {catalog,compilePatch} from '../public/rack-bridge.js';
import {newMacros} from '../public/macros.js';
import {wavHeader} from '../public/bounce.js';
import {exportPatchBundle,importPatchBundle} from '../public/patch-bundle.js';
const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
const dsp=new WebAssembly.Instance(module).exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
const patch={next:3,nodes:[{id:1,code:code('WAV sample player'),x:0,y:0},{id:2,code:code('Stereo monitor'),x:300,y:0}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1}],macros:newMacros(),automation:[]};
const meta={name:'Synthetic PCM',tags:['bench']},validate=p=>compilePatch(dsp,p,48000);
for(const frames of [16384,262144]){
 const bytes=wavHeader(frames,48000),view=new DataView(bytes.buffer);
 for(let i=0;i<frames;i++){view.setInt16(44+i*4,(i%256)-128,true);view.setInt16(46+i*4,128-(i%256),true);}
 const enc=[],dec=[];let length=0;
 for(let i=0;i<25;i++){
  const begin=performance.now(),text=await exportPatchBundle(module,modules,patch,meta,[{id:1,bytes}]),middle=performance.now();
  const result=await importPatchBundle(module,modules,text,validate),end=performance.now();
  assert.equal(result.assets[0].bytes.length,bytes.length);assert.equal(result.assets[0].bytes[44],bytes[44]);length=Buffer.byteLength(text);
  if(i>=5){enc.push(middle-begin);dec.push(end-middle);}
 }
 const report=values=>{values.sort((a,b)=>a-b);return 'p50='+values[9].toFixed(3)+' ms p95='+values[18].toFixed(3)+' ms max='+values[19].toFixed(3)+' ms';};
 console.log('frames='+frames+' bundle='+length+' bytes export '+report(enc)+' import '+report(dec));
}
