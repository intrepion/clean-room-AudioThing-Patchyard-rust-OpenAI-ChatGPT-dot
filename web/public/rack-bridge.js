import {applyNodeControls} from './module-controls.js';
import {midiTime,compareMidiTime,midiFrame} from './midi-timing.js';
// Shared, dependency-free browser/WASM graph bridge. Graph edits happen before audio starts.
export function catalog(dsp){
  const decode=new TextDecoder();
  return Array.from({length:dsp.module_count()},(_,code)=>({
    code,name:decode.decode(new Uint8Array(dsp.memory.buffer,dsp.module_name_ptr(code),dsp.module_name_len(code))),
    inputs:dsp.module_inputs(code),outputs:dsp.module_outputs(code),stereoIn:Boolean(dsp.module_stereo_inputs(code)),stereoOut:Boolean(dsp.module_stereo_outputs(code)),bypassChannels:dsp.module_bypass_channels(code),latencyFrames:typeof dsp.module_latency_frames==="function"?dsp.module_latency_frames(code):0,declaredLatency48k:typeof dsp.module_declared_latency_frames==="function"?dsp.module_declared_latency_frames(code,48000):-1
  }));
}
export function validateTransport(transport){
 if(transport===undefined)return;
 if(!transport||Object.getPrototypeOf(transport)!==Object.prototype||Object.keys(transport).length!==3||
 !Number.isFinite(transport.bpm)||transport.bpm<20||transport.bpm>300||typeof transport.playing!=='boolean'||!Array.isArray(transport.changes)||transport.changes.length>128)throw Error('Invalid transport timeline');
 let prior=-1;
 for(const change of transport.changes){
  if(!change||Object.getPrototypeOf(change)!==Object.prototype||Object.keys(change).length!==2||!Number.isInteger(change.ms)||change.ms<0||change.ms>600000||change.ms<=prior||!Number.isFinite(change.bpm)||change.bpm<20||change.bpm>300)throw Error('Invalid tempo change');
  prior=change.ms;
 }
}
export function validateMidiTimeline(model,modules){
 if(model.midi===undefined)return;
 if(!Array.isArray(model.midi)||model.midi.length>128)throw Error('MIDI timeline limit exceeded');
 let prior=null;
 const targets=new Set(model.nodes.filter(n=>["MIDI note / gate","Polyphonic voice bank","MIDI CC mapping"].includes(modules[n.code]?.name)).map(n=>n.id));
 for(const e of model.midi){
  if(!e||Object.getPrototypeOf(e)!==Object.prototype||Object.keys(e).length!==(Object.hasOwn(e,"time")?7:6)||!targets.has(e.id)||!Number.isInteger(e.ms)||e.ms<0||e.ms>600000||!Number.isInteger(e.status)||e.status<128||e.status>239||!Number.isInteger(e.a)||e.a<0||e.a>127||!Number.isInteger(e.b)||e.b<0||e.b>127)throw Error('Invalid MIDI timeline event');
  midiTime(e);if(prior&&compareMidiTime(prior,e)>0)throw Error("Invalid MIDI timeline order");
  const type=e.status&240;
  if(![128,144,160,176,208,224].includes(type)||e.length!==(type===208?2:3)||(type===176&&e.a>=120&&(![120,123].includes(e.a)||e.b!==0))||(type===208&&e.b!==0))throw Error('Invalid MIDI packet');
  prior=e;
 }
}
export function compilePatch(dsp,model,rate){
  if(!dsp.patch_reset(rate))throw Error('Unsupported sample rate');
  const ids=new Map();
  for(const n of model.nodes){
    if(ids.has(n.id))throw Error('Duplicate module');
    const id=dsp.patch_add(n.code);
    if(!id)throw Error('Module limit or invalid module');
    ids.set(n.id,id);
  }
  if(model.cables.length){
    const ptr=dsp.patch_batch_begin(model.cables.length);
    if(!ptr)throw Error('Cable limit exceeded');
    const view=new DataView(dsp.memory.buffer,ptr,model.cables.length*24);
    for(const [i,c] of model.cables.entries()){
      if(!Number.isInteger(c.out)||c.out<0||c.out>255||!Number.isInteger(c.in)||c.in<0||c.in>255)
        throw Error('Invalid connection or feedback without delay');
      view.setUint32(i*24,ids.get(c.from)||0,true);view.setUint32(i*24+4,c.out,true);
      view.setUint32(i*24+8,ids.get(c.to)||0,true);view.setUint32(i*24+12,c.in,true);
      view.setFloat64(i*24+16,c.gain??1,true);
    }
    if(!dsp.patch_batch_commit())throw Error('Invalid connection or feedback without delay, or invalid cable gain');
  }
  if(!dsp.patch_compile())throw Error('Patch exceeds engine resource limits');
  for(const n of model.nodes){
   applyNodeControls(dsp,ids.get(n.id),n);
   if(n.tuning!==undefined){
    if(typeof n.tuning!=='string')throw Error('Invalid authored tuning');
    const bytes=new TextEncoder().encode(n.tuning);
    if(!bytes.length||bytes.length>4096)throw Error('Invalid authored tuning');
    const ptr=dsp.tuning_preview_begin(bytes.length);
    if(!ptr)throw Error('Invalid authored tuning');
    new Uint8Array(dsp.memory.buffer,ptr,bytes.length).set(bytes);
    if(!dsp.tuning_preview_commit()||!dsp.tuning_preview_apply(ids.get(n.id)))throw Error('Invalid authored tuning');
   }
   if(n.keyMap!==undefined){
    if(typeof n.keyMap!=='string')throw Error('Invalid keyboard map');
    const bytes=new TextEncoder().encode(n.keyMap);
    if(!bytes.length||bytes.length>1024)throw Error('Invalid keyboard map');
    const ptr=dsp.tuning_preview_begin(bytes.length);
    if(!ptr)throw Error('Invalid keyboard map');
    new Uint8Array(dsp.memory.buffer,ptr,bytes.length).set(bytes);
    if(!dsp.tuning_key_map_apply(ids.get(n.id)))throw Error('Invalid keyboard map');
   }
   if(n.bypassed!==undefined&&(typeof n.bypassed!=='boolean'||!dsp.patch_bypass(ids.get(n.id),Number(n.bypassed))))throw Error('Invalid module bypass');
  }
  validateTransport(model.transport);
  if(model.transport){
   if(!dsp.patch_transport_tempo(model.transport.bpm)||!dsp.patch_transport_play(Number(model.transport.playing)))throw Error('Invalid transport controls');
   for(const change of model.transport.changes)if(!dsp.patch_transport_schedule(Math.round(change.ms*rate/1000),change.bpm))throw Error('Invalid tempo event');
  }
  if(model.midi!==undefined){
   validateMidiTimeline(model,catalog(dsp));
   for(const e of model.midi)if(!dsp.patch_midi_schedule(ids.get(e.id),midiFrame(e,rate),e.status,e.a,e.b,e.length))throw Error('Invalid scheduled MIDI event');
  }
  return ids;
}

