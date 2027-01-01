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
    assert.equal(searchModules(modules,'reverb').length,2);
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
import {controlsFor,controlValue} from '../public/module-controls.js';
test('module control panels use actual bounded DSP controls and preserve settings on compile',async()=>{
 const bytes=await readFile(new URL('../public/generated/dsp.wasm',import.meta.url));
 const {instance}=await WebAssembly.instantiate(bytes);const dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 const model={nodes:[{id:1,code:code('Constant control'),controls:{4:.5}},{id:2,code:code('Gain / mute'),controls:{2:.4,3:0}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0}]};
 let ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);
 for(let i=0;i<8192;i++)dsp.patch_left();
 assert.ok(Math.abs(dsp.patch_left()-.02)<.00001);assert.equal(dsp.patch_right(),0);
 assert.equal(dsp.patch_control(ids.get(2),3,1),1);
 for(let i=0;i<8192;i++)dsp.patch_left();
 assert.ok(Math.abs(dsp.patch_left())<1e-12);
 assert.equal(dsp.patch_control(ids.get(2),3,.5),0);
 assert.equal(dsp.patch_control(ids.get(2),1,.5),0);
 assert.equal(dsp.patch_control(ids.get(1),4,NaN),0);
 model.nodes[1].controls[2]=3;
 assert.throws(()=>compilePatch(dsp,model,48000),/Invalid module control/);
 model.nodes[1].controls[2]=.4;
 assert.equal(controlValue(model.nodes[1],controlsFor('Gain / mute')[0]),.4);
 for(const m of modules)for(const c of controlsFor(m.name)){
   ids=compilePatch(dsp,{nodes:[{id:1,code:m.code,controls:{[c.id]:c.value}}],cables:[]},8000);
   assert.equal(dsp.patch_control(ids.get(1),c.id,c.toggle?1:c.min),1,m.name);
   assert.equal(dsp.patch_control(ids.get(1),c.id,c.toggle?0:c.max),1,m.name);
 }
});
test('live DC control ramps for exactly five milliseconds at every rate',async()=>{
 const bytes=await readFile(new URL('../public/generated/dsp.wasm',import.meta.url));
 const module=await WebAssembly.compile(bytes);
 for(const rate of [8000,44100,48000,384000]){
  const dsp=new WebAssembly.Instance(module).exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
  const patch={nodes:[{id:1,code:code('Constant control')},{id:2,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0}]};
  const ids=compilePatch(dsp,patch,rate);
  dsp.patch_level(.1);
  for(let i=0;i<rate/5;i++)dsp.patch_left();
  assert.equal(dsp.patch_control_live(ids.get(1),4,1),1);
  const frames=Math.round(rate*.005);
  for(let i=1;i<=frames;i++){
   if(i===3)assert.equal(dsp.patch_control_live(ids.get(1),4,NaN),0);
   assert.ok(Math.abs(dsp.patch_left()-.1*i/frames)<1e-7);
  }
  assert.ok(Math.abs(dsp.patch_left()-.1)<1e-7);
  assert.equal(dsp.patch_control_live(ids.get(1),7,1),0);
  assert.equal(dsp.patch_control_live(0,4,0),0);
  assert.equal(dsp.patch_control_live(ids.get(1),4,0),1);
  assert.ok(dsp.patch_left()>.09);
  assert.equal(dsp.patch_control_live(ids.get(1),4,.5),1);
  for(let i=0;i<frames;i++)dsp.patch_left();
  assert.ok(Math.abs(dsp.patch_left()-.05)<1e-7);
 }
});
import {inputRange,previews} from '../public/modulation-preview.js';
test('static modulation probe distinguishes constants, polarity, summed sources, and unpatched amplitude',async()=>{
 const bytes=await readFile(new URL('../public/generated/dsp.wasm',import.meta.url));const {instance}=await WebAssembly.instantiate(bytes);
 const modules=catalog(instance.exports),code=name=>modules.find(m=>m.name===name).code;
 const model=newRack(modules);
 assert.deepEqual(previews(model,modules,1).map(r=>[r.low,r.high]),[[220,220],[1,1],[0,0]]);
 model.nodes.push({id:3,code:code('Constant control'),controls:{4:2}},{id:4,code:code('Sine LFO')});
 model.cables.push({from:3,out:0,to:1,in:0,gain:-.5},{from:4,out:0,to:1,in:0,gain:.5},{from:4,out:0,to:1,in:1,gain:-.5});
 assert.deepEqual(inputRange(model,modules,1,0),{min:-1.5,max:-.5,count:2});
 model.cables.push({from:3,out:0,to:1,in:2,gain:.5});
 const [p,a,reset]=previews(model,modules,1);
 assert.deepEqual([reset.low,reset.high],[1,1]);
 assert.ok(Math.abs(p.low-220*2**-1.5)<1e-10);assert.ok(Math.abs(p.high-220*2**-.5)<1e-10);
 assert.deepEqual([a.low,a.high],[0,.5]);
 model.nodes.push({id:5,code:code('Low-pass filter'),controls:{6:3500}});
 model.cables.push({from:3,out:0,to:5,in:1,gain:2});
 assert.equal(previews(model,modules,5,8000)[0].high,3600);
 assert.deepEqual(previews(model,modules,999),[]);
});
import {newMacros,addMapping,pruneMappings,applyMacro} from '../public/macros.js';
test('macros map multiple controls, allow inverted ranges, reject duplicate and bad ranges, and prune removed modules',async()=>{
 const bytes=await readFile(new URL('../public/generated/dsp.wasm',import.meta.url));
 const {instance}=await WebAssembly.instantiate(bytes);const dsp=instance.exports,modules=catalog(dsp);
 const model=newRack(modules);model.macros=newMacros();
 addModule(model,modules.find(m=>m.name==='Gain / mute').code,modules);
 assert.equal(addMapping(model,modules,0,{id:1,parameter:0,from:220,to:440}),true);
 assert.equal(addMapping(model,modules,0,{id:3,parameter:2,from:1,to:0}),true);
 assert.equal(addMapping(model,modules,1,{id:1,parameter:0,from:220,to:440}),false);
 assert.equal(addMapping(model,modules,1,{id:3,parameter:3,from:0,to:1}),false);
 assert.equal(addMapping(model,modules,1,{id:3,parameter:2,from:0,to:3}),false);
 assert.equal(applyMacro(model,modules,0,-1),null);
 assert.deepEqual(applyMacro(model,modules,0,.5),[{id:1,parameter:0,value:330},{id:3,parameter:2,value:.5}]);
 compilePatch(dsp,model,48000);
 removeModule(model,3);pruneMappings(model);assert.equal(model.macros[0].mappings.length,1);
});
import {addPoint,compileAutomation} from '../public/automation.js';
test('automation points compile to ordered sample-clock events and reject duplicates',async()=>{
 const bytes=await readFile(new URL('../public/generated/dsp.wasm',import.meta.url));const {instance}=await WebAssembly.instantiate(bytes);
 const modules=catalog(instance.exports),model=newRack(modules);model.macros=newMacros();
 addMapping(model,modules,0,{id:1,parameter:0,from:220,to:440});
 assert.equal(addPoint(model,{slot:0,seconds:.12,value:.75}),true);
 assert.equal(addPoint(model,{slot:0,seconds:.02,value:.5}),true);
 assert.equal(addPoint(model,{slot:0,seconds:.02,value:.9}),false);
 assert.equal(addPoint(model,{slot:0,seconds:-1,value:.5}),false);
 const events=compileAutomation(model,modules,44100);
 assert.deepEqual(events.map(e=>e.frame),[882,5292]);
 assert.deepEqual(events.map(e=>e.controls[0].value),[330,385]);
 assert.throws(()=>compileAutomation(model,modules,0),/sample rate/);
});
import {captureSnapshot,deleteSnapshot,snapshotDifference} from '../public/snapshots.js';
test('named session snapshots are immutable, independent, and bounded',async()=>{
 const bytes=await readFile(new URL('../public/generated/dsp.wasm',import.meta.url));const {instance}=await WebAssembly.instantiate(bytes);
 const modules=catalog(instance.exports),model=newRack(modules);model.macros=newMacros();model.automation=[];
 addMapping(model,modules,0,{id:1,parameter:0,from:220,to:440});addPoint(model,{slot:0,seconds:1,value:.5});
 const snapshots=[];assert.ok(captureSnapshot(snapshots,model,' First '));
 assert.equal(captureSnapshot(snapshots,model,'first'),false);
 assert.equal(snapshotDifference(snapshots[0],model).changed,0);
 applyMacro(model,modules,0,1);model.cables[0].gain=-1;model.automation[0].value=.9;
 const diff=snapshotDifference(snapshots[0],model);assert.equal(diff.changed,1);assert.ok(diff.connectionsChanged&&diff.macrosChanged&&diff.automationChanged);
 assert.equal(snapshots[0].patch.nodes[0].hz,220);
 assert.equal(snapshots[0].patch.automation[0].value,.5);
 assert.throws(()=>{snapshots[0].patch.nodes[0].hz=9;},TypeError);
 for(let i=1;i<16;i++)assert.ok(captureSnapshot(snapshots,model,'Variant '+i));
 assert.equal(captureSnapshot(snapshots,model,'Over limit'),false);
 assert.equal(deleteSnapshot(snapshots,16),false);assert.ok(deleteSnapshot(snapshots,0));assert.equal(snapshots.length,15);
});
import {recallSnapshot} from '../public/snapshots.js';
test('snapshot recall is transactional and produces a validated detached patch',async()=>{
 const bytes=await readFile(new URL('../public/generated/dsp.wasm',import.meta.url));const {instance}=await WebAssembly.instantiate(bytes);
 const dsp=instance.exports,modules=catalog(dsp),model=newRack(modules);model.macros=newMacros();model.automation=[];
 addMapping(model,modules,0,{id:1,parameter:0,from:220,to:440});
 addPoint(model,{slot:0,seconds:.5,value:1});
 const snapshots=[];captureSnapshot(snapshots,model,'Seed');const original=structuredClone(model);
 model.nodes[0].hz=880;model.cables.pop();
 const changed=structuredClone(model);
 assert.equal(recallSnapshot(snapshots[0],()=>{throw Error('reject');}),null);assert.deepEqual(model,changed);
 const recalled=recallSnapshot(snapshots[0],patch=>{compilePatch(dsp,patch,48000);compileAutomation(patch,modules,48000);});
 assert.deepEqual(recalled,original);
 recalled.nodes[0].hz=777;assert.equal(snapshots[0].patch.nodes[0].hz,220);
});
import {PatchHistory} from '../public/history.js';
test('bounded patch history validates transactions, coalesces identical states, and discards redo on divergence',async()=>{
 const bytes=await readFile(new URL('../public/generated/dsp.wasm',import.meta.url));const {instance}=await WebAssembly.instantiate(bytes);
 const dsp=instance.exports,modules=catalog(dsp),model=newRack(modules);model.macros=newMacros();model.automation=[];
 const validate=m=>{compilePatch(dsp,m,48000);compileAutomation(m,modules,48000);};
 const h=new PatchHistory(model,2);assert.equal(h.record(model),false);
 for(const hz of [330,440,550]){model.nodes[0].hz=hz;assert.ok(h.record(model));}
 assert.equal(h.move('undo',()=>{throw Error('reject');}),null);
 assert.equal(h.move('undo',validate).nodes[0].hz,440);
 assert.equal(h.move('undo',validate).nodes[0].hz,330);
 assert.equal(h.move('undo',validate),null);
 const redo=h.move('redo',validate);assert.equal(redo.nodes[0].hz,440);
 redo.nodes[0].hz=660;assert.ok(h.record(redo));assert.equal(h.canRedo,false);
 assert.equal(h.move('undo',validate).nodes[0].hz,440);
});
import {encodePatch,patchFilename,patchMetadata} from '../public/patch-file.js';
test('versioned patch exports deterministic portable data without audio state',async()=>{
 const bytes=await readFile(new URL('../public/generated/dsp.wasm',import.meta.url));const {instance}=await WebAssembly.instantiate(bytes);
 const modules=catalog(instance.exports),model=newRack(modules);model.macros=newMacros();model.automation=[];
 model.monitor=true;model.permission='ignored';model.samples=[1,2];model.history=['ignored'];
 const metadata=patchMetadata(' Test Patch ',['CV','cv','Utility']);
 const encoded=encodePatch(model,metadata);assert.equal(encoded,encodePatch(model,metadata));
 const doc=JSON.parse(encoded);assert.equal(doc.schema,'signalweft.patch');assert.equal(doc.version,1);
 assert.deepEqual(doc.metadata,{name:'Test Patch',tags:['cv','utility']});
 assert.deepEqual(Object.keys(doc.patch),['next','nodes','cables','macros','automation']);
 assert.equal(patchFilename('../ weird/name'),'weird-name.signalweft.json');
 assert.throws(()=>patchMetadata(''),/patch name/);assert.throws(()=>patchMetadata('A',['x'.repeat(33)]),/tags/);
});
import {decodePatch,MAX_PATCH_BYTES} from '../public/patch-file.js';
test('strict patch import round-trips and rejects malformed, oversized, cyclic, or incompatible candidates',async()=>{
 const bytes=await readFile(new URL('../public/generated/dsp.wasm',import.meta.url));const {instance}=await WebAssembly.instantiate(bytes);
 const dsp=instance.exports,modules=catalog(dsp),model=newRack(modules);model.macros=newMacros();model.automation=[];
 addMapping(model,modules,0,{id:1,parameter:0,from:220,to:440});addPoint(model,{slot:0,seconds:1,value:.5});
 const validate=m=>{compilePatch(dsp,m,48000);compileAutomation(m,modules,48000);};
 const metadata=patchMetadata('Test',['cv']),json=encodePatch(model,metadata);
 assert.deepEqual(decodePatch(json,modules,validate),{metadata,patch:model});
 const rejection=mutate=>{const d=JSON.parse(json);mutate(d);assert.throws(()=>decodePatch(JSON.stringify(d),modules,validate));};
 rejection(d=>d.version=2);rejection(d=>d.patch.nodes[1].id=1);rejection(d=>d.patch.nodes[0].code=999);
 rejection(d=>d.patch.nodes[0].controls={3:1});rejection(d=>d.patch.nodes[0].x=-1);rejection(d=>d.patch.cables[0].gain=3);
 rejection(d=>d.patch.cables.push(d.patch.cables[0]));rejection(d=>d.patch.cables.push({from:1,out:0,to:1,in:0}));
 rejection(d=>d.patch.macros[1].mappings.push(d.patch.macros[0].mappings[0]));rejection(d=>d.patch.automation.push(d.patch.automation[0]));
 rejection(d=>d.patch.nodes[0].secret='unexpected');
 assert.throws(()=>decodePatch(' '.repeat(MAX_PATCH_BYTES+1),modules,validate),/size limit/);
 for(let i=2;i<256;i++)assert.ok(addModule(model,0,modules));
 assert.equal(model.nodes.length,256);assert.ok(model.nodes.every(n=>n.x<=8192&&n.y<=8192));
 assert.doesNotThrow(()=>decodePatch(encodePatch(model,metadata),modules,validate));
});
import {newLibrary,readLibrary,writeLibrary,savePreset,removePreset,searchPresets,renamePreset,writeLibraryChecked,replacePreset,retagPreset,duplicatePreset,LIBRARY_KEY,LIBRARY_PREVIOUS_KEY,reviewPreviousPresetLibrary,restorePreviousPresetLibrary} from '../public/preset-library.js';
test('local preset library has deterministic name and tag filters and preserves old data on rejected writes',async()=>{
 const bytes=await readFile(new URL('../public/generated/dsp.wasm',import.meta.url));const {instance}=await WebAssembly.instantiate(bytes);
 const modules=catalog(instance.exports),model=newRack(modules);model.macros=newMacros();model.automation=[];
 let library=newLibrary();library=savePreset(library,model,{name:'Utility pulse',tags:['cv','bench']});
 library=savePreset(library,model,{name:'Filter test',tags:['bench']});
 assert.deepEqual(searchPresets(library,'utility CV').map(e=>e.metadata.name),['Utility pulse']);
 assert.equal(searchPresets(library,'','bench').length,2);assert.equal(searchPresets(library,'filter','cv').length,0);
 assert.throws(()=>savePreset(library,model,{name:'UTILITY PULSE',tags:[]}));
 let raw=null;const storage={getItem:()=>raw,setItem:(_k,v)=>{raw=v;}};
 writeLibrary(storage,library);assert.deepEqual(readLibrary(storage),library);const unchanged=raw;
 assert.throws(()=>writeLibrary(storage,{version:1,entries:Array(65).fill(library.entries[0])}));assert.equal(raw,unchanged);
 const reduced=removePreset(library,'Filter test');assert.equal(reduced.entries.length,1);
 assert.equal(library.entries.length,2);
});
import {toggleFavorite,markRecent} from '../public/preset-library.js';
test('favorite and recent filters preserve ordering, survive storage migration, and prune deletes',()=>{
 let library={version:1,entries:[{metadata:{name:'A',tags:['test']},file:'a',favorite:false},{metadata:{name:'B',tags:[]},file:'b',favorite:false}],recent:[]};
 library=toggleFavorite(library,'A');assert.deepEqual(searchPresets(library,'','','favorites').map(e=>e.metadata.name),['A']);
 library=markRecent(library,'A');library=markRecent(library,'B');library=markRecent(library,'A');
 assert.deepEqual(searchPresets(library,'','','recent').map(e=>e.metadata.name),['A','B']);
 library=removePreset(library,'A');assert.deepEqual(library.recent,['B']);assert.equal(searchPresets(library,'','','favorites').length,0);
 const file=JSON.stringify({schema:'signalweft.patch',version:1,metadata:{name:'Old',tags:[]}});
 const old=readLibrary({getItem:()=>JSON.stringify({version:1,entries:[{file}]})});
 assert.equal(old.entries[0].favorite,false);assert.deepEqual(old.recent,[]);
});
import {readDrafts,writeDraft,DRAFT_KEYS} from '../public/draft.js';
test('alternating autosave slots recover the latest valid patch and preserve a previous revision on failure',async()=>{
 const bytes=await readFile(new URL('../public/generated/dsp.wasm',import.meta.url));const {instance}=await WebAssembly.instantiate(bytes);
 const dsp=instance.exports,modules=catalog(dsp),model=newRack(modules);model.macros=newMacros();model.automation=[];
 const validate=m=>{compilePatch(dsp,m,48000);compileAutomation(m,modules,48000);};
 const map=new Map(),storage={getItem:k=>map.get(k)??null,setItem:(k,v)=>map.set(k,v)},metadata={name:'Draft',tags:[]};
 let state=readDrafts(storage,modules,validate);state=writeDraft(storage,state,model,metadata);
 assert.equal(writeDraft(storage,state,model,metadata),state);
 model.nodes[0].hz=330;state=writeDraft(storage,state,model,metadata);
 let read=readDrafts(storage,modules,validate);assert.equal(read.current.patch.nodes[0].hz,330);assert.equal(read.previous.patch.nodes[0].hz,220);
 model.nodes[0].hz=550;assert.throws(()=>writeDraft({setItem(){throw Error('quota');}},state,model,metadata));
 assert.equal(readDrafts(storage,modules,validate).current.patch.nodes[0].hz,330);
 map.set(DRAFT_KEYS[state.current.slot],'{broken');read=readDrafts(storage,modules,validate);assert.equal(read.current.patch.nodes[0].hz,220);assert.equal(read.invalid.length,1);
});
test('offline shell contains a deterministic manifest of exact local app assets',async()=>{
 const worker=await readFile(new URL('../dist/sw.js',import.meta.url),'utf8');
 const digest=worker.match(/const BUILD="([0-9a-f]{64})";/);assert.ok(digest);
 const paths=JSON.parse(worker.match(/const PATHS=(\[.*\]);/)[1]);
 for(const required of ['index.html','generated/dsp.wasm','worklet.js','draft.js','patch-file.js','manifest.webmanifest','icon.svg'])assert.ok(paths.includes(required));
 assert.ok(paths.some(p=>p.startsWith('_astro/')&&p.endsWith('.js')));
 assert.ok(paths.every(p=>!p.includes('://')&&p!=='sw.js'));
});
import {shareFragment,readShare,MAX_SHARE_CHARS} from '../public/share.js';
test('bounded local share fragment round-trips Unicode patch metadata and rejects invalid data',async()=>{
 const bytes=await readFile(new URL('../public/generated/dsp.wasm',import.meta.url));const {instance}=await WebAssembly.instantiate(bytes);
 const dsp=instance.exports,modules=catalog(dsp),model=newRack(modules);model.macros=newMacros();model.automation=[];
 const validate=m=>{compilePatch(dsp,m,48000);compileAutomation(m,modules,48000);};
 const metadata={name:'測試 rack 🎛',tags:['modulation']},hash=shareFragment(model,metadata);
 assert.ok(/^#patch=[-A-Za-z0-9_]+$/.test(hash));
 assert.deepEqual(readShare(hash,modules,validate),{metadata,patch:model});assert.equal(readShare('#other',modules,validate),null);
 assert.throws(()=>readShare('#patch=!!!',modules,validate));assert.throws(()=>readShare('#patch='+'A'.repeat(MAX_SHARE_CHARS+1),modules,validate));
 for(let i=2;i<256;i++)addModule(model,0,modules);
 for(let i=3;i<=256;i++)model.cables.push({from:i,out:0,to:2,in:0,gain:.5});
 assert.throws(()=>shareFragment(model,metadata),/too large/);
});
import {demoPatches} from '../public/demos.js';
test('six original demonstration probes compile and render bounded deterministic signals',async()=>{
 const bytes=await readFile(new URL('../public/generated/dsp.wasm',import.meta.url));const module=await WebAssembly.compile(bytes);
 const dsp=new WebAssembly.Instance(module).exports,modules=catalog(dsp),demos=demoPatches(modules);
 assert.equal(demos.length,6);
 for(const rate of [44100,48000])for(const demo of demos){
  const validate=m=>{compilePatch(dsp,m,rate);compileAutomation(m,modules,rate);};
  const result=decodePatch(encodePatch(demo.patch,demo.metadata),modules,validate);
  const ids=compilePatch(dsp,result.patch,rate),events=compileAutomation(result.patch,modules,rate);dsp.patch_level(.1);
  let peak=0,j=0;for(let i=0;i<Math.round(rate*.4);i++){
   while(j<events.length&&events[j].frame===i){for(const c of events[j++].controls)dsp.patch_control_live(ids.get(c.id),c.parameter,c.value);}
   const l=dsp.patch_left(),r=dsp.patch_right();assert.ok(Number.isFinite(l)&&Number.isFinite(r)&&Math.abs(l)<=.1&&Math.abs(r)<=.1);
   if(demo.metadata.name==='Stereo polarity probe')assert.equal(l+r,0);
   peak=Math.max(peak,Math.abs(l),Math.abs(r));
  }
  assert.ok(peak>.005,demo.metadata.name);
 }
});
import {peakOf} from '../public/scope.js';
test('scope peak measurement handles silence, negative polarity, and bounded signals',()=>{
 assert.equal(peakOf(new Float32Array(2048)),0);
 assert.equal(peakOf(Float32Array.of(.125,-.25,.0625)),.25);
});
import {createSpectrumReader,dbfs} from '../public/scope.js';
test('actual shared WASM FFT uses Hann amplitude normalization and exact stereo bin positions',async()=>{
 const bytes=await readFile(new URL('../public/generated/dsp.wasm',import.meta.url));const {instance}=await WebAssembly.instantiate(bytes);
 const reader=createSpectrumReader(instance.exports),size=reader.size;
 const a=Float32Array.from({length:size},(_,i)=>.5*Math.sin(2*Math.PI*31*i/size));
 const b=Float32Array.from({length:size},(_,i)=>.25*Math.sin(2*Math.PI*117*i/size));
 const bins=reader.analyze([a,b]);assert.equal(bins[0].length,1025);
 assert.ok(Math.abs(bins[0][31]-.5)<1e-6);assert.ok(Math.abs(bins[1][117]-.25)<1e-6);
 assert.ok(bins[0][117]<1e-6);assert.ok(Math.abs(dbfs(bins[0][31])+6.0206)<.001);
 assert.equal(reader.analyze([a,b]),bins);
});
import {spectrogramColor} from '../public/scope.js';
test('spectrogram palette is bounded, dark at silence, and brighter for louder bins',()=>{
 const dark=spectrogramColor(-180),mid=spectrogramColor(-45),bright=spectrogramColor(0);
 assert.deepEqual(dark,spectrogramColor(-90));assert.deepEqual(bright,spectrogramColor(12));
 assert.ok(mid[1]>dark[1]&&bright[0]>mid[0]);assert.ok([...dark,...mid,...bright].every(v=>v>=0&&v<=255));
});
import {peakText} from '../public/scope.js';
test('spectral peak estimates frequency between FFT bins and reports silence',async()=>{
 const bytes=await readFile(new URL('../public/generated/dsp.wasm',import.meta.url));const {instance}=await WebAssembly.instantiate(bytes);
 const reader=createSpectrumReader(instance.exports),rate=48000,n=reader.size,hz=437.3;
 reader.analyze([Float32Array.from({length:n},(_,i)=>.25*Math.sin(2*Math.PI*i*hz/rate)),new Float32Array(n)]);
 assert.ok(Math.abs(reader.peaks[0].bin*rate/n-hz)<.5);
 assert.ok(Math.abs(reader.peaks[0].amplitude-.25)<.015);
 assert.equal(peakText(reader.peaks[1],rate,n),'No peak');
});
test('shared WASM impulse and sweep generators emit once, respect duration, and reject live settings',async()=>{
 const bytes=await readFile(new URL('../public/generated/dsp.wasm',import.meta.url));const {instance}=await WebAssembly.instantiate(bytes);
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 const out={id:2,code:code('Stereo monitor'),x:280,y:64};
 for(const rate of [8000,48000]){
  let patch={nodes:[{id:1,code:code('Test impulse'),x:32,y:64},out],cables:[{from:1,out:0,to:2,in:0}]};
  compilePatch(dsp,patch,rate);dsp.patch_level(.1);
  for(let i=0;i<rate*.1;i++){const l=dsp.patch_left();if(i===Math.round(rate*.05))assert.ok(l>.09);else assert.equal(l,0);}
  patch.nodes[0]={id:1,code:code('Linear frequency sweep'),controls:{8:100,9:1000,10:.1}};
  const ids=compilePatch(dsp,patch,rate);dsp.patch_level(.1);let peak=0;
  for(let i=0;i<rate*.1;i++)peak=Math.max(peak,Math.abs(dsp.patch_left()));
  assert.ok(peak>.08&&peak<=.1);assert.equal(dsp.patch_left(),0);assert.equal(dsp.patch_control_live(ids.get(1),8,200),0);
 }
});
test('actual WASM pre-monitor meter reports independent RMS and clipping even with monitor silent',async()=>{
 const bytes=await readFile(new URL('../public/generated/dsp.wasm',import.meta.url));const {instance}=await WebAssembly.instantiate(bytes);
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 const model={nodes:[{id:1,code:code('Constant control'),controls:{4:2}},{id:2,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:0,to:2,in:1,gain:.25}]};
 compilePatch(dsp,model,48000);
 for(let i=0;i<128;i++){assert.equal(dsp.patch_left(),0);assert.equal(dsp.patch_right(),0);}
 assert.equal(dsp.patch_take_meter(),128);
 assert.equal(dsp.patch_meter(0,0),2);assert.equal(dsp.patch_meter(0,1),2);assert.equal(dsp.patch_meter(0,2),128);
 assert.equal(dsp.patch_meter(1,0),.5);assert.equal(dsp.patch_meter(1,1),.5);assert.equal(dsp.patch_meter(1,2),0);
 assert.equal(dsp.patch_take_meter(),0);assert.equal(dsp.patch_meter(0,2),0);
});
test('explicit input frame supplies bounded independent channels, and missing input is silent',async()=>{
 const bytes=await readFile(new URL('../public/generated/dsp.wasm',import.meta.url));const {instance}=await WebAssembly.instantiate(bytes);
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1}]};
 compilePatch(dsp,model,48000);dsp.patch_level(.1);
 for(let i=0;i<8192;i++)dsp.patch_left();
 assert.ok(Math.abs(dsp.patch_input_frame(.25,-.5)-.025)<1e-6);assert.ok(Math.abs(dsp.patch_right()+.05)<1e-6);
 assert.ok(Math.abs(dsp.patch_input_frame(5,NaN)-.1)<1e-6);assert.equal(dsp.patch_right(),0);
 assert.equal(dsp.patch_left(),0);assert.equal(dsp.patch_right(),0);
 assert.equal(modules[code('Stereo audio input')].stereoOut,true);
});
import {renderWav,pcm16,wavHeader} from '../public/bounce.js';
test('offline WAV bounce is exact PCM, bounded, deterministic, cancellable, and rejects device input',async()=>{
 const bytes=await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)),module=await WebAssembly.compile(bytes);
 const dsp=new WebAssembly.Instance(module).exports,modules=catalog(dsp),patch=newRack(modules);
 const rate=48000,frames=777,gain=.1,seconds=frames/rate;
 const wav=await renderWav(module,patch,{seconds,rate,gain});
 assert.equal(wav.length,44+4*frames);assert.equal(new TextDecoder().decode(wav.subarray(0,4)),'RIFF');
 const view=new DataView(wav.buffer);assert.equal(view.getUint32(24,true),rate);assert.equal(view.getUint16(22,true),2);assert.equal(view.getUint32(40,true),frames*4);
 compilePatch(dsp,patch,rate);dsp.patch_level(gain);
 for(let i=0;i<frames;i++){assert.equal(view.getInt16(44+i*4,true),pcm16(dsp.patch_left()));assert.equal(view.getInt16(46+i*4,true),pcm16(dsp.patch_right()));}
 assert.deepEqual(await renderWav(module,patch,{seconds,rate,gain}),wav);
 const controller=new AbortController();controller.abort();await assert.rejects(()=>renderWav(module,patch,{signal:controller.signal}),/cancelled/);
 await assert.rejects(()=>renderWav(module,patch,{seconds:31}),/invalid/);
 assert.throws(()=>wavHeader(0,rate));assert.equal(pcm16(-1),-32768);assert.equal(pcm16(1),32767);
 addModule(patch,modules.find(m=>m.name==='Stereo audio input').code,modules);
 await assert.rejects(()=>renderWav(module,patch,{seconds,rate,gain}),/Remove device input/);
});
test('stereo width module preserves mid, collapses to mono, and widens the side through live automation',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 const descriptor=modules[code('Stereo width')];assert.ok(descriptor.stereoIn&&descriptor.stereoOut);
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:descriptor.code,controls:{11:0}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);
 for(let i=0;i<1024;i++)assert.equal(dsp.patch_input_frame(.4,-.2),dsp.patch_right());
 assert.equal(dsp.patch_control_live(ids.get(2),11,2),1);
 for(let i=1;i<=240;i++){const l=dsp.patch_input_frame(.4,-.2),r=dsp.patch_right();assert.ok(Math.abs((l-r)/(l+r)-6*i/240)<.0001);}
 assert.equal(dsp.patch_control(ids.get(2),11,3),0);
 assert.equal(controlsFor('Stereo width')[0].id,11);
});
import {attachSample} from '../public/sample-file.js';
test('local PCM16 WAV attachment is bounded, deterministic, session-only, and plays once through actual WASM',async()=>{
 const binary=await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)),module=await WebAssembly.compile(binary),dsp=new WebAssembly.Instance(module).exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 const model={nodes:[{id:1,code:code('WAV sample player')},{id:2,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1}]};
 // 960 frames of a mathematical stereo DC fixture, no recording.
 const bytes=new Uint8Array(44+960*4),view=new DataView(bytes.buffer);
 for(const [at,s] of [[0,'RIFF'],[8,'WAVE'],[12,'fmt '],[36,'data']])for(let i=0;i<4;i++)bytes[at+i]=s.charCodeAt(i);
 view.setUint32(4,bytes.length-8,true);view.setUint32(16,16,true);view.setUint16(20,1,true);view.setUint16(22,2,true);
 view.setUint32(24,48000,true);view.setUint32(28,192000,true);view.setUint16(32,4,true);view.setUint16(34,16,true);view.setUint32(40,960*4,true);
 for(let i=0;i<960;i++){view.setInt16(44+i*4,16384,true);view.setInt16(46+i*4,-8192,true);}
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);
 assert.equal(dsp.patch_left(),0);
 assert.throws(()=>attachSample(dsp,ids,{id:1,bytes:new Uint8Array(12)}),/Invalid/);
 attachSample(dsp,ids,{id:1,bytes});
 let l=0,r=0;
 for(let i=0;i<960;i++){l=dsp.patch_left();r=dsp.patch_right();assert.ok(l>0&&r<0);assert.ok(Math.abs(l+2*r)<1e-7);}
 assert.ok(l>.04);
 assert.equal(dsp.patch_left(),0);assert.equal(dsp.patch_right(),0);
 compilePatch(dsp,model,48000);dsp.patch_level(.1);
 for(let i=0;i<10;i++)assert.equal(dsp.patch_left(),0);
});
import {duplicateSubgraph} from '../src/lib/rack.mjs';
test('group duplication preserves internal signed cables and controls, rejects invalid drafts, and places cards without overlap',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),model=newRack(modules);
 model.cables[0].gain=-.7;
 model.nodes[0].controls={0:330};
 const unchanged=structuredClone(model);
 assert.equal(duplicateSubgraph(model,[1,2],modules,()=>{throw Error('reject');}),null);
 assert.deepEqual(model,unchanged);
 const ids=duplicateSubgraph(model,[1,2],modules,m=>compilePatch(dsp,m,48000));
 assert.deepEqual(ids,[3,4]);assert.equal(model.nodes.length,4);assert.equal(model.cables.length,4);
 assert.deepEqual(model.cables[2],{from:3,out:0,to:4,in:0,gain:-.7});
 assert.deepEqual(model.nodes[2].controls,{0:330});model.nodes[2].controls[0]=220;assert.equal(model.nodes[0].controls[0],330);
 const after=structuredClone(model);
 assert.equal(duplicateSubgraph(model,[1,99],modules,()=>{}),null);assert.deepEqual(model,after);
 removeModule(model,1);assert.ok(addModule(model,modules.find(m=>m.name==='Gain / mute').code,modules));
 const last=model.nodes.at(-1);assert.ok(model.nodes.slice(0,-1).every(n=>Math.abs(n.x-last.x)>=235||Math.abs(n.y-last.y)>=320));
});
test('large WASM cable batch is atomic and compiles 256 nodes and 1014 edges',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,code=catalog(dsp).find(m=>m.name==='Four-channel stereo mixer').code;
 const model={nodes:[],cables:[]};
 for(let i=1;i<=256;i++){model.nodes.push({id:i,code});for(let offset=1;offset<=Math.min(i-1,4);offset++)model.cables.push({from:i-offset,out:0,to:i,in:offset-1,gain:.25});}
 assert.equal(model.cables.length,1014);assert.equal(compilePatch(dsp,model,48000).size,256);
 // Attempt a duplicate on the existing graph, then prove it still compiles.
 const ptr=dsp.patch_batch_begin(1),view=new DataView(dsp.memory.buffer,ptr,24);
 view.setUint32(0,1,true);view.setUint32(4,0,true);view.setUint32(8,2,true);view.setUint32(12,0,true);view.setFloat64(16,1,true);
 assert.equal(dsp.patch_batch_commit(),0);assert.equal(dsp.patch_compile(),1);
});

test('analytic wavetable is a stable catalog module and renders bounded repeatable frames',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const a=new WebAssembly.Instance(module).exports,b=new WebAssembly.Instance(module).exports;
 const modules=catalog(a),code=name=>modules.find(m=>m.name===name).code;
 assert.equal(code('WAV sample player'),56);assert.equal(code('Wavetable oscillator'),57);
 assert.equal(controlsFor('Wavetable oscillator')[0].id,0);
 const model={nodes:[{id:1,code:57,controls:{0:1600}},{id:2,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:0,to:2,in:1}]};
 for(const dsp of [a,b]){compilePatch(dsp,model,48000);dsp.patch_level(.1);}
 const values=Array.from({length:1024},()=>{const x=a.patch_left();assert.equal(x,a.patch_right());assert.equal(x,b.patch_left());return x;});
 assert.ok(Math.max(...values)>.05&&Math.max(...values)<=.1);
 assert.ok(Math.min(...values)<-.05);
});

test('wavetable morph controls are validated and smoothly reach phase-matched sine',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const a=new WebAssembly.Instance(module).exports,b=new WebAssembly.Instance(module).exports;
 const modules=catalog(a),out=modules.find(m=>m.name==='Stereo monitor').code;
 const model={nodes:[{id:1,code:57,controls:{0:640,12:0}},{id:2,code:out}],cables:[{from:1,out:0,to:2,in:0}]};
 const id=compilePatch(a,model,48000).get(1);model.nodes[0].controls[12]=1;
 compilePatch(b,model,48000);a.patch_level(.1);b.patch_level(.1);
 assert.equal(controlsFor('Wavetable oscillator')[1].id,12);
 assert.equal(a.patch_control(id,12,1.1),0);
 assert.equal(a.patch_control_live(id,12,-.1),0);
 let differ=false;
 for(let i=0;i<120;i++){if(a.patch_left()!==b.patch_left())differ=true;}
 assert.ok(differ);assert.equal(a.patch_control_live(id,12,1),1);
 for(let i=0;i<240;i++){a.patch_left();b.patch_left();}
 for(let i=0;i<1024;i++)assert.equal(a.patch_left(),b.patch_left());
});

test('hard sync module uses its third input for rising-edge reset with bounded continuity',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const a=new WebAssembly.Instance(module).exports,b=new WebAssembly.Instance(module).exports;
 const modules=catalog(a),code=name=>modules.find(m=>m.name===name).code;
 assert.equal(code('Hard sync oscillator'),58);assert.equal(modules[58].inputs,3);
 const model={nodes:[{id:1,code:58,controls:{0:1440}},{id:2,code:code('Constant control'),controls:{4:0}},{id:3,code:code('Stereo monitor')}],cables:[{from:2,out:0,to:1,in:2},{from:1,out:0,to:3,in:0}]};
 const ids=compilePatch(a,model,48000);compilePatch(b,model,48000);a.patch_level(.1);b.patch_level(.1);
 let previous;
 for(let i=0;i<2048;i++){previous=a.patch_left();assert.equal(previous,b.patch_left());}
 assert.equal(a.patch_control(ids.get(2),4,1),1);
 assert.ok(Math.abs(a.patch_left()-previous)<1e-5);
 let differs=false;
 for(let i=0;i<128;i++){const x=a.patch_left();assert.ok(Number.isFinite(x)&&Math.abs(x)<=.1);if(Math.abs(x-b.patch_left())>.001)differs=true;}
 assert.ok(differs);
});

test('frequency modulation input adds explicit Hz deviation without changing amplitude',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const a=new WebAssembly.Instance(module).exports,b=new WebAssembly.Instance(module).exports;
 const modules=catalog(a),code=name=>modules.find(m=>m.name===name).code;
 assert.equal(code('Frequency modulation oscillator'),59);assert.equal(controlsFor('Frequency modulation oscillator')[1].id,13);
 const model={nodes:[{id:1,code:59,controls:{0:400,13:200}},{id:2,code:code('Constant control'),controls:{4:.5}},{id:3,code:code('Stereo monitor')}],cables:[{from:2,out:0,to:1,in:2},{from:1,out:0,to:3,in:0}]};
 const ids=compilePatch(a,model,48000);
 model.nodes[0]={id:1,code:code('Sine oscillator'),controls:{0:500}};model.cables.shift();
 compilePatch(b,model,48000);a.patch_level(.1);b.patch_level(.1);
 for(let i=0;i<1024;i++)assert.ok(Math.abs(a.patch_left()-b.patch_left())<1e-7);
 assert.equal(a.patch_control(ids.get(1),13,2001),0);
 assert.equal(a.patch_control_live(ids.get(1),13,0),1);
});

test('phase modulation and offset share a phase-matched endpoint and preserve carrier time',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const a=new WebAssembly.Instance(module).exports,b=new WebAssembly.Instance(module).exports;
 const modules=catalog(a),code=name=>modules.find(m=>m.name===name).code;
 assert.equal(code('Phase modulation oscillator'),60);
 const model={nodes:[{id:1,code:60,controls:{0:640,14:.25,15:.5}},{id:2,code:code('Constant control'),controls:{4:-.5}},{id:3,code:code('Stereo monitor')}],cables:[{from:2,out:0,to:1,in:2},{from:1,out:0,to:3,in:0}]};
 const ids=compilePatch(a,model,48000);
 model.nodes[0]={id:1,code:code('Sine oscillator'),controls:{0:640}};model.cables.shift();
 compilePatch(b,model,48000);a.patch_level(.1);b.patch_level(.1);
 for(let i=0;i<1024;i++)assert.ok(Math.abs(a.patch_left()-b.patch_left())<1e-7);
 assert.deepEqual(controlsFor('Phase modulation oscillator').map(c=>c.id),[0,14,15]);
 assert.equal(a.patch_control(ids.get(1),14,1.1),0);
 assert.equal(a.patch_control_live(ids.get(1),15,4.1),0);
 assert.equal(a.patch_control_live(ids.get(1),14,0),1);
 assert.equal(a.patch_control_live(ids.get(1),15,0),1);
 for(let i=0;i<240;i++){a.patch_left();b.patch_left();}
 for(let i=0;i<128;i++)assert.ok(Math.abs(a.patch_left()-b.patch_left())<1e-7);
});

test('additive partial count is bounded, deterministic, and ramps to the fundamental',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const a=new WebAssembly.Instance(module).exports,b=new WebAssembly.Instance(module).exports;
 const modules=catalog(a),code=name=>modules.find(m=>m.name===name).code;
 assert.equal(code('Additive oscillator'),61);
 assert.deepEqual(controlsFor('Additive oscillator').map(c=>c.id),[0,16,21]);
 const model={nodes:[{id:1,code:61,controls:{0:240,16:16}},{id:2,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0}]};
 const ids=compilePatch(a,model,48000);
 model.nodes[0]={id:1,code:code('Sine oscillator'),controls:{0:240}};
 compilePatch(b,model,48000);a.patch_level(.1);b.patch_level(.1);
 let differs=false;
 for(let i=0;i<1000;i++){const x=a.patch_left();assert.ok(Math.abs(x)<=.1);if(Math.abs(x-b.patch_left())>.001)differs=true;}
 assert.ok(differs);assert.equal(a.patch_control(ids.get(1),16,17),0);
 assert.equal(a.patch_control_live(ids.get(1),16,1),1);
 for(let i=0;i<240;i++){a.patch_left();b.patch_left();}
 for(let i=0;i<512;i++)assert.ok(Math.abs(a.patch_left()-b.patch_left())<1e-7);
});

test('oversampling quality is opt-in, restart-only, rate-adaptive, and DC-normalized',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const a=new WebAssembly.Instance(module).exports,b=new WebAssembly.Instance(module).exports;
 const modules=catalog(a),code=name=>modules.find(m=>m.name===name).code;
 assert.ok(controlsFor('Soft waveshaper').every(c=>c.restart));
 for(const rate of [48000,96000,192000]){
  const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:code('Soft waveshaper'),controls:{17:1,18:4,19:.5}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0}]};
  const ids=compilePatch(a,model,rate);
  model.nodes[1].controls[17]=0;compilePatch(b,model,rate);
  a.patch_level(.1);b.patch_level(.1);
  assert.equal(a.patch_control_live(ids.get(2),17,0),0);
  assert.equal(a.patch_control(ids.get(2),17,.5),0);
  let differs=false;
  for(let i=0;i<2048;i++){const x=a.patch_input_frame(.25,0),y=b.patch_input_frame(.25,0);if(Math.abs(x-y)>1e-6)differs=true;}
  assert.equal(differs,rate<=96000);
  assert.ok(Math.abs(a.patch_input_frame(.25,0)-b.patch_input_frame(.25,0))<1e-7);
 }
});

test('sub oscillator produces exact octave division in the compiled rack',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const a=new WebAssembly.Instance(module).exports,b=new WebAssembly.Instance(module).exports;
 const modules=catalog(a),code=name=>modules.find(m=>m.name===name).code;
 assert.equal(code('Sub oscillator'),62);
 for(const octaves of [1,2,3]){
  const model={nodes:[{id:1,code:62,controls:{0:960,20:octaves}},{id:2,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0}]};
  const ids=compilePatch(a,model,48000);
  model.nodes[0]={id:1,code:code('Sine oscillator'),controls:{0:960/2**octaves}};
  compilePatch(b,model,48000);a.patch_level(.1);b.patch_level(.1);
  for(let i=0;i<1024;i++)assert.equal(a.patch_left(),b.patch_left());
  assert.equal(a.patch_control(ids.get(1),20,4),0);
 }
});

test('phase-aligned reset port is stable and a held gate cannot repeatedly reset',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 for(const name of ['Sine oscillator','Sub oscillator','Additive oscillator'])assert.equal(modules[code(name)].inputs,3);
 const model={nodes:[{id:1,code:code('Sine oscillator'),controls:{0:480,21:.25}},{id:2,code:code('Constant control'),controls:{4:0}},{id:3,code:code('Stereo monitor')}],cables:[{from:2,out:0,to:1,in:2},{from:1,out:0,to:3,in:0}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);
 for(let i=0;i<8192;i++)dsp.patch_left();
 assert.equal(dsp.patch_control(ids.get(2),4,1),1);
 const peak=dsp.patch_left();assert.ok(peak>.099);
 const next=dsp.patch_left();assert.ok(next<peak);
 assert.equal(dsp.patch_control_live(ids.get(1),21,.75),1);
 assert.ok(dsp.patch_left()>0);
 assert.equal(dsp.patch_control(ids.get(2),4,0),1);dsp.patch_left();
 assert.equal(dsp.patch_control(ids.get(2),4,1),1);
 assert.ok(dsp.patch_left()<-.099);
});

test('unison normalized voice bank matches sine when detune is zero and spreads smoothly',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const a=new WebAssembly.Instance(module).exports,b=new WebAssembly.Instance(module).exports;
 const modules=catalog(a),code=name=>modules.find(m=>m.name===name).code;
 assert.equal(code('Unison oscillator'),63);
 const model={nodes:[{id:1,code:63,controls:{0:440,22:7,23:0}},{id:2,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0}]};
 const ids=compilePatch(a,model,48000);
 model.nodes[0]={id:1,code:code('Sine oscillator'),controls:{0:440}};
 compilePatch(b,model,48000);a.patch_level(.1);b.patch_level(.1);
 for(let i=0;i<1024;i++)assert.ok(Math.abs(a.patch_left()-b.patch_left())<1e-7);
 assert.equal(a.patch_control(ids.get(1),22,8),0);
 assert.equal(a.patch_control_live(ids.get(1),23,60),1);
 let differs=false;
 for(let i=0;i<1024;i++){const x=a.patch_left();assert.ok(Math.abs(x)<=.1);if(Math.abs(x-b.patch_left())>.001)differs=true;}
 assert.ok(differs);
 assert.equal(a.patch_control_live(ids.get(1),22,1),1);
 for(let i=0;i<240;i++){a.patch_left();b.patch_left();}
 for(let i=0;i<512;i++)assert.ok(Math.abs(a.patch_left()-b.patch_left())<1e-7);
});

test('stereo matrix keeps true stereo ports and supports signed width and crossfeed',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 const matrix=modules[code('Mid/side matrix')];
 assert.equal(matrix.code,64);assert.ok(matrix.stereoIn&&matrix.stereoOut);
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:64,controls:{24:1,25:1,26:0,27:0}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);
 let left;
 for(let i=0;i<8192;i++)left=dsp.patch_input_frame(.5,-.25);
 assert.ok(Math.abs(left+2*dsp.patch_right())<1e-7);
 assert.equal(dsp.patch_control_live(ids.get(2),25,-1),1);
 for(let i=1;i<=240;i++){
  const l=dsp.patch_input_frame(.5,-.25),r=dsp.patch_right();
  assert.ok(Math.abs((l-r)/(l+r)-3*(1-2*i/240))<1e-5);
 }
 assert.equal(dsp.patch_control(ids.get(2),24,2.1),0);
 for(const [id,value] of [[24,0],[25,0],[26,1],[27,1]])assert.equal(dsp.patch_control(ids.get(2),id,value),1);
 const l=dsp.patch_input_frame(.5,-.25),r=dsp.patch_right();assert.ok(Math.abs(l-2*r)<1e-7);
});

test('pink noise is a bounded deterministic source in independent WASM instances',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const a=new WebAssembly.Instance(module).exports,b=new WebAssembly.Instance(module).exports;
 const modules=catalog(a),code=name=>modules.find(m=>m.name===name).code;
 assert.equal(code('Pink noise'),65);assert.equal(modules[65].inputs,0);
 const model={nodes:[{id:1,code:65},{id:2,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:0,to:2,in:1}]};
 for(const dsp of [a,b]){compilePatch(dsp,model,48000);dsp.patch_level(.1);}
 let power=0;
 for(let i=0;i<4096;i++){const x=a.patch_left();assert.equal(x,b.patch_left());assert.equal(x,a.patch_right());assert.ok(Math.abs(x)<=.1);power+=x*x;}
 assert.ok(power>0.01);
});

test('seeded stepped voltage is repeatable and preserves exact sample-clock holds',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const a=new WebAssembly.Instance(module).exports,b=new WebAssembly.Instance(module).exports;
 const modules=catalog(a),code=name=>modules.find(m=>m.name===name).code;
 assert.equal(code('Random stepped voltage'),66);
 const model={nodes:[{id:1,code:66,controls:{28:40,29:123}},{id:2,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0}]};
 const ids=compilePatch(a,model,48000);compilePatch(b,model,48000);a.patch_level(.1);b.patch_level(.1);
 let previous,changed=0;
 for(let i=0;i<6000;i++){
  const x=a.patch_left();assert.equal(x,b.patch_left());
  if(i>1200&&i%1200===0){assert.ok(Math.abs(x-previous)>.0001);changed++;}
  else if(i>2400&&i%1200!==0)assert.ok(Math.abs(x-previous)<1e-6);
  previous=x;
 }
 assert.equal(changed,3);assert.equal(a.patch_control(ids.get(1),29,1.5),0);
 assert.equal(a.patch_control_live(ids.get(1),29,2),0);
 assert.equal(a.patch_control_live(ids.get(1),28,2),1);
});

test('smooth random generator shares seeded knots with stepped voltage without intermediate jumps',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const a=new WebAssembly.Instance(module).exports,b=new WebAssembly.Instance(module).exports;
 const modules=catalog(a),code=name=>modules.find(m=>m.name===name).code;
 assert.equal(code('Random smooth voltage'),67);
 const model={nodes:[{id:1,code:67,controls:{28:40,29:123}},{id:2,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0}]};
 compilePatch(a,model,48000);model.nodes[0].code=66;compilePatch(b,model,48000);a.patch_level(.1);b.patch_level(.1);
 let previous,between=false;
 for(let i=0;i<6000;i++){
  const x=a.patch_left(),y=b.patch_left();
  if(i%1200===0)assert.equal(x,y);
  if(i>2400){assert.ok(Math.abs(x-previous)<.001);if(Math.abs(x-y)>.001)between=true;}
  previous=x;
 }
 assert.ok(between);
});

test('random trigger has exact opportunities, repeatable seed, and bounded pulse duration',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const a=new WebAssembly.Instance(module).exports,b=new WebAssembly.Instance(module).exports;
 const modules=catalog(a),code=name=>modules.find(m=>m.name===name).code;
 assert.equal(code('Random trigger'),68);
 const model={nodes:[{id:1,code:68,controls:{28:40,29:123,30:1,31:2}},{id:2,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0}]};
 const ids=compilePatch(a,model,48000);compilePatch(b,model,48000);a.patch_level(.1);b.patch_level(.1);
 for(let i=0;i<7200;i++){
  const x=a.patch_left();assert.equal(x,b.patch_left());
  const high=i>=1199&&(i-1199)%1200<96;
  assert.equal(x>0,high);
 }
 assert.equal(a.patch_control_live(ids.get(1),29,22),0);
 assert.equal(a.patch_control_live(ids.get(1),30,0),1);
 for(let i=0;i<2400;i++)a.patch_left();
 for(let i=0;i<1200;i++)assert.equal(a.patch_left(),0);
});

test('authored segment envelope renders exact duration and target in WASM',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 assert.equal(code('Multi-segment envelope'),69);
 const model={nodes:[{id:1,code:code('Constant control'),controls:{4:0}},{id:2,code:69,controls:{32:2,33:.001,34:1,35:.002,36:0}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);
 for(let i=0;i<8192;i++)assert.equal(dsp.patch_left(),0);
 assert.equal(dsp.patch_control(ids.get(1),4,1),1);
 for(let i=1;i<=48;i++)assert.ok(Math.abs(dsp.patch_left()-.1*i/48)<1e-7);
 for(let i=1;i<=96;i++)assert.ok(Math.abs(dsp.patch_left()-.1*(1-i/96))<1e-7);
 for(let i=0;i<48;i++)assert.equal(dsp.patch_left(),0);
 assert.equal(dsp.patch_control(ids.get(2),32,2.5),0);
 assert.equal(dsp.patch_control_live(ids.get(2),34,.5),0);
});

test('loopable envelope repeats on held gate and completes the current cycle on release',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 const model={nodes:[{id:1,code:code('Constant control'),controls:{4:0}},{id:2,code:69,controls:{32:2,33:.001,34:1,35:.001,36:0,41:1,42:2}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);
 for(let i=0;i<8192;i++)dsp.patch_left();
 dsp.patch_control(ids.get(1),4,1);
 for(let cycle=0;cycle<3;cycle++){
  for(let i=1;i<=48;i++)assert.ok(Math.abs(dsp.patch_left()-.1*i/48)<1e-7);
  if(cycle===2)dsp.patch_control(ids.get(1),4,0);
  for(let i=1;i<=48;i++)assert.ok(Math.abs(dsp.patch_left()-.1*(1-i/48))<1e-7);
 }
 for(let i=0;i<96;i++)assert.equal(dsp.patch_left(),0);
 assert.equal(dsp.patch_control(ids.get(2),42,.5),0);
 assert.equal(dsp.patch_control_live(ids.get(2),41,0),0);
});

test('ADSR exponential attack and release are independently authored and exact at endpoints',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 const model={nodes:[{id:1,code:code('Constant control'),controls:{4:0}},{id:2,code:code('ADSR envelope'),controls:{43:1,44:1,45:.001,46:0,47:1,48:.002}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);
 for(let i=0;i<8192;i++)dsp.patch_left();
 const progress=t=>(1-Math.exp(-5*t))/(1-Math.exp(-5));
 dsp.patch_control(ids.get(1),4,1);
 for(let i=1;i<=48;i++)assert.ok(Math.abs(dsp.patch_left()-.1*progress(i/48))<1e-7);
 dsp.patch_control(ids.get(1),4,0);
 for(let i=1;i<=96;i++)assert.ok(Math.abs(dsp.patch_left()-.1*(1-progress(i/96)))<1e-7);
 assert.equal(dsp.patch_left(),0);assert.equal(dsp.patch_control_live(ids.get(2),43,0),0);
});

test('dual envelope exposes independent gates and outputs rather than stereo-pair linking',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 const dual=modules[code('Dual ADSR envelope')];assert.equal(dual.code,70);assert.ok(!dual.stereoIn&&!dual.stereoOut);
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:70,controls:{45:.001,46:0,47:1,48:.001,51:.002,52:0,53:1,54:.002}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 compilePatch(dsp,model,48000);dsp.patch_level(.1);
 for(let i=0;i<8192;i++)dsp.patch_input_frame(0,0);
 for(let i=1;i<=48;i++){assert.ok(Math.abs(dsp.patch_input_frame(1,0)-.1*i/48)<1e-7);assert.equal(dsp.patch_right(),0);}
 for(let i=1;i<=96;i++){
  const l=dsp.patch_input_frame(0,1),r=dsp.patch_right();
  assert.ok(Math.abs(l-.1*Math.max(0,1-i/48))<1e-7);
  assert.ok(Math.abs(r-.1*i/96)<1e-7);
 }
});

test('independently set envelope gate hysteresis avoids chatter and releases on zero',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:70,controls:{45:0,46:0,47:1,48:0,51:0,52:0,53:1,54:0,55:.7,56:.2,57:.3,58:.1}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);
 for(let i=0;i<8192;i++)dsp.patch_input_frame(0,0);
 for(const [l,r,expectedLeft,expectedRight] of [[.6,.4,false,true],[.8,.25,true,true],[.55,.15,true,false],[.49,.25,false,false],[.8,.4,true,true],[0,0,false,false]]){
  assert.equal(dsp.patch_input_frame(l,r)>0,expectedLeft);
  assert.equal(dsp.patch_right()>0,expectedRight);
 }
 assert.equal(dsp.patch_control(ids.get(2),55,0),0);
 assert.equal(dsp.patch_control_live(ids.get(2),55,.5),0);
});

test('transient detector emits bounded pulse and separate novelty with holdoff',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 const descriptor=modules[code('Transient detector')];assert.equal(descriptor.code,71);assert.ok(!descriptor.stereoOut);
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:71,controls:{59:.1,60:100,61:2}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);
 let triggers=0,prior=false,highFrames=0,novelty=false;
 for(let i=0;i<12000;i++){
  const input=[0,2400,7200].some(start=>i>=start&&i<start+240)?1:0;
  const high=dsp.patch_input_frame(input,0)>0;const n=dsp.patch_right();assert.ok(n>=0&&n<=.1);
  if(n>.001)novelty=true;if(high&&!prior)triggers++;if(high)highFrames++;prior=high;
 }
 assert.equal(triggers,2);assert.equal(highFrames,192);assert.ok(novelty);
 assert.equal(dsp.patch_control_live(ids.get(2),60,50),1);
});

test('peak and RMS detector exposes independent normalized control outputs',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 const descriptor=modules[code('Peak and RMS detector')];assert.equal(descriptor.code,72);assert.ok(!descriptor.stereoOut);
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:72,controls:{62:20,63:10}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);
 for(let i=0;i<8192;i++)dsp.patch_input_frame(0,0);
 for(let i=1;i<=480;i++){
  assert.ok(Math.abs(dsp.patch_input_frame(-.5,0)-.05)<1e-7);
  assert.ok(Math.abs(dsp.patch_right()-.05*Math.sqrt(1-Math.exp(-i/480)))<1e-7);
 }
 assert.ok(Math.abs(dsp.patch_input_frame(0,0)-.05*Math.exp(-1/960))<1e-7);
 assert.equal(dsp.patch_control_live(ids.get(2),63,1),1);
});

test('rectifier and comparator route signed CV with complementary non-stereo gates',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 assert.equal(code('CV rectifier'),73);assert.equal(code('CV comparator'),74);
 assert.ok(!modules[74].stereoIn&&!modules[74].stereoOut);
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:73,controls:{64:2}},{id:3,code:74,controls:{65:0,66:.2}},{id:4,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0},{from:1,out:1,to:3,in:1},{from:3,out:0,to:4,in:0},{from:3,out:1,to:4,in:1}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);
 for(const [l,r,want] of [[-.8,.4,true],[-.3,.35,true],[.8,.4,false],[-.3,.35,false],[-.8,.4,true]]){
  assert.equal(dsp.patch_input_frame(l,r)>0,want);
  assert.equal(dsp.patch_right()>0,!want);
 }
 assert.equal(dsp.patch_control(ids.get(2),64,1.5),0);
 assert.equal(dsp.patch_control_live(ids.get(2),64,0),0);
});

test('ladder filter modes and feedback have expected DC response in compiled WASM',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 assert.equal(code('Ladder filter'),75);
 for(const mode of [0,1,2]){
  const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:75,controls:{67:1000,68:2,69:mode}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0}]};
  const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);
  let x;for(let i=0;i<12000;i++)x=dsp.patch_input_frame(.6,0);
  assert.ok(Math.abs(x-(mode===0?.02:0))<1e-7);
  assert.equal(dsp.patch_control_live(ids.get(2),69,1),0);
  assert.equal(dsp.patch_control_live(ids.get(2),68,0),1);
 }
});

test('notch cancels the center tone while all-pass retains energy and reverses phase',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 assert.equal(code('Notch filter'),76);assert.equal(code('All-pass filter'),77);
 const model={nodes:[{id:1,code:code('Sine oscillator'),controls:{0:1000}},{id:2,code:76,controls:{6:1000,7:1}},{id:3,code:77,controls:{6:1000,7:1}},{id:4,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:0,to:3,in:0},{from:2,out:0,to:4,in:0},{from:3,out:0,to:4,in:1}]};
 compilePatch(dsp,model,48000);dsp.patch_level(.1);
 let power=0;
 for(let i=0;i<9600;i++){
  const l=dsp.patch_left(),r=dsp.patch_right();
  if(i>=4800){assert.ok(Math.abs(l)<1e-7);power+=r*r;assert.ok(Math.abs(r+.1*Math.sin(2*Math.PI*1000*i/48000))<1e-6);}
 }
 assert.ok(Math.abs(power/4800-.005)<1e-7);
});

test('parallel resonators expose independent band outputs and preserve unaffected tuning',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 assert.equal(code('Parallel resonators'),78);assert.ok(!modules[78].stereoOut);
 const model={nodes:[{id:1,code:code('Sine oscillator'),controls:{0:440}},{id:2,code:78,controls:{70:440,71:4,72:880,73:4}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);
 let l=0,r=0;
 for(let i=0;i<24000;i++){const a=dsp.patch_left(),b=dsp.patch_right();if(i>=12000){l+=a*a;r+=b*b;}}
 assert.ok(l>r*10);
 assert.equal(dsp.patch_control_live(ids.get(2),72,440),1);
 l=0;r=0;
 for(let i=0;i<24000;i++){const a=dsp.patch_left(),b=dsp.patch_right();if(i>=12000){l+=a*a;r+=b*b;}}
 assert.ok(Math.abs(l-r)<1e-5);
});

test('resonator bank has bounded damping and the live wet/dry ramp reaches exact dry output',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 assert.equal(code('Resonator bank'),79);
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:79,controls:{74:440,75:660,76:880,77:1320,78:0,79:1}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);
 let peak=0;for(let i=0;i<4800;i++){const x=dsp.patch_input_frame(i===0?1:0,0);peak=Math.max(peak,Math.abs(x));}
 assert.ok(peak>0&&peak<=.1);
 assert.equal(dsp.patch_control(ids.get(2),78,1.1),0);
 assert.equal(dsp.patch_control_live(ids.get(2),78,1),1);
 assert.equal(dsp.patch_control_live(ids.get(2),79,0),1);
 for(let i=0;i<8192;i++)dsp.patch_input_frame(.25,0);
 assert.ok(Math.abs(dsp.patch_input_frame(.25,0)-.025)<1e-7);
});

test('formant profiles produce distinct original spectral responses and validate restart-only selection',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 assert.equal(code('Formant filter'),80);
 const model={nodes:[{id:1,code:code('Sine oscillator'),controls:{0:800}},{id:2,code:80,controls:{80:0,81:0,82:1}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0}]};
 const powers=[];
 for(const profile of [0,2]){
  model.nodes[1].controls[80]=profile;
  const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);
  let p=0;for(let i=0;i<24000;i++){const x=dsp.patch_left();if(i>=12000)p+=x*x;}powers.push(p);
  assert.equal(dsp.patch_control_live(ids.get(2),80,1),0);
  assert.equal(dsp.patch_control(ids.get(2),80,1.5),0);
 }
 assert.ok(powers[0]>5*powers[1]);
});

test('complementary crossover recombines independently modulated bands sample by sample',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 assert.equal(code('Crossover band split'),81);assert.ok(!modules[81].stereoOut);
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:81,controls:{83:1000}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);
 for(let i=0;i<8192;i++)dsp.patch_input_frame(0,0);
 assert.equal(dsp.patch_control_live(ids.get(2),83,3200),1);
 for(let i=0;i<4096;i++){const input=.25*Math.sin(i*.1),cv=Math.sin(i*.05);const low=dsp.patch_input_frame(input,cv),high=dsp.patch_right();assert.ok(Math.abs(low+high-.1*input)<1e-7);}
});

test('multiband dynamics is transparent by default and applies independent low-band compression',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 assert.equal(code('Multiband dynamics'),82);
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:82},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0}]};
 compilePatch(dsp,model,48000);dsp.patch_level(.1);
 for(let i=0;i<8192;i++)dsp.patch_input_frame(0,0);
 for(let i=0;i<2048;i++){const x=.6*Math.sin(i*.2);assert.ok(Math.abs(dsp.patch_input_frame(x,0)-.1*x)<1e-7);}
 model.nodes[1].controls={86:.25,87:2,93:0,94:0};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);
 let x;for(let i=0;i<8192;i++)x=dsp.patch_input_frame(1,0);
 assert.ok(Math.abs(x-.05)<1e-7);assert.equal(dsp.patch_control_live(ids.get(2),87,4),0);
 assert.equal(dsp.patch_control_live(ids.get(2),92,0),1);
 for(let i=0;i<240;i++)x=dsp.patch_input_frame(1,0);
 assert.ok(Math.abs(x-.1)<1e-7);
});

test('transient shaper independently accentuates attacks and reduces tails with dry bypass',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 assert.equal(code('Transient shaper'),83);
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:83,controls:{95:1,96:-1,97:1}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);
 for(let i=0;i<8192;i++)dsp.patch_input_frame(0,0);
 assert.ok(dsp.patch_input_frame(.5,0)>.05);
 for(let i=0;i<2400;i++)dsp.patch_input_frame(.5,0);
 let cut=false;for(let i=0;i<480;i++){if(dsp.patch_input_frame(.1,0)<.01)cut=true;}assert.ok(cut);
 assert.equal(dsp.patch_control_live(ids.get(2),97,0),1);
 for(let i=0;i<240;i++)dsp.patch_input_frame(.25,0);
 assert.ok(Math.abs(dsp.patch_input_frame(.25,0)-.025)<1e-7);
});

test('soft saturation curves have distinct exact DC transfer and quality compatibility',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 for(const [mode,expected] of [[0,Math.tanh(1)],[1,.5],[2,23/27],[3,2/Math.PI*Math.atan(Math.PI/2)]]){
  const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:code('Soft waveshaper'),controls:{17:1,18:2,19:1,98:mode}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0}]};
  const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);
  let x;for(let i=0;i<8192;i++)x=dsp.patch_input_frame(.5,0);
  assert.ok(Math.abs(x-.1*expected)<1e-7);
  assert.equal(dsp.patch_control_live(ids.get(2),98,2),0);
  assert.equal(dsp.patch_control(ids.get(2),98,2.5),0);
 }
});

test('asymmetric diode has independently expected positive and negative headroom',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 assert.equal(code('Asymmetric diode shaper'),84);
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:84,controls:{18:2,99:1}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);
 let x;for(let i=0;i<8192;i++)x=dsp.patch_input_frame(.5,0);
 assert.ok(Math.abs(x-.025*(1-Math.exp(-4)))<1e-7);
 assert.ok(Math.abs(dsp.patch_input_frame(-.5,0)+.1*(1-Math.exp(-1)))<1e-7);
 assert.equal(dsp.patch_control(ids.get(2),98,1),0);
 assert.equal(dsp.patch_control_live(ids.get(2),99,0),0);
});

test('tape coloration matches biased dc transfer and supports a live dry ramp',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 assert.equal(code('Tape coloration'),85);
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:85,controls:{100:3,101:.15,102:0,103:.25,104:1}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);
 let x;for(let i=0;i<8192;i++)x=dsp.patch_input_frame(.5,0);
 const bias=Math.tanh(.45);assert.ok(Math.abs(x-.1*(Math.tanh(1.95)-bias)/(1+Math.abs(bias)))<1e-7);
 assert.equal(dsp.patch_control_live(ids.get(2),104,0),1);
 for(let i=0;i<240;i++)dsp.patch_input_frame(.5,0);
 assert.ok(Math.abs(dsp.patch_input_frame(.5,0)-.05)<1e-7);
});

test('amp tone controls can mute bands independently and dry mix remains transparent',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 assert.equal(code('Amplifier tone stack'),86);
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:86,controls:{105:4,106:0,107:0,108:0,109:1,110:1}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);
 for(let i=0;i<8192;i++)assert.equal(dsp.patch_input_frame(.5*Math.sin(i*.1),0),0);
 assert.equal(dsp.patch_control_live(ids.get(2),108,1),1);
 let peak=0;for(let i=0;i<2048;i++)peak=Math.max(peak,Math.abs(dsp.patch_input_frame(.5*Math.sin(i*.5),0)));
 assert.ok(peak>.01);
 assert.equal(dsp.patch_control_live(ids.get(2),110,0),1);
 for(let i=0;i<240;i++)dsp.patch_input_frame(.25,0);
 assert.ok(Math.abs(dsp.patch_input_frame(.25,0)-.025)<1e-7);
});

test('caller-selected synthetic stereo impulse convolves exactly and rejects oversized kernels atomically',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=new WebAssembly.Instance(module).exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 assert.equal(code('WAV impulse convolver'),87);assert.ok(modules[87].stereoIn&&modules[87].stereoOut);
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:87},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,model,48000);
 const wav=(frames,rate=48000)=>{
  const bytes=new Uint8Array(44+frames.length*4),v=new DataView(bytes.buffer);
  for(const [at,s] of [[0,'RIFF'],[8,'WAVE'],[12,'fmt '],[36,'data']])for(let i=0;i<4;i++)bytes[at+i]=s.charCodeAt(i);
  v.setUint32(4,bytes.length-8,true);v.setUint32(16,16,true);v.setUint16(20,1,true);v.setUint16(22,2,true);v.setUint32(24,rate,true);v.setUint32(28,rate*4,true);v.setUint16(32,4,true);v.setUint16(34,16,true);v.setUint32(40,frames.length*4,true);
  frames.forEach(([l,r],i)=>{v.setInt16(44+i*4,l,true);v.setInt16(46+i*4,r,true);});return bytes;
 };
 const bytes=wav([[16384,8192],[-8192,16384],[4096,0]]);
 dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(0,0);
 assert.ok(Math.abs(dsp.patch_input_frame(.25,-.5)-.025)<1e-7);assert.ok(Math.abs(dsp.patch_right()+.05)<1e-7);
 attachSample(dsp,ids,{id:2,bytes});
 assert.throws(()=>attachSample(dsp,ids,{id:2,bytes:wav(Array.from({length:16385},()=>[0,0]))}),/Invalid or oversized/);
 for(const [i,expected] of [[0,[.05,.025]],[1,[-.025,.05]],[2,[.0125,0]],[3,[0,0]]]){
  const l=dsp.patch_input_frame(i===0?1:0,i===0?1:0);assert.ok(Math.abs(l-expected[0])<1e-7);assert.ok(Math.abs(dsp.patch_right()-expected[1])<1e-7);
 }
 assert.equal(dsp.patch_control_live(ids.get(2),111,0),1);
});

test('partitioned impulse tail has no extra block latency in WASM',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:87},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,model,48000);const n=1025,bytes=new Uint8Array(44+n*4),v=new DataView(bytes.buffer);
 for(const [at,s] of [[0,'RIFF'],[8,'WAVE'],[12,'fmt '],[36,'data']])for(let i=0;i<4;i++)bytes[at+i]=s.charCodeAt(i);
 v.setUint32(4,bytes.length-8,true);v.setUint32(16,16,true);v.setUint16(20,1,true);v.setUint16(22,2,true);v.setUint32(24,48000,true);v.setUint32(28,192000,true);v.setUint16(32,4,true);v.setUint16(34,16,true);v.setUint32(40,n*4,true);
 v.setInt16(44,8192,true);v.setInt16(44+128*4+2,-8192,true);v.setInt16(44+1024*4,4096,true);
 dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(0,0);
 attachSample(dsp,ids,{id:2,bytes});
 for(let i=0;i<1400;i++){
  const l=dsp.patch_input_frame(i===0?1:0,i===0?1:0),r=dsp.patch_right();
  assert.ok(Math.abs(l-(i===0?.025:i===1024?.0125:0))<1e-7);
  assert.ok(Math.abs(r-(i===128?-.025:0))<1e-7);
 }
});

test('stereo cabinet keeps channels isolated and exact dry endpoint without an IR',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 assert.equal(code('Stereo cabinet filter'),88);assert.ok(modules[88].stereoIn&&modules[88].stereoOut);
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:88},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);
 let p=0;for(let i=0;i<8192;i++){const l=dsp.patch_input_frame(.5*Math.sin(i*.07),0);p+=l*l;assert.equal(dsp.patch_right(),0);}
 assert.ok(p>.01);assert.equal(dsp.patch_control_live(ids.get(2),116,0),1);
 for(let i=0;i<240;i++)dsp.patch_input_frame(.25,-.5);
 assert.ok(Math.abs(dsp.patch_input_frame(.25,-.5)-.025)<1e-7);
 assert.ok(Math.abs(dsp.patch_right()+.05)<1e-7);
});

test('rotary modulation has opposed stereo shading with exact dry endpoint',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 assert.equal(code('Rotary stereo modulation'),89);assert.ok(modules[89].stereoOut&&!modules[89].stereoIn);
 const model={nodes:[{id:1,code:code('Constant control'),controls:{4:.5}},{id:2,code:89,controls:{117:2,118:1,119:1}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);
 let differing=false;
 for(let i=0;i<16000;i++){
  const l=dsp.patch_left(),r=dsp.patch_right();
  if(i>8192){assert.ok(Math.abs(l+r-.075)<1e-7);if(Math.abs(l-r)>.01)differing=true;}
 }
 assert.ok(differing);assert.equal(dsp.patch_control_live(ids.get(2),119,0),1);
 for(let i=0;i<240;i++)dsp.patch_left();
 assert.ok(Math.abs(dsp.patch_left()-.05)<1e-7&&Math.abs(dsp.patch_right()-.05)<1e-7);
});

test('multi-tap delay preserves signed overlapping echoes with a transparent dry endpoint',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 assert.equal(code('Multi-tap delay'),90);
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:90,controls:{120:1,121:.5,122:2,123:-.25,124:2,125:.125,126:3,127:.5}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(0,0);
 for(let i=0;i<200;i++){const x=dsp.patch_input_frame(i===0?1:0,0);assert.ok(Math.abs(x-(i===48?.05:i===96?-.0125:i===144?.05:0))<1e-7);}
 assert.equal(dsp.patch_control_live(ids.get(2),128,0),1);
 for(let i=0;i<240;i++)dsp.patch_input_frame(.25,0);
 assert.ok(Math.abs(dsp.patch_input_frame(.25,0)-.025)<1e-7);
});

test('tempo-synced tap divisions use authored patch BPM and keep mode restart-only',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:90,controls:{121:1,123:0,125:0,127:0,129:240,130:1,131:2}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(0,0);
 for(let i=0;i<3002;i++){const x=dsp.patch_input_frame(i===0?1:0,0);assert.ok(Math.abs(x-(i===3000?.1:0))<1e-7);}
 assert.equal(dsp.patch_control_live(ids.get(2),130,0),0);assert.equal(dsp.patch_control(ids.get(2),131,2.5),0);
 assert.equal(dsp.patch_control_live(ids.get(2),129,120),1);
});

test('reverse-buffer echo plays the preceding window backwards exactly without edge fade',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 assert.equal(code('Reverse-buffer echo'),91);
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:91,controls:{135:50,136:0,137:0,138:1}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);for(let i=0;i<9600;i++)dsp.patch_input_frame(0,0);
 for(let i=0;i<2400;i++)assert.equal(dsp.patch_input_frame(i/2400,0),0);
 for(let i=0;i<2400;i++)assert.ok(Math.abs(dsp.patch_input_frame(0,0)-.1*(2399-i)/2400)<1e-7);
 assert.equal(dsp.patch_control_live(ids.get(2),135,100),0);
 assert.equal(dsp.patch_control_live(ids.get(2),138,0),1);
});

test('wow/flutter zero-depth impulse and dry control are sample exact',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 assert.equal(code('Wow and flutter delay'),92);
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:92,controls:{139:5,141:0,143:0,144:1}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(0,0);
 for(let i=0;i<480;i++){const x=dsp.patch_input_frame(i===0?1:0,0);assert.ok(Math.abs(x-(i===240?.1:0))<1e-7);}
 assert.equal(dsp.patch_control_live(ids.get(2),141,3),1);
 assert.equal(dsp.patch_control_live(ids.get(2),143,1),1);
 assert.equal(dsp.patch_control_live(ids.get(2),144,0),1);
 for(let i=0;i<240;i++)dsp.patch_input_frame(.25,0);
 assert.ok(Math.abs(dsp.patch_input_frame(.25,0)-.025)<1e-7);
});

test('spectral freeze retains isolated tone energy with input silent and releases to dry',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 assert.equal(code('Spectral freeze'),93);
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:93,controls:{145:10,146:1}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);
 for(let i=0;i<4096;i++)dsp.patch_input_frame(.5*Math.sin(2*Math.PI*17*i/1024),0);
 for(let i=0;i<512;i++)dsp.patch_input_frame(.5*Math.sin(2*Math.PI*17*i/1024),1);
 let energy=0;
 for(let i=0;i<8192;i++){const x=dsp.patch_input_frame(0,1);if(i>=4096)energy+=x*x;}
 assert.ok(Math.abs(energy/4096-.00125)<.00004);
 for(let i=0;i<481;i++)dsp.patch_input_frame(.25,0);
 assert.ok(Math.abs(dsp.patch_input_frame(.25,0)-.025)<1e-7);
 assert.equal(dsp.patch_control_live(ids.get(2),145,5),0);
});

test('stereo pitch shifter has independent octave shift and a zero-depth dry ramp',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 assert.equal(code('Stereo pitch shifter'),94);assert.ok(modules[94].stereoIn&&modules[94].stereoOut);
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:94,controls:{147:12,148:50,149:1}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);
 let re=0,im=0,energy=0;
 for(let i=0;i<24000;i++){const l=dsp.patch_input_frame(Math.sin(2*Math.PI*400*i/48000),0);assert.equal(dsp.patch_right(),0);if(i>=12000){re+=l*Math.cos(2*Math.PI*800*i/48000);im+=l*Math.sin(2*Math.PI*800*i/48000);energy+=l*l;}}
 assert.ok(2*(re*re+im*im)/12000**2>.99*energy/12000);
 assert.equal(dsp.patch_control_live(ids.get(2),148,40),0);
 assert.equal(dsp.patch_control_live(ids.get(2),149,0),1);for(let i=0;i<240;i++)dsp.patch_input_frame(.25,-.5);
 assert.ok(Math.abs(dsp.patch_input_frame(.25,-.5)-.025)<1e-7);assert.ok(Math.abs(dsp.patch_right()+.05)<1e-7);
});

test('single-sideband shifter translates an isolated tone by Hz and rejects image sideband',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 assert.equal(code('Single-sideband frequency shifter'),95);
 const model={nodes:[{id:1,code:code('Sine oscillator'),controls:{0:2000}},{id:2,code:95,controls:{150:500,151:1}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0}]};
 compilePatch(dsp,model,48000);dsp.patch_level(.1);
 const bins=[[0,0],[0,0]];
 for(let i=0;i<24000;i++){const y=dsp.patch_left();if(i>=12000)for(const [j,hz] of [2500,1500].entries()){bins[j][0]+=y*Math.cos(2*Math.PI*hz*i/48000);bins[j][1]+=y*Math.sin(2*Math.PI*hz*i/48000);}}
 const p=bins.map(([r,i])=>r*r+i*i);
 assert.ok(p[0]>p[1]*10000);
});

test('granular overlap and live freeze preserve normalized constant history in actual WASM',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:code('Granular history'),controls:{152:20,153:0,154:1,155:2}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0}]};
 const ids=compilePatch(dsp,model,8000);dsp.patch_level(.1);
 for(let i=0;i<2000;i++)dsp.patch_input_frame(.25,0);
 assert.ok(Math.abs(dsp.patch_input_frame(.25,0)-.025)<1e-7);
 assert.equal(dsp.patch_control_live(ids.get(2),156,1),1);
 assert.equal(dsp.patch_control_live(ids.get(2),153,12),1);
 assert.equal(dsp.patch_control_live(ids.get(2),155,0),0);
 for(let i=0;i<1000;i++)assert.ok(Math.abs(dsp.patch_input_frame(-.5,0)-.025)<1e-7);
});

test('room reflections arrive at exact stereo taps and freeze rejects input',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:code('Stereo network reverb'),controls:{157:.5,158:1,162:1}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,model,8000);dsp.patch_level(.1);for(let i=0;i<1000;i++)dsp.patch_input_frame(0,0);
 for(let i=0;i<150;i++){
  const l=dsp.patch_input_frame(i===0?1:0,0);
  assert.ok(Math.abs(l-(i===28?.023:i===76?-.014:0))<1e-7);
  assert.ok(Math.abs(dsp.patch_right()-(i===52?.018:i===108?.010:0))<1e-7);
 }
 compilePatch(dsp,model,8000);dsp.patch_level(.1);for(let i=0;i<1000;i++)dsp.patch_input_frame(0,0);
 assert.equal(dsp.patch_control_live(ids.get(2),170,1),1);
 for(let i=0;i<1000;i++){assert.equal(dsp.patch_input_frame(.5,-.5),0);assert.equal(dsp.patch_right(),0);}
});

test('spring reverb codes and linked stereo compressor external detector have exact WASM dispatch',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 assert.equal(code('Dispersive spring reverb'),96);assert.equal(code('Linked stereo compressor'),97);
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:96,controls:{166:0,167:0,169:1}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 compilePatch(dsp,model,8000);dsp.patch_level(.1);for(let i=0;i<1000;i++)dsp.patch_input_frame(0,0);
 for(let i=0;i<500;i++){
  const l=dsp.patch_input_frame(i===0?.5:0,i===0?-.25:0);
  assert.ok(Math.abs(l-(i===391?.05:0))<1e-7);
  assert.ok(Math.abs(dsp.patch_right()-(i===437?-.025:0))<1e-7);
 }
 model.nodes[1]={id:2,code:97,controls:{171:.25,172:2,173:0,174:0,175:1,176:0}};
 model.nodes.push({id:4,code:code('Constant control'),controls:{4:1}});
 model.cables.push({from:4,out:0,to:2,in:2});
 compilePatch(dsp,model,8000);dsp.patch_level(.1);for(let i=0;i<1000;i++)dsp.patch_input_frame(0,0);
 assert.ok(Math.abs(dsp.patch_input_frame(.125,-.25)-.0125)<1e-7);
 assert.ok(Math.abs(dsp.patch_right()+.025)<1e-7);
 model.nodes[1].controls[176]=1;
 compilePatch(dsp,model,8000);dsp.patch_level(.1);for(let i=0;i<1000;i++)dsp.patch_input_frame(0,0);
 assert.ok(Math.abs(dsp.patch_input_frame(.125,-.25)-.00625)<1e-7);
 assert.ok(Math.abs(dsp.patch_right()+.0125)<1e-7);
});

test('explicit graph recorder capture is bounded, offline, cancellable, and rejects device inputs',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=new WebAssembly.Instance(module).exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 const model={nodes:[{id:1,code:code('Constant control'),controls:{4:.25}},{id:2,code:code('Graph buffer recorder')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:0,to:2,in:1,gain:-1}]};
 const ids=compilePatch(dsp,model,48000),id=ids.get(2);
 assert.equal(code('Graph buffer recorder'),101);
 dsp.patch_left();assert.equal(dsp.patch_recorder_frames(id),0);
 assert.equal(dsp.patch_recorder_arm(id,240001),0);
 assert.equal(dsp.patch_recorder_arm(id,2),1);
 dsp.patch_left();assert.ok(Number.isNaN(dsp.patch_recorder_sample(id,0,0)));
 dsp.patch_left();assert.equal(dsp.patch_recorder_frames(id),2);
 assert.equal(dsp.patch_recorder_sample(id,1,0),.25);
 assert.equal(dsp.patch_recorder_sample(id,1,1),-.25);
 assert.equal(dsp.patch_recorder_clear(id),1);assert.equal(dsp.patch_recorder_frames(id),0);
 const {captureGraphWav}=await import('../public/bounce.js');
 const bytes=await captureGraphWav(module,model,{recorderId:2,seconds:.01});
 assert.equal(bytes.length,44+480*4);
 const view=new DataView(bytes.buffer);assert.equal(view.getInt16(44,true),8192);assert.equal(view.getInt16(46,true),-8192);
 await assert.rejects(captureGraphWav(module,model,{recorderId:2,seconds:5.01}),/between/);
 await assert.rejects(captureGraphWav(module,{...model,nodes:[...model.nodes,{id:3,code:code('Stereo audio input')}]},{recorderId:2,seconds:.01}),/device input/);
 const controller=new AbortController();
 await assert.rejects(captureGraphWav(module,model,{recorderId:2,seconds:.2,signal:controller.signal,onProgress:()=>controller.abort()}),/cancelled/);
});

test('lookahead multiband limiter, noise-gate hold and bass mono use exact WASM controls',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 assert.equal(code('Multiband lookahead limiter'),98);
 assert.equal(code('Noise gate / hold'),99);
 assert.equal(code('Stereo balance / bass mono'),100);
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:98,controls:{182:1,183:0}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0}]};
 compilePatch(dsp,model,8000);dsp.patch_level(.1);
 for(let i=0;i<1000;i++)dsp.patch_input_frame(0,0);
 for(let i=0;i<150;i++)assert.ok(Math.abs(dsp.patch_input_frame(i===0?.25:0,0)-(i===80?.025:0))<1e-7);
 model.nodes[1]={id:2,code:99,controls:{185:.5,186:.2,187:.001,188:0,189:0}};
 compilePatch(dsp,model,8000);dsp.patch_level(.1);
 for(let i=0;i<1000;i++)dsp.patch_input_frame(0,0);
 assert.equal(dsp.patch_input_frame(.45,0),0);
 assert.ok(Math.abs(dsp.patch_input_frame(.5,0)-.05)<1e-7);
 for(let i=0;i<8;i++)assert.ok(Math.abs(dsp.patch_input_frame(.25,0)-.025)<1e-7);
 assert.equal(dsp.patch_input_frame(.25,0),0);
 model.nodes[1]={id:2,code:100,controls:{193:1}};
 model.cables.push({from:1,out:1,to:2,in:1},{from:2,out:1,to:3,in:1});
 compilePatch(dsp,model,8000);dsp.patch_level(.1);
 for(let i=0;i<2000;i++)dsp.patch_input_frame(.25,-.25);
 assert.ok(Math.abs(dsp.patch_input_frame(.25,-.25))<1e-7);
 assert.ok(Math.abs(dsp.patch_right())<1e-7);
});

test('sample loop and reverse settings survive actual WASM PCM attachment',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 const {wavHeader}=await import('../public/bounce.js');
 const bytes=wavHeader(4,48000),view=new DataView(bytes.buffer);
 [0,8192,16384,24576].forEach((v,i)=>{view.setInt16(44+i*4,v,true);view.setInt16(46+i*4,-v,true);});
 const model={nodes:[{id:1,code:code('WAV sample player'),controls:{194:1,195:.25,196:.75,198:1,199:0}},{id:2,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);
 for(let i=0;i<4096;i++)dsp.patch_left();
 attachSample(dsp,ids,{id:1,bytes});
 for(const x of [.5,.25,.5,.25,.5,.25]){
  assert.ok(Math.abs(dsp.patch_left()-.1*x)<1e-7);
  assert.ok(Math.abs(dsp.patch_right()+.1*x)<1e-7);
 }
 assert.equal(dsp.patch_control_live(ids.get(1),198,0),0);
 assert.equal(dsp.patch_control(ids.get(1),199,1.5),0);
});

test('sample trim waveform and normalize preview are exact and leave original PCM unchanged',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const {openSamplePreview}=await import('../public/sample-file.js');
 const {wavHeader}=await import('../public/bounce.js');
 const bytes=wavHeader(4,44100),view=new DataView(bytes.buffer);
 [[100,-100],[8192,-4096],[-16384,8192],[0,0]].forEach(([l,r],i)=>{view.setInt16(44+i*4,l,true);view.setInt16(46+i*4,r,true);});
 const original=bytes.slice(),preview=openSamplePreview(module,bytes);
 assert.equal(preview.frames,4);assert.equal(preview.rate,44100);
 const raw=preview.preview(1,3,false,1);assert.deepEqual(raw.channels,[[[-.5,.25]],[[-.125,.25]]]);assert.equal(raw.peak,.5);
 const normalized=preview.preview(1,3,true,2);assert.equal(normalized.gain,32767/16384);
 const edited=preview.edit(1,3,true),editedView=new DataView(edited.buffer);
 assert.equal(edited.length,52);assert.equal(editedView.getUint32(24,true),44100);assert.equal(editedView.getInt16(48,true),-32767);
 assert.deepEqual(bytes,original);assert.throws(()=>preview.edit(3,3),/nonempty/);
 assert.throws(()=>preview.preview(0,5),/nonempty/);assert.throws(()=>preview.preview(0,4,false,513),/resolution/);
 assert.equal(openSamplePreview(module,preview.edit(3,4,true)).preview(0,1,true).peak,0);
});

test('polyphonic sampler slices and pitch CV work with unconnected gate in exact WASM',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 assert.equal(code('Polyphonic WAV sampler'),102);
 const {wavHeader}=await import('../public/bounce.js');
 const bytes=wavHeader(8,48000),view=new DataView(bytes.buffer);
 for(let i=0;i<8;i++){view.setInt16(44+i*4,i*4096,true);view.setInt16(46+i*4,-i*4096,true);}
 const model={nodes:[{id:1,code:102,controls:{200:1,202:2,204:1}},{id:2,code:code('Stereo monitor')},{id:3,code:code('Constant control'),controls:{4:1}}],cables:[{from:3,out:0,to:1,in:1},{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);
 for(let i=0;i<4096;i++)dsp.patch_left();
 attachSample(dsp,ids,{id:1,bytes});
 for(const x of [.5,.75,0,0]){assert.ok(Math.abs(dsp.patch_left()-.1*x)<1e-7);assert.ok(Math.abs(dsp.patch_right()+.1*x)<1e-7);}
});

test('pinned sample fingerprints reject missing and altered bytes without storing media',async()=>{
 const {fingerprintSample,verifySampleReferences,validSampleReference}=await import('../public/sample-file.js');
 const {wavHeader,renderWav}=await import('../public/bounce.js');
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const modules=catalog(new WebAssembly.Instance(module).exports),code=name=>modules.find(m=>m.name===name).code;
 const bytes=wavHeader(4,48000),ref=await fingerprintSample(bytes);
 assert.ok(validSampleReference(ref));assert.equal(ref.sha256.length,64);
 const model={next:3,nodes:[{id:1,code:code('WAV sample player'),x:0,y:0,asset:ref},{id:2,code:code('Stereo monitor'),x:1,y:0}],cables:[{from:1,out:0,to:2,in:0}],macros:newMacros(),automation:[]};
 await assert.rejects(verifySampleReferences(model,undefined),/missing/);
 const bad=bytes.slice();bad[44]=1;
 await assert.rejects(verifySampleReferences(model,{id:1,bytes:bad}),/mismatch/);
 await verifySampleReferences(model,{id:1,bytes});
 await assert.rejects(renderWav(module,model,{seconds:.01}),/missing/);
 assert.ok((await renderWav(module,model,{seconds:.01,sampleAsset:{id:1,bytes}})).length>44);
 const text=encodePatch(model,{name:'Pinned',tags:[]});
 assert.deepEqual(decodePatch(text,modules,()=>{}).patch.nodes[0].asset,ref);
 assert.ok(!text.includes('RIFF'));assert.ok(!validSampleReference({...ref,path:'private.wav'}));
 const wrong=structuredClone(model);wrong.nodes[0].code=code('Sine oscillator');
 assert.throws(()=>decodePatch(encodePatch(wrong,{name:'Bad',tags:[]}),modules,()=>{}),/asset reference/);
});

test('session media library deduplicates actual PCM, bounds memory, and supports multiple attachments',async()=>{
 const {createSampleLibrary,fingerprintSample,verifySampleReferences}=await import('../public/sample-file.js');
 const {wavHeader}=await import('../public/bounce.js');
 const a=wavHeader(4,48000),b=a.slice(),c=a.slice();
 new DataView(b.buffer).setInt16(44,16384,true);
 new DataView(c.buffer).setInt16(44,8192,true);
 const ar=await fingerprintSample(a),br=await fingerprintSample(b),cr=await fingerprintSample(c);
 const lib=createSampleLibrary({maxEntries:2,maxBytes:a.length+b.length});
 const first=lib.add(a,'first.wav',ar),second=lib.add(b,'second.wav',br);
 assert.equal(lib.add(a.slice(),'dup.wav',ar),first);
 assert.equal(lib.stats().bytes,a.length+b.length);
 assert.deepEqual(lib.search('SECOND'),[second]);
 assert.deepEqual(lib.search(ar.sha256.slice(0,12)),[first]);
 assert.throws(()=>lib.add(c,'third.wav',cr),/limit/);
 const byteBound=createSampleLibrary({maxEntries:3,maxBytes:a.length+b.length-1});byteBound.add(a,'first.wav',ar);
 assert.throws(()=>byteBound.add(b,'second.wav',br),/limit/);assert.equal(byteBound.stats().bytes,a.length);
 assert.throws(()=>lib.add(b,'bad.wav',ar),/fingerprint/);
 assert.equal(lib.remove(ar.sha256,[ar.sha256]),false);
 assert.equal(lib.remove(ar.sha256,[]),true);
 assert.equal(lib.add(c,'third.wav',cr).name,'third.wav');
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=new WebAssembly.Instance(module).exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 const model={nodes:[{id:1,code:code('WAV sample player'),asset:br},{id:2,code:code('WAV sample player'),asset:cr},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:3,in:0},{from:2,out:0,to:3,in:1}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);for(let i=0;i<4096;i++)dsp.patch_left();
 const assets=[{id:1,bytes:b},{id:2,bytes:c}];
 await verifySampleReferences(model,assets);attachSample(dsp,ids,assets);
 assert.ok(Math.abs(dsp.patch_left()-.05)<1e-7);assert.ok(Math.abs(dsp.patch_right()-.025)<1e-7);
 await assert.rejects(verifySampleReferences(model,assets.slice(0,1)),/missing/);
 assert.throws(()=>attachSample(dsp,ids,[assets[0],assets[0]]),/Duplicate/);
});

test('accent pattern banks, ratchets, lane division and cellular scan dispatch in exact WASM',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 assert.equal(code('Accent pattern sequencer'),103);assert.equal(code('Cellular grid sequencer'),104);
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:103,controls:{205:2,206:.25,207:.5,214:1,215:.5,222:.001,223:.001,266:1,267:2,268:2,269:1,270:-.75,278:1,286:.001}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 compilePatch(dsp,model,8000);dsp.patch_level(.1);
 for(let i=0;i<1000;i++)dsp.patch_input_frame(0,0);
 for(const [pitch,gate] of [[.25,1],[.5,.8],[.25,1],[.5,.8],[-.75,1],[.25,1]]){
  assert.ok(Math.abs(dsp.patch_input_frame(1,0)-.1*pitch)<1e-7);
  assert.ok(Math.abs(dsp.patch_right()-.1*gate)<1e-7);
  for(let i=0;i<8;i++)dsp.patch_input_frame(0,0);
 }
 model.nodes[1].controls={205:1,214:1,222:.001375,238:3};
 compilePatch(dsp,model,8000);dsp.patch_level(.1);
 for(let i=0;i<1000;i++)dsp.patch_input_frame(0,0);
 for(const [i,g] of [1,1,0,0,1,1,0,0,1,1,0,0].entries()){
  dsp.patch_input_frame(i===0?1:0,0);assert.ok(Math.abs(dsp.patch_right()-.1*g)<1e-7);
 }
 model.nodes[1]={id:2,code:104,controls:{328:8,329:8,330:8,334:3,335:.001}};
 const ids=compilePatch(dsp,model,8000);dsp.patch_level(.1);
 for(let i=0;i<1000;i++)dsp.patch_input_frame(0,0);
 for(const expected of [[0,0,0,1,0,0,0,0],[0,0,1,1,1,0,0,0]]){
  for(const gate of expected){
   assert.ok(Math.abs(dsp.patch_input_frame(1,0)-.1*gate)<1e-7);
   assert.ok(Math.abs(dsp.patch_right()-.1*3/64)<1e-7);
   for(let i=0;i<8;i++)dsp.patch_input_frame(0,0);
  }
 }
 assert.equal(dsp.patch_control(ids.get(2),326,2.5),0);
});

test('pattern bank copy swap and clear are reversible pure edits preserving chain settings',async()=>{
 const {editPatternBanks}=await import('../public/module-controls.js');
 const node={id:1,code:103,controls:{205:3,206:.25,214:.5,267:2,266:1,270:-.5}};
 const original=structuredClone(node),copy=editPatternBanks(node,'copy');
 assert.equal(copy[266],3);assert.equal(copy[270],.25);assert.equal(copy[278],.5);assert.equal(copy[267],2);
 assert.deepEqual(node,original);
 const swapped=editPatternBanks(node,'swap');
 assert.equal(swapped[205],1);assert.equal(swapped[206],-.5);assert.equal(swapped[270],.25);
 const restored=editPatternBanks({...node,controls:swapped},'swap');
 for(const id of [205,206,214,266,267,270])assert.equal(restored[id],node.controls[id]);
 const cleared=editPatternBanks(node,'clear');assert.equal(cleared[270],0);assert.equal(cleared[266],8);assert.equal(cleared[206],.25);
});

test('transport timeline and MIDI expression packets are sample-accurate in real WASM',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 const model={next:3,nodes:[{id:1,code:code('MIDI note / gate'),x:0,y:0,controls:{341:8,342:0,343:0}},{id:2,code:code('Stereo monitor'),x:1,y:0}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1}],macros:newMacros(),automation:[],transport:{bpm:120,playing:true,changes:[{ms:10,bpm:180},{ms:20,bpm:90}]},midi:[{id:1,ms:10,status:0x93,a:69,b:100,length:3},{id:1,ms:20,status:0x83,a:69,b:0,length:3}]};
 const ids=compilePatch(dsp,model,8000);dsp.patch_level(.1);
 for(let i=0;i<240;i++){
  dsp.patch_left();
  assert.equal(dsp.patch_transport_current_tempo(),i<80?120:i<160?180:90);
  if(i<80||i>=160)assert.equal(dsp.patch_right(),0);
  else assert.ok(dsp.patch_right()>0);
 }
 assert.equal(dsp.patch_midi_schedule(ids.get(1),10,0x90,69,100,3),0);
 const text=encodePatch(model,{name:'Expression',tags:[]}),decoded=decodePatch(text,modules,()=>{}).patch;
 assert.deepEqual(decoded.transport,model.transport);assert.deepEqual(decoded.midi,model.midi);
 const invalid=structuredClone(model);invalid.transport.changes.push({ms:20,bpm:60});assert.throws(()=>compilePatch(dsp,invalid,8000),/tempo/);
});

test('MIDI realtime and explicit one-shot CC learn dispatch without devices',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 assert.equal(code('MIDI realtime clock'),105);assert.equal(code('MIDI CC mapping'),106);
 const model={nodes:[{id:1,code:105},{id:2,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1}]};
 let ids=compilePatch(dsp,model,8000);dsp.patch_level(.1);for(let i=0;i<1000;i++)dsp.patch_left();
 assert.equal(dsp.patch_midi_realtime(ids.get(1),0xfa),1);assert.equal(dsp.patch_midi_realtime(ids.get(1),0xf8),1);
 assert.ok(Math.abs(dsp.patch_left()-.1)<1e-7);assert.ok(Math.abs(dsp.patch_right()-.1/24)<1e-7);
 assert.equal(dsp.patch_left(),0);assert.equal(dsp.patch_midi_realtime(ids.get(1),0xfc),1);assert.equal(dsp.patch_midi_realtime(ids.get(1),0xfe),0);
 model.nodes[0]={id:1,code:106,controls:{339:-1,340:1}};
 ids=compilePatch(dsp,model,8000);dsp.patch_level(.1);for(let i=0;i<1000;i++)dsp.patch_left();
 assert.equal(dsp.patch_midi_short(ids.get(1),0xb3,7,127,3),0);
 assert.equal(dsp.patch_midi_cc_learn(ids.get(1),1),1);
 assert.equal(dsp.patch_midi_short(ids.get(1),0xb3,7,127,3),1);
 assert.equal(dsp.patch_midi_cc_assignment(ids.get(1)),391);
 assert.ok(Math.abs(dsp.patch_left()-.1)<1e-7);
 assert.ok(Math.abs(dsp.patch_right()-.1)<1e-7);
 assert.equal(dsp.patch_midi_short(ids.get(1),0xb2,7,0,3),0);
 dsp.patch_left();assert.equal(dsp.patch_right(),0);
});

test('fractional scale degrees retune held MIDI CV in actual WASM',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 const model={nodes:[{id:1,code:code('MIDI note / gate'),controls:{344:.5,345:19}},{id:2,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1}]};
 const ids=compilePatch(dsp,model,8000);dsp.patch_level(.1);for(let i=0;i<1000;i++)dsp.patch_left();
 assert.equal(dsp.patch_midi_short(ids.get(1),0x90,69,100,3),1);
 assert.ok(Math.abs(dsp.patch_left()-.1*.5/19)<1e-7);
 assert.ok(Math.abs(dsp.patch_right()-.1)<1e-7);
 assert.equal(dsp.patch_control(ids.get(1),344,-.5),1);
 assert.ok(Math.abs(dsp.patch_left()+.1*.5/19)<1e-7);
 assert.equal(dsp.patch_midi_short(ids.get(1),0x80,69,0,3),1);
 dsp.patch_left();assert.equal(dsp.patch_right(),0);
});

test('explicit broadcast routes overlapping note ranges to independent MIDI layers',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 const model={nodes:[{id:1,code:code('MIDI note / gate'),controls:{347:69}},{id:2,code:code('MIDI note / gate'),controls:{346:69}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:1,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 compilePatch(dsp,model,8000);dsp.patch_level(.1);for(let i=0;i<1000;i++)dsp.patch_left();
 for(const [note,count,expected] of [[68,1,[.1,0]],[69,2,[.1,.1]],[70,1,[0,.1]]]){
  assert.equal(dsp.patch_midi_broadcast(0x90,note,100,3),count);
  assert.ok(Math.abs(dsp.patch_left()-expected[0])<1e-7);
  assert.ok(Math.abs(dsp.patch_right()-expected[1])<1e-7);
  assert.equal(dsp.patch_midi_broadcast(0x80,note,0,3),count);
  assert.equal(dsp.patch_left(),0);assert.equal(dsp.patch_right(),0);
 }
});

test('MIDI packet output has absolute frame stamps and never sends to a device',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 assert.equal(code('MIDI packet output'),107);
 const model={nodes:[{id:1,code:code('MIDI note / gate')},{id:2,code:107,controls:{348:3,349:80}}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1}]};
 const ids=compilePatch(dsp,model,8000),target=ids.get(2);
 assert.equal(dsp.patch_midi_schedule(ids.get(1),8,0x90,69,100,3),1);
 assert.equal(dsp.patch_midi_schedule(ids.get(1),16,0x80,69,0,3),1);
 for(let i=0;i<17;i++){
  dsp.patch_left();
  if(i===8||i===16){
   assert.equal(dsp.patch_midi_output_frame(target),BigInt(i));
   assert.equal(dsp.patch_midi_output_pop(target),i===8?(0x93|69<<8|80<<16):(0x83|69<<8));
  }
  assert.equal(dsp.patch_midi_output_pop(target),0);
 }
});

test('explicit software MIDI recovery clears stale queued input and emits bounded output panic',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 const model={nodes:[{id:1,code:code('MIDI note / gate')},{id:2,code:107}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1}]};
 const ids=compilePatch(dsp,model,8000),input=ids.get(1),target=ids.get(2);
 assert.equal(dsp.patch_midi_short(input,0x90,69,100,3),1);
 dsp.patch_left();assert.equal(dsp.patch_midi_output_pop(target),0x90|69<<8|100<<16);
 assert.equal(dsp.patch_midi_schedule(input,5,0x90,70,100,3),1);
 assert.equal(dsp.patch_midi_recover(input),1);
 assert.equal(dsp.patch_midi_recover(target),1);
 assert.equal(dsp.patch_midi_output_frame(target),1n);
 assert.equal(dsp.patch_midi_output_pop(target),0xb0|123<<8);
 for(let i=0;i<8;i++)dsp.patch_left();
 assert.equal(dsp.patch_midi_output_pop(target),0);
 assert.equal(dsp.patch_midi_short(input,0x90,71,100,3),1);
 dsp.patch_left();assert.equal(dsp.patch_midi_output_pop(target),0x90|71<<8|100<<16);
});

test('cable label and color roundtrip, insertion, and validation do not alter DSP',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),model=newRack(modules);
 model.macros=newMacros();model.automation=[];
 const reference=structuredClone(model);model.cables[0].color='mint';model.cables[0].label='Pitch CV 演算';
 const meta={name:'Labels',tags:[]},validate=m=>compilePatch(dsp,m,48000);
 assert.deepEqual(decodePatch(encodePatch(model,meta),modules,validate).patch,model);
 const samples=m=>{compilePatch(dsp,m,48000);dsp.patch_level(.1);return Array.from({length:128},()=>[dsp.patch_left(),dsp.patch_right()]);};
 assert.deepEqual(samples(model),samples(reference));
 for(const [field,value] of [['color','url(#x)'],['color',null],['color',['mint']],['label',''],['label','a'.repeat(65)],['label','bad\nline'],['label','a\u202eb'],['label',null]]){
  const bad=JSON.parse(encodePatch(model,meta));bad.patch.cables[0][field]=value;assert.throws(()=>decodePatch(JSON.stringify(bad),modules,validate),/Invalid cable/);
 }
 assert.ok(insertOnCable(model,0,modules.find(m=>m.name==='Gain / mute').code,modules,validate));
 assert.equal(model.cables[0].label,undefined);assert.equal(model.cables[1].label,'Pitch CV 演算');assert.equal(model.cables[1].color,'mint');
});

import {groupOrigins,moveGroup} from '../src/lib/rack.mjs';
test('group translations clamp as a rigid set, reject stale or duplicate origins, and cancel to origin',()=>{
 const model={nodes:[{id:1,x:10,y:20},{id:2,x:100,y:200},{id:3,x:500,y:600}]};
 const origins=groupOrigins(model,[1,2]);assert.ok(origins);
 assert.ok(moveGroup(model,origins,-200,9000));
 assert.deepEqual(model.nodes,[{id:1,x:0,y:8012},{id:2,x:90,y:8192},{id:3,x:500,y:600}]);
 assert.ok(moveGroup(model,origins,2.5,-2.6));
 assert.deepEqual(model.nodes.slice(0,2),[{id:1,x:13,y:17},{id:2,x:103,y:197}]);
 assert.ok(moveGroup(model,origins,0,0));assert.deepEqual(model.nodes.slice(0,2),origins);
 const before=structuredClone(model);assert.equal(groupOrigins(model,[1,1]),null);assert.equal(groupOrigins(model,[9]),null);
 assert.equal(moveGroup(model,[...origins,{id:9,x:1,y:1}],1,1),false);assert.equal(moveGroup(model,origins,NaN,1),false);assert.deepEqual(model,before);
});

test('duplication preserves relative layout and optional MIDI events with remapped IDs',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 const model={next:4,nodes:[{id:1,code:code('MIDI note / gate'),x:20,y:80,controls:{344:.5}},{id:2,code:code('Stereo monitor'),x:410,y:150},{id:3,code:code('Constant control'),x:700,y:500}],cables:[{from:1,out:1,to:2,in:0,gain:-.5,label:'gate',color:'sky'},{from:3,out:0,to:2,in:1}],midi:[{id:1,ms:50,status:144,a:69,b:100,length:3}]};
 const ids=duplicateSubgraph(model,[1,2],modules,m=>compilePatch(dsp,m,48000),true);assert.deepEqual(ids,[4,5]);
 assert.equal(model.nodes[4].x-model.nodes[3].x,390);assert.equal(model.nodes[4].y-model.nodes[3].y,70);
 assert.deepEqual(model.cables[2],{from:4,out:1,to:5,in:0,gain:-.5,label:'gate',color:'sky'});
 assert.deepEqual(model.midi.map(e=>e.id),[1,4]);
 const before=structuredClone(model);
 assert.equal(duplicateSubgraph(model,[4,5],modules,()=>{throw Error('invalid');},true),null);assert.deepEqual(model,before);
 assert.deepEqual(duplicateSubgraph(model,[1],modules,m=>compilePatch(dsp,m,48000)),[6]);assert.deepEqual(model.midi.map(e=>e.id),[1,4]);
});

import {boundaryPorts} from '../src/lib/rack.mjs';
test('subrack groups roundtrip and expose only boundary sockets without changing render',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),m=newRack(modules);m.macros=newMacros();m.automation=[];
 assert.ok(insertOnCable(m,0,modules.find(x=>x.name==='Gain / mute').code,modules,p=>compilePatch(dsp,p,48000)));
 const reference=structuredClone(m),group={name:'Voice',nodes:[1,3],collapsed:true};m.groups=[group];
 assert.deepEqual(boundaryPorts(m,group,modules).filter(p=>p.id===1&&p.side==='out'),[{id:1,side:'out',index:0}]); // shared internal/external output
 assert.ok(boundaryPorts(m,group,modules).some(p=>p.id===3&&p.side==='out'));
 assert.ok(!boundaryPorts(m,group,modules).some(p=>p.id===3&&p.side==='in'));
 const meta={name:'Groups',tags:[]},validate=p=>compilePatch(dsp,p,48000);
 assert.deepEqual(decodePatch(encodePatch(m,meta),modules,validate).patch,m);
 const samples=p=>{validate(p);dsp.patch_level(.1);return Array.from({length:128},()=>[dsp.patch_left(),dsp.patch_right()]);};
 assert.deepEqual(samples(m),samples(reference));
 for(const groups of [null,[{...group,nodes:[1]}],[{...group,nodes:[1,99]}],[{...group,nodes:[1,1]}],[{...group,collapsed:0}],[group,{...group,name:'Other'}]]){
  const bad=JSON.parse(encodePatch(m,meta));bad.patch.groups=groups;assert.throws(()=>decodePatch(JSON.stringify(bad),modules,validate),/subrack/i);
 }
 removeModule(m,3);assert.deepEqual(m.groups,[]);
});

import {encodeSubgraph,decodeSubgraph} from '../public/patch-file.js';
import {extractSubgraph,appendSubgraph} from '../src/lib/rack.mjs';
test('portable subgraph clipboard is strict and pastes atomically with fresh module IDs',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),m=newRack(modules);
 const validate=p=>compilePatch(dsp,p,48000),f=extractSubgraph(m,[1,2]);f.cables[0].label='copy gate';
 const text=encodeSubgraph(f);assert.deepEqual(decodeSubgraph(text,modules,validate),f);
 const before=structuredClone(m);
 for(const mutate of [
  d=>d.version=2,d=>d.fragment.nodes[0].asset={sha256:'0'.repeat(64),bytes:12},
  d=>d.fragment.nodes[0].controls={0:99999},d=>d.fragment.nodes[0].x=-1,
  d=>d.fragment.cables[0].to=999,d=>d.fragment.cables.push({...d.fragment.cables[0]}),
  d=>d.fragment.nodes[0].session='bad',d=>d.fragment.midi=[{id:999,ms:0,status:144,a:69,b:1,length:3}],
 ]){
  const bad=JSON.parse(text);mutate(bad);assert.throws(()=>decodeSubgraph(JSON.stringify(bad),modules,validate));assert.deepEqual(m,before);
 }
 assert.throws(()=>decodeSubgraph(' '.repeat(524289),modules,validate),/size limit/);
 assert.equal(appendSubgraph(m,f,modules,()=>{throw Error('rejected');}),null);assert.deepEqual(m,before);
 assert.deepEqual(appendSubgraph(m,decodeSubgraph(text,modules,validate),modules,validate),[3,4]);
 assert.equal(m.cables[2].label,'copy gate');assert.deepEqual(m.cables[2],{...f.cables[0],from:3,to:4});
});

import {disconnectCable} from '../src/lib/rack.mjs';
test('no-space group placement and invalid cable removal are atomic',()=>{
 const model={next:2,nodes:[{id:1,code:0,x:0,y:0}],cables:[{from:1,out:0,to:1,in:0}]},before=structuredClone(model);
 const fragment={nodes:[{id:11,code:0,x:0,y:0},{id:12,code:0,x:8192,y:8192}],cables:[],midi:[]};
 assert.equal(appendSubgraph(model,fragment,[{code:0}],()=>{throw Error('unexpected validation');}),null);
 for(const index of [-1,1,0.5,NaN])assert.equal(disconnectCable(model,index),false);
 assert.deepEqual(model,before);
 assert.equal(disconnectCable(model,0),true);assert.deepEqual(model.cables,[]);
 const h=new PatchHistory({...model,macros:newMacros(),automation:[]});
 assert.equal(h.canUndo,false);assert.equal(h.move('unknown',()=>{}),null);
 h.record({...model,macros:newMacros(),automation:[],next:3});assert.equal(h.canUndo,true);
});

import {removeAndReconnect} from '../src/lib/rack.mjs';
test('dry bypass preserves stereo samples and patch/subgraph state and rejects unsupported modules',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 const model={next:4,nodes:[{id:1,code:code('Stereo audio input'),x:0,y:0},{id:2,code:code('Stereo delay'),x:300,y:0,bypassed:true},{id:3,code:code('Stereo monitor'),x:600,y:0}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}],macros:newMacros(),automation:[]};
 const validate=m=>compilePatch(dsp,m,48000),ids=validate(model);dsp.patch_level(.1);
 for(let i=0;i<4096;i++)dsp.patch_input_frame(0,0);
 assert.ok(Math.abs(dsp.patch_input_frame(.5,-.25)-.05)<1e-7);assert.ok(Math.abs(dsp.patch_right()+.025)<1e-7);
 assert.equal(dsp.patch_bypass(ids.get(1),1),0);assert.equal(dsp.patch_bypass(ids.get(2),2),0);assert.equal(dsp.patch_bypass(0,1),0);
 assert.equal(dsp.patch_bypass(ids.get(2),0),1);assert.equal(dsp.patch_input_frame(.5,-.25),0);
 const meta={name:'Bypass',tags:[]};assert.deepEqual(decodePatch(encodePatch(model,meta),modules,validate).patch,model);
 const fragment=extractSubgraph(model,[2]);assert.equal(decodeSubgraph(encodeSubgraph(fragment),modules,validate).nodes[0].bypassed,true);
 for(const [which,value] of [[0,true],[1,null],[1,1]]){const bad=JSON.parse(encodePatch(model,meta));bad.patch.nodes[which].bypassed=value;assert.throws(()=>decodePatch(JSON.stringify(bad),modules,validate),/bypass/);}
});
test('reconnect removal composes gains per channel with atomic failure paths',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 const original={next:5,nodes:[{id:1,code:code('Stereo audio input'),x:0,y:0},{id:2,code:code('Linked stereo compressor'),x:300,y:0},{id:3,code:code('Stereo monitor'),x:600,y:0},{id:4,code:code('Constant control'),x:0,y:400}],cables:[{from:1,out:0,to:2,in:0,gain:-.5},{from:1,out:1,to:2,in:1},{from:4,out:0,to:2,in:2},{from:2,out:0,to:3,in:0,gain:.5,label:'L'},{from:2,out:1,to:3,in:1,color:'sky'}],macros:newMacros(),automation:[]};
 original.macros[0].mappings=[{id:2,parameter:171,from:.1,to:.5}];
 const validate=m=>compilePatch(dsp,m,48000),m=structuredClone(original);
 assert.ok(removeAndReconnect(m,2,modules,validate));
 assert.deepEqual(m.cables,[{from:1,out:0,to:3,in:0,gain:-.25,label:'L'},{from:1,out:1,to:3,in:1,color:'sky',gain:1}]);assert.equal(m.nodes.length,3);assert.deepEqual(m.macros[0].mappings,[]);
 for(const mutate of [
  m=>m.cables=[],m=>m.cables.push({from:2,out:0,to:2,in:0}),
  m=>m.cables.push({from:1,out:0,to:3,in:0}),m=>{m.cables[0].gain=2;m.cables[3].gain=2;},
  m=>{m.cables[0].gain=NaN;},
  m=>{m.cables=m.cables.filter(c=>c.to===2&&c.in===0||c.from===2&&c.out===1);},
  m=>{m.cables.push(...Array.from({length:1024},()=>({from:4,out:0,to:3,in:0})));},
 ]){const bad=structuredClone(original);mutate(bad);const saved=structuredClone(bad);assert.equal(removeAndReconnect(bad,2,modules,validate),false);assert.deepEqual(bad,saved);}
 const rejected=structuredClone(original);assert.equal(removeAndReconnect(rejected,2,modules,()=>{throw Error('reject');}),false);assert.deepEqual(rejected,original);
 assert.equal(removeAndReconnect(rejected,999,modules,validate),false);assert.equal(removeAndReconnect(rejected,1,modules,validate),false);
});

import {scheduleGraphCrossfade,resetGraphCrossfade,SWAP_SECONDS} from '../public/graph-swap.js';
test('graph crossfade schedules complementary gains and bounded rollback',()=>{
 const fake=()=>{const calls=[];return {calls,cancelScheduledValues:t=>calls.push(['cancel',t]),setValueAtTime:(v,t)=>calls.push(['set',v,t]),linearRampToValueAtTime:(v,t)=>calls.push(['ramp',v,t])};};
 const a=fake(),b=fake(),end=scheduleGraphCrossfade(a,b,1);
 assert.equal(end,1.01+SWAP_SECONDS);
 assert.deepEqual(a.calls,[['cancel',1],['set',1,1],['set',1,1.01],['ramp',0,end]]);
 assert.deepEqual(b.calls,[['cancel',1],['set',0,1],['set',0,1.01],['ramp',1,end]]);
 resetGraphCrossfade(a,b,2);assert.deepEqual(a.calls.slice(-2),[['cancel',2],['set',1,2]]);assert.deepEqual(b.calls.slice(-2),[['cancel',2],['set',0,2]]);
 assert.throws(()=>scheduleGraphCrossfade(a,b,NaN),/clock/);assert.throws(()=>scheduleGraphCrossfade(a,b,-1),/clock/);
});

import {presetContent} from '../public/preset-library.js';
test('preset search combines title, tags, known modules, and explicitly authored parameter values',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const modules=catalog(instance.exports),m=newRack(modules);m.macros=newMacros();m.automation=[];
 let library=savePreset(newLibrary(),m,{name:'First',tags:['demo']});
 m.nodes[0].hz=330;
 m.nodes.push({id:3,code:modules.find(m=>m.name==='Gain / mute').code,x:0,y:350,controls:{2:.5}});m.next=4;
 library=savePreset(library,m,{name:'Second',tags:['demo']});
 const sine=m.nodes[0].code,gain=m.nodes[2].code;
 assert.deepEqual(searchPresets(library,'330 sine','demo','all',{modules}).map(e=>e.metadata.name),['Second']);
 assert.deepEqual(searchPresets(library,'','demo','all',{modules,kind:sine,parameter:0}).map(e=>e.metadata.name),['First','Second']);
 assert.deepEqual(searchPresets(library,'','','all',{modules,kind:gain,parameter:2}).map(e=>e.metadata.name),['Second']);
 assert.equal(searchPresets(library,'','','all',{modules,kind:gain,parameter:0}).length,0);
 assert.deepEqual(presetContent({file:'bad'},modules),[]);
});

import {exportPresetBundle,mergePresetBundle,exportSelectedPresets,reviewPresetBundle,resolvePresetBundle} from '../public/preset-library.js';
test('portable preset bundles preserve tags, favorites, and recent history without overwriting collisions',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),m=newRack(modules);m.macros=newMacros();m.automation=[];
 let a=savePreset(newLibrary(),m,{name:'Alpha',tags:['cv']});a=toggleFavorite(a,'Alpha');a=markRecent(a,'Alpha');
 let b=savePreset(newLibrary(),m,{name:'Beta',tags:['bench']});b=markRecent(b,'Beta');
 const raw=exportPresetBundle(a),merged=mergePresetBundle(b,raw,modules,p=>compilePatch(dsp,p,48000));
 assert.deepEqual(merged.entries.map(e=>[e.metadata.name,e.metadata.tags,e.favorite]),[['Beta',['bench'],false],['Alpha',['cv'],true]]);
 assert.deepEqual(merged.recent,['Beta','Alpha']);
 const before=structuredClone(merged);assert.deepEqual(mergePresetBundle(merged,raw,modules,p=>compilePatch(dsp,p,48000)),merged);
 m.nodes[0].hz=555;const conflict=savePreset(newLibrary(),m,{name:'Alpha',tags:['cv']});
 assert.throws(()=>mergePresetBundle(merged,exportPresetBundle(conflict),modules,p=>compilePatch(dsp,p,48000)),/conflict/);assert.deepEqual(merged,before);
 for(const mutate of [d=>d.version=2,d=>d.entries[0].favorite=1,d=>d.recent=['missing'],d=>d.entries.push(d.entries[0]),d=>d.entries[0].file='{}']){
  const bad=JSON.parse(raw);mutate(bad);assert.throws(()=>mergePresetBundle(merged,JSON.stringify(bad),modules,p=>compilePatch(dsp,p,48000)));assert.deepEqual(merged,before);
 }
});

import {blendSnapshots} from '../public/snapshots.js';
test('snapshot blend interpolates compatible controls, signed cables and macro values, rejects discrete changes',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),a=newRack(modules);a.macros=newMacros();a.automation=[];
 const b=structuredClone(a);b.nodes[0].hz=440;b.cables[0].gain=-1;b.macros[0].value=1;
 const validate=p=>compilePatch(dsp,p,48000),left={patch:a},right={patch:b},before=structuredClone(a);
 const blend=blendSnapshots(left,right,.5,modules,validate);assert.equal(blend.nodes[0].controls[0],330);assert.equal(blend.cables[0].gain,0);assert.equal(blend.macros[0].value,.5);assert.deepEqual(a,before);
 assert.deepEqual(blendSnapshots(left,right,0,modules,validate),a);assert.deepEqual(blendSnapshots(left,right,1,modules,validate),b);
 assert.throws(()=>blendSnapshots(left,right,-1,modules,validate),/blend/);assert.throws(()=>blendSnapshots(null,right,.5,modules,validate),/snapshots/);
 const topology=structuredClone(b);topology.cables.pop();assert.throws(()=>blendSnapshots(left,{patch:topology},.5,modules,validate),/topology/);
 const changed=structuredClone(b);changed.cables[0].in=1;changed.cables[1].in=0;assert.throws(()=>blendSnapshots(left,{patch:changed},.5,modules,validate),/endpoints/);
 const identity=structuredClone(b);identity.nodes[0].code=modules.find(m=>m.name==='Triangle oscillator').code;
 assert.throws(()=>blendSnapshots(left,{patch:identity},.5,modules,()=>{}),/identity/);
 const c=structuredClone(a);c.nodes[0]={id:1,code:modules.find(m=>m.name==='Soft waveshaper').code,x:32,y:64,controls:{17:0}};
 const d=structuredClone(c);d.nodes[0].controls[17]=1;
 assert.throws(()=>blendSnapshots({patch:c},{patch:d},.5,modules,validate),/Non-interpolable control/);
 assert.throws(()=>blendSnapshots(left,right,.5,modules,()=>{throw Error('validation rejected');}),/validation rejected/);
});

import {macroResponse} from '../public/macros.js';
test('macro curves and inversion share identical manual and sample-clock automation mappings',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,modules=catalog(dsp),m=newRack(modules);m.macros=newMacros();m.automation=[];
 for(const [curve,p] of [['linear',.25],['ease-in',.0625],['ease-out',.4375],['smoothstep',.15625]]){
  assert.equal(macroResponse(.25,curve),p);assert.equal(macroResponse(0,curve),0);assert.equal(macroResponse(1,curve),1);
  assert.equal(macroResponse(1,curve,true),0);assert.equal(macroResponse(0,curve,true),1);
 }
 assert.equal(macroResponse(.5,'fake'),null);assert.equal(macroResponse(-1),null);assert.equal(macroResponse(.5,'linear',1),null);
 for(const mapping of [{curve:'fake'},{curve:null},{invert:1},{invert:null}])assert.equal(addMapping(m,modules,0,{id:1,parameter:0,from:220,to:440,...mapping}),false);
 assert.ok(addMapping(m,modules,0,{id:1,parameter:0,from:220,to:440,curve:'ease-in',invert:true}));
 assert.ok(addPoint(m,{slot:0,seconds:.25,value:.25}));const manual=applyMacro(m,modules,0,.25);
 assert.deepEqual(manual,compileAutomation(m,modules,48000)[0].controls);assert.equal(manual[0].value,344);
 const validate=p=>compilePatch(dsp,p,48000),meta={name:'Curves',tags:[]};
 assert.deepEqual(decodePatch(encodePatch(m,meta),modules,validate).patch,m);
 for(const field of ['curve','invert']){const bad=JSON.parse(encodePatch(m,meta));bad.patch.macros[0].mappings[0][field]=null;assert.throws(()=>decodePatch(JSON.stringify(bad),modules,validate),/macro mapping/);}
});

import {mappingOwner,transferMapping} from '../public/macros.js';
test('macro collisions expose the owner and transfer preserves the exact mapping without changing control values',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const modules=catalog(instance.exports),m=newRack(modules);m.macros=newMacros();m.automation=[];
 const mapping={id:1,parameter:0,from:440,to:220,curve:'smoothstep',invert:true};
 assert.equal(mappingOwner(m,1,0),null);assert.ok(addMapping(m,modules,0,mapping));assert.equal(mappingOwner(m,1,0),0);
 const before=structuredClone(m);assert.equal(transferMapping(m,modules,0,1,0),false);assert.equal(transferMapping(m,modules,9,1,0),false);assert.equal(transferMapping(m,modules,1,99,0),false);assert.deepEqual(m,before);
 assert.ok(transferMapping(m,modules,2,1,0));assert.equal(mappingOwner(m,1,0),2);assert.deepEqual(m.macros[2].mappings,[mapping]);assert.deepEqual(m.macros[0].mappings,[]);assert.deepEqual(m.nodes,before.nodes);
 assert.equal(addMapping(m,modules,1,mapping),false);
 const full=structuredClone(m);full.macros[1].mappings=Array.from({length:64},(_,i)=>({id:10+i,parameter:0,from:40,to:100}));const saved=structuredClone(full);
 assert.equal(transferMapping(full,modules,1,1,0),false);assert.deepEqual(full,saved);
});

import {pointKey,editPoint,removePoint} from '../public/automation.js';
test('automation selection edits lane and time atomically, keeps sample order, and rejects collisions',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const modules=catalog(instance.exports),m=newRack(modules);m.macros=newMacros();
 const a={slot:0,seconds:.25,value:.5},b={slot:1,seconds:.5,value:.7};
 assert.ok(addPoint(m,a));assert.ok(addPoint(m,b));const before=structuredClone(m);
 assert.equal(editPoint(m,pointKey(a),{...b,value:.9}),false);assert.equal(editPoint(m,'missing',a),false);assert.equal(editPoint(m,pointKey(a),{...a,seconds:601}),false);assert.deepEqual(m,before);
 const moved={slot:2,seconds:.75,value:.1};assert.ok(editPoint(m,pointKey(a),moved));assert.deepEqual(m.automation,[b,moved]);
 assert.deepEqual(compileAutomation(m,modules,48000).map(e=>e.frame),[24000,36000]);
 assert.equal(removePoint(m,'missing'),false);assert.ok(removePoint(m,pointKey(moved)));assert.deepEqual(m.automation,[b]);
});

import {exportPatchBundle,importPatchBundle} from '../public/patch-bundle.js';
test('self-contained patch bundle pins synthetic PCM bytes and rejects missing or altered media atomically',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=new WebAssembly.Instance(module).exports,modules=catalog(dsp);
 const code=name=>modules.find(m=>m.name===name).code,m={next:3,nodes:[{id:1,code:code('WAV sample player'),x:0,y:0},{id:2,code:code('Stereo monitor'),x:300,y:0}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1}],macros:newMacros(),automation:[]};
 const {wavHeader}=await import('../public/bounce.js');const bytes=wavHeader(480,48000),view=new DataView(bytes.buffer);for(let i=0;i<480;i++){view.setInt16(44+i*4,10000,true);view.setInt16(46+i*4,-5000,true);}
 const meta={name:'Synthetic',tags:['fixture']},validate=p=>compilePatch(dsp,p,48000);
 const raw=await exportPatchBundle(module,modules,m,meta,[{id:1,bytes,name:'private-filename.wav'}]);
 assert.ok(!raw.includes('private-filename'));assert.equal(m.nodes[0].asset,undefined);
 const imported=await importPatchBundle(module,modules,raw,validate);assert.deepEqual(imported.assets[0].bytes,bytes);assert.deepEqual(imported.metadata,meta);assert.deepEqual(imported.patch.nodes[0].asset,imported.assets[0].reference);
 const ids=validate(imported.patch);attachSample(dsp,ids,imported.assets);dsp.patch_level(.1);const l=dsp.patch_left();assert.ok(l>0);assert.ok(dsp.patch_right()<0);
 for(const mutate of [d=>d.media=[],d=>d.media[0].sha256='0'.repeat(64),d=>d.media[0].wav='!!!!',d=>d.media.push(d.media[0]),d=>d.media[0].id=999,d=>d.version=2]){
  const bad=JSON.parse(raw);mutate(bad);await assert.rejects(()=>importPatchBundle(module,modules,JSON.stringify(bad),validate));
 }
 await assert.rejects(()=>exportPatchBundle(module,modules,imported.patch,meta,[]),/missing/);
 await assert.rejects(()=>exportPatchBundle(module,modules,m,meta,[{id:999,bytes}]),/target/);
});

test('processor block counters accept actual frames and distinguish measured and unavailable timing',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports;compilePatch(dsp,newRack(catalog(dsp)),48000);
 assert.equal(dsp.patch_processor_block(1,-1),0);
 for(let i=0;i<128;i++)dsp.patch_left();
 assert.equal(dsp.patch_processor_block(128,-1),1);
 for(let i=0;i<64;i++)dsp.patch_left();
 assert.equal(dsp.patch_processor_block(64,2000000),1);
 assert.equal(dsp.patch_processor_block(0,NaN),0);
 assert.equal(dsp.patch_processor_block(1,0),0);
 assert.deepEqual(Array.from({length:9},(_,i)=>dsp.patch_processor_metric(i)),[192,2,64,128,1,2000000,2000000,1333333,1]);
});

test('WASM graph budget reports actual caps, sample attachment frames, and bypass state',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const d=instance.exports,modules=catalog(d),code=name=>modules.find(m=>m.name===name).code;
 const m={nodes:[{id:1,code:code('Stereo delay'),bypassed:true},{id:2,code:code('WAV sample player')},{id:3,code:code('Stereo monitor')}],cables:[]};
 const ids=compilePatch(d,m,48000),read=()=>Array.from({length:11},(_,i)=>d.patch_budget_metric(i));
 const a=read();assert.deepEqual(a.slice(0,4),[3,256,0,1024]);assert.ok(a[4]>0);assert.equal(a[5],33554432);assert.deepEqual(a.slice(6),[0,262144,0,32768,1]);
 const {wavHeader}=await import('../public/bounce.js');attachSample(d,ids,{id:2,bytes:wavHeader(32,48000)});assert.equal(read()[6],32);
 assert.equal(d.patch_bypass(ids.get(1),0),1);assert.equal(read()[10],0);
});

import {renderWavWithReceipt,sha256Hex} from '../public/bounce.js';
test('offline render receipt binds exact engine, authored patch, settings, attached media, and bytes deterministically',async()=>{
 const engine=await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)),module=await WebAssembly.compile(engine),dsp=new WebAssembly.Instance(module).exports;
 const patch=newRack(catalog(dsp));patch.macros=newMacros();patch.automation=[];
 const meta={name:'Synthetic probe',tags:['fixture']},hash=await sha256Hex(engine);
 const options={seconds:.01234,rate:44100,gain:.1};
 const a=await renderWavWithReceipt(module,hash,patch,meta,options),b=await renderWavWithReceipt(module,hash,patch,meta,options);
 assert.deepEqual(a,b);assert.equal(a.receipt.engineSha256,hash);assert.equal(a.receipt.wavSha256,await sha256Hex(a.bytes));assert.equal(a.receipt.patchSha256,await sha256Hex(new TextEncoder().encode(encodePatch(patch,meta))));
 assert.equal(a.receipt.settings.frames,Math.round(options.seconds*options.rate));assert.equal(a.receipt.wavBytes,a.bytes.length);assert.deepEqual(a.receipt.media,[]);
 const changed=await renderWavWithReceipt(module,hash,patch,meta,{...options,gain:.05});assert.notEqual(changed.receipt.wavSha256,a.receipt.wavSha256);
 await assert.rejects(()=>renderWavWithReceipt(module,'bad',patch,meta,options),/fingerprint/);
});

import {createWaveformReader} from '../public/scope.js';
test('waveform reader measures original synthetic cycle frequency and rejects unstable or nonfinite samples',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsp=instance.exports,reader=createWaveformReader(dsp),size=dsp.spectrum_fft_size();
 const l=Float32Array.from({length:size},(_,i)=>.125+.5*Math.sin(2*Math.PI*16*i/size)),r=new Float32Array(size).fill(.25);
 const [a,b]=reader.analyze([l,r],48000);assert.ok(Math.abs(a.frequency-375)<1e-5);assert.ok(Math.abs(a.mean-.125)<1e-8);assert.equal(b.frequency,null);assert.equal(b.mean,.25);
 r[0]=NaN;assert.equal(reader.analyze([r],48000)[0],null);assert.throws(()=>reader.analyze([new Float32Array(3)],48000),/window/);
});

test('spectral peak hold retains independent maxima and clears on window or hold changes',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const {createSpectrumReader}=await import('../public/scope.js'),reader=createSpectrumReader(instance.exports),size=reader.size;
 const wave=a=>Float32Array.from({length:size},(_,i)=>a*Math.sin(2*Math.PI*37*i/size));
 reader.setHold(true);reader.analyze([wave(.5),wave(.25)]);reader.analyze([wave(.1),wave(.1)]);
 assert.ok(Math.abs(reader.held[0][37]-.5)<1e-6);assert.ok(Math.abs(reader.held[1][37]-.25)<1e-6);
 reader.setWindow(1);assert.ok(reader.held[0].every(v=>v===0));reader.analyze([wave(.2),wave(.1)]);assert.ok(reader.bins[0][36]<1e-6);
 reader.setWindow(2);reader.analyze([wave(.2),wave(.1)]);assert.ok(Math.abs(reader.bins[0][37]-.2)<1e-6);
 reader.setWindow(3);reader.analyze([wave(.2),wave(.1)]);assert.ok(Math.abs(reader.bins[0][37]-.2)<1e-6);
 reader.setHold(false);assert.ok(reader.held[1].every(v=>v===0));assert.throws(()=>reader.setWindow(9),/window/);
});

test('stereo correlation reader distinguishes aligned, inverted, decorrelated, and silent windows',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const {createCorrelationReader}=await import('../public/scope.js'),read=createCorrelationReader(instance.exports),size=instance.exports.spectrum_fft_size();
 const wave=(phase=0)=>Float32Array.from({length:size},(_,i)=>.125+.5*Math.sin(2*Math.PI*16*i/size+phase));
 const l=wave();assert.equal(read([l,l]),1);assert.ok(Math.abs(read([l,wave(Math.PI)])+1)<1e-8);assert.ok(Math.abs(read([l,wave(Math.PI/2)]))<1e-8);
 const r=new Float32Array(size);assert.equal(read([l,r]),null);r[0]=NaN;assert.equal(read([l,r]),null);
 assert.throws(()=>read([l]),/window/);assert.throws(()=>read([l,new Float32Array(3)]),/window/);
});

test('meter history retains bounded aggregate windows, isolates input and output, rejects invalid readings, and clears',async()=>{
 const {createMeterHistory}=await import('../public/scope.js'),history=createMeterHistory(3);
 const sample=(v=1)=>({frames:100,peak:[v,.25],rms:[.5,.125],clipped:[v>1?2:0,0]});
 assert.throws(()=>createMeterHistory(61),/capacity/);assert.throws(()=>createMeterHistory(0),/capacity/);
 const a=sample();assert.ok(history.push(a));a.peak[0]=99;assert.equal(history.readings()[0].peak[0],1);
 const read=history.readings();read[0].peak[0]=98;assert.equal(history.readings()[0].peak[0],1);
 for(const v of [2,3,4])assert.ok(history.push(sample(v)));
 assert.deepEqual(history.readings().map(r=>r.peak[0]),[2,3,4]);
 assert.equal(history.push(null),false);assert.equal(history.push({...sample(),frames:0}),false);
 assert.equal(history.push({...sample(),peak:[NaN,0]}),false);assert.equal(history.push({...sample(),rms:[-1,0]}),false);
 assert.equal(history.push({...sample(),clipped:[101,0]}),false);assert.equal(history.push({...sample(),clipped:[.1,0]}),false);
 assert.equal(history.push({...sample(),peak:[1]}),false);assert.equal(history.readings().length,3);
 history.clear();assert.deepEqual(history.readings(),[]);assert.ok(history.push(sample(.5)));assert.equal(history.readings().length,1);
});

test('calibration probe is silent until enabled and routes an original analytic test sine independently',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 assert.equal(code('Stereo calibration probe'),108);
 const patch={nodes:[{id:1,code:108,controls:{351:1000,352:.25,353:3}},{id:2,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1}]};
 compilePatch(dsp,patch,48000);dsp.patch_level(.1);for(let i=0;i<100;i++){assert.equal(dsp.patch_left(),0);assert.equal(dsp.patch_right(),0);}
 patch.nodes[0].controls[350]=1;const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);
 let peak=0;for(let i=0;i<4800;i++){const l=dsp.patch_left(),r=dsp.patch_right();assert.ok(Math.abs(l+r)<1e-9);peak=Math.max(peak,Math.abs(l));}
 assert.ok(Math.abs(peak-.025)<1e-7);assert.equal(dsp.patch_control_live(ids.get(1),350,0),0);
 assert.equal(dsp.patch_control(ids.get(1),353,1.5),0);
});

test('portable transfer review rejects unknown fields, noncanonical revisions, and changed local drafts or media',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),patch=newRack(modules);patch.macros=newMacros();patch.automation=[];
 const metadata={name:'Remote synthetic rack',tags:[]},doc=encodePatch(patch,metadata),validate=p=>compilePatch(dsp,p,48000);
 const envelope={schema:'signalweft.patch-transfer',version:1,sourceId:'client-a',sourceRevision:'9223372036854775807',documentJson:doc};
 const {prepareReview,reviewedPatch,inspectTransfer}=await import('../public/transfer-review.js');
 const local={document:doc,drafts:[null,null],attachmentGeneration:1};
 const reviewed=prepareReview(JSON.stringify(envelope),local,modules,validate);
 assert.equal(reviewed.sourceId,'client-a');assert.equal(reviewed.sourceRevision,'9223372036854775807');
 assert.equal(reviewedPatch(reviewed,local,modules,validate).metadata.name,metadata.name);
 for(const update of [{document:doc+' '},{drafts:['changed',null]},{attachmentGeneration:2}])assert.throws(()=>reviewedPatch(reviewed,{...local,...update},modules,validate),/changed/);
 for(const update of [{token:'extra'},{sourceRevision:'0'},{sourceRevision:'01'},{sourceRevision:'9223372036854775808'},{sourceId:'../x'},{documentJson:'{}'},{version:2}])assert.throws(()=>inspectTransfer(JSON.stringify({...envelope,...update}),modules,validate));
});
test('stale separate draft writers cannot override an observed newer saved patch',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),patch=newRack(modules);patch.macros=newMacros();patch.automation=[];
 const map=new Map(),storage={getItem:k=>map.get(k)??null,setItem:(k,v)=>map.set(k,v)},validate=p=>compilePatch(dsp,p,48000),metadata={name:'Local synthetic rack',tags:[]};
 const a=readDrafts(storage,modules,validate),b=readDrafts(storage,modules,validate);
 writeDraft(storage,a,patch,metadata);
 patch.nodes[0].hz=330;assert.throws(()=>writeDraft(storage,b,patch,metadata),/another tab/);
 assert.equal(readDrafts(storage,modules,validate).current.patch.nodes[0].hz,220);
});

test('strict JSON scanner rejects escape-equivalent duplicate keys and excessive nesting',async()=>{
 const {parseStrictJson}=await import('../public/strict-json.js');
 for(const raw of ['{"a":1,"a":2}','{"a":1,"\\u0061":2}','{"n":{"x":1,"x":2}}','[{"a":1,"a":2}]','{"x":1,','['.repeat(66)+'0'+']'.repeat(66)])assert.throws(()=>parseStrictJson(raw));
 const valid=' { "a": [null,true,false,-3.1e+2,{"x":"quoted \\" braces { } \\u0061"}], "b": {"x":2} } ';
 assert.deepEqual(parseStrictJson(valid),JSON.parse(valid));assert.deepEqual(parseStrictJson('[]'),[]);
 assert.deepEqual(parseStrictJson('{}'),{});assert.equal(parseStrictJson('"hello"'),'hello');assert.equal(parseStrictJson('42'),42);
});
test('deterministic generated patch and preset corruptions reject without altering prior library',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports,modules=catalog(dsp);
 const validate=p=>{compilePatch(dsp,p,48000);compileAutomation(p,modules,48000);};
 let seed=0x93713581;const next=()=>{seed=(Math.imul(seed,1664525)+1013904223)>>>0;return seed;};
 const base=newRack(modules);base.macros=newMacros();base.automation=[];
 let library=savePreset(newLibrary(),base,{name:'Untouched',tags:['probe']});const before=structuredClone(library);
 for(let i=0;i<40;i++){
  const model=structuredClone(base),hz=40+next()%1961;model.nodes[0].hz=hz;
  const metadata={name:'Generated '+i,tags:['probe']},valid=encodePatch(model,metadata);
  assert.equal(encodePatch(decodePatch(valid,modules,validate).patch,metadata),valid);
  const bundle=exportPresetBundle(savePreset(newLibrary(),model,metadata));
  assert.equal(mergePresetBundle(library,bundle,modules,validate).entries.length,2);
  const bad=JSON.parse(valid);bad.patch.nodes[0].hz=2001+next()%1000;
  const duplicate=valid.replace('"hz": '+hz,'"hz": '+hz+', "\\u0068z": '+hz);
  assert.notEqual(duplicate,valid);
  const cut=valid.slice(0,1+next()%(valid.trimEnd().length-1));
  for(const broken of [JSON.stringify(bad),duplicate,cut]){
   assert.throws(()=>decodePatch(broken,modules,validate));
   const invalid=JSON.parse(bundle);invalid.entries[0].file=broken;
   assert.throws(()=>mergePresetBundle(library,JSON.stringify(invalid),modules,validate));
   assert.deepEqual(library,before);
  }
 }
});

test('draft limits, malformed revisions, quota errors, and exhausted revisions fail without overwriting pairs',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports,modules=catalog(dsp);
 const validate=p=>compilePatch(dsp,p,48000),model=newRack(modules);model.macros=newMacros();model.automation=[];
 const metadata={name:'Draft bounds',tags:[]},file=encodePatch(model,metadata),map=new Map(),storage={getItem:k=>map.get(k)??null,setItem:(k,v)=>map.set(k,v)};
 for(const raw of [' '.repeat(1024*1024+1),JSON.stringify({version:2,revision:1,file}),JSON.stringify({version:1,revision:0,file}),JSON.stringify({version:1,revision:1.5,file}),JSON.stringify({version:1,revision:1,file:42})]){
  map.set(DRAFT_KEYS[0],raw);const state=readDrafts(storage,modules,validate);assert.deepEqual(state.invalid,[0]);assert.equal(state.current,null);
  assert.throws(()=>writeDraft(storage,state,model,metadata),/preserved/);assert.equal(map.get(DRAFT_KEYS[0]),raw);
 }
 const maximal=JSON.stringify({version:1,revision:Number.MAX_SAFE_INTEGER,file});map.set(DRAFT_KEYS[0],maximal);
 const exhausted=readDrafts(storage,modules,validate);model.nodes[0].hz=331;
 assert.throws(()=>writeDraft(storage,exhausted,model,metadata),/revision limit/);assert.equal(map.get(DRAFT_KEYS[0]),maximal);
 map.set(DRAFT_KEYS[0],JSON.stringify({version:1,revision:1,file}));
 const state=readDrafts(storage,modules,validate);
 assert.throws(()=>writeDraft({...storage,setItem(){throw Error('quota');}},state,model,metadata),/quota/);
 assert.throws(()=>writeDraft(storage,{...state,rawSlots:null},model,metadata),/another tab/);
});
test('transfer size and shape limits reject nulls, missing fields, and invalid review identity',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports,modules=catalog(dsp);
 const validate=p=>compilePatch(dsp,p,48000),model=newRack(modules);model.macros=newMacros();model.automation=[];
 const file=encodePatch(model,{name:'Transfer bounds',tags:[]}),t={schema:'signalweft.patch-transfer',version:1,sourceId:'source',sourceRevision:'1',documentJson:file};
 const {inspectTransfer,prepareReview,reviewedPatch,MAX_TRANSFER_BYTES}=await import('../public/transfer-review.js');
 for(const raw of [null,' '.repeat(MAX_TRANSFER_BYTES+1),'é'.repeat(MAX_TRANSFER_BYTES/2+1),'null','[]',JSON.stringify({...t,sourceId:1}),JSON.stringify({...t,sourceRevision:1}),JSON.stringify({...t,documentJson:null}),JSON.stringify({...t,schema:'other'}),JSON.stringify({...t,other:'field',sourceId:undefined})])assert.throws(()=>inspectTransfer(raw,modules,validate));
 const local={document:file,drafts:[null,null],attachmentGeneration:0},review=prepareReview(JSON.stringify(t),local,modules,validate);
 assert.throws(()=>reviewedPatch(null,local,modules,validate),/changed/);
 assert.throws(()=>reviewedPatch(review,{...local,drafts:[null]},modules,validate),/changed/);
});

test('linked stereo expander is continuous at the knee, preserves balance, and supports independent sidechain',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 assert.equal(code('Linked stereo expander'),109);assert.ok(modules[109].stereoIn&&modules[109].stereoOut);
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:109,controls:{354:-20,355:2,356:12,357:0,358:0,359:40,360:0}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:1,out:1,to:2,in:2},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(0,0);
 for(const [db,attenuation] of [[-40,-20],[-26,-6],[-20,-1.5],[-14,0],[-6,0]]){
  const x=10**(db/20),expected=x*.1*10**(attenuation/20);
  assert.ok(Math.abs(dsp.patch_input_frame(x,-x*.5)-expected)<1e-7);
  assert.ok(Math.abs(dsp.patch_right()+expected*.5)<1e-7);
 }
 assert.equal(dsp.patch_control(ids.get(2),360,1),1);
 assert.ok(Math.abs(dsp.patch_input_frame(.4,0)-.0004)<1e-7);
 assert.equal(dsp.patch_control(ids.get(2),360,.5),0);
 assert.equal(dsp.patch_control_live(ids.get(2),354,-10),0);
 assert.equal(dsp.patch_control(ids.get(2),359,81),0);
 assert.equal(dsp.patch_control(ids.get(2),355,1),1);
 assert.ok(Math.abs(dsp.patch_input_frame(.4,0)-.04)<1e-7);
});

test('de-esser attenuation meter identifies each module and reports bypass, not output volume',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 assert.equal(code('Linked stereo de-esser'),110);
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:110,controls:{361:2000,362:-30,363:4,364:.002,365:.05,366:12}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(0);
 const id=ids.get(2);
 for(let i=0;i<9600;i++)dsp.patch_input_frame(.5*Math.sin(2*Math.PI*6000*i/48000),0);
 assert.ok(dsp.patch_deesser_reduction_db(id)>5&&dsp.patch_deesser_reduction_db(id)<=12);
 assert.equal(dsp.patch_deesser_reduction_db(ids.get(1)),-1);assert.equal(dsp.patch_deesser_reduction_db(0),-1);
 assert.equal(dsp.patch_control_live(id,361,6000),0);assert.equal(dsp.patch_control(id,366,37),0);
 assert.equal(dsp.patch_bypass(id,1),1);assert.equal(dsp.patch_deesser_reduction_db(id),0);
});

test('dynamic EQ controls deliver signed center gain on a linked stereo signal without affecting unity',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Linked stereo dynamic EQ'),111);
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:111,controls:{367:1000,368:4,369:-60,370:6,371:12,372:0,373:0}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);
 const id=ids.get(2);
 for(const depth of [12,-12,0]){
  assert.equal(dsp.patch_control(id,371,depth),1);
  let dry=0,wet=0;
  for(let i=0;i<12000;i++){const phi=2*Math.PI*1000*i/48000,l=.2*Math.sin(phi),r=.2*Math.cos(phi);const y=dsp.patch_input_frame(l,r),z=dsp.patch_right();if(i>=10000){dry+=l*l+r*r;wet+=y*y+z*z;}}
  assert.ok(Math.abs(10*Math.log10(wet/(dry*.01))-depth)<1e-4);
 }
 assert.equal(dsp.patch_control_live(id,371,6),0);assert.equal(dsp.patch_control(id,370,0),0);assert.equal(dsp.patch_control(id,371,19),0);
});

test('diffusion produces the exact single-stage delayed impulse and reports bounded graph storage',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Stereo allpass diffusion'),112);
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:112,controls:{374:1,375:.5,376:1,377:1}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(0,0);
 const distance=Math.round(.0023*48000),id=ids.get(2);
 for(let i=0;i<distance*5;i++){
  const got=dsp.patch_input_frame(i===0?1:0,0);
  const want=i===0?-.05:i%distance===0?.075*.5**(i/distance-1):0;
  assert.ok(Math.abs(got-want)<1e-7);assert.equal(dsp.patch_right(),0);
 }
 assert.ok(dsp.patch_budget_metric(4)>0);assert.equal(dsp.patch_control(id,376,1.5),0);
 assert.equal(dsp.patch_control_live(id,375,.2),0);assert.equal(dsp.patch_bypass(id,1),1);
 assert.ok(Math.abs(dsp.patch_input_frame(.2,-.3)-.02)<1e-7);assert.ok(Math.abs(dsp.patch_right()+.03)<1e-7);
});

test('plucked-string delay feedback reproduces exact abstract impulse and pitch CV',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Plucked string resonator'),113);
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:113,controls:{378:500,379:.1,380:0,381:0,382:1}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:2},{from:2,out:0,to:3,in:0}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(0,1);
 const id=ids.get(2),period=48,feedback=10**(-3/100);
 for(let i=0;i<period*5;i++){
  const got=dsp.patch_input_frame(i===0?1:0,1),want=i>0&&i%period===0?.1*feedback**(i/period-1):0;
  assert.ok(Math.abs(got-want)<1e-7);
 }
 assert.equal(dsp.patch_control(id,382,.5),0);assert.equal(dsp.patch_control_live(id,379,2),0);assert.equal(dsp.patch_bypass(id,1),1);
 assert.ok(Math.abs(dsp.patch_input_frame(.2,1)-.02)<1e-7);
});

test('driven waveguide distinguishes reflection polarity and remains silent until explicitly excited',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Driven waveguide resonator'),114);
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:114,controls:{383:1000,384:.5,385:0,386:3,387:.5,388:1}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)assert.equal(dsp.patch_input_frame(0,0),0);
 const id=ids.get(2),period=24;
 for(let i=0;i<period*5;i++){
   const got=dsp.patch_input_frame(i===0?1:0,0),want=i>0&&i%period===0?.1*(-.5)**(i/period-1):0;
   assert.ok(Math.abs(got-want)<1e-7);
 }
 assert.equal(dsp.patch_control(id,388,.5),0);assert.equal(dsp.patch_control_live(id,386,4),0);
 let peak=0;for(let i=0;i<1024;i++)peak=Math.max(peak,Math.abs(dsp.patch_input_frame(0,1)));
 assert.ok(peak>.01&&peak<=.1);
});

test('modal percussion combines independently decaying inharmonic numerical modes',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Inharmonic modal percussion'),115);
 const controls={389:500,390:1,391:1.7,394:.1,395:.2,398:1,399:.5,400:0,401:0,402:0};
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:115,controls},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)assert.equal(dsp.patch_input_frame(0,0),0);
 const id=ids.get(2),r0=10**(-3/4800),r1=10**(-3/9600);
 for(let i=0;i<4000;i++){
  const got=dsp.patch_input_frame(i===0?1:0,0);
  const want=.025*(r0**i*Math.sin(2*Math.PI*500*i/48000)+.5*r1**i*Math.sin(2*Math.PI*850*i/48000));
  assert.ok(Math.abs(got-want)<1e-7);
 }
 assert.equal(dsp.patch_control_live(id,395,1),0);assert.equal(dsp.patch_control(id,397,0),0);
});

test('harmonic exciter adds selected harmonics and preserves exact dry bypass with zero wet mix',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Stereo harmonic exciter'),116);
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:116,controls:{403:800,404:4,405:1,406:0,407:0,408:1}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);
 const id=ids.get(2);let sine=0,cosine=0;
 for(let i=0;i<24000;i++){
   const phi=2*Math.PI*2000*i/48000,y=dsp.patch_input_frame(.3*Math.sin(phi),0);
   if(i>=12000){sine+=y*Math.sin(phi*3);cosine+=y*Math.cos(phi*3);}
   assert.equal(dsp.patch_right(),0);
 }
 assert.ok(Math.hypot(sine,cosine)/6000>.002);
 assert.equal(dsp.patch_control(id,408,0),1);
 assert.ok(Math.abs(dsp.patch_input_frame(.2,-.3)-.02)<1e-7);assert.ok(Math.abs(dsp.patch_right()+.03)<1e-7);
 assert.equal(dsp.patch_control(id,407,.5),0);assert.equal(dsp.patch_control_live(id,405,.1),0);
});

test('bit reducer preparation controls preserve exact holds and optional bounded error feedback',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:code('Sample / bit reducer'),controls:{409:3,410:3,411:1,412:0,413:1,414:0}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);for(let i=0;i<8193;i++)dsp.patch_input_frame(0,0);
 const id=ids.get(2);
 for(const [x,want] of [[.2,1/3],[1,1/3],[-1,1/3],[-.6,-2/3],[0,-2/3],[0,-2/3]])assert.ok(Math.abs(dsp.patch_input_frame(x,0)-want*.1)<1e-7);
 assert.equal(dsp.patch_control(id,410,1),1);assert.equal(dsp.patch_control(id,414,1),1);
 let sum=0;for(let i=0;i<1000;i++)sum+=dsp.patch_input_frame(.2,0);
 assert.ok(Math.abs(sum/1000-.02)<1e-6);
 assert.equal(dsp.patch_control(id,412,.5),0);assert.equal(dsp.patch_control(id,413,.5),0);assert.equal(dsp.patch_control_live(id,414,.5),0);
});

test('subharmonic divider tracks crossings and stops stale DC after an exact timeout',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Subharmonic crossing divider'),117);
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:117,controls:{415:5,416:.1,417:.01,418:.5}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)assert.equal(dsp.patch_input_frame(0,0),0);
 const id=ids.get(2);
 for(let i=0;i<10;i++){dsp.patch_input_frame(-1,0);assert.ok(Math.abs(dsp.patch_input_frame(1,0)-(i%5<3?.05:-.05))<1e-7);}
 for(let i=1;i<480;i++)assert.ok(Math.abs(dsp.patch_input_frame(1,0)+.05)<1e-7);
 assert.equal(dsp.patch_input_frame(1,0),0);
 assert.equal(dsp.patch_control(id,415,3.5),0);assert.equal(dsp.patch_control_live(id,418,1),0);
});

test('quadrature oscillator outputs independent sine and cosine without implicit stereo linking',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Quadrature oscillator'),118);
 assert.equal(modules[118].stereoOut,false);
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:118,controls:{419:1000,420:.25,421:1}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);for(let i=0;i<8200;i++)dsp.patch_input_frame(0,0);
 for(let i=0;i<48;i++){
  const l=dsp.patch_input_frame(0,i===0?1:0),r=dsp.patch_right(),phi=Math.PI/2+2*Math.PI*i/48;
  assert.ok(Math.abs(l-.1*Math.sin(phi))<1e-7&&Math.abs(r-.1*Math.cos(phi))<1e-7);
 }
 assert.equal(dsp.patch_control_live(ids.get(2),419,500),0);
});

test('through-zero FM signed offset freezes and reverses with independent reset gate',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:59,controls:{0:1000,13:500,21:.25,422:-1000}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:2},{from:1,out:1,to:2,in:3},{from:2,out:0,to:3,in:0}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)assert.equal(dsp.patch_input_frame(0,0),0);
 const id=ids.get(2);
 for(let i=0;i<96;i++){const want=.1*Math.sin(2*Math.PI*(.25-i*500/48000));assert.ok(Math.abs(dsp.patch_input_frame(-1,1)-want)<1e-7);}
 const prior=dsp.patch_input_frame(0,1);for(let i=0;i<30;i++)assert.equal(dsp.patch_input_frame(0,1),prior);
 dsp.patch_input_frame(0,0);assert.ok(Math.abs(dsp.patch_input_frame(0,1)-.1)<1e-7);
 assert.equal(dsp.patch_control_live(id,422,0),1);assert.equal(dsp.patch_control(id,422,20001),0);
});

test('user-selected wavetable cycles interpolate within a bounded spectral bank and reject malformed replacements',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code,wt=code('Wavetable oscillator');
 const patch={nodes:[{id:1,code:wt,controls:{0:1000,12:.5}},{id:2,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0}]};
 const ids=compilePatch(dsp,patch,48000);
 const wav=frames=>{
  const bytes=new Uint8Array(44+frames*2),v=new DataView(bytes.buffer);
  for(const [at,s] of [[0,'RIFF'],[8,'WAVE'],[12,'fmt '],[36,'data']])for(let i=0;i<4;i++)bytes[at+i]=s.charCodeAt(i);
  v.setUint32(4,bytes.length-8,true);v.setUint32(16,16,true);v.setUint16(20,1,true);v.setUint16(22,1,true);v.setUint32(24,48000,true);v.setUint32(28,96000,true);v.setUint16(32,2,true);v.setUint16(34,16,true);v.setUint32(40,frames*2,true);
  for(let i=0;i<frames;i++){const phi=2*Math.PI*(i%512)/512;v.setInt16(44+2*i,Math.round(16384*(i<512?Math.sin(phi):Math.cos(phi))),true);}return bytes;
 };
 attachSample(dsp,ids,{id:1,bytes:wav(1024)});assert.equal(dsp.patch_budget_metric(6),1024);
 const bytesBefore=dsp.patch_budget_metric(4);assert.equal(bytesBefore,2*7*512*4);
 assert.throws(()=>attachSample(dsp,ids,{id:1,bytes:wav(513)}),/Invalid or oversized/);
 assert.equal(dsp.patch_budget_metric(4),bytesBefore);
 dsp.patch_level(.1);for(let i=0;i<48000;i++)dsp.patch_left();
 for(let i=0;i<48;i++){const phi=i*2*Math.PI/48;assert.ok(Math.abs(dsp.patch_left()-.025*(Math.sin(phi)+Math.cos(phi)))<3e-6);}
 assert.equal(dsp.patch_control(ids.get(1),12,1),1);
 for(let i=0;i<48;i++)assert.ok(Math.abs(dsp.patch_left()-.05*Math.cos(2*Math.PI*i/48))<3e-6);
});

test('continuous analytic morph matches phase-coherent adjacent endpoints and accepts smoothed live control',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsps=Array.from({length:3},()=>new WebAssembly.Instance(module).exports),modules=catalog(dsps[0]),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Continuous waveform morph'),119);
 const ids=dsps.map((dsp,i)=>{const ids=compilePatch(dsp,{nodes:[{id:1,code:119,controls:{423:1000,424:[1,1.5,2][i],427:.5}},{id:2,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0}]},48000);dsp.patch_level(.1);return ids;});
 for(let i=0;i<4096;i++){const [l,m,r]=dsps.map(dsp=>dsp.patch_left());assert.ok(Math.abs(m-(l+r)*.5)<1e-7);}
 assert.equal(dsps[1].patch_control_live(ids[1].get(1),424,3),1);assert.equal(dsps[1].patch_control(ids[1].get(1),424,3.1),0);
});

test('ducking delay attenuates only wet output and restores existing feedback after external sidechain falls',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Ducking stereo delay'),120);
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:120,controls:{428:1,429:2,430:.5,431:0,432:1,433:-20,434:20,435:0,436:0,437:1}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:2},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(0,0);
 const id=ids.get(2);
 for(let i=0;i<=144;i++){const l=dsp.patch_input_frame(i===0?1:0,i===48?1:0),want=i===48?.01:i>0&&i%48===0?.1*.5**(i/48-1):0;assert.ok(Math.abs(l-want)<1e-7);assert.equal(dsp.patch_right(),0);}
 assert.equal(dsp.patch_control(id,437,.5),0);assert.equal(dsp.patch_control_live(id,434,0),0);
});

test('frozen cross-feedback delays ignore new wet input after live transition',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const a=new WebAssembly.Instance(module).exports,b=new WebAssembly.Instance(module).exports;
 const modules=catalog(a),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Cross-feedback freeze delay'),121);
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:121,controls:{438:1,439:2,440:.9,441:.75,442:.2,443:.6,444:1,445:0}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ai=compilePatch(a,patch,48000).get(2),bi=compilePatch(b,patch,48000).get(2);
 a.patch_level(.1);b.patch_level(.1);for(let i=0;i<8192;i++){a.patch_input_frame(0,0);b.patch_input_frame(0,0);}
 a.patch_input_frame(.25,-.125);b.patch_input_frame(.25,-.125);
 assert.equal(a.patch_control_live(ai,445,1),1);assert.equal(b.patch_control_live(bi,445,1),1);
 for(let i=0;i<240;i++){a.patch_input_frame(0,0);b.patch_input_frame(0,0);}
 let energy=0;for(let i=0;i<9600;i++){const x=a.patch_input_frame(1,-1),y=b.patch_input_frame(0,0);assert.equal(x,y);assert.equal(a.patch_right(),b.patch_right());energy+=x*x+a.patch_right()**2;}
 assert.ok(energy>1e-8);assert.equal(a.patch_control_live(ai,440,.2),0);assert.equal(a.patch_control(ai,445,.5),0);
});

test('stereo chorus fixed taps and signed feedback are independent with live parameter validation',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Stereo chorus ensemble'),122);
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:122,controls:{446:.35,447:15,448:0,449:.5,450:-.5,451:1}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(0,0);
 const id=ids.get(2);
 for(let i=0;i<2881;i++){const l=dsp.patch_input_frame(i===0?1:0,i===3?.5:0),expected=start=>i>start&&(i-start)%720===0?.1*(-.5)**((i-start)/720-1):0;assert.ok(Math.abs(l-expected(0))<1e-7);assert.ok(Math.abs(dsp.patch_right()-.5*expected(3))<1e-7);}
 assert.equal(dsp.patch_control_live(id,449,.25),1);assert.equal(dsp.patch_control_live(id,450,.81),0);
});

test('stereo tremolo pan equal-power modulation preserves stereo energy and accepts tempo division',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Stereo tremolo / autopan'),123);
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:123,controls:{452:1,453:2,454:1,455:0,456:0,457:0}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(0,0);
 const id=ids.get(2);
 for(let i=0;i<1000;i++){const l=dsp.patch_input_frame(.5,.5),r=dsp.patch_right();assert.ok(Math.abs(l*l+r*r-.005)<1e-8);}
 assert.equal(dsp.patch_control_live(id,454,0),1);for(let i=0;i<240;i++)dsp.patch_input_frame(.5,.5);
 assert.ok(Math.abs(dsp.patch_input_frame(.5,.5)-.05)<1e-7);assert.ok(Math.abs(dsp.patch_right()-.05)<1e-7);
 assert.equal(dsp.patch_control_live(id,456,3),0);assert.equal(dsp.patch_control(id,456,3),1);
});

test('tuned comb signed feedback reproduces numeric impulse response at octave CV pitch',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Tuned comb filter'),124);
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:124,controls:{458:500,459:-.5,460:-.5,461:0,462:1}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(0,1);
 const id=ids.get(2);
 for(let i=0;i<241;i++){const l=dsp.patch_input_frame(i===0?1:0,1),want=i===0?.1:i%48===0?-.05*(-.5)**(i/48-1):0;assert.ok(Math.abs(l-want)<1e-7);}
 assert.equal(dsp.patch_control_live(id,459,.5),1);assert.equal(dsp.patch_control_live(id,460,1),0);
});

test('stereo phaser static cascade preserves numeric impulse energy and independent channels',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Stereo four-stage phaser'),125);
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:125,controls:{463:.3,464:1000,465:0,466:.5,467:0,468:1}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(0,0);
 let energy=0;for(let i=0;i<4800;i++){const x=dsp.patch_input_frame(i===0?.25:0,0);energy+=x*x;assert.equal(dsp.patch_right(),0);}
 assert.ok(Math.abs(energy-.000625)<1e-10);assert.equal(dsp.patch_control_live(ids.get(2),466,.25),1);assert.equal(dsp.patch_control_live(ids.get(2),467,.9),0);
});

test('variable-slope stereo filter cascades provide additional stopband rejection and live slope',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsps=[new WebAssembly.Instance(module).exports,new WebAssembly.Instance(module).exports],modules=catalog(dsps[0]),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Stereo variable-slope filter'),126);
 const ids=dsps.map((dsp,i)=>{let ids=compilePatch(dsp,{nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:126,controls:{469:1000,470:Math.SQRT1_2,471:0,472:i,473:1}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]},48000);dsp.patch_level(.1);return ids.get(2);});
 let e=[0,0];for(let i=0;i<8192;i++){const x=.3*Math.sin(2*Math.PI*8000*i/48000);for(let j=0;j<2;j++){const y=dsps[j].patch_input_frame(x,0);assert.equal(dsps[j].patch_right(),0);if(i>4096)e[j]+=y*y;}}
 assert.ok(e[1]<e[0]*.05);assert.equal(dsps[0].patch_control_live(ids[0],472,1),1);assert.equal(dsps[0].patch_control_live(ids[0],472,1.01),0);
});

test('stereo tilt EQ normalizes pivot magnitude and preserves neutral dry response',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Stereo tilt equalizer'),127);
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:127,controls:{474:1000,475:24,476:1}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);
 let input=0,output=0;for(let i=0;i<12000;i++){const x=.2*Math.sin(2*Math.PI*1000*i/48000),y=dsp.patch_input_frame(x,0);assert.equal(dsp.patch_right(),0);if(i>=9600){input+=x*x;output+=y*y;}}
 assert.ok(Math.abs(output/(input*.01)-1)<1e-6);
 const id=ids.get(2);assert.equal(dsp.patch_control_live(id,475,0),1);for(let i=0;i<240;i++)dsp.patch_input_frame(.2,-.1);
 assert.ok(Math.abs(dsp.patch_input_frame(.2,-.1)-.02)<1e-7);assert.ok(Math.abs(dsp.patch_right()+.01)<1e-7);assert.equal(dsp.patch_control(id,475,-24.1),0);
});

test('linked stereo transient shaping preserves pan and independent rise and tail control',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Linked stereo transient shaper'),128);
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:128,controls:{477:.8,478:-.6,479:.75,480:2,481:50,482:0}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(0,0);
 let a=0,b=0;for(let i=0;i<9600;i++){const x=i<2400?.4:.05;a+=(x-a)*(1-Math.exp(-1/96));b+=(x-b)*(1-Math.exp(-1/2400));const delta=(a-b)/(a+b+.01),want=.1*x*(1+.75*(.8*Math.max(0,delta)-.6*Math.max(0,-delta)));const got=dsp.patch_input_frame(x,-x*.25);assert.ok(Math.abs(got-want)<1e-7);assert.ok(Math.abs(dsp.patch_right()+got*.25)<1e-8);}
 const id=ids.get(2);assert.equal(dsp.patch_control_live(id,477,-1),1);assert.equal(dsp.patch_control_live(id,481,60),0);
});

test('stereo RMS gate links channel gain and opens only after detector energy reaches threshold',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Linked stereo RMS gate'),129);
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:129,controls:{483:-20,484:6,485:10,486:0,487:0,488:0,489:0,490:0}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(0,0);
 let power=0;for(let i=0;i<1000;i++){power+=(.025-power)*(1-Math.exp(-1/480));const l=dsp.patch_input_frame(.2,-.1),want=power>=.01?.02:0;assert.ok(Math.abs(l-want)<1e-7);assert.ok(Math.abs(dsp.patch_right()+l*.5)<1e-7);}
 const id=ids.get(2);assert.equal(dsp.patch_control_live(id,489,1),1);assert.equal(dsp.patch_control_live(id,485,20),0);
});

test('window comparator preserves entry and exit boundaries with complementary gates',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Hysteretic window comparator'),130);
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:130,controls:{491:.25,492:.25,493:.125}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(.9,0);
 for(const [delta,inside] of [[.375,false],[.25,true],[.375,true],[.4,false],[.3,false],[.125,true],[-.375,true],[-.4,false],[-.3,false],[-.25,true]]){
  const got=dsp.patch_input_frame(.25+delta,0);assert.ok(Math.abs(got-(inside?.1:0))<1e-7);assert.ok(Math.abs(dsp.patch_right()-(inside?0:.1))<1e-7);
 }
 const id=ids.get(2);assert.equal(dsp.patch_control_live(id,493,0),1);assert.equal(dsp.patch_control_live(id,492,-1),0);assert.equal(dsp.patch_input_frame(.55,0),0);
});

test('asymmetric slew matches exponential attack and release and tracks on explicit gate',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Asymmetric curve slew'),131);
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:131,controls:{494:.1,495:.2,496:1}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(0,0);
 for(let i=1;i<=4800;i++)assert.ok(Math.abs(dsp.patch_input_frame(.5,0)-.05*(1-Math.exp(-i/4800)))<1e-7);
 assert.ok(Math.abs(dsp.patch_input_frame(.5,1)-.05)<1e-7);
 for(let i=1;i<=4800;i++)assert.ok(Math.abs(dsp.patch_input_frame(-.5,0)-.1*(-.5+Math.exp(-i/9600)))<1e-7);
 const id=ids.get(2);assert.equal(dsp.patch_control_live(id,495,0),1);assert.ok(Math.abs(dsp.patch_input_frame(-.5,0)+.05)<1e-7);assert.equal(dsp.patch_control_live(id,496,0),0);
});

test('stereo A/B crossfade uses equal power and live exact endpoint with channel isolation',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Stereo A/B crossfader'),132);
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:132,controls:{497:.5,498:1}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:3},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(0,0);
 const x=dsp.patch_input_frame(.4,-.4),y=dsp.patch_right();assert.ok(Math.abs(x-.04*Math.SQRT1_2)<1e-7);assert.equal(y,-x);
 const id=ids.get(2);assert.equal(dsp.patch_control_live(id,498,0),1);for(let i=0;i<240;i++)dsp.patch_input_frame(.4,-.4);assert.ok(Math.abs(dsp.patch_input_frame(.4,-.4)-.02)<1e-7);
 assert.equal(dsp.patch_control_live(id,497,1),1);for(let i=0;i<240;i++)dsp.patch_input_frame(.4,-.4);assert.equal(dsp.patch_input_frame(.4,-.4),0);assert.ok(Math.abs(dsp.patch_right()+.04)<1e-7);
});

test('dual sample and hold independently or jointly captures both values on rising trigger',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsps=[new WebAssembly.Instance(module).exports,new WebAssembly.Instance(module).exports],modules=catalog(dsps[0]),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Dual sample and hold'),133);
 for(let shared=0;shared<=1;shared++){
  const dsp=dsps[shared],ids=compilePatch(dsp,{nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:133,controls:{499:shared,500:.25,501:-.25}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:1,out:0,to:2,in:2},{from:1,out:1,to:2,in:3},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]},48000);
  dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(0,0);
  for(const [a,b,al,br] of [[.7,.2,.7,shared?.2:-.25],[.5,.8,.7,shared?.2:.8],[.39,-.5,.7,shared?.2:.8],[.9,.1,.9,shared?.1:.8]]){
   const left=dsp.patch_input_frame(a,b);assert.ok(Math.abs(left-al*.1)<1e-7);assert.ok(Math.abs(dsp.patch_right()-br*.1)<1e-7);
  }
  assert.equal(dsp.patch_control_live(ids.get(2),499,1),0);
 }
});

test('clocked random scale step deterministically replays bounded pitch CV after reset',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Clocked random scale step'),134);
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:134,controls:{502:77,503:145,504:-12,505:2}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(0,0);
 const sequence=()=>Array.from({length:64},()=>{dsp.patch_input_frame(0,0);const pitch=dsp.patch_input_frame(1,0);assert.ok(Math.abs(dsp.patch_right()-.1)<1e-7);assert.equal(dsp.patch_input_frame(1,0),pitch);assert.equal(dsp.patch_right(),0);assert.ok([0,4,7,12,16,19].some(n=>Math.abs(pitch-.1*(n-12)/12)<1e-7));return pitch;});
 const first=sequence();dsp.patch_input_frame(0,0);assert.ok(Math.abs(dsp.patch_input_frame(1,1)+.1)<1e-7);assert.equal(dsp.patch_right(),0);assert.deepEqual(sequence(),first);
 assert.equal(dsp.patch_control(ids.get(2),503,0),0);assert.equal(dsp.patch_control_live(ids.get(2),502,18),0);
});

test('clock multiplier emits exact fractional subdivision pulses and times out',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Clock multiplier'),135);
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:135,controls:{506:3,507:2}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(0,0);
 function check(clock,reset,pulse,locked){const x=dsp.patch_input_frame(clock,reset);assert.ok(Math.abs(x-pulse*.1)<1e-7);assert.ok(Math.abs(dsp.patch_right()-locked*.1)<1e-7);}
 check(1,0,1,0);for(let i=1;i<11;i++)check(0,0,0,0);check(1,0,1,1);
 for(let i=1;i<22;i++)check(0,0,Number([4,8,11,15,19].includes(i)),1);check(0,0,0,0);
 check(1,0,1,0);check(0,1,0,0);assert.equal(dsp.patch_control_live(ids.get(2),506,4),0);
});

test('bipolar logic preserves independent threshold memory and complementary truth table',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Hysteretic bipolar logic'),136);
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:136,controls:{508:2,509:.25,510:.125}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(0,0);
 for(const [a,b,want] of [[.375,.25,1],[.125,.375,-1],[.12,.25,1],[.25,.12,-1],[.375,.375,-1],[-1,.25,1]]){
  const x=dsp.patch_input_frame(a,b);assert.ok(Math.abs(x-want*.1)<1e-7);assert.equal(dsp.patch_right(),-x);
 }
 assert.equal(dsp.patch_control_live(ids.get(2),508,0),0);assert.equal(dsp.patch_control_live(ids.get(2),509,0),1);
});

test('stereo follower linked peak and RMS use independent time constants',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Stereo peak and RMS follower'),137);
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:137,controls:{511:10,512:20,513:40,514:0}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(0,0);
 for(let i=1;i<=4800;i++){const x=dsp.patch_input_frame(.8,-.2);assert.ok(Math.abs(x-.08*(1-Math.exp(-i/480)))<1e-7);assert.ok(Math.abs(dsp.patch_right()-.1*Math.sqrt(.34*(1-Math.exp(-i/1920))))<1e-7);}
 assert.equal(dsp.patch_control_live(ids.get(2),512,0),1);assert.equal(dsp.patch_input_frame(0,0),0);assert.ok(dsp.patch_right()>0);assert.equal(dsp.patch_control_live(ids.get(2),514,1),0);
});

test('triggered burst exact count spacing and cancellation at sample boundaries',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Triggered pulse burst'),138);
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:138,controls:{515:3,516:1,517:0}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(0,0);
 for(let i=0;i<=144;i++){const x=dsp.patch_input_frame([0,24].includes(i)?1:0,0);assert.ok(Math.abs(x-([0,48,96].includes(i)?.1:0))<1e-7);assert.ok(Math.abs(dsp.patch_right()-(i<96?.1:0))<1e-7);}
 assert.ok(dsp.patch_input_frame(1,0)>0);assert.equal(dsp.patch_input_frame(0,1),0);assert.equal(dsp.patch_right(),0);
 for(let i=0;i<200;i++)assert.equal(dsp.patch_input_frame(0,0),0);
 assert.equal(dsp.patch_control_live(ids.get(2),515,4),0);
});

test('queued trigger delay preserves accepted event times reports overflow and cancels',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Queued trigger delay'),139);
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:139,controls:{518:1}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(0,0);
 for(let i=0;i<=96;i++){const pulse=i>=48&&i<80&&i%2===0,overflow=i>=32&&i<40&&i%2===0;
  assert.ok(Math.abs(dsp.patch_input_frame(i<40&&i%2===0?1:0,0)-(pulse?.1:0))<1e-7);assert.ok(Math.abs(dsp.patch_right()-(overflow?.1:0))<1e-7);
 }
 assert.equal(dsp.patch_input_frame(1,0),0);assert.equal(dsp.patch_input_frame(0,1),0);
 for(let i=0;i<100;i++)assert.equal(dsp.patch_input_frame(0,0),0);
 assert.equal(dsp.patch_control_live(ids.get(2),518,0),0);
});

test('pulse width and period measurements publish one coherent completed cycle and expire',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Pulse width and period'),140);
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:140,controls:{519:.01,520:1}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(0,0);
 for(let i=0;i<100;i++)assert.equal(dsp.patch_input_frame(i<25?1:0,0),0);
 assert.ok(Math.abs(dsp.patch_input_frame(1,0)-.025)<1e-7);assert.ok(Math.abs(dsp.patch_right()-.1*100/48000)<1e-7);
 for(let i=1;i<480;i++)assert.ok(Math.abs(dsp.patch_input_frame(0,0)-.025)<1e-7);
 assert.equal(dsp.patch_input_frame(0,0),0);assert.equal(dsp.patch_right(),0);assert.equal(dsp.patch_control_live(ids.get(2),520,0),0);
});

test('CV address selector routes three lanes with independent hysteresis and index CV',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('CV-addressed signal selector'),141);
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:141,controls:{521:.05,522:0}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:0,to:2,in:1,gain:-1},{from:1,out:0,to:2,in:2,gain:.5},{from:1,out:1,to:2,in:3},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(0,0);
 for(const [address,want,index] of [[.35,.04,0],[.4,-.04,.05],[.35,-.04,.05],[.27,.04,0],[1,.02,.1],[.65,.02,.1],[.5,-.04,.05],[0,.04,0]]){
  assert.ok(Math.abs(dsp.patch_input_frame(.4,address)-want)<1e-7);assert.ok(Math.abs(dsp.patch_right()-index)<1e-7);
 }
 assert.equal(dsp.patch_control_live(ids.get(2),521,.01),1);assert.equal(dsp.patch_control_live(ids.get(2),522,1),0);
});

test('clocked sequential switch reverse order wrap and held gate',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Clocked sequential switch'),142);
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:142,controls:{523:1,524:0,525:2}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:0,to:2,in:1,gain:-1},{from:1,out:0,to:2,in:2,gain:.5},{from:1,out:1,to:2,in:3},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(0,0);
 const check=(clock,value,index)=>{assert.ok(Math.abs(dsp.patch_input_frame(.4,clock)-value)<1e-7);assert.ok(Math.abs(dsp.patch_right()-index)<1e-7);};
 check(0,.02,.1);for(const [value,index] of [[-.04,.05],[.04,0],[.02,.1],[-.04,.05]]){check(1,value,index);check(.5,value,index);check(.39,value,index);}
 assert.equal(dsp.patch_control_live(ids.get(2),525,0),0);
});

test('attack hold release envelope exact curved segments and active gate',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Attack hold release envelope'),143);
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:143,controls:{526:4/48000,527:2/48000,528:4/48000,529:2,530:0,531:0}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(0,0);
 for(const [i,want] of [0.0625,0.25,0.5625,1,1,1,0.5625,0.25,0.0625,0,0].entries()){
  assert.ok(Math.abs(dsp.patch_input_frame(i===0?1:0,0)-want*.1)<1e-7);assert.ok(Math.abs(dsp.patch_right()-(want>0?.1:0))<1e-7);
 }
 assert.equal(dsp.patch_control_live(ids.get(2),529,3),0);
});

test('bounded random walk freezes its phase while held and replays after reset',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Bounded random walk'),144);
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:144,controls:{532:40,533:1,534:0,535:42}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(0,1);
 const read=()=>Array.from({length:8},()=>{for(let i=0;i<1199;i++)dsp.patch_input_frame(0,0);const x=dsp.patch_input_frame(0,0);assert.equal(x,dsp.patch_right());assert.ok(Math.abs(x)<=.10000001);return x;});
 const first=read();for(let i=0;i<2000;i++)assert.equal(dsp.patch_input_frame(0,1),first.at(-1));
 assert.equal(dsp.patch_input_frame(1,0),0);assert.deepEqual(read(),first);
 assert.equal(dsp.patch_control_live(ids.get(2),533,.2),1);assert.equal(dsp.patch_control_live(ids.get(2),535,7),0);
});

test('stereo precedence delay exact signed impulse and mono anchor',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Stereo precedence microdelay'),145);
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:145,controls:{536:1,537:1,538:0}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(0,0);
 for(let i=0;i<=96;i++){const x=dsp.patch_input_frame(i===0?.25:0,i===0?-.5:0);assert.ok(Math.abs(x-(i===0?.025:0))<1e-7);assert.ok(Math.abs(dsp.patch_right()-(i===48?-.05:0))<1e-7);}
 assert.equal(dsp.patch_control_live(ids.get(2),538,1),1);for(let i=0;i<240;i++)dsp.patch_input_frame(.25,-.5);assert.ok(Math.abs(dsp.patch_input_frame(.25,-.5)+.0125)<1e-7);assert.equal(dsp.patch_right(),dsp.patch_input_frame(.25,-.5));
});

test('stereo comb flanger independent channels and signed short feedback taps',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Stereo comb flanger'),146);
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:146,controls:{539:.25,540:2,541:0,542:.5,543:-.5,544:1,545:0}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(0,0);
 for(let i=0;i<=480;i++){const want=start=>i>start&&(i-start)%96===0?.1*(-.5)**((i-start)/96-1):0;const x=dsp.patch_input_frame(i===0?1:0,i===3?.5:0);assert.ok(Math.abs(x-want(0))<1e-7);assert.ok(Math.abs(dsp.patch_right()-.5*want(3))<1e-7);}
 assert.equal(dsp.patch_control_live(ids.get(2),543,.25),1);assert.equal(dsp.patch_control_live(ids.get(2),545,1),0);
});

test('stereo band notch frequency responses complement at each sample and isolate channels',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsps=[new WebAssembly.Instance(module).exports,new WebAssembly.Instance(module).exports],modules=catalog(dsps[0]),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Stereo band-pass notch morph'),147);
 for(let response=0;response<2;response++){
  const dsp=dsps[response];compilePatch(dsp,{nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:147,controls:{546:1000,547:2,548:response,549:1}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]},48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(0,0);
 }
 let energy=[0,0];for(let i=0;i<4800;i++){const x=.2*Math.sin(2*Math.PI*1000*i/48000),a=dsps[0].patch_input_frame(x,0),b=dsps[1].patch_input_frame(x,0);assert.ok(Math.abs(a+b-x*.1)<1e-7);assert.equal(dsps[0].patch_right(),0);assert.equal(dsps[1].patch_right(),0);if(i>=2400){energy[0]+=a*a;energy[1]+=b*b;}}
 assert.ok(energy[0]>.45);assert.ok(energy[1]<1e-8);
});

test('stereo parametric peaking EQ exact center gain in dB and neutral live endpoint',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const dsps=[new WebAssembly.Instance(module).exports,new WebAssembly.Instance(module).exports],modules=catalog(dsps[0]),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Stereo parametric peaking EQ'),148);
 for(let j=0;j<2;j++){
  const dsp=dsps[j],ids=compilePatch(dsp,{nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:148,controls:{550:1000,551:2,552:j===0?-12:12,553:1}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]},48000);
  dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(0,0);
  let xEnergy=0,yEnergy=0;for(let i=0;i<4800;i++){const x=.1*Math.sin(2*Math.PI*1000*i/48000),y=dsp.patch_input_frame(x,0);assert.equal(dsp.patch_right(),0);if(i>=2400){xEnergy+=x*x;yEnergy+=y*y;}}
  assert.ok(Math.abs(10*Math.log10(yEnergy/(xEnergy*.01))-(j===0?-12:12))<1e-5);
  assert.equal(dsp.patch_control_live(ids.get(2),552,0),1);for(let i=0;i<240;i++)dsp.patch_input_frame(.2,0);assert.ok(Math.abs(dsp.patch_input_frame(.2,0)-.02)<1e-7);
 }
});

test('stereo dual shelf EQ reaches independent DC and Nyquist gain endpoints',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Stereo dual shelf EQ'),149);
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:149,controls:{554:250,555:2000,556:12,557:-6,558:1}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);for(let i=0;i<16384;i++)dsp.patch_input_frame(.05,i%2===0?.05:-.05);
 assert.ok(Math.abs(dsp.patch_input_frame(.05,.05)-.005*10**(12/20))<1e-7);assert.ok(Math.abs(dsp.patch_right()-.005*10**(-6/20))<1e-7);
 assert.equal(dsp.patch_control_live(ids.get(2),556,0),1);assert.equal(dsp.patch_control_live(ids.get(2),557,0),1);for(let i=0;i<240;i++)dsp.patch_input_frame(.2,-.1);assert.ok(Math.abs(dsp.patch_input_frame(.2,-.1)-.02)<1e-7);assert.ok(Math.abs(dsp.patch_right()+.01)<1e-7);
});

test('stereo oversampled waveshaper analytic DC transfer and silent opposite channel',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Stereo oversampled waveshaper'),150);
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:150,controls:{559:4,560:.75,561:.2,562:0,563:1}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(0,0);
 for(let i=0;i<128;i++)dsp.patch_input_frame(.25,0);
 const want=.1*(.25*.25+.75*(Math.tanh(1.8)-Math.tanh(.8)));assert.ok(Math.abs(dsp.patch_input_frame(.25,0)-want)<1e-7);assert.equal(dsp.patch_right(),0);
 assert.equal(dsp.patch_control_live(ids.get(2),562,1),0);assert.equal(dsp.patch_control_live(ids.get(2),561,-.2),1);
});

test('stereo DC removal independent mid and side pole references',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Stereo mid-side DC removal'),151);
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:151,controls:{564:5,565:20,566:1,567:1}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(0,0);
 for(let i=0;i<2400;i++){const m=.0125*Math.exp(-2*Math.PI*5*i/48000),s=.0125*Math.exp(-2*Math.PI*20*i/48000);const l=dsp.patch_input_frame(.25,0);assert.ok(Math.abs(l-m-s)<1e-7);assert.ok(Math.abs(dsp.patch_right()-m+s)<1e-7);}
 assert.equal(dsp.patch_control_live(ids.get(2),567,0),1);for(let i=0;i<240;i++)dsp.patch_input_frame(.25,-.125);assert.ok(Math.abs(dsp.patch_input_frame(.25,-.125)-.025)<1e-7);assert.ok(Math.abs(dsp.patch_right()+.0125)<1e-7);
});

test('frequency-selective width centers low side expands high side and preserves neutral',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Frequency-selective stereo width'),152);
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:152,controls:{568:250,569:0,570:1.5,571:1}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(.2,-.2);
 assert.ok(Math.abs(dsp.patch_input_frame(.2,-.2))<1e-8);
 for(let i=0;i<8192;i++){const x=i%2===0?.2:-.2;dsp.patch_input_frame(x,-x);}
 assert.ok(Math.abs(dsp.patch_input_frame(.2,-.2)-.03)<1e-7);assert.ok(Math.abs(dsp.patch_right()+.03)<1e-7);
 assert.equal(dsp.patch_control_live(ids.get(2),569,1),1);assert.equal(dsp.patch_control_live(ids.get(2),570,1),1);for(let i=0;i<240;i++)dsp.patch_input_frame(.2,-.1);assert.ok(Math.abs(dsp.patch_input_frame(.2,-.1)-.02)<1e-7);assert.ok(Math.abs(dsp.patch_right()+.01)<1e-7);
});

test('linked stereo automatic gain targets RMS with hard boost cut limits and dry endpoint',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports;
 const modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;assert.equal(code('Linked stereo automatic gain'),153);
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:153,controls:{572:-20,573:24,574:24,575:1,576:0,577:0,578:1,579:0}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(.5,-.5);
 assert.ok(Math.abs(dsp.patch_input_frame(.5,-.5)-.01)<1e-7);assert.ok(Math.abs(dsp.patch_right()+.01)<1e-7);
 assert.equal(dsp.patch_control(ids.get(2),574,6),1);assert.ok(Math.abs(dsp.patch_input_frame(.5,-.5)-.05*10**(-6/20))<1e-7);
 assert.equal(dsp.patch_control_live(ids.get(2),578,0),1);for(let i=0;i<240;i++)dsp.patch_input_frame(.5,-.5);assert.ok(Math.abs(dsp.patch_input_frame(.5,-.5)-.05)<1e-7);
});

test('24-bit signed PCM WAV decoder preserves sub-PCM16 source precision and padded mono',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const {openSamplePreview}=await import('../public/sample-file.js');
 function wave24(values,channels=1){const size=values.length*3,bytes=new Uint8Array(44+size+size%2),v=new DataView(bytes.buffer);
  for(const [at,s] of [[0,'RIFF'],[8,'WAVE'],[12,'fmt '],[36,'data']])for(let i=0;i<4;i++)bytes[at+i]=s.charCodeAt(i);
  v.setUint32(4,bytes.length-8,true);v.setUint32(16,16,true);v.setUint16(20,1,true);v.setUint16(22,channels,true);v.setUint32(24,48000,true);v.setUint32(28,48000*channels*3,true);v.setUint16(32,channels*3,true);v.setUint16(34,24,true);v.setUint32(40,size,true);
  values.forEach((n,i)=>{bytes[44+i*3]=n;bytes[45+i*3]=n>>8;bytes[46+i*3]=n>>16;});return bytes;
 }
 const bytes=wave24([-8388608,1,8388607]),copy=bytes.slice(),preview=openSamplePreview(module,bytes);
 assert.equal(preview.frames,3);assert.equal(preview.rate,48000);
 assert.deepEqual(preview.preview(1,2).channels,[[[1/8388608,1/8388608]],[[1/8388608,1/8388608]]]);assert.equal(preview.preview(0,3).peak,1);
 const edited=preview.edit(0,3),view=new DataView(edited.buffer);assert.equal(view.getUint16(34,true),16);assert.equal(view.getInt16(44,true),-32768);assert.equal(view.getInt16(52,true),32767);assert.deepEqual(bytes,copy);
 assert.throws(()=>openSamplePreview(module,bytes.slice(0,-1)),/Invalid/);
 const bad=bytes.slice();new DataView(bad.buffer).setUint16(32,2,true);assert.throws(()=>openSamplePreview(module,bad),/Invalid/);
});

test('32-bit integer PCM WAV preserves tiny signed source values and handles extrema',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const {openSamplePreview}=await import('../public/sample-file.js');
 const bytes=new Uint8Array(44+24),v=new DataView(bytes.buffer);
 for(const [at,s] of [[0,'RIFF'],[8,'WAVE'],[12,'fmt '],[36,'data']])for(let i=0;i<4;i++)bytes[at+i]=s.charCodeAt(i);
 v.setUint32(4,bytes.length-8,true);v.setUint32(16,16,true);v.setUint16(20,1,true);v.setUint16(22,2,true);v.setUint32(24,48000,true);v.setUint32(28,384000,true);v.setUint16(32,8,true);v.setUint16(34,32,true);v.setUint32(40,24,true);
 [-2147483648,2147483647,-1,1,-1073741824,1073741824].forEach((n,i)=>v.setInt32(44+i*4,n,true));
 const original=bytes.slice(),sample=openSamplePreview(module,bytes);assert.equal(sample.frames,3);assert.deepEqual(sample.preview(0,1).channels,[[[-1,-1]],[[1,1]]]);
 assert.deepEqual(sample.preview(1,2).channels,[[[-1/2147483648,-1/2147483648]],[[1/2147483648,1/2147483648]]]);
 assert.deepEqual(sample.preview(2,3).channels,[[[-.5,-.5]],[[.5,.5]]]);assert.deepEqual(bytes,original);
 v.setUint16(32,4,true);assert.throws(()=>openSamplePreview(module,bytes),/Invalid/);
});

test('8-bit unsigned PCM uses exact 128 midpoint, mono duplication, and odd padding',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const {openSamplePreview}=await import('../public/sample-file.js');
 const bytes=new Uint8Array(50),v=new DataView(bytes.buffer);
 for(const [at,s] of [[0,'RIFF'],[8,'WAVE'],[12,'fmt '],[36,'data']])for(let i=0;i<4;i++)bytes[at+i]=s.charCodeAt(i);
 v.setUint32(4,bytes.length-8,true);v.setUint32(16,16,true);v.setUint16(20,1,true);v.setUint16(22,1,true);v.setUint32(24,8000,true);v.setUint32(28,8000,true);v.setUint16(32,1,true);v.setUint16(34,8,true);v.setUint32(40,5,true);bytes.set([0,127,128,129,255],44);
 const sample=openSamplePreview(module,bytes);assert.equal(sample.frames,5);assert.equal(sample.rate,8000);
 const values=[-1,-1/128,0,1/128,127/128].map(x=>[x,x]);assert.deepEqual(sample.preview(0,5,false,5).channels,[values,values]);
 const copy=sample.edit(0,5),out=new DataView(copy.buffer);assert.equal(out.getUint16(34,true),16);assert.equal(out.getInt16(44,true),-32768);assert.equal(out.getInt16(52,true),0);assert.equal(out.getInt16(60,true),32512);
 v.setUint32(4,41,true);assert.throws(()=>openSamplePreview(module,bytes.slice(0,49)),/Invalid/);
});

test('float32 WAV finite normalized source values and invalid values reject atomically',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const {openSamplePreview}=await import('../public/sample-file.js');
 const bytes=new Uint8Array(44+16),v=new DataView(bytes.buffer);
 for(const [at,s] of [[0,'RIFF'],[8,'WAVE'],[12,'fmt '],[36,'data']])for(let i=0;i<4;i++)bytes[at+i]=s.charCodeAt(i);
 v.setUint32(4,bytes.length-8,true);v.setUint32(16,16,true);v.setUint16(20,3,true);v.setUint16(22,2,true);v.setUint32(24,48000,true);v.setUint32(28,384000,true);v.setUint16(32,8,true);v.setUint16(34,32,true);v.setUint32(40,16,true);
 [-1,1,.25,-.125].forEach((n,i)=>v.setFloat32(44+i*4,n,true));const original=bytes.slice(),sample=openSamplePreview(module,bytes);
 assert.deepEqual(sample.preview(0,2,false,2).channels,[[[-1,-1],[.25,.25]],[[1,1],[-.125,-.125]]]);assert.deepEqual(bytes,original);
 for(const invalid of [NaN,Infinity,-Infinity,1.01,-1.01]){const bad=original.slice();new DataView(bad.buffer).setFloat32(48,invalid,true);assert.throws(()=>openSamplePreview(module,bad),/Invalid/);}
 assert.equal(openSamplePreview(module,original).frames,2);
});

test('WAVE_FORMAT_EXTENSIBLE recognized PCM and float GUIDs with exact valid bits and channel masks',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const {openSamplePreview}=await import('../public/sample-file.js');
 const bytes=new Uint8Array(76),v=new DataView(bytes.buffer);
 for(const [at,s] of [[0,'RIFF'],[8,'WAVE'],[12,'fmt '],[60,'data']])for(let i=0;i<4;i++)bytes[at+i]=s.charCodeAt(i);
 v.setUint32(4,bytes.length-8,true);v.setUint32(16,40,true);v.setUint16(20,0xfffe,true);v.setUint16(22,2,true);v.setUint32(24,48000,true);v.setUint32(28,384000,true);v.setUint16(32,8,true);v.setUint16(34,32,true);v.setUint16(36,22,true);v.setUint16(38,32,true);v.setUint32(40,3,true);v.setUint16(44,3,true);bytes.set([0,0,0,0,16,0,128,0,0,170,0,56,155,113],46);v.setUint32(64,8,true);v.setFloat32(68,.25,true);v.setFloat32(72,-.5,true);
 const sample=openSamplePreview(module,bytes);assert.deepEqual(sample.preview(0,1).channels,[[[.25,.25]],[[-.5,-.5]]]);
 for(const offset of [36,38,40,44,50,59]){const bad=bytes.slice();bad[offset]^=1;assert.throws(()=>openSamplePreview(module,bad),/Invalid/);}
 v.setUint16(44,1,true);v.setInt32(68,1,true);v.setInt32(72,-1,true);
 assert.deepEqual(openSamplePreview(module,bytes).preview(0,1).channels,[[[1/2147483648,1/2147483648]],[[-1/2147483648,-1/2147483648]]]);
});

test('explicit AIFF conversion uses the shared WASM decoder and preserves PCM24 bytes',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const {openSamplePreview}=await import('../public/sample-file.js');
 const source=new Uint8Array(64),v=new DataView(source.buffer);
 for(const [at,s] of [[0,'FORM'],[8,'AIFF'],[12,'COMM'],[38,'SSND']])for(let i=0;i<4;i++)source[at+i]=s.charCodeAt(i);
 v.setUint32(4,56);v.setUint32(16,18);v.setUint16(20,1);v.setUint32(22,3);v.setUint16(26,24);v.setUint16(28,0x400e);v.setBigUint64(30,0xac44000000000000n);
 v.setUint32(42,17);source.set([128,0,0,0,0,1,127,255,255],54);
 const dsp=new WebAssembly.Instance(module).exports,ptr=dsp.patch_sample_begin(source.length);assert.ok(ptr);
 const original=source.slice();new Uint8Array(dsp.memory.buffer,ptr,source.length).set(source);const output=dsp.sample_aiff_convert(),length=dsp.sample_preview_edit_len();assert.ok(output);assert.equal(length,54);
 const wav=new Uint8Array(dsp.memory.buffer,output,length).slice();assert.deepEqual([...wav.slice(44)],[0,0,128,1,0,0,255,255,127,0]);
 const preview=openSamplePreview(module,wav);assert.equal(preview.rate,44100);assert.equal(preview.frames,3);assert.deepEqual(preview.preview(1,2).channels,[[[1/8388608,1/8388608]],[[1/8388608,1/8388608]]]);assert.deepEqual(source,original);
 const bad=source.slice();bad[53]=1;const p=dsp.patch_sample_begin(bad.length);new Uint8Array(dsp.memory.buffer,p,bad.length).set(bad);assert.equal(dsp.sample_aiff_convert(),0);assert.equal(dsp.sample_preview_edit_len(),0);
});

test('AIFF conversion remains explicit, retains source bytes, and bundles only canonical WAV fingerprint',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=new WebAssembly.Instance(module).exports,modules=catalog(dsp);
 const {convertAiff,fingerprintSample}=await import('../public/sample-file.js');
 const source=new Uint8Array(64),v=new DataView(source.buffer);
 for(const [at,s] of [[0,'FORM'],[8,'AIFF'],[12,'COMM'],[38,'SSND']])for(let i=0;i<4;i++)source[at+i]=s.charCodeAt(i);
 v.setUint32(4,56);v.setUint32(16,18);v.setUint16(20,1);v.setUint32(22,3);v.setUint16(26,24);v.setUint16(28,0x400e);v.setBigUint64(30,0xac44000000000000n);v.setUint32(42,17);source.set([128,0,0,0,0,1,127,255,255],54);
 const original=source.slice(),converted=convertAiff(module,source);assert.deepEqual(source,original);assert.equal(converted.frames,3);assert.equal(converted.rate,44100);
 const code=name=>modules.find(m=>m.name===name).code,m={next:3,nodes:[{id:1,code:code('WAV sample player'),x:0,y:0},{id:2,code:code('Stereo monitor'),x:300,y:0}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1}],macros:newMacros(),automation:[]};
 const ref=await fingerprintSample(converted.bytes),srcRef=await fingerprintSample(source),meta={name:'Local conversion',tags:['fixture']};
 assert.notEqual(srcRef.sha256,ref.sha256);
 const raw=await exportPatchBundle(module,modules,m,meta,[{id:1,bytes:converted.bytes,name:'private-source.aiff'}]);
 assert.ok(!raw.includes('private-source'));assert.ok(!raw.includes(srcRef.sha256));assert.ok(raw.includes(ref.sha256));
 const result=await importPatchBundle(module,modules,raw,p=>compilePatch(dsp,p,48000));assert.deepEqual(result.assets[0].bytes,converted.bytes);assert.deepEqual(result.patch.nodes[0].asset,ref);
 const bad=source.slice();bad[53]=1;assert.throws(()=>convertAiff(module,bad),/Invalid/);
});

test('sample edit fade preview and canonical PCM copy have identical exact frame weights',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),{openSamplePreview}=await import('../public/sample-file.js'),{wavHeader}=await import('../public/bounce.js');
 const bytes=wavHeader(6,48000),v=new DataView(bytes.buffer);for(let i=0;i<6;i++){v.setInt16(44+i*4,16384,true);v.setInt16(46+i*4,-8192,true);}
 const original=bytes.slice(),preview=openSamplePreview(module,bytes),p=preview.preview(0,6,false,6,3,3);
 const expected=[0,.25,.5,.5,.25,0];assert.deepEqual(p.channels,[expected.map(x=>[x,x]),expected.map(x=>[-x*.5,-x*.5])]);
 const edited=preview.edit(0,6,false,3,3),e=new DataView(edited.buffer);for(let i=0;i<6;i++){assert.equal(e.getInt16(44+i*4,true),expected[i]*32768);assert.equal(e.getInt16(46+i*4,true),expected[i]===0?0:-expected[i]*16384);}
 assert.deepEqual(bytes,original);assert.throws(()=>preview.edit(0,6,false,4,3),/Fade lengths/);
});

test('sample normalization remains finite for smallest decoded float32 values',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),{openSamplePreview}=await import('../public/sample-file.js');
 const bytes=new Uint8Array(52),v=new DataView(bytes.buffer);
 for(const [at,s] of [[0,'RIFF'],[8,'WAVE'],[12,'fmt '],[36,'data']])for(let i=0;i<4;i++)bytes[at+i]=s.charCodeAt(i);
 v.setUint32(4,44,true);v.setUint32(16,16,true);v.setUint16(20,3,true);v.setUint16(22,2,true);v.setUint32(24,48000,true);v.setUint32(28,384000,true);v.setUint16(32,8,true);v.setUint16(34,32,true);v.setUint32(40,8,true);v.setUint32(44,1,true);v.setUint32(48,0x80000001,true);
 const preview=openSamplePreview(module,bytes),p=preview.preview(0,1,true,1);
 assert.ok(Number.isFinite(p.gain));assert.equal(p.channels[0][0][0],32767/32768);assert.equal(p.channels[1][0][0],-32767/32768);
 const e=new DataView(preview.edit(0,1,true).buffer);assert.equal(e.getInt16(44,true),32767);assert.equal(e.getInt16(46,true),-32767);
});

test('sample reverse preview and canonical copy use playback-order fades without mutating source',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),{openSamplePreview}=await import('../public/sample-file.js'),{wavHeader}=await import('../public/bounce.js');
 const bytes=wavHeader(4,48000),v=new DataView(bytes.buffer);[[4096,-4096],[8192,-4096],[16384,-8192],[24576,-16384]].forEach(([l,r],i)=>{v.setInt16(44+i*4,l,true);v.setInt16(46+i*4,r,true);});
 const original=bytes.slice(),preview=openSamplePreview(module,bytes),p=preview.preview(0,4,false,4,1,0,true);
 assert.equal(p.peak,.5);assert.deepEqual(p.channels[0],[[0,0],[.5,.5],[.25,.25],[.125,.125]]);
 const reversed=preview.edit(0,4,false,1,0,true),e=new DataView(reversed.buffer);assert.deepEqual([0,1,2,3].map(i=>e.getInt16(44+i*4,true)),[0,16384,8192,4096]);assert.deepEqual(bytes,original);
});

test('sample channel operation preview and explicit copy share exact values',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),{openSamplePreview}=await import('../public/sample-file.js'),{wavHeader}=await import('../public/bounce.js');
 const bytes=wavHeader(1,48000),v=new DataView(bytes.buffer);v.setInt16(44,8192,true);v.setInt16(46,-4096,true);
 const preview=openSamplePreview(module,bytes);
 for(const [mode,l,r] of [[0,.25,-.125],[1,-.125,.25],[2,.25,.25],[3,-.125,-.125],[4,.0625,.0625]]){
  assert.deepEqual(preview.preview(0,1,false,1,0,0,false,mode).channels,[[[l,l]],[[r,r]]]);const edited=preview.edit(0,1,false,0,0,false,mode),e=new DataView(edited.buffer);assert.equal(e.getInt16(44,true),l*32768);assert.equal(e.getInt16(46,true),r*32768);
 }
 assert.throws(()=>preview.edit(0,1,false,0,0,false,5),/channel mode/);assert.equal(v.getInt16(44,true),8192);
});

test('sample DC measurement and correction preserve the original selection and stereo scale',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),{openSamplePreview}=await import('../public/sample-file.js'),{wavHeader}=await import('../public/bounce.js');
 const bytes=wavHeader(2,48000),v=new DataView(bytes.buffer);[8192,-16384,24576,0].forEach((n,i)=>v.setInt16(44+2*i,n,true));
 const preview=openSamplePreview(module,bytes),raw=preview.preview(0,2,false,2),dc=preview.preview(0,2,false,2,0,0,false,0,true);
 assert.deepEqual(raw.dcMean,[.5,-.25]);assert.deepEqual(dc.dcMean,[.5,-.25]);assert.equal(dc.dcScale,1);
 assert.deepEqual(dc.channels,[[[-.25,-.25],[.25,.25]],[[-.25,-.25],[.25,.25]]]);
 const out=new DataView(preview.edit(0,2,false,0,0,false,0,true).buffer);assert.deepEqual([0,1,2,3].map(i=>out.getInt16(44+2*i,true)),[-8192,-8192,8192,8192]);
 assert.equal(v.getInt16(44,true),8192);assert.deepEqual(preview.preview(0,2,false,2).channels,raw.channels);
});

test('sample loop seam preview and export share exact overlap and retained frame count',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),{openSamplePreview}=await import('../public/sample-file.js'),{wavHeader}=await import('../public/bounce.js');
 const bytes=wavHeader(6,48000),v=new DataView(bytes.buffer);[0,8192,16384,24576,16384,8192].forEach((n,i)=>{v.setInt16(44+4*i,n,true);v.setInt16(46+4*i,-n,true);});
 const preview=openSamplePreview(module,bytes),seam=preview.preview(0,6,false,6,0,0,false,0,false,2);
 assert.equal(seam.editedFrames,4);assert.deepEqual(seam.channels[0],[[.5,.5],[.75,.75],[.5,.5],[.25,.25]]);
 const out=preview.edit(0,6,false,0,0,false,0,false,2);assert.equal(out.length,60);const v2=new DataView(out.buffer);assert.deepEqual([0,1,2,3].map(i=>v2.getInt16(44+4*i,true)),[16384,24576,16384,8192]);
 assert.throws(()=>preview.edit(0,6,false,0,0,false,0,false,4),/loop seam/);assert.throws(()=>preview.edit(0,6,false,3,2,false,0,false,2),/Fade lengths/);assert.equal(v.getInt16(44,true),0);
});

test('sample rate conversion has exact preview length and a new WAV rate without altering source',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),{openSamplePreview}=await import('../public/sample-file.js'),{wavHeader}=await import('../public/bounce.js');
 const bytes=wavHeader(4,48000),v=new DataView(bytes.buffer);[0,16384,8192,16384].forEach((n,i)=>{v.setInt16(44+4*i,n,true);v.setInt16(46+4*i,-n,true);});
 const sample=openSamplePreview(module,bytes),down=sample.preview(0,4,false,4,0,0,false,0,false,0,24000);
 assert.equal(down.editedFrames,2);assert.equal(down.editedRate,24000);assert.deepEqual(down.channels[0],[[.25,.25],[.375,.375]]);
 const out=sample.edit(0,4,false,0,0,false,0,false,0,24000),w=new DataView(out.buffer);assert.equal(w.getUint32(24,true),24000);assert.equal(out.length,52);assert.equal(w.getInt16(44,true),8192);assert.equal(w.getInt16(48,true),12288);
 assert.equal(v.getUint32(24,true),48000);assert.equal(sample.preview(0,4,false,4).editedFrames,4);assert.throws(()=>sample.edit(0,4,false,0,0,false,0,false,0,7999),/target sample rate/);
});

test('optional cubic playback uses bounded shape-preserving interpolation in both samplers',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),{wavHeader}=await import('../public/bounce.js');
 for(const [kind,param,extra] of [['WAV sample player',580,{}],['Polyphonic WAV sampler',581,{200:1}]]){
  for(const cubic of [0,1]){
   const dsp=new WebAssembly.Instance(module).exports,code=name=>catalog(dsp).find(m=>m.name===name).code,bytes=wavHeader(4,48000),view=new DataView(bytes.buffer);view.setUint32(24,12000,true);view.setUint32(28,48000,true);
   [0,0,16384,16384].forEach((v,i)=>{view.setInt16(44+i*4,v,true);view.setInt16(46+i*4,-v,true);});
   const model={nodes:[{id:1,code:code(kind),controls:{...extra,[param]:cubic}},{id:2,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1}]};
   const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);for(let i=0;i<4096;i++)dsp.patch_left();attachSample(dsp,ids,{id:1,bytes});
   for(let i=0;i<5;i++)assert.equal(dsp.patch_left(),0);
   const expected=.1*(cubic?.078125:.125);assert.ok(Math.abs(dsp.patch_left()-expected)<1e-7);assert.ok(Math.abs(dsp.patch_right()+expected)<1e-7);
   assert.equal(dsp.patch_control_live(ids.get(1),param,1),0);assert.equal(dsp.patch_control(ids.get(1),param,.5),0);
  }
 }
});

test('one-shot WAV playback pitch is exact at octave rates and defaults to original phase',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),{wavHeader}=await import('../public/bounce.js');
 for(const [pitch,expected] of [[0,[0,.125,.25,.375,.5]], [12,[0,.25,.5,.75,0]],[-12,[0,.0625,.125,.1875,.25]]]){
  const dsp=new WebAssembly.Instance(module).exports,code=name=>catalog(dsp).find(m=>m.name===name).code,bytes=wavHeader(4,48000),view=new DataView(bytes.buffer);view.setUint32(24,24000,true);view.setUint32(28,96000,true);
  [0,8192,16384,24576].forEach((v,i)=>{view.setInt16(44+i*4,v,true);view.setInt16(46+i*4,-v,true);});
  const model={nodes:[{id:1,code:code('WAV sample player'),controls:{582:pitch}},{id:2,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1}]};
  const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);for(let i=0;i<4096;i++)dsp.patch_left();attachSample(dsp,ids,{id:1,bytes});
  for(const x of expected){assert.ok(Math.abs(dsp.patch_left()-.1*x)<1e-7);assert.ok(Math.abs(dsp.patch_right()+.1*x)<1e-7);}
  assert.equal(dsp.patch_control_live(ids.get(1),582,12),0);assert.equal(dsp.patch_control(ids.get(1),582,25),0);
 }
});

test('ping-pong sampled loop reflects its own endpoints in WASM',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),{wavHeader}=await import('../public/bounce.js');
 const dsp=new WebAssembly.Instance(module).exports,code=name=>catalog(dsp).find(m=>m.name===name).code,bytes=wavHeader(4,48000),view=new DataView(bytes.buffer);
 [0,8192,16384,24576].forEach((v,i)=>{view.setInt16(44+i*4,v,true);view.setInt16(46+i*4,-v,true);});
 const model={nodes:[{id:1,code:code('WAV sample player'),controls:{194:1,583:1}},{id:2,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);for(let i=0;i<4096;i++)dsp.patch_left();attachSample(dsp,ids,{id:1,bytes});
 for(const x of [0,.25,.5,.75,.5,.25,0,.25]){assert.ok(Math.abs(dsp.patch_left()-.1*x)<1e-7);assert.ok(Math.abs(dsp.patch_right()+.1*x)<1e-7);}
 assert.equal(dsp.patch_control_live(ids.get(1),583,0),0);assert.equal(dsp.patch_control(ids.get(1),583,.5),0);
});

test('sample gated release counts exact frames and never changes the unconnected default',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),{wavHeader}=await import('../public/bounce.js');
 const dsp=new WebAssembly.Instance(module).exports,code=name=>catalog(dsp).find(m=>m.name===name).code,bytes=wavHeader(16,48000),view=new DataView(bytes.buffer);view.setUint32(24,8000,true);view.setUint32(28,32000,true);
 for(let i=0;i<16;i++){view.setInt16(44+i*4,16384,true);view.setInt16(46+i*4,-8192,true);}
 const model={nodes:[{id:1,code:code('WAV sample player'),controls:{194:1,584:1,585:.5}},{id:2,code:code('Stereo monitor')},{id:3,code:code('Constant control'),controls:{4:0}}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:3,out:0,to:1,in:0}]};
 const ids=compilePatch(dsp,model,8000);dsp.patch_level(.1);for(let i=0;i<4096;i++)dsp.patch_left();attachSample(dsp,ids,{id:1,bytes});
 assert.equal(dsp.patch_control(ids.get(3),4,1),1);assert.ok(Math.abs(dsp.patch_left()-.05)<1e-7);
 assert.equal(dsp.patch_control(ids.get(3),4,0),1);for(const gain of [.75,.5,.25,0,0]){assert.ok(Math.abs(dsp.patch_left()-.05*gain)<1e-7);assert.ok(Math.abs(dsp.patch_right()+.025*gain)<1e-7);}
 assert.equal(dsp.patch_control_live(ids.get(1),584,0),0);
});

test('sample scrub addresses an isolated attached region',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),{wavHeader}=await import('../public/bounce.js');
 const dsp=new WebAssembly.Instance(module).exports,code=name=>catalog(dsp).find(m=>m.name===name).code,bytes=wavHeader(4,48000),view=new DataView(bytes.buffer);
 [16384,0,16384,0].forEach((v,i)=>{view.setInt16(44+i*4,v,true);view.setInt16(46+i*4,-v,true);});
 const model={nodes:[{id:1,code:code('Voltage-controlled WAV scrub'),controls:{588:.25,589:.75,586:.5}},{id:2,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);for(let i=0;i<4096;i++)dsp.patch_left();attachSample(dsp,ids,{id:1,bytes});
 assert.ok(Math.abs(dsp.patch_left()-.025)<1e-7);assert.ok(Math.abs(dsp.patch_right()+.025)<1e-7);
 assert.equal(dsp.patch_control_live(ids.get(1),586,1),1);for(let i=0;i<240;i++)dsp.patch_left();assert.ok(Math.abs(dsp.patch_left()-.05)<1e-7);
 assert.equal(dsp.patch_control_live(ids.get(1),588,0),0);assert.equal(dsp.patch_control(ids.get(1),591,.5),0);
});

test('polyphonic sample attack and end fade follow exact device frames',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),{wavHeader}=await import('../public/bounce.js');
 const dsp=new WebAssembly.Instance(module).exports,code=name=>catalog(dsp).find(m=>m.name===name).code,bytes=wavHeader(8,48000),view=new DataView(bytes.buffer);view.setUint32(24,8000,true);view.setUint32(28,32000,true);
 for(let i=0;i<8;i++){view.setInt16(44+i*4,16384,true);view.setInt16(46+i*4,-8192,true);}
 const model={nodes:[{id:1,code:code('Polyphonic WAV sampler'),controls:{200:1,592:.5,593:.5}},{id:2,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1}]};
 const ids=compilePatch(dsp,model,8000);dsp.patch_level(.1);for(let i=0;i<4096;i++)dsp.patch_left();attachSample(dsp,ids,{id:1,bytes});
 for(const gain of [0,.25,.5,.75,.75,.5,.25,0,0]){assert.ok(Math.abs(dsp.patch_left()-.05*gain)<1e-7);assert.ok(Math.abs(dsp.patch_right()+.025*gain)<1e-7);}
 assert.equal(dsp.patch_control_live(ids.get(1),592,250),0);assert.equal(dsp.patch_control(ids.get(1),593,2001),0);
});

test('polyphonic sample velocity input latches at trigger and unconnected port stays unity',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),{wavHeader}=await import('../public/bounce.js');
 for(const connected of [false,true]){
  const dsp=new WebAssembly.Instance(module).exports,code=name=>catalog(dsp).find(m=>m.name===name).code,bytes=wavHeader(8,48000),view=new DataView(bytes.buffer);view.setUint32(24,8000,true);view.setUint32(28,32000,true);
  for(let i=0;i<8;i++){view.setInt16(44+i*4,16384,true);view.setInt16(46+i*4,-8192,true);}
  const model={nodes:[{id:1,code:code('Polyphonic WAV sampler'),controls:{200:1,594:2}},{id:2,code:code('Stereo monitor')},{id:3,code:code('Constant control'),controls:{4:.5}}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},...(connected?[{from:3,out:0,to:1,in:3}]:[])]};
  const ids=compilePatch(dsp,model,8000);dsp.patch_level(.1);for(let i=0;i<4096;i++)dsp.patch_left();attachSample(dsp,ids,{id:1,bytes});
  const g=connected?.25:1;assert.ok(Math.abs(dsp.patch_left()-.05*g)<1e-7);assert.equal(dsp.patch_control(ids.get(3),4,1),1);assert.ok(Math.abs(dsp.patch_left()-.05*g)<1e-7);
 }
});

test('poly sample per-voice spread retains independent stereo channels in WASM',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),{wavHeader}=await import('../public/bounce.js');
 const dsp=new WebAssembly.Instance(module).exports,code=name=>catalog(dsp).find(m=>m.name===name).code,bytes=wavHeader(8,48000),view=new DataView(bytes.buffer);view.setUint32(24,8000,true);view.setUint32(28,32000,true);
 for(let i=0;i<8;i++){view.setInt16(44+i*4,16384,true);view.setInt16(46+i*4,-8192,true);}
 const model={nodes:[{id:1,code:code('Polyphonic WAV sampler'),controls:{200:2,596:1}},{id:2,code:code('Stereo monitor')},{id:3,code:code('Constant control'),controls:{4:0}}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:3,out:0,to:1,in:0}]};
 const ids=compilePatch(dsp,model,8000);dsp.patch_level(.1);for(let i=0;i<4096;i++)dsp.patch_left();attachSample(dsp,ids,{id:1,bytes});
 assert.equal(dsp.patch_control(ids.get(3),4,1),1);assert.ok(Math.abs(dsp.patch_left()-.025)<1e-7);assert.equal(dsp.patch_right(),0);
 assert.equal(dsp.patch_control(ids.get(3),4,0),1);dsp.patch_left();assert.equal(dsp.patch_control(ids.get(3),4,1),1);assert.ok(Math.abs(dsp.patch_left()-.025)<1e-7);assert.ok(Math.abs(dsp.patch_right()+.0125)<1e-7);
});

test('granular WAV cloud has bounded deterministic triangular grain output',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),{wavHeader}=await import('../public/bounce.js');
 const dsp=new WebAssembly.Instance(module).exports,code=name=>catalog(dsp).find(m=>m.name===name).code,bytes=wavHeader(128,48000),view=new DataView(bytes.buffer);view.setUint32(24,8000,true);view.setUint32(28,32000,true);
 for(let i=0;i<128;i++){view.setInt16(44+i*4,16384,true);view.setInt16(46+i*4,-8192,true);}
 const model={nodes:[{id:1,code:code('Granular WAV cloud'),controls:{597:1,598:10,600:0,603:42}},{id:2,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1}]};
 const ids=compilePatch(dsp,model,8000);dsp.patch_level(.1);for(let i=0;i<4096;i++)dsp.patch_left();attachSample(dsp,ids,{id:1,bytes});
 for(let i=0;i<80;i++){const w=1-Math.abs(2*i/79-1);assert.ok(Math.abs(dsp.patch_left()-.05*w/16)<1e-7);assert.ok(Math.abs(dsp.patch_right()+.025*w/16)<1e-7);}
 assert.equal(dsp.patch_left(),0);assert.equal(dsp.patch_control(ids.get(1),603,1.5),0);assert.equal(dsp.patch_control_live(ids.get(1),598,50),0);
});

test('edited PCM24 copy preserves sub-PCM16 source values and independent channels',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),{openSamplePreview}=await import('../public/sample-file.js');
 const bytes=new Uint8Array(50),v=new DataView(bytes.buffer);
 for(const [at,s] of [[0,'RIFF'],[8,'WAVE'],[12,'fmt '],[36,'data']])for(let i=0;i<4;i++)bytes[at+i]=s.charCodeAt(i);
 v.setUint32(4,42,true);v.setUint32(16,16,true);v.setUint16(20,1,true);v.setUint16(22,2,true);v.setUint32(24,48000,true);v.setUint32(28,288000,true);v.setUint16(32,6,true);v.setUint16(34,24,true);v.setUint32(40,6,true);bytes.set([1,0,0,255,255,255],44);
 const sample=openSamplePreview(module,bytes),out=sample.edit(0,1,false,0,0,false,0,false,0,48000,24);assert.deepEqual(out,bytes);
 const norm=sample.preview(0,1,true,1,0,0,false,0,false,0,48000,24);assert.equal(norm.gain,8388607);
 assert.equal(new DataView(sample.edit(0,1).buffer).getUint16(34,true),16);assert.throws(()=>sample.edit(0,1,false,0,0,false,0,false,0,48000,12),/encoding/);
});

test('edited float32 copy retains tiny normalized source values with an exact fact chunk',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),{openSamplePreview}=await import('../public/sample-file.js');
 const bytes=new Uint8Array(52),v=new DataView(bytes.buffer);
 for(const [at,s] of [[0,'RIFF'],[8,'WAVE'],[12,'fmt '],[36,'data']])for(let i=0;i<4;i++)bytes[at+i]=s.charCodeAt(i);
 v.setUint32(4,44,true);v.setUint32(16,16,true);v.setUint16(20,3,true);v.setUint16(22,2,true);v.setUint32(24,48000,true);v.setUint32(28,384000,true);v.setUint16(32,8,true);v.setUint16(34,32,true);v.setUint32(40,8,true);v.setFloat32(44,1e-8,true);v.setFloat32(48,-1e-8,true);
 const sample=openSamplePreview(module,bytes),out=sample.edit(0,1,false,0,0,false,0,false,0,48000,32),o=new DataView(out.buffer);
 assert.equal(out.length,66);assert.equal(o.getUint16(20,true),3);assert.equal(o.getUint32(46,true),1);assert.equal(o.getFloat32(58,true),v.getFloat32(44,true));assert.equal(o.getFloat32(62,true),v.getFloat32(48,true));
 assert.deepEqual(openSamplePreview(module,out).preview(0,1).channels,sample.preview(0,1).channels);
});

test('explicit edited AIFF export roundtrips canonical WAV precision and source unchanged',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),{openSamplePreview,convertAiff}=await import('../public/sample-file.js'),{wavHeader}=await import('../public/bounce.js');
 const bytes=wavHeader(2,44100),view=new DataView(bytes.buffer);view.setInt16(44,8192,true);view.setInt16(46,-8192,true);view.setInt16(48,16384,true);view.setInt16(50,-16384,true);
 const original=bytes.slice(),preview=openSamplePreview(module,bytes);
 for(const bits of [16,24]){
  const wav=preview.edit(0,2,false,0,0,true,0,false,0,44100,bits),aiff=preview.exportAiff(0,2,false,0,0,true,0,false,0,44100,bits);
  assert.equal(aiff.length,wav.length+10);assert.deepEqual(convertAiff(module,aiff).bytes,wav);
 }
 assert.deepEqual(bytes,original);assert.throws(()=>preview.exportAiff(0,2,false,0,0,false,0,false,0,44100,32),/supports/);
});

test('source marker files are bounded, fingerprint-scoped and strict JSON without media',async()=>{
 const {encodeSampleMarkers,decodeSampleMarkers,appendMarker,createMarkerSession}=await import('../public/sample-markers.js');
 const ref={sha256:'a'.repeat(64),bytes:48},other={sha256:'b'.repeat(64),bytes:48},markers=appendMarker([],8,'Middle',2,5),more=appendMarker(markers,8,'Head',0,2);
 assert.deepEqual(more.map(x=>x.label),['Head','Middle']);const text=encodeSampleMarkers(ref,8,more);
 assert.deepEqual(decodeSampleMarkers(text,ref,8),more);assert.throws(()=>decodeSampleMarkers(text,other,8),/mismatch/);
 assert.throws(()=>decodeSampleMarkers(text,ref,9),/mismatch/);assert.throws(()=>appendMarker(more,8,'Head',4,6),/duplicate/);assert.throws(()=>appendMarker(more,8,'Bad',5,9),/Invalid/);
 const session=createMarkerSession();session.set(ref,8,more);const clone=session.get(ref);clone[0].label='Changed';assert.equal(session.get(ref)[0].label,'Head');assert.deepEqual(session.get(other),[]);
 assert.throws(()=>decodeSampleMarkers(text.replace('"version": 1','"version": 1,"version": 1'),ref,8),/duplicate/i);
});

test('source marker validation covers exact shapes, Unicode, ordering, and bounded session capacity',async()=>{
 const {encodeSampleMarkers,decodeSampleMarkers,appendMarker,createMarkerSession,MAX_MARKER_BYTES,MAX_SAMPLE_MARKERS}=await import('../public/sample-markers.js');
 const ref={sha256:'a'.repeat(64),bytes:48},m={label:'A',start:0,end:2},encode=(frames,markers)=>encodeSampleMarkers(ref,frames,markers);
 for(const frames of [0,262145,1.5,NaN])assert.throws(()=>encode(frames,[m]),/Invalid marker set/);
 for(const markers of [null,Array(MAX_SAMPLE_MARKERS+1).fill(m),[null],[{...m,unexpected:1}],[Object.assign(Object.create(null),m)],[{...m,label:1}],[{...m,label:' A '}],[{...m,label:''}],[{...m,label:'x'.repeat(65)}],[{...m,label:'\u202e'}],[{...m,label:'\ud800'}],[{...m,start:-1}],[{...m,start:0.5}],[{...m,end:1.5}],[{...m,end:0}],[{...m,end:3}]])assert.throws(()=>encode(2,markers),/Invalid/);
 const valid=[{label:'Z',start:0,end:2},{label:'B',start:0,end:1},{label:'A',start:0,end:1},{label:'E',start:1,end:2}];
 const doc=JSON.parse(encode(2,valid));assert.deepEqual(doc.markers.map(x=>x.label),['A','B','Z','E']);assert.equal(appendMarker([],2,'  marker  ',0,1)[0].label,'marker');
 assert.throws(()=>encodeSampleMarkers({},2,[m]),/fingerprint/);
 for(const bad of [null,'x'.repeat(MAX_MARKER_BYTES+1),'é'.repeat(MAX_MARKER_BYTES)])assert.throws(()=>decodeSampleMarkers(bad,ref,2),/limit/);
 for(const update of [{schema:'other'},{version:2},{source:{}},{extra:1},{markers:[{...m,end:3}]}])assert.throws(()=>decodeSampleMarkers(JSON.stringify({...doc,...update}),ref,2),/mismatch|Invalid/);
 assert.throws(()=>decodeSampleMarkers(JSON.stringify(doc),{},2),/mismatch/);
 const session=createMarkerSession(),refs=Array.from({length:65},(_,i)=>({sha256:i.toString(16).padStart(64,'0'),bytes:48}));
 for(const r of refs.slice(0,64))session.set(r,2,[m]);assert.throws(()=>session.set(refs[64],2,[m]),/full/);assert.deepEqual(session.set(refs[0],2,[]),[]);assert.deepEqual(session.get(refs[0]),[]);
 const returned=session.set(refs[64],2,[m]);returned[0].end=1;assert.equal(session.get(refs[64])[0].end,2);assert.throws(()=>session.get({}),/fingerprint/);
});

test('source onset suggestions find numerical window rises at exact frames',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),{openSamplePreview}=await import('../public/sample-file.js'),{wavHeader}=await import('../public/bounce.js');
 const bytes=wavHeader(256,48000),v=new DataView(bytes.buffer);
 for(const [start,end,x] of [[40,64,16384],[130,160,24576]])for(let i=start;i<end;i++){v.setInt16(44+i*4,x,true);v.setInt16(46+i*4,-x,true);}
 const preview=openSamplePreview(module,bytes);assert.deepEqual(preview.suggestOnsets(32,.2,1),[40,130]);assert.deepEqual(preview.suggestOnsets(32,.2,100),[40]);assert.deepEqual(preview.suggestOnsets(32,.9,1),[]);assert.throws(()=>preview.suggestOnsets(31,.2,1),/Invalid/);
});

test('source frame navigator keeps zoom pan and cursor bounded at one frame and full file',async()=>{
 const {makeSourceView,setSourceCursor,zoomSourceView,panSourceView,sourceFrameAtFraction}=await import('../public/sample-navigator.js');
 let v=makeSourceView(256);v=setSourceCursor(v,130);v=zoomSourceView(v,true);assert.deepEqual(v,{frames:256,start:66,end:194,cursor:130});
 assert.equal(sourceFrameAtFraction(v,1),193);assert.equal(sourceFrameAtFraction(v,-1),66);v=panSourceView(v,1);assert.equal(v.end,256);v=setSourceCursor(v,0);assert.equal(v.start,0);
 for(let i=0;i<12;i++)v=zoomSourceView(v,true);assert.deepEqual(v,{frames:256,start:0,end:1,cursor:0});
 for(let i=0;i<12;i++)v=zoomSourceView(v,false);assert.deepEqual(v,{frames:256,start:0,end:256,cursor:0});
 assert.throws(()=>makeSourceView(0),/Invalid/);assert.throws(()=>sourceFrameAtFraction(v,NaN),/Invalid/);
});

test('source viewport validation rejects every invalid coordinate and preserves edge-clamped navigation',async()=>{
 const {makeSourceView,setSourceCursor,zoomSourceView,panSourceView,sourceFrameAtFraction}=await import('../public/sample-navigator.js'),v=makeSourceView(8);
 for(const bad of [null,undefined,{...v,frames:1.5},{...v,frames:0},{...v,frames:262145},{...v,start:1.5},{...v,end:7.5},{...v,cursor:.5},{...v,start:-1},{...v,end:9},{...v,start:8,end:8},{...v,start:1,cursor:0},{...v,cursor:8}])assert.throws(()=>zoomSourceView(bad,true),/Invalid/);
 assert.throws(()=>setSourceCursor(v,1.5),/Invalid/);assert.throws(()=>panSourceView(v,0),/Invalid/);assert.throws(()=>panSourceView(v,2),/Invalid/);
 assert.deepEqual(setSourceCursor(v,-100),v);assert.equal(setSourceCursor(v,100).cursor,7);
 const narrowed=zoomSourceView(setSourceCursor(v,7),true);assert.deepEqual(narrowed,{frames:8,start:4,end:8,cursor:7});
 assert.deepEqual(panSourceView(narrowed,-1),{frames:8,start:2,end:6,cursor:5});
 assert.equal(sourceFrameAtFraction(narrowed,Number.MAX_VALUE),7);
 assert.equal(sourceFrameAtFraction(narrowed,.5),6);
 const one=makeSourceView(1);assert.deepEqual(panSourceView(one,1),one);assert.deepEqual(zoomSourceView(one,true),one);assert.deepEqual(zoomSourceView(one,false),one);assert.equal(sourceFrameAtFraction(one,1),0);
});

test('slice audition scales only a canonical PCM16 copy and stays within explicit level',async()=>{
 const {attenuateAuditionWav}=await import('../public/sample-audition.js'),{wavHeader}=await import('../public/bounce.js');
 const bytes=wavHeader(2,48000),v=new DataView(bytes.buffer);[-32768,32767,16384,-8192].forEach((n,i)=>v.setInt16(44+i*2,n,true));
 const original=bytes.slice(),audition=attenuateAuditionWav(bytes,.2),a=new DataView(audition.buffer);
 assert.deepEqual([0,1,2,3].map(i=>a.getInt16(44+i*2,true)),[-6554,6553,3277,-1638]);assert.deepEqual(bytes,original);
 assert.throws(()=>attenuateAuditionWav(bytes,.21),/Invalid/);assert.throws(()=>attenuateAuditionWav(bytes,NaN),/Invalid/);
 v.setUint16(20,3,true);assert.throws(()=>attenuateAuditionWav(bytes,.1),/canonical/);
});

test('audition canonical header validation rejects malformed copies and never aliases a typed-array view',async()=>{
 const {attenuateAuditionWav}=await import('../public/sample-audition.js'),{wavHeader}=await import('../public/bounce.js'),source=wavHeader(2,48000);
 const view=new DataView(source.buffer);view.setInt16(44,32767,true);view.setInt16(46,-32768,true);
 const padded=Buffer.concat([Buffer.from([21,22,23]),Buffer.from(source),Buffer.from([24,25])]),sub=padded.subarray(3,3+source.length),before=Buffer.from(padded);
 const rendered=attenuateAuditionWav(sub,.1);assert.deepEqual(padded,before);assert.equal(new DataView(rendered.buffer).getInt16(44,true),3277);
 assert.deepEqual(attenuateAuditionWav(source,0).subarray(44),new Uint8Array(8));
 for(const bad of [null,new Uint8Array(47),new Uint8Array(2*1024*1024+1)])assert.throws(()=>attenuateAuditionWav(bad),/Invalid/);
 assert.throws(()=>attenuateAuditionWav(source,-.1),/Invalid/);
 const wrong16=(at,value)=>{const bytes=source.slice();new DataView(bytes.buffer).setUint16(at,value,true);return bytes;};
 const wrong32=(at,value)=>{const bytes=source.slice();new DataView(bytes.buffer).setUint32(at,value,true);return bytes;};
 for(const at of [0,8,12,36]){const bytes=source.slice();bytes[at]=0;assert.throws(()=>attenuateAuditionWav(bytes),/canonical/);}
 for(const bad of [wrong32(4,0),wrong32(16,18),wrong16(20,3),wrong16(22,1),wrong32(24,7999),wrong32(24,192001),wrong32(28,0),wrong16(32,2),wrong16(34,24),wrong32(40,0)])assert.throws(()=>attenuateAuditionWav(bad),/canonical/);
 const odd=new Uint8Array(source.length+1);odd.set(source);const ov=new DataView(odd.buffer);ov.setUint32(4,odd.length-8,true);ov.setUint32(40,odd.length-44,true);assert.throws(()=>attenuateAuditionWav(odd),/canonical/);
});

test('stereo spectral band has exact fixed identity latency for numerical impulse',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:code('Stereo spectral band')},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);for(let i=0;i<4096;i++)dsp.patch_input_frame(0,0);
 for(let i=0;i<2048;i++){const l=dsp.patch_input_frame(i===0?.5:0,i===0?-.25:0);assert.ok(Math.abs(l-(i===1024?.05:0))<1e-7);assert.ok(Math.abs(dsp.patch_right()-(i===1024?-.025:0))<1e-7);}
 assert.equal(dsp.patch_control_live(ids.get(2),604,200),0);assert.equal(dsp.patch_control_live(ids.get(2),608,0),1);
});

test('independent spectral gate suppresses quiet channel using exact gain floor',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:code('Stereo spectral gate'),controls:{609:-20,610:-40,611:0,612:0}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(.5,.001);
 assert.ok(Math.abs(dsp.patch_right()-0.000001)<1e-7);assert.ok(dsp.patch_input_frame(.5,.001)>.04);
 assert.equal(dsp.patch_control_live(ids.get(2),609,-30),0);assert.equal(dsp.patch_control_live(ids.get(2),613,0),1);
});

test('spectral magnitude morph selects B magnitude with A phase using independent numerical inputs',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:code('Stereo spectral magnitude morph'),controls:{614:1,615:0}},{id:3,code:code('Stereo monitor')},{id:4,code:code('Constant control'),controls:{4:-.25}},{id:5,code:code('Constant control'),controls:{4:.25}}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:4,out:0,to:2,in:2},{from:5,out:0,to:2,in:3},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(.5,-.5);assert.ok(Math.abs(dsp.patch_input_frame(.5,-.5)-.025)<1e-7);assert.ok(Math.abs(dsp.patch_right()+.025)<1e-7);assert.equal(dsp.patch_control_live(ids.get(2),615,1),0);
});

test('stereo envelope vocoder retains stereo carrier under shared modulator envelope',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:code('Stereo envelope vocoder'),controls:{617:1,618:500,619:4000,621:0,622:10}},{id:3,code:code('Stereo monitor')},{id:4,code:code('Sine oscillator'),hz:500}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:4,out:0,to:2,in:2},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);let energy=0;
 for(let i=0;i<8192;i++){const x=Math.sin(2*Math.PI*500*i/48000),l=dsp.patch_input_frame(x,-x),r=dsp.patch_right();assert.ok(Math.abs(l+r)<1e-6);if(i>4096)energy+=l*l;}
 assert.ok(energy>0.01);assert.equal(dsp.patch_control_live(ids.get(2),617,0),0);assert.equal(dsp.patch_control_live(ids.get(2),623,0),1);
});

test('selective spectral hold captures authored numerical band under rising gate',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:code('Stereo selective spectral hold'),controls:{624:500,625:1000,626:10}},{id:3,code:code('Stereo monitor')},{id:4,code:code('Constant control'),controls:{4:0}}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:4,out:0,to:2,in:2},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);for(let i=0;i<5120;i++){const x=.4*Math.sin(2*Math.PI*16*i/1024);if(i===4096)assert.equal(dsp.patch_control(ids.get(4),4,1),1);dsp.patch_input_frame(x,-x);}
 let energy=0;for(let i=0;i<4096;i++){const l=dsp.patch_input_frame(0,0),r=dsp.patch_right();assert.ok(Math.abs(l+r)<1e-6);if(i>2048)energy+=l*l;}
 assert.ok(energy>.5);assert.equal(dsp.patch_control_live(ids.get(2),624,100),0);
});

test('spectral bin shift retains odd-bin phase advance across WASM hops',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:code('Stereo spectral bin shift'),controls:{628:5}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);let a=0,b=0;for(let i=0;i<8192;i++){const x=.5*Math.sin(2*Math.PI*32*i/1024),l=dsp.patch_input_frame(x,-x);if(i>=4096){a+=l*Math.sin(2*Math.PI*37*i/1024);b+=l*Math.cos(2*Math.PI*37*i/1024);}}
 assert.ok(Math.abs(Math.hypot(a,b)*2/4096-.05)<.003);assert.equal(dsp.patch_control(ids.get(2),628,1.5),0);
});

test('spectral delay adds whole hops and exact bounded feedback to base latency',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:code('Stereo three-band spectral delay'),controls:{632:1,633:1,634:1,635:.5,636:.5,637:.5}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);for(let i=0;i<4096;i++)dsp.patch_input_frame(0,0);
 for(let i=0;i<3072;i++){const x=i===0?.5:0;const y=dsp.patch_input_frame(x,-x*.5);const expected=i>=1536&&(i-1024)%512===0?.05*Math.pow(.5,(i-1024)/512-1):0;assert.ok(Math.abs(y-expected)<1e-7);assert.ok(Math.abs(dsp.patch_right()+expected*.5)<1e-7);}
 assert.equal(dsp.patch_control(ids.get(2),632,1.5),0);
});

test('spectral flux detector produces one control pulse on positive numerical spectral rise',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:code('Spectral flux detector'),controls:{639:.05,640:100}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);for(let i=0;i<4096;i++)dsp.patch_input_frame(0,0);let pulses=0;
 for(let i=0;i<5120;i++){dsp.patch_input_frame(.5*Math.sin(2*Math.PI*32*i/1024),0);if(dsp.patch_right()>.05)pulses++;}
 assert.equal(pulses,1);assert.equal(dsp.patch_control_live(ids.get(2),639,.2),0);
});

test('explicit latency alignment matches declared fixed spectral latency through parallel WASM routes',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 assert.equal(modules[code('Stereo spectral band')].latencyFrames,1024);
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:code('Stereo spectral band')},{id:3,code:code('Stereo latency alignment'),controls:{641:1024}},{id:4,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:0,to:3,in:0},{from:2,out:0,to:4,in:0},{from:3,out:0,to:4,in:1}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);for(let i=0;i<4096;i++)dsp.patch_input_frame(0,0);for(let i=0;i<2048;i++){const l=dsp.patch_input_frame(i===0?.5:0,0);assert.ok(Math.abs(l-dsp.patch_right())<1e-7);if(i===1024)assert.ok(Math.abs(l-.05)<1e-7);}
 assert.equal(dsp.patch_control(ids.get(3),641,16385),0);assert.equal(dsp.patch_control_live(ids.get(3),641,0),0);
});

test('spectral band and reject complement matches delayed numerical input in WASM',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:code('Stereo spectral band'),controls:{604:500,605:4000,606:80}},{id:3,code:code('Stereo spectral band'),controls:{604:500,605:4000,606:80,607:1}},{id:4,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:0,to:3,in:0},{from:2,out:0,to:4,in:0},{from:3,out:0,to:4,in:0}]};
 compilePatch(dsp,model,48000);dsp.patch_level(.1);for(let i=0;i<4096;i++)dsp.patch_input_frame(0,0);
 const x=i=>i<0?0:((Math.imul(i,1664525)+1013904223)>>>16)/65536-.5;
 for(let i=0;i<4096;i++){const y=dsp.patch_input_frame(x(i),0);assert.ok(Math.abs(y-.1*x(i-1024))<1e-6);}
});

test('phase scope projects aligned and opposite polarities on distinct fixed axes, with bounded finite points',async()=>{
 const {drawPhaseScope}=await import('../public/scope.js'),points=[],ctx={beginPath(){},moveTo(){},lineTo(){},stroke(){},fillRect(...args){if(args[2]===2&&args[3]===2)points.push(args);}};
 const canvas={width:204,height:204,getContext:()=>ctx},a=new Float32Array([.1,-.1]);
 assert.equal(drawPhaseScope(canvas,[a,a]),2);assert.ok(points.every(p=>p[0]===101));assert.ok(points[0][1]<101&&points[1][1]>101);
 points.length=0;assert.equal(drawPhaseScope(canvas,[a,new Float32Array([-.1,.1])]),2);assert.ok(points.every(p=>p[1]===101));assert.ok(points[0][0]>101&&points[1][0]<101);
 points.length=0;const many=new Float32Array(2048);many[0]=NaN;assert.equal(drawPhaseScope(canvas,[many,many]),255);assert.equal(points.length,255);
 assert.equal(drawPhaseScope(canvas,null),0);assert.equal(drawPhaseScope(canvas,[a,many]),0);assert.equal(drawPhaseScope({getContext:()=>null},null),0);
});

test('spectral band selection reports exact discrete peaks and squared amplitudes without time-power claims',async()=>{
 const {measureSpectrumBand}=await import('../public/scope.js'),a=new Float32Array([0,.25,.5,.25,0]),b=new Float32Array(5);
 const r=measureSpectrumBand([a,b],8000,8,998,3001);
 assert.equal(r.firstBin,1);assert.equal(r.lastBin,3);assert.equal(r.binHz,1000);
 assert.deepEqual(r.channels,[{peakBin:2,peakHz:2000,peakAmplitude:.5,sumSquaredAmplitude:.375},{peakBin:null,peakHz:null,peakAmplitude:0,sumSquaredAmplitude:0}]);
 assert.equal(measureSpectrumBand([a,b],8000,8,1001,1999),null);
 assert.equal(measureSpectrumBand([a,b],8000,8,2000,2000).firstBin,2);
 assert.equal(measureSpectrumBand([a,b],8000,8,1,4001),null);
 assert.equal(measureSpectrumBand([a,b],8000,8,2000,1000),null);
 assert.equal(measureSpectrumBand([a,b],8000,8,NaN,1000),null);
 assert.equal(measureSpectrumBand([a,b],8000,10,0,4000),null);
 a[2]=NaN;assert.equal(measureSpectrumBand([a,b],8000,8,0,4000),null);
});

test('aggregate band reports allowlist numerical fields and reject malformed snapshots',async()=>{
 const {measureSpectrumBand,encodeSpectrumBandReport}=await import('../public/scope.js'),a=new Float32Array([0,.25,.5,.25,0]);
 const band=measureSpectrumBand([a,a],8000,8,0,4000);band.bins=[1,2,3];band.device='never export';band.channels[0].rawSamples=[1,2];
 const text=encodeSpectrumBandReport(band,3),r=JSON.parse(text);
 assert.deepEqual(Object.keys(r),['schema','window','source','sampleRate','fftSize','lowHz','highHz','binHz','firstBin','lastBin','channels']);
 assert.equal(r.schema,'signalweft-spectrum-band-v1');assert.equal(r.window,'blackman');assert.equal(r.source,'current-attenuated-monitor');
 assert.deepEqual(Object.keys(r.channels[0]),['peakBin','peakHz','peakAmplitude','sumSquaredAmplitude']);assert.equal(r.channels[0].peakHz,2000);
 assert.equal(text,encodeSpectrumBandReport(band,3));assert.equal(encodeSpectrumBandReport(null,0),null);assert.equal(encodeSpectrumBandReport(band,4),null);assert.equal(encodeSpectrumBandReport({...band,binHz:1},0),null);
 assert.equal(encodeSpectrumBandReport({...band,channels:[{...band.channels[0],peakHz:123},band.channels[1]]},0),null);
 assert.equal(encodeSpectrumBandReport({...band,channels:[{...band.channels[0],sumSquaredAmplitude:NaN},band.channels[1]]},0),null);
});

test('spectral inspection boundaries reject malformed channels and inconsistent aggregate reports',async()=>{
 const {drawPhaseScope,measureSpectrumBand,encodeSpectrumBandReport}=await import('../public/spectral-inspection.js');
 const points=[],ctx={beginPath(){},moveTo(){},lineTo(){},stroke(){},fillRect(...args){if(args[2]===2&&args[3]===2)points.push(args);}},canvas={width:204,height:204,getContext:()=>ctx};
 const a=new Float32Array([0,.25,.5,.25,0]),b=new Float32Array(5);
 assert.equal(drawPhaseScope(canvas,[a]),0);assert.equal(drawPhaseScope(canvas,[[],[]]),0);assert.equal(drawPhaseScope(canvas,[b,b]),5);
 const pairs=[a,b],f=(channels= pairs,rate=8000,size=8,low=0,high=4000)=>measureSpectrumBand(channels,rate,size,low,high);
 for(const [channels,rate,size,low,high] of [
  [null,8000,8,0,4000],[[a],8000,8,0,4000],[[a,[]],8000,8,0,4000],
  [pairs,NaN,8,0,4000],[pairs,7999,8,0,4000],[pairs,384001,8,0,4000],
  [pairs,8000,8.1,0,4000],[pairs,8000,0,0,4000],[pairs,8000,8194,0,4000],[pairs,8000,7,0,4000],
  [pairs,8000,8,-1,4000],[pairs,8000,8,0,NaN]
 ])assert.equal(f(channels,rate,size,low,high),null);
 a[1]=-.2;assert.equal(f(),null);a[1]=.25;
 const good=f(),report=(patch={},window=0)=>encodeSpectrumBandReport({...good,...patch},window);
 for(const patch of [{sampleRate:Infinity},{sampleRate:7999},{sampleRate:384001},{fftSize:8.5},{fftSize:0},{fftSize:8194},{fftSize:7},{binHz:999},{lowHz:NaN},{highHz:NaN},{lowHz:-1},{lowHz:3000,highHz:2000},{highHz:4001},{firstBin:1},{lastBin:3},{lowHz:1,highHz:999,firstBin:1,lastBin:0},{channels:null},{channels:[a]}])assert.equal(report(patch),null);
 assert.equal(report({},.5),null);
 const left=good.channels[0],right=good.channels[1];
 for(const c of [null,{...left,peakAmplitude:Infinity},{...left,peakAmplitude:-1},{...left,sumSquaredAmplitude:NaN},{...left,sumSquaredAmplitude:.1},{...right,peakHz:1},{...right,peakAmplitude:1,sumSquaredAmplitude:1},{...right,sumSquaredAmplitude:1},{...left,peakBin:1.1},{...left,peakBin:-1},{...left,peakBin:5},{...left,peakHz:123},{...left,peakAmplitude:0}])assert.equal(report({channels:[c,right]}),null);
 assert.ok(report());assert.ok(report({channels:[right,right]}));
});

test('string differential pickup exact half-period impulse does not alter loop feedback',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports,modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:code('Plucked string resonator'),controls:{378:1000,379:.1,380:0,381:0,642:.5,643:1}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0}]};
 const ids=compilePatch(dsp,patch,48000);dsp.patch_level(.1);for(let i=0;i<8192;i++)dsp.patch_input_frame(0,0);
 const feedback=10**(-3/100);
 for(let i=0;i<192;i++){const got=dsp.patch_input_frame(i===0?1:0,0),want=i>=24&&(i-24)%48===0?-.1*feedback**((i-24)/48):i>0&&i%48===0?.1*feedback**(i/48-1):0;assert.ok(Math.abs(got-want)<1e-7);}
 assert.equal(dsp.patch_control(ids.get(2),642,0),0);assert.equal(dsp.patch_control_live(ids.get(2),643,.5),0);
});

test('pluck excitation smoothing preserves exact neutral compatibility and repeatable seeded coloration',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),run=color=>{
  const d=new WebAssembly.Instance(module).exports,modules=catalog(d),code=name=>modules.find(m=>m.name===name).code;
  const controls={378:1000,380:0,381:1,382:42};if(color!==null)controls[644]=color;
  const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:code('Plucked string resonator'),controls},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0}]};compilePatch(d,patch,48000);d.patch_level(.1);for(let i=0;i<8192;i++)d.patch_input_frame(0,0);
  return Array.from({length:240},(_,i)=>d.patch_input_frame(0,i===0?1:0));
 };
 const neutral=run(null),shaded=run(.75);assert.deepEqual(neutral,run(0));assert.deepEqual(shaded,run(.75));assert.notDeepEqual(shaded,neutral);assert.ok(shaded.every(Number.isFinite));assert.ok(shaded.some(v=>Math.abs(v)>1e-5));
});

test('modal optional fourth input scales gate strikes at trigger without changing legacy unconnected velocity',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),run=(velocity,connected)=>{
  const d=new WebAssembly.Instance(module).exports,code=name=>catalog(d).find(m=>m.name===name).code;
  const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:code('Inharmonic modal percussion')},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:1},{from:2,out:0,to:3,in:0}]};if(connected)patch.cables.push({from:1,out:1,to:2,in:3});
  compilePatch(d,patch,48000);d.patch_level(.1);for(let i=0;i<8192;i++)d.patch_input_frame(0,0);
  return Array.from({length:512},(_,i)=>d.patch_input_frame(i<256?1:0,i===0?velocity:0));
 };
 const a=run(0,false),b=run(.5,true),c=run(0,true);assert.ok(a.some(v=>Math.abs(v)>1e-4));assert.ok(b.every((x,i)=>Math.abs(x-a[i]/2)<1e-7));assert.ok(c.every(x=>x===0));
});

test('driven waveguide pressure smoothing is optional and deterministic',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),run=time=>{
  const d=new WebAssembly.Instance(module).exports,code=name=>catalog(d).find(m=>m.name===name).code,controls={383:1000,384:.5,385:0,387:.5};if(time!==null)controls[645]=time;
  const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:code('Driven waveguide resonator'),controls},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0}]};compilePatch(d,patch,48000);d.patch_level(.1);for(let i=0;i<8192;i++)d.patch_input_frame(0,0);
  return Array.from({length:4096},(_,i)=>d.patch_input_frame(0,i<2048?1:0));
 };
 const direct=run(null),soft=run(10);assert.deepEqual(direct,run(0));assert.deepEqual(soft,run(10));assert.notDeepEqual(soft,direct);assert.ok(soft.every(Number.isFinite));assert.ok(soft.some(v=>Math.abs(v)>1e-5));
});

test('coupled strings transfer a synthetic impulse into the second resonator at the exact delay',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),run=coupling=>{
  const d=new WebAssembly.Instance(module).exports,code=name=>catalog(d).find(m=>m.name===name).code;assert.equal(code('Coupled string resonators'),165);
  const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:165,controls:{646:1000,647:500,648:.1,649:coupling,650:0}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};compilePatch(d,patch,48000);d.patch_level(.1);for(let i=0;i<8192;i++)d.patch_input_frame(0,0);
  return Array.from({length:192},(_,i)=>[d.patch_input_frame(i===0?1:0,0),d.patch_right()]);
 };
 const a=run(.5),b=run(0),g=10**(-3/50);assert.ok(Math.abs(a[48][0]-.1)<1e-7);assert.ok(Math.abs(a[144][1]-.05*g)<1e-7);assert.ok(b.every(x=>x[1]===0));
});

test('coupled string inverted cross path reverses only the sympathetically excited channel',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),run=invert=>{
  const d=new WebAssembly.Instance(module).exports,code=name=>catalog(d).find(m=>m.name===name).code;
  const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:code('Coupled string resonators'),controls:{646:1000,647:500,649:.5,650:0,651:invert}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};const ids=compilePatch(d,patch,48000);assert.equal(d.patch_control(ids.get(2),651,.5),0);d.patch_level(.1);for(let i=0;i<8192;i++)d.patch_input_frame(0,0);
  return Array.from({length:576},(_,i)=>[d.patch_input_frame(i===0?1:0,0),d.patch_right()]);
 };
 const a=run(0),b=run(1);assert.ok(a.every((x,i)=>x[0]===b[i][0]&&Math.abs(x[1]+b[i][1])<1e-12));assert.ok(a[144][1]>0);
});

test('coupled strings right decay ratio changes only the independent right impulse envelope',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),d=instance.exports,code=name=>catalog(d).find(m=>m.name===name).code;
 const patch={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:code('Coupled string resonators'),controls:{646:1000,647:1000,648:.1,649:0,650:0,652:2,653:0}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};const ids=compilePatch(d,patch,48000);assert.equal(d.patch_control(ids.get(2),652,4.1),0);d.patch_level(.1);for(let i=0;i<8192;i++)d.patch_input_frame(0,0);
 for(let i=0;i<480;i++){const l=d.patch_input_frame(i===0?1:0,i===0?1:0),r=d.patch_right();if(i>0&&i%48===0){assert.ok(Math.abs(l-.1*(10**(-3/100))**(i/48-1))<1e-7);assert.ok(Math.abs(r-.1*(10**(-3/200))**(i/48-1))<1e-7);}}
});

test('declared limiter latency uses the shared exact rate-dependent rounded sample count',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),d=instance.exports,code=name=>catalog(d).find(m=>m.name===name).code;
 const limiter=code('Lookahead limiter'),multi=code('Multiband lookahead limiter');
 for(const rate of [8000,8100,44100,48000,96000,384000]){assert.equal(d.module_declared_latency_frames(limiter,rate),Math.round(rate*.005));assert.equal(d.module_declared_latency_frames(multi,rate),2*Math.round(rate*.005));}
 assert.equal(d.module_declared_latency_frames(limiter,0),-1);assert.equal(d.module_declared_latency_frames(code('Plucked string resonator'),48000),-1);assert.equal(d.module_declared_latency_frames(code('Stereo spectral band'),48000),1024);
});

test('declared path latency ABI distinguishes a mixed range, alignment, disconnected, and unknown',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),d=instance.exports,{declaredPathLatency}=await import('../public/rack-bridge.js'),code=name=>catalog(d).find(m=>m.name===name).code;
 const patch={nodes:[{id:1,code:code('Sine oscillator')},{id:2,code:code('Stereo spectral band')},{id:3,code:code('Stereo latency alignment'),controls:{641:0}},{id:4,code:code('Stereo monitor')},{id:5,code:code('Through')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:0,to:3,in:0},{from:2,out:0,to:4,in:0},{from:3,out:0,to:4,in:1}]};
 let ids=compilePatch(d,patch,48000);assert.deepEqual(declaredPathLatency(d,ids.get(4)),{state:'known',earliest:0,latest:1024,spread:1024});assert.deepEqual(declaredPathLatency(d,ids.get(5)),{state:'disconnected'});assert.deepEqual(declaredPathLatency(d,0),{state:'unavailable'});
 assert.equal(d.patch_control(ids.get(3),641,1024),1);assert.deepEqual(declaredPathLatency(d,ids.get(4)),{state:'known',earliest:1024,latest:1024,spread:0});
 patch.nodes[1].code=code('Fractional delay');ids=compilePatch(d,patch,48000);assert.deepEqual(declaredPathLatency(d,ids.get(4)),{state:'unknown'});
});

test('manual alignment suggestions compare only exact known incoming routes and never edit the graph',async()=>{
 const {alignmentHints}=await import('../public/rack-bridge.js'),pack=(a,b)=>(BigInt(a)<<32n)|BigInt(b),values=new Map([[1,pack(0,0)],[2,pack(1024,1024)],[3,-1n],[4,pack(0,1024)],[5,pack(20000,20000)],[6,-2n]]),dsp={patch_declared_path_latency:id=>values.get(id)??-3n},ids=new Map([...values.keys()].map(id=>[id,id]));
 const direct={from:1,out:0,to:7,in:0},late={from:2,out:0,to:7,in:1},model={cables:[direct,late]},before=structuredClone(model);
 assert.deepEqual(alignmentHints(dsp,model,ids,7),{state:'mismatch',hints:[{...direct,frames:1024,withinSingleModule:true}]});assert.deepEqual(model,before);
 assert.deepEqual(alignmentHints(dsp,{cables:[direct]},ids,7),{state:'aligned',hints:[]});
 assert.deepEqual(alignmentHints(dsp,{cables:[]},ids,7),{state:'disconnected',hints:[]});
 for(const from of [3,4,6])assert.equal(alignmentHints(dsp,{cables:[direct,{...late,from}]},ids,7).state,'uncertain');
 assert.deepEqual(alignmentHints(dsp,{cables:[direct,{...late,from:3,gain:0}]},ids,7),{state:'aligned',hints:[]});
 assert.deepEqual(alignmentHints(dsp,{cables:[direct,{...late,from:5}]},ids,7).hints,[{...direct,frames:20000,withinSingleModule:false}]);
});

test('manual alignment insertion is detached, exact, and preserves the selected cable metadata',async()=>{
 const {insertAlignmentOnRoute}=await import('../src/lib/rack.mjs'),module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),d=new WebAssembly.Instance(module).exports,modules=catalog(d),code=name=>modules.find(m=>m.name===name).code;
 const model={next:3,nodes:[{id:1,code:code('Sine oscillator'),x:32,y:64,hz:220},{id:2,code:code('Stereo monitor'),x:280,y:64}],cables:[{from:1,out:0,to:2,in:0,gain:-.5,label:'left route',color:'mint'},{from:1,out:0,to:2,in:1}]},hint={from:1,out:0,to:2,in:0,frames:512},valid=m=>compilePatch(d,m,48000);
 const before=structuredClone(model);
 for(const bad of [null,{...hint,frames:0},{...hint,frames:16385},{...hint,frames:1.5},{...hint,to:3}]){assert.equal(insertAlignmentOnRoute(model,bad,modules,valid),false);assert.deepEqual(model,before);}
 assert.equal(insertAlignmentOnRoute(model,hint,modules.filter(m=>m.name!=='Stereo latency alignment'),valid),false);
 assert.equal(insertAlignmentOnRoute(model,hint,modules,()=>{throw Error('budget')}),false);assert.deepEqual(model,before);
 const muted=structuredClone(model);muted.cables[0].gain=0;assert.equal(insertAlignmentOnRoute(muted,hint,modules,valid),false);
 const capped=structuredClone(model);capped.cables=Array(1024).fill(model.cables[0]);assert.equal(insertAlignmentOnRoute(capped,hint,modules,valid),false);
 const exhausted={...structuredClone(model),next:1_000_000_000};assert.equal(insertAlignmentOnRoute(exhausted,hint,modules,valid),false);
 assert.ok(insertAlignmentOnRoute(model,hint,modules,valid));assert.equal(model.nodes.length,3);assert.equal(model.nodes[2].code,code('Stereo latency alignment'));assert.deepEqual(model.nodes[2].controls,{641:512});
 assert.deepEqual(model.cables,[{from:1,out:0,to:3,in:0,gain:1},{...before.cables[0],from:3,out:0},before.cables[1]]);
 const ids=valid(model),result=d.patch_declared_path_latency(ids.get(2));assert.equal(Number(result&0xffffffffn),512);
});

test('true stereo alignment pair uses one bounded module and preserves both downstream cables atomically',async()=>{
 const {insertAlignmentOnStereoPair}=await import('../src/lib/rack.mjs'),module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),d=new WebAssembly.Instance(module).exports,modules=catalog(d),code=name=>modules.find(m=>m.name===name).code;
 const model={next:3,nodes:[{id:1,code:code('Stereo audio input'),x:32,y:64},{id:2,code:code('Stereo monitor'),x:280,y:64}],cables:[{from:1,out:0,to:2,in:0,gain:.75,label:'left',color:'mint'},{from:1,out:1,to:2,in:1,gain:-.5,label:'right',color:'rose'}]},pair=model.cables.map(c=>({...c,frames:1024})),before=structuredClone(model),valid=m=>compilePatch(d,m,48000);
 for(const bad of [null,[],[pair[0],null],[{...pair[0],frames:0},pair[1]],[{...pair[0],frames:16385},pair[1]],[{...pair[0],frames:1.5},pair[1]],[pair[0],{...pair[1],frames:1}],[pair[0],{...pair[1],from:3}],[pair[0],{...pair[1],to:3}],[{...pair[0],in:1},pair[1]],[pair[0],{...pair[1],out:0}],[pair[0],pair[0]]]){assert.equal(insertAlignmentOnStereoPair(model,bad,modules,valid),false);assert.deepEqual(model,before);}
 assert.equal(insertAlignmentOnStereoPair(model,pair,modules.filter(m=>m.name!=='Stereo latency alignment'),valid),false);
 const mono=structuredClone(model);mono.nodes[0].code=code('Sine oscillator');assert.equal(insertAlignmentOnStereoPair(mono,pair,modules,valid),false);
 const wrongSink=structuredClone(model);wrongSink.nodes[1].code=code('Monitor');assert.equal(insertAlignmentOnStereoPair(wrongSink,pair,modules,valid),false);
 const missing=structuredClone(model);missing.cables.pop();assert.equal(insertAlignmentOnStereoPair(missing,pair,modules,valid),false);
 const muted=structuredClone(model);muted.cables[1].gain=0;assert.equal(insertAlignmentOnStereoPair(muted,pair,modules,valid),false);
 const capped=structuredClone(model);capped.cables=Array(1023).fill(model.cables[0]);assert.equal(insertAlignmentOnStereoPair(capped,pair,modules,valid),false);
 const exhausted={...structuredClone(model),next:1_000_000_000};assert.equal(insertAlignmentOnStereoPair(exhausted,pair,modules,valid),false);
 assert.equal(insertAlignmentOnStereoPair(model,pair,modules,()=>{throw Error('budget');}),false);assert.deepEqual(model,before);
 assert.ok(insertAlignmentOnStereoPair(model,pair,modules,valid));assert.equal(model.nodes.length,3);assert.deepEqual(model.nodes[2].controls,{641:1024});
 assert.deepEqual(model.cables,[{from:1,out:0,to:3,in:0,gain:1},{...before.cables[0],from:3,out:0},{from:1,out:1,to:3,in:1,gain:1},{...before.cables[1],from:3,out:1}]);
 const ids=valid(model),packed=d.patch_declared_path_latency(ids.get(2));assert.equal(packed,(1024n<<32n)|1024n);
});

test('stereo alignment advice groups only complementary known routes with identical frame requirements',async()=>{
 const {stereoAlignmentPairs}=await import('../public/rack-bridge.js'),modules=[{code:1,stereoOut:true},{code:2,stereoIn:true},{code:3,stereoOut:false},{code:4,stereoIn:false}],model={nodes:[{id:1,code:1},{id:2,code:2},{id:3,code:3},{id:4,code:4}]};
 const a={from:1,to:2,out:0,in:0,frames:1024,withinSingleModule:true},b={...a,out:1,in:1};
 assert.deepEqual(stereoAlignmentPairs([a,b],model,modules),[[a,b]]);
 for(const hints of [[a],[b],[a,{...b,frames:2048}],[a,{...b,withinSingleModule:false}],[a,{...b,to:4}],[{...a,from:3},{...b,from:3}],[{...a,to:4},{...b,to:4}],[{...a,out:1},b]])assert.deepEqual(stereoAlignmentPairs(hints,model,modules),[]);
});

test('reference-rate comparison reveals a fixed-frame alignment does not follow rate-dependent lookahead',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),d=instance.exports,modules=catalog(d),code=name=>modules.find(m=>m.name===name).code,{compareMonitorBuffering}=await import('../public/rack-bridge.js');
 const patch={nodes:[{id:1,code:code('Sine oscillator')},{id:2,code:code('Lookahead limiter')},{id:3,code:code('Stereo latency alignment'),controls:{641:240}},{id:4,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:0,to:3,in:0},{from:2,out:0,to:4,in:0},{from:3,out:0,to:4,in:1}]},before=structuredClone(patch);
 assert.deepEqual(compareMonitorBuffering(d,patch,modules),[{rate:44100,monitors:[{id:4,state:'known',earliest:221,latest:240,spread:19}]},{rate:48000,monitors:[{id:4,state:'known',earliest:240,latest:240,spread:0}]},{rate:96000,monitors:[{id:4,state:'known',earliest:240,latest:480,spread:240}]}]);assert.deepEqual(patch,before);
});

test('buffering comparison export is an allowlisted rate-matched numerical snapshot',async()=>{
 const {encodeBufferingComparison}=await import('../public/rack-bridge.js'),reports=[44100,48000,96000].map(rate=>({rate,monitors:[{id:1,state:'known',earliest:0,latest:240,spread:240,rawSamples:[1,2]},{id:2,state:'unknown',device:'not exported'}],patch:'not exported'}));
 const text=encodeBufferingComparison(reports),r=JSON.parse(text);assert.deepEqual(Object.keys(r),['schema','reports']);assert.equal(r.schema,'signalweft.declared-buffering-v1');assert.deepEqual(Object.keys(r.reports[0]),['rate','monitors']);assert.deepEqual(r.reports[0].monitors,[{id:1,state:'known',earliest:0,latest:240,spread:240},{id:2,state:'unknown'}]);assert.equal(text,encodeBufferingComparison(reports));
 for(const invalid of [null,[],[...reports.slice(1),reports[0]],[{...reports[0],monitors:[null]},...reports.slice(1)],[{...reports[0],monitors:[{id:0,state:'unknown'}]},...reports.slice(1)],[{...reports[0],monitors:[{id:1,state:'unknown'},{id:1,state:'unknown'}]},...reports.slice(1)],[{...reports[0],monitors:[{id:1,state:'known',earliest:1,latest:0,spread:-1}]},...reports.slice(1)],[{...reports[0],monitors:[{...reports[0].monitors[0],spread:7},reports[0].monitors[1]]},...reports.slice(1)],[{...reports[0],monitors:[{id:5,state:'unknown'}]},...reports.slice(1)]])assert.equal(encodeBufferingComparison(invalid),null);
});

test('batched buffering ABI copies stable node IDs and matches every individual query after control updates',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),d=instance.exports,modules=catalog(d),code=name=>modules.find(m=>m.name===name).code,{readDeclaredLatencySnapshot,declaredPathLatency}=await import('../public/rack-bridge.js');
 assert.equal(readDeclaredLatencySnapshot(d).size,0);
 const patch={nodes:[{id:1,code:code('Sine oscillator')},{id:2,code:code('Stereo latency alignment'),controls:{641:32}},{id:3,code:code('Stereo monitor')},{id:4,code:code('Through')}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0}]};
 const ids=compilePatch(d,patch,48000),a=readDeclaredLatencySnapshot(d);
 for(const id of ids.values())assert.deepEqual(declaredPathLatency(d,id,a),declaredPathLatency(d,id));assert.deepEqual(declaredPathLatency(d,ids.get(3),a),{state:'known',earliest:32,latest:32,spread:0});
 assert.equal(d.patch_control(ids.get(2),641,64),1);const b=readDeclaredLatencySnapshot(d);assert.deepEqual(declaredPathLatency(d,ids.get(3),b),{state:'known',earliest:64,latest:64,spread:0});assert.equal(declaredPathLatency(d,ids.get(3),a).latest,32);
 d.patch_reset(48000);assert.equal(readDeclaredLatencySnapshot(d).size,0);
});

import {graphSelection,kindSelection} from '../public/rack-selection.js';
test('authored graph selection traverses bounded directed connections without mutating the patch',()=>{
 const model={nodes:[4,2,1,3,9].map(id=>({id})),cables:[{from:1,to:2},{from:1,to:3},{from:2,to:4},{from:3,to:4}]};
 const before=JSON.stringify(model);
 assert.deepEqual(graphSelection(model,[4],'upstream'),[4,2,1,3]);
 assert.deepEqual(graphSelection(model,[1],'downstream'),[4,2,1,3]);
 assert.deepEqual(graphSelection(model,[2],'adjacent'),[4,2,1]);
 assert.deepEqual(graphSelection(model,[2],'connected'),[4,2,1,3]);
 assert.deepEqual(graphSelection(model,[9],'connected'),[9]);
 assert.deepEqual(graphSelection(model,[4,9],'upstream'),[4,2,1,3,9]);
 assert.equal(JSON.stringify(model),before);
 const cycle=structuredClone(model);cycle.cables.push({from:4,to:1});
 assert.deepEqual(graphSelection(cycle,[1],'downstream'),[4,2,1,3]);
 for(const bad of [[],[1,1],[100],null,Array(257).fill(1)])assert.equal(graphSelection(model,bad,'upstream'),null);
 assert.equal(graphSelection(model,[1],'invalid'),null);
 assert.equal(graphSelection({...model,nodes:null},[1],'upstream'),null);
 assert.equal(graphSelection({...model,nodes:Array(257).fill({id:1})},[1],'upstream'),null);
 assert.equal(graphSelection({...model,cables:null},[1],'upstream'),null);
 assert.equal(graphSelection({...model,cables:Array(1025).fill({from:1,to:2})},[1],'upstream'),null);
 assert.equal(graphSelection({...model,nodes:[{id:1},{id:1}]},[1],'upstream'),null);
 for(const cable of [{from:100,to:1},{from:1,to:100}])assert.equal(graphSelection({...model,cables:[cable]},[1],'upstream'),null);
});

test('matching module type selection supports explicit replace and extend',()=>{
 const model={nodes:[{id:3,code:1},{id:1,code:2},{id:2,code:1},{id:9,code:3}]};
 assert.deepEqual(kindSelection(model,1,[1],false),[3,2]);
 assert.deepEqual(kindSelection(model,1,[1],true),[3,1,2]);
 assert.deepEqual(kindSelection(model,2,[],true),[1]);
 assert.equal(kindSelection(model,10,[],false),null);
 for(const code of [-1,1.5])assert.equal(kindSelection(model,code,[],false),null);
 assert.equal(kindSelection(model,1,[],'extend'),null);
 for(const seeds of [null,[100],[1,1],Array(257).fill(1)])assert.equal(kindSelection(model,1,seeds,true),null);
 for(const nodes of [null,Array(257).fill({id:1}),[{id:1,code:1},{id:1,code:2}]])assert.equal(kindSelection({nodes},1,[],false),null);
});

import {alignAnchors,distributeAnchors,snapTranslation,keyboardMovementStep,previewDagLayout} from '../public/rack-layout.js';
test('layout alignment preserves authored routing and rejects invalid or collapsed selection',()=>{
 const model={nodes:[{id:3,x:60,y:101},{id:1,x:0,y:300},{id:2,x:8192,y:8192},{id:4,x:121,y:64}],cables:[{from:3,to:1}]};
 const original=JSON.stringify(model),pick=[3,1,4];
 assert.deepEqual(alignAnchors(model,pick,'x','low'),[{id:3,x:0,y:101},{id:1,x:0,y:300},{id:4,x:0,y:64}]);
 assert.deepEqual(alignAnchors(model,[3,4],'x','mid'),[{id:3,x:91,y:101},{id:4,x:91,y:64}]);
 assert.deepEqual(alignAnchors(model,[1,2],'y','high'),[{id:1,x:0,y:8192},{id:2,x:8192,y:8192}]);
 assert.equal(JSON.stringify(model),original);
 assert.equal(alignAnchors(model,pick,'z','low'),null);assert.equal(alignAnchors(model,pick,'x','bad'),null);
 for(const ids of [null,[],[1],[1,1],[1,100],Array(257).fill(1)])assert.equal(alignAnchors(model,ids,'x','low'),null);
 for(const nodes of [null,Array(257).fill({id:1}),[{id:1,x:0,y:1},{id:1,x:0,y:1}],[{id:1,x:0,y:1},{id:3,x:-1,y:1}],[{id:1,x:0,y:1},{id:3,x:0,y:8193}],[{id:1,x:0,y:1},{id:3,x:0,y:1.5}]])assert.equal(alignAnchors({...model,nodes},[1,3],'x','low'),null);
 assert.equal(alignAnchors({...model,groups:[{collapsed:true,nodes:[1,2]}]},pick,'x','low'),null);
 assert.ok(alignAnchors({...model,groups:[{collapsed:false,nodes:[1,2]},{collapsed:true,nodes:[2]}]},pick,'x','low'));
});

test('anchor distribution is deterministic for ties and preserves endpoints and other axis',()=>{
 const model={nodes:[{id:9,x:10,y:5},{id:1,x:10,y:200},{id:4,x:31,y:30},{id:2,x:8192,y:12},{id:8,x:100,y:0}]};
 const before=JSON.stringify(model);
 assert.deepEqual(distributeAnchors(model,[1,9,4],'x'),[{id:9,x:21,y:5},{id:1,x:10,y:200},{id:4,x:31,y:30}]);
 assert.deepEqual(distributeAnchors(model,[2,4,1,9],'x'),[{id:9,x:2737,y:5},{id:1,x:10,y:200},{id:4,x:5465,y:30},{id:2,x:8192,y:12}]);
 assert.deepEqual(distributeAnchors(model,[1,9,4],'y'),[{id:9,x:10,y:5},{id:1,x:10,y:200},{id:4,x:31,y:103}]);
 assert.equal(JSON.stringify(model),before);
 assert.equal(distributeAnchors(model,[1,9],'x'),null);assert.equal(distributeAnchors(model,[1,9,4],'z'),null);
 assert.equal(distributeAnchors({nodes:model.nodes.map(n=>({...n,x:10}))},[1,9,4],'x'),null);
});

test('optional movement snap uses rigid symmetric translation and fine keyboard override',()=>{
 assert.deepEqual(snapTranslation(9,-9,true),[0,0]);
 assert.deepEqual(snapTranslation(10,-10,true),[20,-20]);
 assert.deepEqual(snapTranslation(-31,31,true),[-40,40]);
 assert.deepEqual(snapTranslation(12.5,-12.5,false),[12.5,-12.5]);
 assert.equal(snapTranslation(NaN,0,true),null);assert.equal(snapTranslation(0,Infinity,true),null);assert.equal(snapTranslation(0,0,'enabled'),null);
 assert.equal(keyboardMovementStep(false,false),10);assert.equal(keyboardMovementStep(false,true),20);assert.equal(keyboardMovementStep(true,true),1);
});

test('DAG layout preview is dimension aware, bounded, detached, and rejects cycles',()=>{
 const model={nodes:[{id:4,x:400,y:100},{id:2,x:20,y:10},{id:1,x:100,y:200},{id:3,x:50,y:250}],cables:[{from:1,to:2},{from:1,to:3},{from:2,to:4},{from:3,to:4}]};
 const ids=[1,2,3,4],sizes=[{id:1,width:100,height:80},{id:2,width:110,height:40},{id:3,width:90,height:100},{id:4,width:150,height:60}],before=JSON.stringify(model);
 assert.deepEqual(previewDagLayout(model,ids,sizes,[]),[{id:4,x:270,y:10},{id:2,x:140,y:10},{id:1,x:20,y:10},{id:3,x:140,y:70}]);
 assert.deepEqual(previewDagLayout(model,ids,sizes,[{x:0,y:0,width:500,height:500}]),[{id:4,x:770,y:0},{id:2,x:640,y:0},{id:1,x:520,y:0},{id:3,x:640,y:60}]);
 assert.equal(previewDagLayout(model,ids,sizes,[{x:0,y:0,width:8192,height:8192}]),null);
 assert.equal(JSON.stringify(model),before);
 assert.equal(previewDagLayout({...model,cables:[...model.cables,{from:4,to:1}]},ids,sizes,[]),null);
 assert.ok(previewDagLayout({...model,cables:[...model.cables,{from:1,to:9}]},ids,sizes,[]));
 assert.ok(previewDagLayout({...model,cables:[]},ids,sizes,[{x:0,y:0,width:8192,height:200}]));
 for(const s of [null,[],sizes.map(n=>({...n,id:1})),sizes.map(n=>({...n,width:8192})),sizes.map(n=>({...n,height:8192})),sizes.map(n=>({...n,width:0})),sizes.map(n=>({...n,height:1.5})),sizes.map(n=>n.id===1?{...n,id:8}:n)])assert.equal(previewDagLayout(model,ids,s,[]),null);
 for(const o of [null,[null],[{x:-1,y:0,width:1,height:1}],[{x:1,y:-1,width:1,height:1}],[{x:1,y:0,width:0,height:1}],[{x:1,y:0,width:1,height:0}],Array(257).fill({x:0,y:0,width:1,height:1})])assert.equal(previewDagLayout(model,ids,sizes,o),null);
 assert.equal(previewDagLayout({...model,cables:null},ids,sizes,[]),null);assert.equal(previewDagLayout({...model,cables:Array(1025).fill({from:1,to:2})},ids,sizes,[]),null);
 assert.equal(previewDagLayout(model,[1],sizes,[]),null);
});

import {minimapTransform,minimapPoint,centeredScroll} from '../public/rack-minimap.js';
test('minimap geometry is letterboxed, zoom independent, and bounded',()=>{
 const t=minimapTransform(1000,500,200,160);assert.deepEqual(t,{scale:.2,ox:0,oy:30,sceneWidth:1000,sceneHeight:500});
 assert.deepEqual(minimapPoint(t,100,80),[500,250]);assert.deepEqual(minimapPoint(t,-10,0),[0,0]);assert.deepEqual(minimapPoint(t,250,200),[1000,500]);
 assert.deepEqual(centeredScroll(t,100,80,2,400,300),[800,350]);assert.deepEqual(centeredScroll(t,200,130,2,400,300),[1600,700]);assert.deepEqual(centeredScroll(t,0,30,1,400,300),[0,0]);
 assert.deepEqual(centeredScroll(t,100,80,.25,400,300),[0,0]);
 assert.equal(minimapTransform(0,1,1,1),null);assert.equal(minimapTransform(Infinity,1,1,1),null);
 assert.equal(minimapPoint(null,0,0),null);assert.equal(minimapPoint(t,NaN,0),null);assert.equal(minimapPoint(t,0,Infinity),null);
 assert.equal(centeredScroll(null,1,1,1,1,1),null);assert.equal(centeredScroll(t,1,1,0,1,1),null);assert.equal(centeredScroll(t,1,1,1,Infinity,1),null);
});

import {cableTable,cableKey,CABLE_PAGE_SIZE,bulkCableMetadata,bulkCableGain,bulkCableRemoval} from '../public/cable-table.js';
test('cable table matches names and labels with stable keys and bounded pages',()=>{
 const catalog=[{code:1,name:'Signal source'},{code:2,name:'Gain stage'}];
 const model={nodes:[{id:1,code:1},...Array.from({length:35},(_,i)=>({id:i+2,code:2}))],cables:Array.from({length:35},(_,i)=>({from:1,out:0,to:i+2,in:0,...(i===30?{label:'Blue pulse'}:{})}))};
 const before=JSON.stringify(model),all=cableTable(model,catalog);
 assert.equal(all.total,35);assert.equal(all.rows.length,CABLE_PAGE_SIZE);assert.equal(all.pages,2);
 const last=cableTable(model,catalog,'',999);assert.equal(last.page,1);assert.equal(last.rows.length,11);assert.equal(cableTable(model,catalog,'',-1).page,0);
 const filter=cableTable(model,catalog,'  BLUE stage ');assert.equal(filter.total,1);assert.equal(filter.rows[0].key,'1:0:32:0');assert.equal(cableKey(model.cables[30]),filter.rows[0].key);
 assert.equal(cableTable(model,catalog,'not found').total,0);assert.equal(cableTable(model,catalog,'not found').pages,1);
 assert.equal(JSON.stringify(model),before);
 for(const nodes of [null,Array(257).fill({id:1}),[{id:1},{id:1}]])assert.equal(cableTable({...model,nodes},catalog),null);
 for(const cables of [null,Array(1025).fill(model.cables[0]),[model.cables[0],model.cables[0]], [{...model.cables[0],from:100}],[{...model.cables[0],to:100}]])assert.equal(cableTable({...model,cables},catalog),null);
 assert.equal(cableTable(model,null),null);assert.equal(cableTable(model,catalog,null),null);assert.equal(cableTable(model,catalog,'x'.repeat(257)),null);assert.equal(cableTable(model,catalog,'',1.5),null);
 assert.equal(cableTable(model,[catalog[0]]),null);assert.equal(cableTable(model,[catalog[1]]),null);
});

test('bulk cable metadata is atomic, preserves gain and routing, and supports explicit clearing',()=>{
 const model={cables:[{from:1,out:0,to:2,in:0,gain:-.5,color:'amber'},{from:1,out:0,to:2,in:1,gain:0,label:'Original'},{from:1,out:0,to:3,in:1,gain:1}]};
 const keys=model.cables.map(cableKey),before=JSON.stringify(model),chosen=keys.slice(0,2);
 const changed=bulkCableMetadata(model,chosen,{color:'mint',label:'Stereo'});
 assert.deepEqual(changed.map(c=>[c.gain,c.color,c.label]),[[-.5,'mint','Stereo'],[0,'mint','Stereo'],[1,undefined,undefined]]);
 assert.deepEqual(changed.map(cableKey),keys);assert.equal(JSON.stringify(model),before);
 assert.deepEqual(bulkCableMetadata({cables:changed},chosen,{color:'auto',label:''}).map(c=>[c.gain,c.color,c.label]),[[-.5,undefined,undefined],[0,undefined,undefined],[1,undefined,undefined]]);
 assert.equal(bulkCableMetadata(model,[keys[0]],{label:'Other'})[0].color,'amber');
 assert.equal(bulkCableMetadata(model,[keys[1]],{color:'sky'})[1].label,'Original');
 for(const bad of [null,[],[keys[0],keys[0]],['missing'],Array(1025).fill(keys[0])])assert.equal(bulkCableMetadata(model,bad,{label:'a'}),null);
 for(const cables of [null,Array(1025).fill(model.cables[0]),[model.cables[0],model.cables[0]]])assert.equal(bulkCableMetadata({cables},[keys[0]],{label:'a'}),null);
 for(const edits of [null,[],1,{}, {foo:1},{label:3},{label:'x'.repeat(65)},{color:1},{color:'unknown'}])assert.equal(bulkCableMetadata(model,chosen,edits),null);
});

test('bulk cable gain scales signed values exactly with atomic bound and canonical zero',()=>{
 const model={cables:[{from:1,out:0,to:2,in:0,gain:-.5,color:'mint'},{from:1,out:0,to:2,in:1,gain:0,label:'R'},{from:1,out:0,to:3,in:0},{from:1,out:0,to:4,in:0,gain:1.5}]};
 const keys=model.cables.map(cableKey),before=JSON.stringify(model);
 const after=bulkCableGain(model,keys.slice(0,3),-2);
 assert.deepEqual(after.map(c=>c.gain),[1,0,-2,1.5]);assert.deepEqual(after.map(cableKey),keys);assert.equal(after[0].color,'mint');assert.equal(after[1].label,'R');assert.equal(JSON.stringify(model),before);
 assert.equal(bulkCableGain(model,keys,2),null);assert.equal(bulkCableGain(model,[],1),null);
 for(const factor of [NaN,Infinity,'1',2.001,-3])assert.equal(bulkCableGain(model,[keys[0]],factor),null);
 assert.equal(bulkCableGain({cables:[{...model.cables[0],gain:Infinity}]},[keys[0]],1),null);
});

test('bulk cable removal preserves unrelated edges and rejects stale identities',()=>{
 const model={cables:[{from:1,out:0,to:2,in:0},{from:1,out:0,to:2,in:1,gain:-.5},{from:2,out:0,to:3,in:0,label:'Other'}]},before=JSON.stringify(model);
 const keys=model.cables.map(cableKey);assert.deepEqual(bulkCableRemoval(model,[keys[1],keys[0]]),[model.cables[2]]);
 assert.deepEqual(bulkCableRemoval(model,keys),[]);assert.equal(bulkCableRemoval(model,[keys[0],'invalid']),null);assert.equal(bulkCableRemoval(model,[]),null);assert.equal(JSON.stringify(model),before);
});

test('preset rename preserves immutable patch, favorites, tags, and recent references',()=>{
 const model={next:1,nodes:[],cables:[],macros:Array.from({length:4},()=>({value:0,mappings:[]})),automation:[]},validate=()=>{};
 let library=savePreset(newLibrary(),model,{name:'Alpha',tags:['utility']});library=savePreset(library,model,{name:'Beta',tags:[]});
 library=toggleFavorite(library,'Alpha');library=markRecent(markRecent(library,'Beta'),'Alpha');const before=JSON.stringify(library);
 const change=renamePreset(library,'Alpha','New name',[],validate);
 assert.equal(change.entries[0].metadata.name,'New name');assert.deepEqual(change.entries[0].metadata.tags,['utility']);assert.equal(change.entries[0].favorite,true);
 assert.deepEqual(change.recent,['New name','Beta']);assert.deepEqual(JSON.parse(change.entries[0].file).patch,JSON.parse(library.entries[0].file).patch);assert.equal(JSON.stringify(library),before);
 assert.equal(renamePreset(library,'Alpha','Alpha',[],validate),library);
 assert.equal(renamePreset(library,'Alpha','ALPHA',[],validate).entries[0].metadata.name,'ALPHA');
 assert.throws(()=>renamePreset(library,'Alpha','beta',[],validate),/unique/);
 assert.throws(()=>renamePreset(library,'Missing','New',[],validate),/no longer exists/);
 assert.throws(()=>renamePreset(library,'Alpha','',[],validate));assert.throws(()=>renamePreset(library,'Alpha','Good',[],()=>{throw Error('Invalid');}));
});

test('preset replacement preserves identity and stale independent library writers are rejected',()=>{
 const model={next:1,nodes:[],cables:[],macros:Array.from({length:4},()=>({value:0,mappings:[]})),automation:[]},validate=()=>{};
 let library=savePreset(newLibrary(),model,{name:'Alpha',tags:['old']});library=toggleFavorite(library,'Alpha');library=markRecent(library,'Alpha');
 const replacement=replacePreset(library,'Alpha',model,['new'],[],validate);
 assert.equal(replacement.entries[0].metadata.name,'Alpha');assert.deepEqual(replacement.entries[0].metadata.tags,['new']);assert.equal(replacement.entries[0].favorite,true);assert.deepEqual(replacement.recent,['Alpha']);assert.deepEqual(library.entries[0].metadata.tags,['old']);
 assert.throws(()=>replacePreset(library,'Missing',model,[],[],validate),/no longer exists/);
 assert.throws(()=>replacePreset(library,'Alpha',model,[],[],()=>{throw Error('Invalid');}));
 let raw=null,previousRaw=null;const storage={getItem:key=>key===LIBRARY_KEY?raw:previousRaw,setItem:(key,value)=>{if(key===LIBRARY_KEY)raw=value;else previousRaw=value;}};
 const observed=writeLibraryChecked(storage,null,library);assert.equal(observed,raw);
 const current=writeLibraryChecked(storage,observed,replacement);assert.equal(current,raw);assert.notEqual(observed,current);
 assert.throws(()=>writeLibraryChecked(storage,observed,library),/another tab/);assert.equal(raw,current);
 const faulty={getItem:()=>current,setItem:()=>{throw Error('quota');}};assert.throws(()=>writeLibraryChecked(faulty,current,library),/quota/);
});

test('preset retag normalizes filters and preserves portable identity and content',()=>{
 const model={next:1,nodes:[],cables:[],macros:Array.from({length:4},()=>({value:0,mappings:[]})),automation:[]},validate=()=>{};
 let library=savePreset(newLibrary(),model,{name:'Alpha',tags:['old']});library=markRecent(toggleFavorite(library,'Alpha'),'Alpha');
 const result=retagPreset(library,'Alpha',['  CV ','cv','MODULATION'],[],validate);
 assert.deepEqual(result.entries[0].metadata.tags,['cv','modulation']);assert.equal(result.entries[0].favorite,true);assert.deepEqual(result.recent,['Alpha']);
 assert.deepEqual(searchPresets(result,'','cv'),result.entries);assert.deepEqual(searchPresets(result,'','old'),[]);
 assert.deepEqual(JSON.parse(result.entries[0].file).patch,JSON.parse(library.entries[0].file).patch);assert.deepEqual(library.entries[0].metadata.tags,['old']);
 assert.throws(()=>retagPreset(library,'Not here',[],[],validate));assert.throws(()=>retagPreset(library,'Alpha',[],[],()=>{throw Error('Invalid');}));
});

test('preset duplicate preserves authored content but begins unfavorited and unrecent',()=>{
 const model={next:1,nodes:[],cables:[],macros:Array.from({length:4},()=>({value:0,mappings:[]})),automation:[]},validate=()=>{};
 let library=savePreset(newLibrary(),model,{name:'Alpha',tags:['utility']});library=markRecent(toggleFavorite(library,'Alpha'),'Alpha');
 const result=duplicatePreset(library,'Alpha','Beta',[],validate);
 assert.equal(result.entries.length,2);assert.deepEqual(result.entries[1].metadata,{name:'Beta',tags:['utility']});assert.equal(result.entries[1].favorite,false);assert.deepEqual(result.recent,['Alpha']);
 assert.deepEqual(JSON.parse(result.entries[1].file).patch,JSON.parse(library.entries[0].file).patch);assert.equal(library.entries.length,1);
 assert.throws(()=>duplicatePreset(library,'Alpha','alpha',[],validate),/unique/);assert.throws(()=>duplicatePreset(library,'Missing','Beta',[],validate));
 let full=library;for(let i=0;i<63;i++)full=savePreset(full,model,{name:'N'+i,tags:[]});assert.throws(()=>duplicatePreset(full,'Alpha','Beta',[],validate),/unique/);
});

import {comparePresets} from '../public/preset-compare.js';
test('preset comparison uses explicit authored stable identities and does not mutate entries',()=>{
 const catalog=[{code:0,name:'Constant control',inputs:0,outputs:1},{code:1,name:'Gain / mute',inputs:1,outputs:1}],validate=()=>{};
 const base={next:6,nodes:[{id:1,code:0,x:0,y:0},{id:2,code:1,x:50,y:50},{id:3,code:1,x:20,y:20},{id:4,code:1,x:0,y:50}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:0,to:3,in:0},{from:1,out:0,to:4,in:0}],macros:Array.from({length:4},()=>({value:0,mappings:[]})),automation:[]};
 const other=structuredClone(base);other.nodes=other.nodes.filter(n=>n.id!==4);other.nodes[1].x=80;other.nodes.push({id:5,code:1,x:100,y:100});other.cables=other.cables.filter(c=>c.to!==4);other.cables[0].gain=.25;other.cables.push({from:1,out:0,to:5,in:0});other.macros[0].value=.5;
 let library=savePreset(newLibrary(),base,{name:'One',tags:['before']});library=savePreset(library,other,{name:'Two',tags:['after']});
 const before=JSON.stringify(library);
 const result=comparePresets(library,'One','Two',catalog,validate);
 assert.deepEqual(result,{nodes:{added:[5],removed:[4],changed:[2]},cables:{added:['1:0:5:0'],removed:['1:0:4:0'],changed:['1:0:2:0']},metadataChanged:true,sections:['macros']});
 assert.deepEqual(comparePresets(library,'One','One',catalog,validate),{nodes:{added:[],removed:[],changed:[]},cables:{added:[],removed:[],changed:[]},metadataChanged:false,sections:[]});
 assert.equal(JSON.stringify(library),before);assert.throws(()=>comparePresets(library,'One','Missing',catalog,validate));
 assert.throws(()=>comparePresets(library,'Missing','One',catalog,validate));assert.throws(()=>comparePresets(library,'One','Two',catalog,()=>{throw Error('Invalid');}));
});

test('selected preset export preserves only selected portable entries and recent references',()=>{
 const model={next:1,nodes:[],cables:[],macros:Array.from({length:4},()=>({value:0,mappings:[]})),automation:[]},validate=()=>{};
 let library=newLibrary();for(const name of ['One','Two','Three'])library=savePreset(library,model,{name,tags:['local']});
 library=markRecent(markRecent(toggleFavorite(library,'Two'),'Two'),'One');
 const before=JSON.stringify(library),text=exportSelectedPresets(library,['Three','Two']);assert.deepEqual(JSON.parse(text).recent,['Two']);const result=mergePresetBundle(newLibrary(),text,[],validate);
 assert.deepEqual(result.entries.map(e=>e.metadata.name),['Two','Three']);assert.equal(result.entries[0].favorite,true);assert.deepEqual(result.recent,['Two']);
 assert.equal(JSON.stringify(library),before);
 for(const bad of [null,[],['Two','Two'],['Missing'],Array(65).fill('Two')])assert.throws(()=>exportSelectedPresets(library,bad));
});

test('preset import review classifies duplicates conflicts and capacity without mutating local data',()=>{
 const model={next:1,nodes:[],cables:[],macros:Array.from({length:4},()=>({value:0,mappings:[]})),automation:[]},validate=()=>{};
 let local=savePreset(newLibrary(),model,{name:'One',tags:[]});local=savePreset(local,model,{name:'Same',tags:[]});
 let incoming=savePreset(newLibrary(),model,{name:'One',tags:['different']});incoming=savePreset(incoming,model,{name:'Same',tags:[]});incoming=savePreset(incoming,model,{name:'New',tags:[]});
 const before=JSON.stringify(local),review=reviewPresetBundle(local,exportPresetBundle(incoming),[],validate);
 assert.deepEqual(review.rows,[{name:'One',status:'conflict'},{name:'Same',status:'duplicate'},{name:'New',status:'new'}]);assert.equal(review.candidate,null);assert.equal(review.capacityExceeded,false);assert.equal(JSON.stringify(local),before);
 const safe=reviewPresetBundle(local,exportSelectedPresets(incoming,['Same','New']),[],validate);assert.equal(safe.candidate.entries.length,3);assert.equal(safe.capacityExceeded,false);
 let full=local;for(let i=0;i<62;i++)full=savePreset(full,model,{name:'N'+i,tags:[]});const tooMany=reviewPresetBundle(full,exportSelectedPresets(incoming,['New']),[],validate);assert.equal(tooMany.capacityExceeded,true);assert.equal(tooMany.candidate,null);
});

test('preset conflict resolution keeps or uniquely renames each incoming identity atomically',()=>{
 const model={next:1,nodes:[],cables:[],macros:Array.from({length:4},()=>({value:0,mappings:[]})),automation:[]},validate=()=>{};
 let local=newLibrary(),incoming=newLibrary();for(const name of ['One','Two']){local=savePreset(local,model,{name,tags:['local']});incoming=savePreset(incoming,model,{name,tags:['incoming']});}
 incoming=savePreset(incoming,model,{name:'Three',tags:[]});incoming=markRecent(markRecent(toggleFavorite(incoming,'Two'),'One'),'Two');
 const raw=exportPresetBundle(incoming),before=JSON.stringify(local),choices=[{name:'One',action:'keep'},{name:'Two',action:'rename',replacement:'Two import'}];
 let result;assert.doesNotThrow(()=>{result=resolvePresetBundle(local,raw,choices,[],validate);});
 assert.deepEqual(result.entries.map(e=>e.metadata.name),['One','Two','Two import','Three']);assert.deepEqual(result.entries[0].metadata.tags,['local']);assert.equal(result.entries[2].favorite,true);assert.deepEqual(result.recent,['Two import']);assert.equal(JSON.stringify(local),before);
 for(const bad of [null,[],[choices[0],choices[0]],[choices[0],{name:'Missing',action:'keep'}],[choices[0],{name:'Two',action:'other'}],[choices[0],{name:'Two',action:'rename'}],[choices[0],{name:'Two',action:'rename',replacement:'three'}]])assert.throws(()=>resolvePresetBundle(local,raw,bad,[],validate));
 assert.throws(()=>resolvePresetBundle(local,raw,[{name:'One',action:'rename',replacement:'New'},{name:'Two',action:'rename',replacement:'new'}],[],validate),/conflict/);
 let full=local;for(let i=0;i<60;i++)full=savePreset(full,model,{name:'N'+i,tags:[]});full=savePreset(full,model,{name:'Last',tags:[]});assert.throws(()=>resolvePresetBundle(full,raw,choices,[],validate),/capacity/);
});

test('previous preset library recovery is bounded, checked, and explicit for unreadable current data',()=>{
 const model={next:1,nodes:[],cables:[],macros:Array.from({length:4},()=>({value:0,mappings:[]})),automation:[]},validate=()=>{},values=new Map();
 let failKey;const storage={getItem:k=>values.get(k)??null,setItem:(k,v)=>{if(k===failKey)throw Error('quota');values.set(k,v);}};
 assert.throws(()=>reviewPreviousPresetLibrary(storage,[],validate),/No previous/);
 const a=savePreset(newLibrary(),model,{name:'First',tags:[]}),b=savePreset(a,model,{name:'Second',tags:[]});
 const ar=writeLibraryChecked(storage,null,a),br=writeLibraryChecked(storage,ar,b);
 assert.equal(storage.getItem(LIBRARY_PREVIOUS_KEY),ar);assert.equal(storage.getItem(LIBRARY_KEY),br);
 const review=reviewPreviousPresetLibrary(storage,[],validate);assert.equal(review.currentReadable,true);assert.equal(review.library.entries.length,1);
 const restored=restorePreviousPresetLibrary(storage,review,[],validate);assert.equal(restored.raw,ar);assert.equal(storage.getItem(LIBRARY_PREVIOUS_KEY),br);
 assert.throws(()=>restorePreviousPresetLibrary(storage,review,[],validate),/changed/);
 values.set(LIBRARY_KEY,'bad JSON');const broken=reviewPreviousPresetLibrary(storage,[],validate);assert.equal(broken.currentReadable,false);
 assert.throws(()=>restorePreviousPresetLibrary(storage,broken,[],validate),/explicitly/);assert.equal(storage.getItem(LIBRARY_KEY),'bad JSON');
 assert.equal(restorePreviousPresetLibrary(storage,broken,[],validate,true).raw,br);assert.equal(storage.getItem(LIBRARY_PREVIOUS_KEY),br);
 failKey=LIBRARY_PREVIOUS_KEY;assert.throws(()=>writeLibraryChecked(storage,br,a),/quota/);assert.equal(storage.getItem(LIBRARY_KEY),br);
 failKey=LIBRARY_KEY;assert.throws(()=>writeLibraryChecked(storage,br,a),/quota/);assert.equal(storage.getItem(LIBRARY_KEY),br);
});

import {macroMappingRows,editMapping} from '../public/macros.js';
test('macro mapping overview groups stable targets and rejects duplicated ownership',()=>{
 const modules=[{code:0,name:'Gain / mute'},{code:1,name:'Sine oscillator'}],model={nodes:[{id:1,code:0},{id:2,code:1}],macros:Array.from({length:4},()=>({value:.5,mappings:[]}))};
 model.macros[0].mappings=[{id:1,parameter:2,from:0,to:1}];model.macros[2].mappings=[{id:2,parameter:0,from:220,to:440,curve:'ease-in',invert:true}];
 const before=JSON.stringify(model),rows=macroMappingRows(model,modules);
 assert.deepEqual(rows.map(r=>[r.slot,r.id,r.parameter,r.label,r.value]),[[0,1,2,'Gain',.5],[2,2,0,'Frequency',275]]);
 assert.equal(rows[1].invert,true);assert.equal(rows[1].curve,'ease-in');assert.equal(JSON.stringify(model),before);
 const duplicate=structuredClone(model);duplicate.macros[1].mappings=[{...model.macros[0].mappings[0]}];assert.equal(macroMappingRows(duplicate,modules),null);
 assert.equal(macroMappingRows({...model,macros:[]},modules),null);
 const invalid=structuredClone(model);invalid.macros[0].mappings=null;assert.equal(macroMappingRows(invalid,modules),null);invalid.macros[0].mappings=Array(65).fill(model.macros[0].mappings[0]);assert.equal(macroMappingRows(invalid,modules),null);
 invalid.macros[0].mappings=[{id:99,parameter:1,from:0,to:1}];assert.equal(macroMappingRows(invalid,modules),null);
});

test('subgraph version two optionally copies internal macro targets without media or macro values',()=>{
 const modules=[{code:0,name:'Sine oscillator',inputs:2,outputs:1},{code:1,name:'Gain / mute',inputs:1,outputs:1}];
 const model={next:3,nodes:[{id:1,code:0,x:0,y:0,hz:220},{id:2,code:1,x:20,y:30}],cables:[{from:1,out:0,to:2,in:0}],macros:Array.from({length:4},()=>({value:.5,mappings:[]})),automation:[]};
 model.macros[0].mappings=[{id:1,parameter:0,from:220,to:440}];model.macros[1].mappings=[{id:2,parameter:2,from:0,to:1}];
 const before=JSON.stringify(model),fragment=extractSubgraph(model,[1],false,true),text=encodeSubgraph(fragment),doc=JSON.parse(text);
 assert.equal(doc.version,2);assert.deepEqual(doc.fragment.macroMappings,[{id:1,parameter:0,from:220,to:440,slot:0}]);assert.equal(Object.hasOwn(doc.fragment,'macros'),false);
 const accepted=decodeSubgraph(text,modules,()=>{});assert.deepEqual(accepted.macroMappings,fragment.macroMappings);assert.equal(JSON.stringify(model),before);
 const old=encodeSubgraph(extractSubgraph(model,[1]));assert.equal(JSON.parse(old).version,1);assert.equal(Object.hasOwn(decodeSubgraph(old,modules,()=>{}),'macroMappings'),false);
 for(const bad of [null,[{...fragment.macroMappings[0],slot:4}],[{...fragment.macroMappings[0],id:2}],[{...fragment.macroMappings[0],from:0}],[fragment.macroMappings[0],fragment.macroMappings[0]]]){
  const invalid=structuredClone(doc);invalid.fragment.macroMappings=bad;assert.throws(()=>decodeSubgraph(JSON.stringify(invalid),modules,()=>{}));
 }
 assert.equal(appendSubgraph(model,accepted,modules,()=>{}),null);assert.equal(JSON.stringify(model),before);
});

test('macro-bearing subgraph paste requires an explicit policy and preserves fresh ownership atomically',()=>{
 const modules=[{code:0,name:'Sine oscillator',inputs:2,outputs:1},{code:1,name:'Gain / mute',inputs:1,outputs:1}],validate=()=>{};
 const original={next:3,nodes:[{id:1,code:0,x:0,y:0,hz:220},{id:2,code:1,x:250,y:0}],cables:[{from:1,out:0,to:2,in:0}],macros:Array.from({length:4},()=>({value:.75,mappings:[]})),automation:[]};
 original.macros[0].mappings=[{id:1,parameter:0,from:220,to:440}];
 const fragment=extractSubgraph(original,[1],false,true),before=JSON.stringify(original);
 assert.equal(appendSubgraph(original,fragment,modules,validate),null);
 assert.equal(appendSubgraph(original,fragment,modules,validate,{macroPolicy:'preserve'}),null);
 assert.equal(appendSubgraph(original,fragment,modules,validate,{macroPolicy:'preserve',addMapping:()=>false}),null);assert.equal(JSON.stringify(original),before);
 const preserved=structuredClone(original);assert.deepEqual(appendSubgraph(preserved,fragment,modules,validate,{macroPolicy:'preserve',addMapping}),[3]);
 assert.deepEqual(preserved.macros[0].mappings.map(m=>m.id),[1,3]);assert.equal(preserved.macros[0].value,.75);assert.equal(preserved.nodes[2].hz,220);
 const omitted=structuredClone(original);assert.deepEqual(appendSubgraph(omitted,fragment,modules,validate,{macroPolicy:'omit'}),[3]);assert.deepEqual(omitted.macros[0].mappings.map(m=>m.id),[1]);
 const invalid=structuredClone(fragment);invalid.macroMappings[0].slot=4;assert.equal(appendSubgraph(original,invalid,modules,validate,{macroPolicy:'preserve',addMapping}),null);
 invalid.macroMappings[0].slot=0;invalid.macroMappings[0].id=99;assert.equal(appendSubgraph(original,invalid,modules,validate,{macroPolicy:'preserve',addMapping}),null);
 assert.equal(appendSubgraph(original,fragment,modules,()=>{throw Error('reject');},{macroPolicy:'preserve',addMapping}),null);assert.equal(JSON.stringify(original),before);
});

test('macro mapping edit preserves owner and validates both endpoints before changing a row',()=>{
 const modules=[{code:0,name:'Gain / mute'}],model={nodes:[{id:1,code:0,controls:{2:.75}}],macros:Array.from({length:4},()=>({value:.5,mappings:[]}))};
 assert.ok(addMapping(model,modules,0,{id:1,parameter:2,from:0,to:1}));const before=JSON.stringify(model);
 for(const replacement of [null,{from:-1,to:1},{from:0,to:3},{from:0,to:NaN},{from:0,to:1,curve:'bogus'},{from:0,to:1,invert:1}])assert.equal(editMapping(model,modules,0,1,2,replacement),false);
 assert.equal(editMapping(model,modules,1,1,2,{from:0,to:1}),false);assert.equal(editMapping(model,modules,9,1,2,{from:0,to:1}),false);assert.equal(JSON.stringify(model),before);
 assert.ok(editMapping(model,modules,0,1,2,{from:1,to:2,curve:'ease-in',invert:true}));assert.equal(model.nodes[0].controls[2],.75);assert.equal(model.macros[0].value,.5);
 assert.deepEqual(applyMacro(model,modules,0,.5),[{id:1,parameter:2,value:1.25}]);assert.equal(model.nodes[0].controls[2],1.25);
 assert.ok(editMapping(model,modules,0,1,2,{from:0,to:1}));assert.equal(Object.hasOwn(model.macros[0].mappings[0],'curve'),false);
});

import {transformPoints,duplicatePoints} from '../public/automation.js';
test('automation time transform quantizes in one lane and rejects any collision atomically',()=>{
 const model={macros:Array.from({length:4},()=>({value:0,mappings:[]})),automation:[{slot:0,seconds:1,value:.2},{slot:1,seconds:1,value:.8},{slot:0,seconds:2,value:.4},{slot:0,seconds:5,value:1}]};
 const before=JSON.stringify(model);
 for(const keys of [null,[],['0:1','0:1'],['0:1','1:1'],['missing'],Array(129).fill('0:1')])assert.equal(transformPoints(model,keys,1,0),null);
 for(const scale of [NaN,0,17])assert.equal(transformPoints(model,['0:1'],scale,0),null);
 assert.equal(transformPoints(model,['0:1'],1,Infinity),null);assert.equal(transformPoints(model,['0:1'],1,601),null);
 assert.equal(transformPoints(model,['0:1','0:2'],1,3),null);assert.equal(transformPoints(model,['0:1'],1,-2),null);assert.equal(JSON.stringify(model),before);
 assert.deepEqual(transformPoints(model,['0:1'],1,0),['0:1']);assert.equal(JSON.stringify(model),before);
 assert.deepEqual(transformPoints(model,['0:1','0:2'],2,.1234567),['0:1.123457','0:3.123457']);
 assert.deepEqual(model.automation.map(p=>[p.slot,p.seconds,p.value]),[[1,1,.8],[0,1.123457,.2],[0,3.123457,.4],[0,5,1]]);
 assert.deepEqual(compileAutomation(model,[],48000).map(e=>e.frame),[48000,53926,149926,240000]);
});

test('automation region duplication retains original values and rejects collisions and capacity',()=>{
 const model={macros:Array.from({length:4},()=>({value:0,mappings:[]})),automation:[{slot:0,seconds:1,value:.2},{slot:1,seconds:1,value:.8},{slot:0,seconds:2,value:.4}]},before=JSON.stringify(model);
 for(const keys of [null,[],['0:1','0:1'],['0:1','1:1'],['missing'],Array(129).fill('0:1')])assert.equal(duplicatePoints(model,keys,3),null);
 for(const offset of [0,NaN,601,1,-2])assert.equal(duplicatePoints(model,['0:1','0:2'],offset),null);assert.equal(JSON.stringify(model),before);
 assert.deepEqual(duplicatePoints(model,['0:1','0:2'],2.25),['0:3.25','0:4.25']);assert.deepEqual(model.automation.map(p=>[p.slot,p.seconds,p.value]),[[0,1,.2],[1,1,.8],[0,2,.4],[0,3.25,.2],[0,4.25,.4]]);
 const full={...model,automation:Array.from({length:128},(_,i)=>({slot:0,seconds:i,value:.5}))};assert.equal(duplicatePoints(full,['0:1'],200),null);
});

test('pattern bank direction is explicitly authored and follows bank copy swap and clear',async()=>{
 const {editPatternBanks}=await import('../public/module-controls.js'),node={controls:{700:2,701:1}};
 assert.equal(editPatternBanks(node,'copy')[701],2);assert.equal(editPatternBanks(node,'swap')[700],1);assert.equal(editPatternBanks(node,'swap')[701],2);assert.equal(editPatternBanks(node,'clear')[701],0);
});

test('actual WASM pattern ping-pong preserves exact directed gate and pitch order',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:code('Accent pattern sequencer'),controls:{205:3,206:0,207:.25,208:.5,214:1,215:1,216:1,700:2}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);for(let i=0;i<4096;i++)dsp.patch_input_frame(0,0);
 for(const expected of [0,.025,.05,.025,0,.025]){let l=dsp.patch_input_frame(1,0);assert.ok(Math.abs(l-expected)<1e-6);assert.ok(Math.abs(dsp.patch_right()-.1)<1e-6);dsp.patch_input_frame(0,0);}
 assert.equal(dsp.patch_control(ids.get(2),700,1.5),0);
});

test('seeded WASM pattern shuffle covers each authored step once per cycle',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 const controls={205:8,262:777,700:3};for(let i=0;i<8;i++){controls[206+i]=i/8;controls[214+i]=1;}
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:code('Accent pattern sequencer'),controls},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0},{from:2,out:1,to:3,in:1}]};
 const run=()=>{compilePatch(dsp,model,48000);dsp.patch_level(.1);for(let j=0;j<4096;j++)dsp.patch_input_frame(0,0);const out=[];for(let i=0;i<16;i++){out.push(Math.round(dsp.patch_input_frame(1,0)*80));dsp.patch_input_frame(0,0);}return out;};
 const a=run();assert.deepEqual(a,run());for(const cycle of [a.slice(0,8),a.slice(8)])assert.deepEqual(cycle.sort((x,y)=>x-y),[0,1,2,3,4,5,6,7]);
});

test('rest mask preserves accent fields under pattern bank edits',async()=>{
 const {editPatternBanks}=await import('../public/module-controls.js'),node={controls:{702:2,703:128,214:.5,278:1}};
 const copy=editPatternBanks(node,'copy');assert.equal(copy[703],2);assert.equal(copy[278],.5);assert.equal(editPatternBanks(node,'swap')[702],128);assert.equal(editPatternBanks(node,'clear')[703],0);
});

test('authored pattern micro-delay shifts a gate by exact numerical frames in WASM',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:code('Accent pattern sequencer'),controls:{205:1,214:1,222:.001,704:.001}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:1,to:3,in:0}]};
 const ids=compilePatch(dsp,model,48000);dsp.patch_level(.1);for(let j=0;j<4096;j++)dsp.patch_input_frame(0,0);for(let i=0;i<120;i++){const y=dsp.patch_input_frame(i===0?1:0,0);assert.ok(Math.abs(y-(i>=48&&i<96?.1:0))<1e-6);}
 assert.equal(dsp.patch_control(ids.get(2),704,.501),0);
});

test('actual WASM swung clock emits exact pair-aligned sample pulses',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 const model={nodes:[{id:1,code:code('Clock divide / multiply'),controls:{720:2,721:1,722:625}},{id:2,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0}],transport:{bpm:120,playing:true,changes:[]}};
 compilePatch(dsp,model,8000);dsp.patch_level(.1);const pulses=[];for(let i=0;i<8001;i++)if(dsp.patch_left()>0)pulses.push(i);assert.deepEqual(pulses,[0,2500,4000,6500,8000]);
});

test('actual WASM subdivision phase offset follows integer reference timing',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 const model={nodes:[{id:1,code:code('Clock divide / multiply'),controls:{720:2,721:1,723:250}},{id:2,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0}],transport:{bpm:120,playing:true,changes:[]}};
 const ids=compilePatch(dsp,model,8000);dsp.patch_level(.1);const pulses=[];for(let i=0;i<8001;i++)if(dsp.patch_left()>0)pulses.push(i);assert.deepEqual(pulses,[0,1500,3500,5500,7500]);assert.equal(dsp.patch_control(ids.get(1),723,1000),0);
});

test('transport bar counter emits independent exact beat and downbeat CV pulses in WASM',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 const model={nodes:[{id:1,code:code('Transport bar counter'),controls:{724:3}},{id:2,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1}],transport:{bpm:120,playing:true,changes:[]}};
 compilePatch(dsp,model,8000);dsp.patch_level(.1);const beats=[],bars=[];for(let i=0;i<12001;i++){if(dsp.patch_left()>0)beats.push(i);if(dsp.patch_right()>0)bars.push(i);}assert.deepEqual(beats,[0,4000,8000,12000]);assert.deepEqual(bars,[0,12000]);
});

test('Euclidean gate WASM clock follows exact rotated numerical mask',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 const model={nodes:[{id:1,code:code('Stereo audio input')},{id:2,code:code('Euclidean gate sequencer'),controls:{725:8,726:3,727:2,728:.000125}},{id:3,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:2,out:0,to:3,in:0}]};
 compilePatch(dsp,model,8000);dsp.patch_level(.1);for(let j=0;j<4096;j++)dsp.patch_input_frame(0,0);const result=[];for(let i=0;i<8;i++){result.push(dsp.patch_input_frame(1,0)>.05);assert.equal(dsp.patch_input_frame(0,0),0);}
 const expected=Array(8).fill(false);for(let i=0;i<8;i++)if((i*3)%8<3)expected[(i+2)%8]=true;assert.deepEqual(result,expected);
});

import {euclideanPreview,euclideanAccentPreview} from '../public/euclidean-preview.js';
test('Euclidean preview bounded grid matches all effective counts and cyclic rotations',()=>{
 for(let steps=1;steps<=64;steps++)for(let pulses=0;pulses<=64;pulses++){
  const a=euclideanPreview(steps,pulses,0),b=euclideanPreview(steps,pulses,1);
  assert.equal(a.grid.filter(Boolean).length,Math.min(steps,pulses));assert.equal(a.grid.length,steps);
  for(let i=0;i<steps;i++)assert.equal(a.grid[i],b.grid[(i+1)%steps]);
 }
 for(const values of [[0,0,0],[65,1,0],[8,-1,0],[8,65,0],[8,3,-1],[8,3,64],[8,1.5,0],[NaN,0,0]])assert.equal(euclideanPreview(...values),null);
});

test('Euclidean accent preview selects exact subset without altering pulse grid',()=>{
 const base=euclideanPreview(13,5,2),accent=euclideanAccentPreview(13,5,2,2,1);
 assert.deepEqual(accent.grid,base.grid);assert.equal(accent.accentGrid.filter(Boolean).length,2);assert.ok(accent.accentGrid.every((v,i)=>!v||base.grid[i]));
 assert.equal(euclideanAccentPreview(13,0,0,64,0).accents,0);assert.deepEqual(euclideanAccentPreview(13,5,2,64,0).accentGrid,base.grid);
 for(const args of [[0,0,0,0,0],[8,3,0,-1,0],[8,3,0,65,0],[8,3,0,1.5,0],[8,3,0,1,-1],[8,3,0,1,64],[8,3,0,1,1.5]])assert.equal(euclideanAccentPreview(...args),null);
});

test('scheduled MIDI mono sustain preserves gate until pedal release in exact WASM',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 const model={nodes:[{id:1,code:code('MIDI note / gate')},{id:2,code:code('Stereo monitor')}],cables:[{from:1,out:1,to:2,in:0}],midi:[
 {id:1,ms:0,status:0x90,a:69,b:100,length:3},{id:1,ms:1,status:0xb0,a:64,b:127,length:3},{id:1,ms:2,status:0x80,a:69,b:0,length:3},{id:1,ms:4,status:0xb0,a:64,b:0,length:3}]};
 compilePatch(dsp,model,8000);dsp.patch_level(.1);for(let i=0;i<48;i++){const v=dsp.patch_left();assert.ok(Math.abs(v-(i<32?.1*(1-Math.pow(39/40,i+1)):0))<1e-6);}
});

test('polyphonic WASM sustain holds released note audio until explicit pedal-up',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 const model={nodes:[{id:1,code:code('Polyphonic voice bank')},{id:2,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0}],midi:[
 {id:1,ms:0,status:0x90,a:69,b:100,length:3},{id:1,ms:1,status:0xb0,a:64,b:127,length:3},{id:1,ms:2,status:0x80,a:69,b:0,length:3},{id:1,ms:20,status:0xb0,a:64,b:0,length:3}]};
 compilePatch(dsp,model,8000);dsp.patch_level(.1);let energy=0;for(let i=0;i<200;i++){const v=dsp.patch_left();if(i>=32&&i<160)energy+=v*v;if(i>=160)assert.equal(v,0);}assert.ok(energy>0);
});

test('WASM channel mode releases or silences only the addressed MIDI target channel',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 const model={nodes:[{id:1,code:code('MIDI note / gate')},{id:2,code:code('Stereo monitor')}],cables:[{from:1,out:1,to:2,in:0}],midi:[
 {id:1,ms:0,status:0x90,a:69,b:100,length:3},{id:1,ms:1,status:0xb0,a:64,b:127,length:3},{id:1,ms:2,status:0xb0,a:123,b:0,length:3},{id:1,ms:4,status:0xb0,a:120,b:0,length:3}]};
 compilePatch(dsp,model,8000);dsp.patch_level(.1);for(let i=0;i<48;i++)assert.ok(Math.abs(dsp.patch_left()-(i<32?.1*(1-Math.pow(39/40,i+1)):0))<1e-6);
});

test('WASM mono sostenuto captures the original key but not later keys',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 const model={nodes:[{id:1,code:code('MIDI note / gate')},{id:2,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:1,to:2,in:1}],midi:[
 {id:1,ms:0,status:0x90,a:69,b:100,length:3},{id:1,ms:1,status:0xb0,a:66,b:127,length:3},{id:1,ms:2,status:0x90,a:81,b:100,length:3},{id:1,ms:3,status:0x80,a:81,b:0,length:3},{id:1,ms:4,status:0x80,a:69,b:0,length:3},{id:1,ms:5,status:0xb0,a:66,b:0,length:3}]};
 compilePatch(dsp,model,8000);dsp.patch_level(.1);for(let i=0;i<48;i++){const pitch=dsp.patch_left();if(i>=16&&i<24)assert.ok(Math.abs(pitch-(.1*(1-Math.pow(39/40,i+1))))<1e-6);else if(i<40)assert.equal(pitch,0);assert.ok(Math.abs(dsp.patch_right()-(i<40?.1*(1-Math.pow(39/40,i+1)):0))<1e-6);}
});

test('WASM channel-local RPN bend range applies exact fractional sensitivity and null selection',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 const model={nodes:[{id:1,code:code('MIDI note / gate')},{id:2,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0}],midi:[
 {id:1,ms:0,status:0x90,a:69,b:100,length:3},{id:1,ms:1,status:0xb0,a:101,b:0,length:3},{id:1,ms:2,status:0xb0,a:100,b:0,length:3},{id:1,ms:3,status:0xb0,a:6,b:6,length:3},{id:1,ms:4,status:0xb0,a:38,b:50,length:3},{id:1,ms:5,status:0xe0,a:127,b:127,length:3},{id:1,ms:6,status:0xb0,a:101,b:127,length:3},{id:1,ms:7,status:0xb0,a:6,b:2,length:3}]};
 compilePatch(dsp,model,8000);dsp.patch_level(.1);for(let i=0;i<72;i++){const v=dsp.patch_left();assert.ok(Math.abs(v-(i>=40?(.1*(1-Math.pow(39/40,i+1)))*6.5/12:0))<1e-6);}
});

test('WASM mono low note priority remains on lower key until its release',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 const model={nodes:[{id:1,code:code('MIDI note / gate'),controls:{731:1}},{id:2,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0}],midi:[
 {id:1,ms:0,status:0x90,a:57,b:100,length:3},{id:1,ms:1,status:0x90,a:81,b:100,length:3},{id:1,ms:2,status:0x80,a:57,b:0,length:3}]};
 compilePatch(dsp,model,8000);dsp.patch_level(.1);for(let i=0;i<24;i++)assert.ok(Math.abs(dsp.patch_left()-((i<16?-1:1)*(.1*(1-Math.pow(39/40,i+1)))))<1e-6);
});

test('mono legato glide in actual WASM snaps first key and reaches exact endpoint after eight frames',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 const model={nodes:[{id:1,code:code('MIDI note / gate'),controls:{735:.001}},{id:2,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0}],midi:[{id:1,ms:0,status:0x90,a:69,b:100,length:3},{id:1,ms:1,status:0x90,a:81,b:100,length:3}]};
 compilePatch(dsp,model,8000);dsp.patch_level(.1);for(let i=0;i<24;i++)assert.ok(Math.abs(dsp.patch_left()-(i<8?0:(.1*(1-Math.pow(39/40,i+1)))*Math.min(1,(i-7)/8)))<1e-6);
});

test('local Scala preview uses shared Rust and clears stale results on invalid input',async()=>{
 const {instance:{exports:dsp}}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url)));
 const inspect=text=>{const bytes=new TextEncoder().encode(text),ptr=dsp.tuning_preview_begin(bytes.length);assert.ok(ptr);new Uint8Array(dsp.memory.buffer,ptr,bytes.length).set(bytes);return dsp.tuning_preview_commit();};
 assert.equal(inspect('Numeric fixture\n3\n200.0\n3/2\n2'),3);assert.equal(dsp.tuning_preview_cv(69),0);assert.equal(dsp.tuning_preview_cv(72),1);assert.ok(Math.abs(dsp.tuning_preview_cv(70)-1/6)<1e-12);assert.ok(Number.isNaN(dsp.tuning_preview_cv(128)));
 assert.equal(inspect('Invalid\n1\n0/1'),0);assert.ok(Number.isNaN(dsp.tuning_preview_cv(69)));
 assert.equal(dsp.tuning_preview_begin(65537),0);assert.ok(Number.isNaN(dsp.tuning_preview_cv(69)));assert.equal(dsp.tuning_preview_begin(0),0);
});

test('authored per-node Scala scale is applied after controls and does not leak to another patch',async()=>{
 const {instance:{exports:dsp}}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),code=name=>catalog(dsp).find(m=>m.name===name).code;
 const m={nodes:[{id:1,code:code('MIDI note / gate'),tuning:'Numeric fixture\n2\n700.0\n2',controls:{345:12}},{id:2,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0}],midi:[{id:1,ms:0,status:144,a:71,b:100,length:3}]};
 compilePatch(dsp,m,8000);dsp.patch_level(.1);assert.ok(Math.abs(dsp.patch_left()-.1/40)<1e-7);
 delete m.nodes[0].tuning;compilePatch(dsp,m,8000);dsp.patch_level(.1);assert.ok(Math.abs(dsp.patch_left()-.1/40/6)<1e-7);
 m.nodes[1].tuning='Fixture\n1\n2';assert.throws(()=>compilePatch(dsp,m,8000),/Invalid authored tuning/);
});

test('portable authored tuning import enforces target, type, UTF-8 bounds, and Rust validation',async()=>{
 const {instance:{exports:dsp}}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 const scale='Numeric fixture\n2\n700.0\n2',meta={name:'Numeric scale',tags:[]};
 const model={next:4,nodes:[{id:1,code:code('MIDI note / gate'),x:0,y:0,tuning:scale},{id:2,code:code('Polyphonic voice bank'),x:120,y:0,tuning:scale},{id:3,code:code('Stereo monitor'),x:240,y:0}],cables:[],macros:newMacros(),automation:[]};
 const text=encodePatch(model,meta),validate=p=>compilePatch(dsp,p,8000);
 assert.deepEqual(decodePatch(text,modules,validate).patch,model);
 for(const [index,value] of [[0,null],[0,1],[0,''],[0,'é'.repeat(2049)],[0,'x'.repeat(4097)],[2,scale]]){
  const candidate=JSON.parse(text);candidate.patch.nodes[index].tuning=value;
  // Shape is validated before the shared Rust decoder; this isolates byte bounds.
  assert.throws(()=>decodePatch(JSON.stringify(candidate),modules,()=>{}),/Invalid authored tuning/);
 }
 const invalid=JSON.parse(text);invalid.patch.nodes[0].tuning='Numeric fixture\n1\n0/1';
 assert.throws(()=>decodePatch(JSON.stringify(invalid),modules,validate),/Invalid authored tuning/);
 delete invalid.patch.nodes[0].tuning;
 assert.equal(decodePatch(JSON.stringify(invalid),modules,validate).patch.nodes[0].tuning,undefined);
});

test('authored tuning reference note and absolute frequency survive custom scale application',async()=>{
 const {instance:{exports:dsp}}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),code=name=>catalog(dsp).find(m=>m.name===name).code;
 const model={nodes:[{id:1,code:code('MIDI note / gate'),tuning:'Numeric\n2\n700.0\n2',controls:{345:19,736:60,737:880}},{id:2,code:code('Stereo monitor')}],cables:[{from:1,out:0,to:2,in:0}],midi:[{id:1,ms:0,status:144,a:60,b:100,length:3}]};
 compilePatch(dsp,model,8000);dsp.patch_level(.1);assert.ok(Math.abs(dsp.patch_left()-.1/40)<1e-7);
});

test('portable keyboard map suppresses unmapped note onset in actual shared WASM',async()=>{
 const {instance:{exports:dsp}}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),code=name=>catalog(dsp).find(m=>m.name===name).code;
 const model={nodes:[{id:1,code:code('MIDI note / gate'),tuning:'Numeric\n3\n200.0\n700.0\n2',keyMap:'0 x 2'},{id:2,code:code('Stereo monitor')}],cables:[{from:1,out:1,to:2,in:0}],midi:[{id:1,ms:0,status:144,a:70,b:100,length:3},{id:1,ms:1,status:144,a:71,b:100,length:3}]};
 compilePatch(dsp,model,8000);dsp.patch_level(.1);for(let i=0;i<8;i++)assert.equal(dsp.patch_left(),0.);assert.ok(Math.abs(dsp.patch_left()-.1*(1-Math.pow(39/40,9)))<1e-7);
 model.nodes[0].keyMap='0 4';assert.throws(()=>compilePatch(dsp,model,8000),/Invalid keyboard map/);
});

test('portable keyboard map import enforces target type UTF-8 bound and selected scale',async()=>{
 const {instance:{exports:dsp}}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
 const model={next:3,nodes:[{id:1,code:code('MIDI note / gate'),x:0,y:0,tuning:'Numeric\n2\n700.0\n2',keyMap:'0 x 1'},{id:2,code:code('Stereo monitor'),x:120,y:0}],cables:[],macros:newMacros(),automation:[]};
 const text=encodePatch(model,{name:'Numeric map',tags:[]}),validate=p=>compilePatch(dsp,p,8000);
 assert.deepEqual(decodePatch(text,modules,validate).patch,model);
 for(const [index,value] of [[0,null],[0,1],[0,''],[0,'é'.repeat(513)],[0,'x'.repeat(1025)],[1,'0']]){
  const candidate=JSON.parse(text);candidate.patch.nodes[index].keyMap=value;
  assert.throws(()=>decodePatch(JSON.stringify(candidate),modules,()=>{}),/Invalid keyboard map/);
 }
 const invalid=JSON.parse(text);invalid.patch.nodes[0].keyMap='0 2';
 assert.throws(()=>decodePatch(JSON.stringify(invalid),modules,validate),/Invalid keyboard map/);
});

test('standalone scale specification is exact, bounded, and rejects unknown or invalid fields',async()=>{
 const {instance:{exports:dsp}}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),{inspectScale,encodeScale,decodeScale}=await import('../public/scale-file.js');
 const spec={scale:'Fixture\n2\n700.0\n2',keyMap:'0 x 1',note:69,hz:440},encoded=encodeScale(dsp,spec);
 assert.deepEqual(decodeScale(dsp,encoded),spec);assert.equal(encodeScale(dsp,decodeScale(dsp,encoded)),encoded);
 const report=inspectScale(dsp,spec);assert.equal(report.count,2);assert.equal(report.values[69],0);assert.equal(report.values[70],null);
 assert.throws(()=>encodeScale(dsp,{...spec,scale:'invalid'}),/Invalid or unsupported/);
 for(const bad of [null,[],{...spec,extra:1},{...spec,scale:1},{...spec,keyMap:3},{...spec,note:1.5},{...spec,note:-1},{...spec,note:128},{...spec,hz:NaN},{...spec,hz:219},{...spec,hz:881}])assert.throws(()=>encodeScale(dsp,bad),/Invalid scale specification/);
 for(const bad of [{...spec,scale:''},{...spec,scale:'a'.repeat(4097)},{...spec,keyMap:'0 '.repeat(513)}])assert.throws(()=>encodeScale(dsp,bad),/size/);
 assert.throws(()=>encodeScale(dsp,{...spec,keyMap:'0 9'}),/Invalid tuning/);
 const doc=JSON.parse(encoded);for(const bad of [{...doc,version:2},{...doc,schema:'other'},{...doc,extra:1},null])assert.throws(()=>decodeScale(dsp,JSON.stringify(bad)),/Unsupported/);
 for(const bad of [false,'a'.repeat(32769),'é'.repeat(20000)])assert.throws(()=>decodeScale(dsp,bad),/too large/);
 assert.throws(()=>decodeScale(dsp,encoded.replace('"version": 1','"version": 1,"version": 1')),/duplicate/i);
 const missingPtr={tuning_preview_begin:()=>0};assert.throws(()=>inspectScale(missingPtr,spec),/buffer unavailable/);
 const noMap={...dsp,tuning_map_preview_begin:()=>0};assert.throws(()=>inspectScale(noMap,spec),/map preview buffer unavailable/);
 assert.equal(inspectScale(dsp,{...spec,keyMap:''}).values[70]!==null,true);
});

test('local MIDI file preview reports only supported aggregate lanes and clears invalid state',async()=>{
 const {instance:{exports:dsp}}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),{inspectLocalSmf,MAX_SMF_BYTES}=await import('../public/smf-preview.js');
 // Abstract controller transition; no musical phrase or external material.
 const bytes=Uint8Array.from([77,84,104,100,0,0,0,6,0,0,0,1,1,224,77,84,114,107,0,0,0,12,0,0xb2,7,40,0x81,0,7,0,0,0xff,0x2f,0]);
 assert.deepEqual(inspectLocalSmf(dsp,bytes),{format:0,tracks:1,ppq:480,events:2,ignored:0,durationMicros:133333,lanes:[{track:0,channel:2,count:2}]});
 assert.throws(()=>inspectLocalSmf(dsp,bytes.slice(0,-1)),/Invalid or unsupported/);assert.equal(dsp.smf_preview_info(3),0n);assert.equal(dsp.smf_preview_lane_count(0,2),0);
 for(const input of [null,new Uint8Array(0),new Uint8Array(MAX_SMF_BYTES+1)])assert.throws(()=>inspectLocalSmf(dsp,input),/no larger/);
 assert.throws(()=>inspectLocalSmf({smf_preview_begin:()=>0},bytes),/buffer unavailable/);
});

test('selected local MIDI lane retains exact rational time and never broadcasts across targets',async()=>{
 const {instance:{exports:dsp}}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),{inspectLocalSmf,selectSmfLane}=await import('../public/smf-preview.js'),{midiFrame,compareMidiTime}=await import('../public/midi-timing.js');
 const bytes=Uint8Array.from([77,84,104,100,0,0,0,6,0,0,0,1,1,224,77,84,114,107,0,0,0,12,0,0xb2,7,40,0x81,0,7,0,0,0xff,0x2f,0]),review=inspectLocalSmf(dsp,bytes);
 const result=selectSmfLane(dsp,review,0,2,4,1000,'MIDI CC mapping');assert.equal(result.events.length,2);assert.ok(result.events.every(e=>e.id===4&&e.status===0xb2));assert.deepEqual(result.events[1].time,{numerator:64000000,ppq:480});assert.equal(midiFrame(result.events[1],48000),6400);assert.equal(compareMidiTime(result.events[1],{ms:133}),1);
 const cut=selectSmfLane(dsp,review,0,2,4,100,'MIDI note / gate');assert.equal(cut.clipped,1);assert.equal(cut.cleanup,true);assert.deepEqual(cut.events.at(-1),{id:4,ms:100,status:0xb2,a:120,b:0,length:3});
 assert.throws(()=>selectSmfLane(dsp,review,0,1,4,100,'MIDI CC mapping'),/valid MIDI lane/);
 assert.throws(()=>midiFrame({ms:133,time:{numerator:64000000,ppq:0}},48000),/Invalid exact/);
});

test('exact MIDI timestamp rejects malformed rational fields and bounds',async()=>{
 const {midiTime,midiFrame,compareMidiTime}=await import('../public/midi-timing.js');
 const exact={ms:0,time:{numerator:500000,ppq:960}};
 assert.deepEqual(midiTime({ms:3}),[3000n,1n]);
 const t={ms:5,time:{numerator:500000,ppq:96}};
 assert.deepEqual(midiTime(t),[500000n,96n]);assert.equal(midiFrame(t,8000),42);
 assert.equal(compareMidiTime(exact,t),-1);assert.equal(compareMidiTime(t,exact),1);assert.equal(compareMidiTime(t,t),0);
 for(const time of [null,0,[],{}, {numerator:1,ppq:1,extra:1},{numerator:1.5,ppq:1},{numerator:-1,ppq:1},{numerator:1,ppq:1.5},{numerator:1,ppq:0},{numerator:1,ppq:32768},{numerator:600000001,ppq:1},{numerator:1000,ppq:1}]){
  assert.throws(()=>midiTime({ms:0,time}),/Invalid exact MIDI timestamp/);
 }
});

test('local MIDI lane selection rejects stale oversized or missing reviewed controller packets',async()=>{
 const {selectSmfLane}=await import('../public/smf-preview.js');
 const packet=(track,status,numerator)=>[track,status,7,40,3,numerator,480];
 const review={events:3,lanes:[{track:0,channel:2,count:1}]};
 let packets=[packet(1,0xb2,0),packet(0,0xb3,0),packet(0,0xb2,480000)];
 const dsp={smf_preview_info:()=>BigInt(packets.length),smf_preview_packet:(i,j)=>BigInt(packets[i][j])};
 assert.equal(selectSmfLane(dsp,review,0,2,4,2,'MIDI CC mapping').events.length,1);
 for(const args of [[null,0,2,4,2,'MIDI CC mapping'],[review,.5,2,4,2,'MIDI CC mapping'],[review,0,.5,4,2,'MIDI CC mapping'],[review,0,1,4,2,'MIDI CC mapping'],[review,0,2,.5,2,'MIDI CC mapping'],[review,0,2,0,2,'MIDI CC mapping'],[review,0,2,4,.5,'MIDI CC mapping'],[review,0,2,4,-1,'MIDI CC mapping'],[review,0,2,4,600001,'MIDI CC mapping'],[review,0,2,4,2,'Other']])assert.throws(()=>selectSmfLane(dsp,...args),/valid MIDI lane/);
 assert.throws(()=>selectSmfLane(dsp,review,0,2,4,0,'MIDI CC mapping'),/No supported packets/);
 assert.throws(()=>selectSmfLane(dsp,{...review,events:4},0,2,4,2,'MIDI CC mapping'),/review changed/);
 packets=Array.from({length:129},()=>packet(0,0xb2,0));
 assert.throws(()=>selectSmfLane(dsp,{events:129,lanes:[{track:0,channel:2,count:129}]},0,2,4,2,'MIDI CC mapping'),/128-event/);
});

test('explicit selected target MIDI export preserves caller-authored numerical packets only',async()=>{
 const {instance:{exports:dsp}}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),{exportAuthoredSmf,inspectLocalSmf}=await import('../public/smf-preview.js');
 const model={midi:[{id:4,ms:0,status:0xb2,a:7,b:40,length:3},{id:7,ms:1,status:0xb1,a:7,b:10,length:3},{id:4,ms:133,status:0xb2,a:7,b:0,length:3,time:{numerator:64000000,ppq:480}}]};
 const a=exportAuthoredSmf(dsp,model,4);assert.deepEqual(a,exportAuthoredSmf(dsp,model,4));const info=inspectLocalSmf(dsp,a);
 assert.equal(info.ppq,30000);assert.equal(info.events,2);assert.deepEqual(info.lanes,[{track:0,channel:2,count:2}]);assert.equal(info.durationMicros,133333);assert.throws(()=>exportAuthoredSmf(dsp,model,9),/Choose a target/);
});

test('authored MIDI export rejects malformed targets packets and buffer outcomes',async()=>{
 const {instance:{exports:dsp}}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),{exportAuthoredSmf}=await import('../public/smf-preview.js');
 const event={id:4,ms:0,status:0xb2,a:7,b:40,length:3},model={midi:[event]};
 for(const [m,id] of [[{},4],[model,.5],[{midi:[{...event,id:0}]},0],[{midi:Array.from({length:129},()=>event)},4]])assert.throws(()=>exportAuthoredSmf(dsp,m,id),/Choose a target/);
 assert.throws(()=>exportAuthoredSmf({smf_export_begin:()=>0},model,4),/buffer unavailable/);
 for(const [key,value] of [['status',127],['status',240],['status',176.5],['a',-1],['a',128],['a',1.5],['b',-1],['b',128],['b',1.5],['length',1]]){
  assert.throws(()=>exportAuthoredSmf(dsp,{midi:[{...event,[key]:value}]},4),/Invalid MIDI packet/);
 }
 assert.throws(()=>exportAuthoredSmf(dsp,{midi:[{...event,a:123,b:1}]},4),/export rejected/);
 const fake={memory:new WebAssembly.Memory({initial:1}),smf_export_begin:()=>16,smf_export_commit:()=>10,smf_export_ptr:()=>0};
 assert.throws(()=>exportAuthoredSmf(fake,model,4),/export rejected/);
});

test('exact imported rational MIDI time dispatches at the correct frame rather than the legacy floor millisecond',async()=>{
 const module=await WebAssembly.compile(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=new WebAssembly.Instance(module).exports,code=name=>catalog(dsp).find(m=>m.name===name).code;
 const {midiFrame}=await import('../public/midi-timing.js');
 const events=[{id:1,ms:1,status:0x90,a:69,b:100,length:3,time:{numerator:500000,ppq:480}},{id:1,ms:1,status:0x80,a:69,b:0,length:3,time:{numerator:520000,ppq:480}}];
 const model={nodes:[{id:1,code:code('MIDI note / gate')},{id:2,code:code('Stereo monitor')}],cables:[{from:1,out:1,to:2,in:0}],midi:events};
 for(const rate of [44100,48000,96000]){
  const a=midiFrame(events[0],rate),b=midiFrame(events[1],rate);assert.ok(a>Math.round(rate/1000)&&b>a);
  compilePatch(dsp,model,rate);dsp.patch_level(.1);
  for(let frame=0;frame<b+3;frame++)assert.ok(Math.abs(dsp.patch_left()-(frame>=a&&frame<b?.1*(1-Math.pow(1-1/(rate*.005),frame+1)):0))<1e-7,rate+':'+frame);
 }
 const legacy={...model,midi:[{id:1,ms:1,status:0x90,a:69,b:100,length:3},{id:1,ms:2,status:0x80,a:69,b:0,length:3}]};compilePatch(dsp,legacy,48000);dsp.patch_level(.1);for(let frame=0;frame<100;frame++)assert.ok(Math.abs(dsp.patch_left()-(frame>=48&&frame<96?.1*(1-Math.pow(239/240,frame+1)):0))<1e-7);
});

test('all named control panels address unique real catalog modules and coherent descriptors',async()=>{
 const {controlPanelNames}=await import('../public/module-controls.js');
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports,modules=catalog(dsp);
 assert.equal(new Set(modules.map(m=>m.name)).size,modules.length);
 assert.equal(new Set(modules.map(m=>m.code)).size,modules.length);
 for(const name of controlPanelNames())assert(modules.some(m=>m.name===name),name);
 for(const m of modules){
  assert(m.inputs>=0&&m.inputs<=30&&m.outputs>=0&&m.outputs<=30,m.name);
  const panel=controlsFor(m.name);assert.equal(new Set(panel.map(c=>c.id)).size,panel.length,m.name);
  for(const c of panel){
   assert(Number.isInteger(c.id)&&c.id>=0&&c.label.trim()&&Number.isFinite(c.value),m.name);
   if(c.toggle)assert(c.value===0||c.value===1,m.name);
   else {assert(Number.isFinite(c.min)&&Number.isFinite(c.max)&&Number.isFinite(c.step)&&c.min<c.max&&c.step>0&&c.min<=c.value&&c.value<=c.max,m.name);
    if(c.integer)assert([c.min,c.max,c.step,c.value].every(Number.isInteger),m.name);}
  }
 }
});

test('original diagnostic patch files decode and produce only the specified numeric behavior',async()=>{
 const {instance}=await WebAssembly.instantiate(await readFile(new URL('../public/generated/dsp.wasm',import.meta.url))),dsp=instance.exports,modules=catalog(dsp);
 for(const name of ['stereo-polarity','controller-timing']){
  const raw=await readFile(new URL('../../fixtures/diagnostics/'+name+'.signalweft.json',import.meta.url),'utf8');
  const parsed=decodePatch(raw,modules,p=>compilePatch(dsp,p,48000));
  compilePatch(dsp,parsed.patch,48000);assert.equal(dsp.patch_level(.1),1);
  for(let i=0;i<4096;i++)dsp.patch_left();
  if(name==='stereo-polarity'){
   assert.ok(Math.abs(dsp.patch_left()-.025)<1e-7);assert.ok(Math.abs(dsp.patch_right()+.025)<1e-7);
  }else{
   assert.equal(dsp.patch_left(),0);assert.equal(dsp.patch_right(),0);
   assert.deepEqual(parsed.patch.midi[0].time,{numerator:500000,ppq:480});
  }
 }
});
