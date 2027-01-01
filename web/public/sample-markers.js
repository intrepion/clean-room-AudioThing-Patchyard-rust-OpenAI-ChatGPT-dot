import {parseStrictJson} from './strict-json.js';
import {sameSampleReference,validSampleReference} from './sample-file.js';
export const MAX_SAMPLE_MARKERS=32,MAX_MARKER_BYTES=16*1024;
const shape=(obj,keys)=>obj&&Object.getPrototypeOf(obj)===Object.prototype&&Object.keys(obj).length===keys.length&&keys.every(k=>Object.hasOwn(obj,k));
function labelOkay(label){return typeof label==='string'&&label===label.trim()&&[...label].length>=1&&[...label].length<=64&&!/[\u0000-\u001f\u007f-\u009f\u202a-\u202e\u2066-\u2069\ud800-\udfff]/u.test(label);}
function validateMarkers(markers,frames){
 if(!Number.isInteger(frames)||frames<1||frames>262144||!Array.isArray(markers)||markers.length>MAX_SAMPLE_MARKERS)throw Error('Invalid marker set');
 const labels=new Set();
 for(const m of markers){
  if(!shape(m,['label','start','end'])||!labelOkay(m.label)||labels.has(m.label)||!Number.isInteger(m.start)||!Number.isInteger(m.end)||m.start<0||m.end>frames||m.start>=m.end)throw Error('Invalid or duplicate sample marker');
  labels.add(m.label);
 }
 return markers.map(m=>({...m})).sort((a,b)=>a.start-b.start||a.end-b.end||(a.label<b.label?-1:a.label>b.label?1:0));
}
export function appendMarker(markers,frames,label,start,end){return validateMarkers([...markers,{label:label.trim(),start,end}],frames);}
export function encodeSampleMarkers(ref,frames,markers){
 if(!validSampleReference(ref))throw Error('Invalid source fingerprint');
 const text=JSON.stringify({schema:'signalweft.sample-markers',version:1,source:{...ref},frames,markers:validateMarkers(markers,frames)},null,2)+'\n';
 if(new TextEncoder().encode(text).length>MAX_MARKER_BYTES)throw Error('Marker file exceeds limit');
 return text;
}
export function decodeSampleMarkers(text,ref,frames){
 if(typeof text!=='string'||text.length>MAX_MARKER_BYTES||new TextEncoder().encode(text).length>MAX_MARKER_BYTES)throw Error('Marker file exceeds limit');
 const doc=parseStrictJson(text);
 if(!shape(doc,['schema','version','source','frames','markers'])||doc.schema!=='signalweft.sample-markers'||doc.version!==1||!validSampleReference(doc.source)||!validSampleReference(ref)||!sameSampleReference(doc.source,ref)||doc.frames!==frames)throw Error('Marker source or frame count mismatch');
 return validateMarkers(doc.markers,frames);
}
export function createMarkerSession(){
 const sets=new Map();
 const key=ref=>{if(!validSampleReference(ref))throw Error('Invalid source fingerprint');return ref.sha256+':'+ref.bytes;};
 return {
  get(ref){return (sets.get(key(ref))??[]).map(m=>({...m}));},
  set(ref,frames,markers){
   const id=key(ref),valid=validateMarkers(markers,frames);
   if(!valid.length){sets.delete(id);return [];}
   if(!sets.has(id)&&sets.size>=64)throw Error('Session marker library is full; clear an unused set.');
   sets.set(id,valid);return valid.map(m=>({...m}));
  }
 };
}