// Explicit conservative snapshot, not a timing estimate or automatic PDC.
export function declaredPathLatency(dsp,id,snapshot){
 const packed=snapshot?snapshot.get(id)??-3n:dsp.patch_declared_path_latency(id);
 if(packed===-1n)return {state:'unknown'};
 if(packed===-2n)return {state:'disconnected'};
 if(packed<0n)return {state:'unavailable'};
 const earliest=Number(packed>>32n),latest=Number(packed&0xffffffffn);
 return {state:'known',earliest,latest,spread:latest-earliest};
}

// Immediately copy the bounded native snapshot; never retain its WASM view.
export function readDeclaredLatencySnapshot(dsp){
 const ptr=dsp.patch_latency_snapshot_ptr(),count=dsp.patch_latency_snapshot_count();
 if(!Number.isInteger(count)||count<0||count>256)throw Error('Invalid declared buffering snapshot');
 if(!count)return new Map();
 const view=new BigInt64Array(dsp.memory.buffer,ptr,count*2),result=new Map();
 for(let i=0;i<count*2;i+=2){
  const id=Number(view[i]);if(!Number.isInteger(id)||id<1||result.has(id))throw Error('Invalid latency snapshot node');
  result.set(id,view[i+1]);
 }
 return result;
}
// Advisory only: no insertion or graph edit. A source with internally mixed
// paths or unknown buffering cannot be compensated by one exact delay.
export function alignmentHints(dsp,model,ids,sinkId,snapshot){
 const routes=model.cables.filter(c=>c.to===sinkId&&(c.gain??1)!==0);
 if(!routes.length)return {state:'disconnected',hints:[]};
 const measured=routes.map(c=>({c,path:declaredPathLatency(dsp,ids.get(c.from)??0,snapshot)}));
 if(measured.some(({path})=>path.state!=='known'||path.earliest!==path.latest))return {state:'uncertain',hints:[]};
 const max=Math.max(...measured.map(({path})=>path.latest));
 const hints=measured.filter(({path})=>path.latest<max).map(({c,path})=>({from:c.from,out:c.out,to:c.to,in:c.in,frames:max-path.latest,withinSingleModule:max-path.latest<=16384}));
 return {state:hints.length?'mismatch':'aligned',hints};
}

