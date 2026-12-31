import {catalog,compilePatch} from './rack-bridge.js';
import {compileAutomation} from './automation.js';
import {encodePatch} from './patch-file.js';
import {attachSample,verifySampleReferences,fingerprintSample} from './sample-file.js';
const RATES=[44100,48000,96000];
export function wavHeader(frames,rate){
 if(!Number.isInteger(frames)||frames<1||frames>30*96000||!RATES.includes(rate))throw Error('Invalid WAV dimensions');
 const data=new Uint8Array(44+frames*4),view=new DataView(data.buffer);
 const fourcc=(offset,s)=>{for(let i=0;i<4;i++)data[offset+i]=s.charCodeAt(i);};
 fourcc(0,'RIFF');view.setUint32(4,data.length-8,true);fourcc(8,'WAVE');fourcc(12,'fmt ');
 view.setUint32(16,16,true);view.setUint16(20,1,true);view.setUint16(22,2,true);view.setUint32(24,rate,true);
 view.setUint32(28,rate*4,true);view.setUint16(32,4,true);view.setUint16(34,16,true);fourcc(36,'data');view.setUint32(40,frames*4,true);
 return data;
}
export function pcm16(sample){
 if(!Number.isFinite(sample))return 0;
 const x=Math.max(-1,Math.min(1,sample));
 return Math.round(x*(x<0?32768:32767));
}
// A fresh offline engine renders only the stored graph. No AudioContext, capture API,
// external source, or media permission is involved. Yield between bounded chunks.
export async function renderWav(module,patch,{seconds=1,rate=48000,gain=.1,signal,sampleAsset,onProgress=()=>{}}={}){
 if(!RATES.includes(rate)||!Number.isFinite(seconds)||seconds<.01||seconds>30||!Number.isFinite(gain)||gain<0||gain>.2)throw Error('Render duration, sample rate, or level is invalid');
 const dsp=new WebAssembly.Instance(module).exports,modules=catalog(dsp);
 if(patch.nodes.some(n=>modules[n.code]?.name==='Stereo audio input'))throw Error('Remove device input modules before offline rendering; no device recording is performed');
 await verifySampleReferences(patch,sampleAsset);
 const ids=compilePatch(dsp,patch,rate),events=compileAutomation(patch,modules,rate);
 attachSample(dsp,ids,sampleAsset);
 if(!dsp.patch_level(gain))throw Error('Invalid monitor level');
 const frames=Math.round(seconds*rate),data=wavHeader(frames,rate),view=new DataView(data.buffer);
 let next=0;
 for(let start=0;start<frames;start+=4096){
  if(signal?.aborted)throw Error('Render cancelled');
  const end=Math.min(frames,start+4096);
  for(let i=start;i<end;i++){
   while(next<events.length&&events[next].frame===i){
    for(const c of events[next++].controls)dsp.patch_control_live(ids.get(c.id),c.parameter,c.value);
   }
   const l=dsp.patch_left(),r=dsp.patch_right();view.setInt16(44+i*4,pcm16(l),true);view.setInt16(46+i*4,pcm16(r),true);
  }
  onProgress(end/frames);
  if(end<frames)await new Promise(resolve=>setTimeout(resolve,0));
 }
 if(signal?.aborted)throw Error('Render cancelled');
 return data;
}

export async function sha256Hex(bytes){
 const digest=await crypto.subtle.digest('SHA-256',bytes);
 return Array.from(new Uint8Array(digest),b=>b.toString(16).padStart(2,'0')).join('');
}
// Deterministic receipt of the exact patch, engine bytes, settings, attached
// media fingerprints, and finished WAV. No file path or wall-clock timestamp.
export async function renderWavWithReceipt(module,engineSha256,patch,metadata,options={}){
 if(typeof engineSha256!=='string'||!/^[0-9a-f]{64}$/.test(engineSha256))throw Error('Invalid engine fingerprint');
 const {seconds=1,rate=48000,gain=.1,signal,sampleAsset}=options;
 const patchText=encodePatch(patch,metadata);
 const assets=Array.isArray(sampleAsset)?sampleAsset:sampleAsset?[sampleAsset]:[];
 const bytes=await renderWav(module,patch,options);
 const media=await Promise.all(assets.map(async a=>({id:a.id,...await fingerprintSample(a.bytes)})));
 media.sort((a,b)=>a.id-b.id);
 const receipt={schema:'signalweft.render-receipt',version:1,engineSha256,patchSha256:await sha256Hex(new TextEncoder().encode(patchText)),wavSha256:await sha256Hex(bytes),settings:{seconds,rate,gain,frames:Math.round(seconds*rate),channels:2,format:'PCM16 LE'},media,wavBytes:bytes.length};
 if(signal?.aborted)throw Error('Render cancelled');
 return {bytes,receipt};
}

// Explicit offline graph buffer capture; the caller decides whether to attach
// the returned PCM to a session sampler. Never reads device input or persists it.
export async function captureGraphWav(module,patch,{recorderId,seconds=1,signal,sampleAsset,onProgress=()=>{}}={}){
 const rate=48000;
 if(!Number.isFinite(seconds)||seconds<.01||seconds>5)throw Error('Buffer capture must be between 0.01 and 5 seconds.');
 if(signal?.aborted)throw Error('Capture cancelled');
 const dsp=new WebAssembly.Instance(module).exports,modules=catalog(dsp);
 if(patch.nodes.some(n=>modules[n.code]?.name==='Stereo audio input'))throw Error('Remove device input modules before graph capture.');
 if(!patch.nodes.some(n=>n.id===recorderId&&modules[n.code]?.name==='Graph buffer recorder'))throw Error('Choose a graph buffer recorder.');
 await verifySampleReferences(patch,sampleAsset);
 const ids=compilePatch(dsp,patch,rate),id=ids.get(recorderId),frames=Math.round(seconds*rate);
 const events=compileAutomation(patch,modules,rate);
 attachSample(dsp,ids,sampleAsset);
 if(!dsp.patch_recorder_arm(id,frames))throw Error('Graph buffer capture exceeds its limits.');
 let next=0;
 try{
  for(let start=0;start<frames;start+=4096){
   if(signal?.aborted)throw Error('Capture cancelled');
   const end=Math.min(frames,start+4096);
   for(let i=start;i<end;i++){
    while(next<events.length&&events[next].frame===i){
     for(const c of events[next++].controls)dsp.patch_control_live(ids.get(c.id),c.parameter,c.value);
    }
    dsp.patch_left();
   }
   onProgress(end/frames);
   if(end<frames)await new Promise(resolve=>setTimeout(resolve,0));
  }
  if(signal?.aborted)throw Error('Capture cancelled');
  if(dsp.patch_recorder_frames(id)!==frames)throw Error('Graph capture did not complete.');
  const data=wavHeader(frames,rate),view=new DataView(data.buffer);
  for(let i=0;i<frames;i++)for(let c=0;c<2;c++){
   const v=dsp.patch_recorder_sample(id,i,c);
   if(!Number.isFinite(v))throw Error('Invalid captured frame');
   view.setInt16(44+i*4+c*2,pcm16(v),true);
  }
  return data;
 }finally{dsp.patch_recorder_clear(id);}
}
