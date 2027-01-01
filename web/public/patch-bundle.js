import {parseStrictJson} from './strict-json.js';
// Explicit local bundle of authored patch data and user-attached PCM WAV bytes.
// No device permissions, file paths, session state, or external media are fetched.
import {encodePatch,decodePatch,MAX_PATCH_BYTES} from './patch-file.js';
import {compilePatch} from './rack-bridge.js';
import {compileAutomation} from './automation.js';
import {MAX_WAV_BYTES,acceptsSampleKind,attachSample,fingerprintSample,sameSampleReference,verifySampleReferences} from './sample-file.js';
export const MAX_BUNDLE_BYTES=24*1024*1024;
const MAX_MEDIA=16*1024*1024,MAX_ATTACHMENTS=64;
const size=s=>new TextEncoder().encode(s).length;
const shape=(o,keys)=>o&&Object.getPrototypeOf(o)===Object.prototype&&Object.keys(o).length===keys.length&&keys.every(k=>Object.hasOwn(o,k));
function encodeBytes(bytes){
 let binary='';for(let i=0;i<bytes.length;i+=32768)binary+=String.fromCharCode(...bytes.subarray(i,i+32768));return btoa(binary);
}
function decodeBytes(encoded){
 if(typeof encoded!=='string'||encoded.length>Math.ceil(MAX_WAV_BYTES/3)*4||encoded.length%4!==0||!/^[A-Za-z0-9+/]*={0,2}$/.test(encoded))throw Error('Invalid WAV encoding');
 const binary=atob(encoded),bytes=Uint8Array.from(binary,c=>c.charCodeAt(0));
 if(bytes.length<12||bytes.length>MAX_WAV_BYTES||encodeBytes(bytes)!==encoded)throw Error('Invalid WAV encoding');
 return bytes;
}
function validateMedia(module,modules,patch,assets){
 const dsp=new WebAssembly.Instance(module).exports,ids=compilePatch(dsp,patch,48000);
 compileAutomation(patch,modules,48000);attachSample(dsp,ids,assets);
}
export async function exportPatchBundle(module,modules,patch,metadata,assets){
 if(!Array.isArray(assets)||assets.length>MAX_ATTACHMENTS)throw Error('Too many bundle attachments');
 if(assets.some(a=>!(a.bytes instanceof Uint8Array)||a.bytes.length<12||a.bytes.length>MAX_WAV_BYTES))throw Error('Invalid bundle WAV bytes');
 if(assets.reduce((total,a)=>total+a.bytes.length,0)>MAX_MEDIA)throw Error('Bundle media exceeds limit');
 const draft=structuredClone(patch),seen=new Set(),media=[];let total=0;
 await verifySampleReferences(draft,assets);
 for(const asset of assets){
  const n=draft.nodes.find(n=>n.id===asset.id);
  if(!n||!acceptsSampleKind(modules[n.code].name)||seen.has(asset.id))throw Error('Invalid bundle attachment target');
  seen.add(asset.id);const reference=await fingerprintSample(asset.bytes);total+=reference.bytes;
  if(total>MAX_MEDIA)throw Error('Bundle media exceeds limit');
  n.asset=reference;media.push({id:asset.id,sha256:reference.sha256,wav:encodeBytes(asset.bytes)});
 }
 const text=JSON.stringify({schema:'signalweft.bundle',version:1,patch:encodePatch(draft,metadata),media});
 if(size(text)>MAX_BUNDLE_BYTES)throw Error('Bundle exceeds size limit');
 validateMedia(module,modules,draft,assets);return text;
}
export async function importPatchBundle(module,modules,text,validate){
 if(typeof text!=='string'||text.length>MAX_BUNDLE_BYTES||size(text)>MAX_BUNDLE_BYTES)throw Error('Bundle exceeds size limit');
 const doc=parseStrictJson(text);
 if(!shape(doc,['schema','version','patch','media'])||doc.schema!=='signalweft.bundle'||doc.version!==1||typeof doc.patch!=='string'||doc.patch.length>MAX_PATCH_BYTES||!Array.isArray(doc.media)||doc.media.length>MAX_ATTACHMENTS)throw Error('Invalid patch bundle');
 const result=decodePatch(doc.patch,modules,validate),assets=[],seen=new Set();let total=0;
 for(const item of doc.media){
  if(!shape(item,['id','sha256','wav'])||!Number.isInteger(item.id)||seen.has(item.id)||typeof item.sha256!=='string'||!/^[0-9a-f]{64}$/.test(item.sha256))throw Error('Invalid bundle attachment');
  const node=result.patch.nodes.find(n=>n.id===item.id);
  if(!node?.asset||!acceptsSampleKind(modules[node.code].name))throw Error('Invalid bundle attachment target');
  const bytes=decodeBytes(item.wav);total+=bytes.length;
  if(total>MAX_MEDIA)throw Error('Bundle media exceeds limit');
  const reference=await fingerprintSample(bytes);
  if(item.sha256!==reference.sha256||!sameSampleReference(reference,node.asset))throw Error('Bundle sample fingerprint mismatch');
  seen.add(item.id);assets.push({id:item.id,bytes,reference,name:'Bundled WAV '+item.id,kind:modules[node.code].name});
 }
 await verifySampleReferences(result.patch,assets);validateMedia(module,modules,result.patch,assets);
 return {...result,assets};
}