export function stereoAlignmentPairs(hints,model,modules){
 const pairs=[];
 for(const h of hints){
  if(h.out!==0||h.in!==0||!h.withinSingleModule)continue;
  const source=modules.find(m=>m.code===model.nodes.find(n=>n.id===h.from)?.code),sink=modules.find(m=>m.code===model.nodes.find(n=>n.id===h.to)?.code);
  if(!source?.stereoOut||!sink?.stereoIn)continue;
  const right=hints.find(x=>x.from===h.from&&x.to===h.to&&x.out===1&&x.in===1&&x.frames===h.frames&&x.withinSingleModule);
  if(right)pairs.push([h,right]);
 }
 return pairs;
}

// Comparison is a stopped, explicit authoring operation using the same compiler
// at each supported bounce reference rate. Never presents a fixed-frame delay
// as automatically rate-portable.
export function compareMonitorBuffering(dsp,model,modules){
 const sinks=model.nodes.filter(n=>['Stereo monitor','Monitor'].includes(modules.find(m=>m.code===n.code)?.name));
 return [44100,48000,96000].map(rate=>{
  const ids=compilePatch(dsp,model,rate),snapshot=readDeclaredLatencySnapshot(dsp);
  return {rate,monitors:sinks.map(n=>({id:n.id,...declaredPathLatency(dsp,ids.get(n.id),snapshot)}))};
 });
}

// Allowlisted local report: declared buffering only, not audio measurements,
// user/device identifiers, patch names, graph files, or sample data.
export function encodeBufferingComparison(reports){
 const rates=[44100,48000,96000];
 if(!Array.isArray(reports)||reports.length!==rates.length)return null;
 let priorIds=null;
 const result=[];
 for(let i=0;i<rates.length;i++){
  const r=reports[i];if(!r||r.rate!==rates[i]||!Array.isArray(r.monitors)||r.monitors.length>256)return null;
  const ids=new Set(),monitors=[];
  for(const m of r.monitors){
   if(!m||!Number.isInteger(m.id)||m.id<1||m.id>=1_000_000_000||ids.has(m.id)||!['known','unknown','disconnected','unavailable'].includes(m.state))return null;
   ids.add(m.id);
   if(m.state==='known'){
    if(!Number.isInteger(m.earliest)||!Number.isInteger(m.latest)||m.earliest<0||m.latest<m.earliest||m.latest>4_194_304||m.spread!==m.latest-m.earliest)return null;
    monitors.push({id:m.id,state:m.state,earliest:m.earliest,latest:m.latest,spread:m.spread});
   }else monitors.push({id:m.id,state:m.state});
  }
  if(priorIds&&(priorIds.size!==ids.size||[...priorIds].some(id=>!ids.has(id))))return null;
  priorIds=ids;result.push({rate:r.rate,monitors});
 }
 return JSON.stringify({schema:'signalweft.declared-buffering-v1',reports:result},null,2)+'\n';
}
