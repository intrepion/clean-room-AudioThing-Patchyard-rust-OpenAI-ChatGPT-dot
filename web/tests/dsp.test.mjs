import test from 'node:test';
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
test('exact built WASM is deterministic, silent by default and bounded', async () => {
  const bytes = await readFile(new URL('../public/generated/dsp.wasm', import.meta.url));
  const {instance:{exports:dsp}} = await WebAssembly.instantiate(bytes);
  assert.equal(dsp.initialize(48000), 1);
  assert.equal(dsp.sample(), 0);
  assert.equal(dsp.frequency(440), 1);
  assert.equal(dsp.level(.1), 1);
  assert.equal(dsp.level(1), 0);
  const values = Array.from({length:2048}, () => dsp.sample());
  assert.ok(values.every(v => Number.isFinite(v) && Math.abs(v) <= .1));
  assert.ok(values.some(v => v > .08));
  dsp.initialize(48000); dsp.sample(); dsp.frequency(440); dsp.level(.1);
  assert.deepEqual(Array.from({length:2048}, () => dsp.sample()), values);
});

import {catalog,compilePatch} from '../public/rack-bridge.js';
import {newRack,addModule,removeModule,searchModules} from '../src/lib/rack.mjs';
test('actual compiled rack WASM renders deterministic stereo at 44.1 and 48 kHz',async()=>{
  const bytes=await readFile(new URL('../public/generated/dsp.wasm',import.meta.url));
  const module=await WebAssembly.compile(bytes);
  for(const rate of [44100,48000]){
    const a=new WebAssembly.Instance(module).exports,b=new WebAssembly.Instance(module).exports;
    const modules=catalog(a),model=newRack(modules);
    assert.ok(modules.length>40);
    assert.equal(searchModules(modules,'reverb').length,1);
    compilePatch(a,model,rate);compilePatch(b,model,rate);
    a.patch_level(.1);b.patch_level(.1);
    let peak=0;
    for(let i=0;i<4096;i++){
      const l=a.patch_left(),r=a.patch_right(),other=b.patch_left();
      assert.equal(l,r);assert.equal(l,other);assert.equal(r,b.patch_right());peak=Math.max(peak,Math.abs(l));
    }
    assert.ok(peak>.08&&peak<=.1);
    const reverb=modules.find(m=>m.name==='Stereo network reverb');
    assert.ok(addModule(model,reverb.code,modules));assert.ok(removeModule(model,3));
    model.cables.push({from:1,out:0,to:2,in:9});
    assert.throws(()=>compilePatch(a,model,rate),/Invalid connection/);
  }
});
test('signed cable levels apply in the actual WASM stereo graph',async()=>{
 const bytes=await readFile(new URL('../public/generated/dsp.wasm',import.meta.url));
 const {instance}=await WebAssembly.instantiate(bytes);
 const dsp=instance.exports,model=newRack(catalog(dsp));
 model.cables[1].gain=-1;
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);
 for(let i=0;i<1024;i++){const left=dsp.patch_left();assert.equal(left+dsp.patch_right(),0);}
 assert.equal(dsp.patch_gain(ids.get(1),0,ids.get(2),1,0),1);
 for(let i=0;i<1024;i++){dsp.patch_left();assert.equal(dsp.patch_right(),0);}
});
import {insertOnCable} from '../src/lib/rack.mjs';
test('atomic insertion preserves old edge gain and rejects invalid replacements',async()=>{
 const bytes=await readFile(new URL('../public/generated/dsp.wasm',import.meta.url));const {instance}=await WebAssembly.instantiate(bytes);
 const dsp=instance.exports,modules=catalog(dsp),model=newRack(modules);model.cables[0].gain=-.5;
 const untouched=structuredClone(model);
 const source=modules.find(m=>m.name==='White noise');
 assert.equal(insertOnCable(model,0,source.code,modules,m=>compilePatch(dsp,m,48000)),false);assert.deepEqual(model,untouched);
 const gain=modules.find(m=>m.name==='Gain / mute');
 assert.equal(insertOnCable(model,0,gain.code,modules,()=>{throw Error('invalid');}),false);assert.deepEqual(model,untouched);
 assert.equal(insertOnCable(model,0,gain.code,modules,m=>compilePatch(dsp,m,48000)),true);
 assert.equal(model.nodes.length,3);assert.equal(model.cables.length,3);assert.equal(model.cables[1].gain,-.5);assert.equal(model.cables[0].to,3);
});
import {connectStereoPair} from '../src/lib/rack.mjs';
test('stereo pair helper is atomic and never pairs pitch and gate ports',async()=>{
 const bytes=await readFile(new URL('../public/generated/dsp.wasm',import.meta.url));const {instance}=await WebAssembly.instantiate(bytes);
 const dsp=instance.exports,modules=catalog(dsp),model=newRack(modules);
 const delay=modules.find(m=>m.name==='Stereo delay');addModule(model,delay.code,modules);
 const cable={from:3,out:0,to:2,in:0};
 const old=structuredClone(model);
 assert.equal(connectStereoPair(model,cable,modules,()=>{throw Error('reject');}),0);
 assert.deepEqual(model,old);
 assert.equal(connectStereoPair(model,cable,modules,m=>compilePatch(dsp,m,48000)),2);
 assert.equal(connectStereoPair(model,cable,modules,m=>compilePatch(dsp,m,48000)),0);
 const seq=modules.find(m=>m.name==='Pitch + gate sequencer');addModule(model,seq.code,modules);
 assert.equal(connectStereoPair(model,{from:4,out:0,to:2,in:0},modules,m=>compilePatch(dsp,m,48000)),1);
});
