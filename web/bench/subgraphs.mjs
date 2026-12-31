// Deterministic, software-only graph authoring benchmark using release WASM.
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {performance} from 'node:perf_hooks';
import {catalog,compilePatch} from '../public/rack-bridge.js';
import {newMacros} from '../public/macros.js';
import {encodeSubgraph,decodeSubgraph} from '../public/patch-file.js';
import {extractSubgraph,appendSubgraph} from '../src/lib/rack.mjs';

const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
const dsp=instance.exports,modules=catalog(dsp),code=modules.find(m=>m.name==='Gain / mute').code;
const base={next:129,nodes:Array.from({length:128},(_,i)=>({id:i+1,code,x:32+(i%16)*248,y:64+Math.floor(i/16)*340})),cables:Array.from({length:127},(_,i)=>({from:i+1,out:0,to:i+2,in:0,gain:.5})),macros:newMacros(),automation:[]};
const validate=p=>compilePatch(dsp,p,48000);
for(const size of [16,64]){
 const source=extractSubgraph(base,Array.from({length:size},(_,i)=>i+1)),text=encodeSubgraph(source),times=[];
 for(let trial=0;trial<220;trial++){
  const start=performance.now(),fragment=decodeSubgraph(text,modules,validate),draft=structuredClone(base),ids=appendSubgraph(draft,fragment,modules,validate);
  const elapsed=performance.now()-start;
  assert.equal(ids.length,size);assert.equal(draft.nodes.length,128+size);assert.equal(draft.cables.length,127+size-1);
  assert.equal(draft.nodes.at(-1).x-draft.nodes[128].x,source.nodes.at(-1).x-source.nodes[0].x);
  assert.equal(draft.nodes.at(-1).y-draft.nodes[128].y,source.nodes.at(-1).y-source.nodes[0].y);
  if(trial>=20)times.push(elapsed);
 }
 times.sort((a,b)=>a-b);
 console.log(`nodes=128 + ${size} text=${Buffer.byteLength(text)} bytes p50=${times[99].toFixed(3)} ms p95=${times[189].toFixed(3)} ms p99=${times[197].toFixed(3)} ms max=${times[199].toFixed(3)} ms`);
}
