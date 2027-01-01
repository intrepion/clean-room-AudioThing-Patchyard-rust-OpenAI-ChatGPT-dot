
import {parseStrictJson} from './strict-json.js';
const encoder=new TextEncoder(),MAX_FILE=32768;
const exact=(object,keys)=>object!==null&&typeof object==='object'&&Object.getPrototypeOf(object)===Object.prototype&&Object.keys(object).length===keys.length&&keys.every(k=>Object.hasOwn(object,k));
function checked(spec){
 if(!exact(spec,['scale','keyMap','note','hz'])||typeof spec.scale!=='string'||typeof spec.keyMap!=='string'||!Number.isInteger(spec.note)||spec.note<0||spec.note>127||!Number.isFinite(spec.hz)||spec.hz<220||spec.hz>880)throw Error('Invalid scale specification');
 const bytes=encoder.encode(spec.scale),map=encoder.encode(spec.keyMap);
 if(bytes.length===0||bytes.length>4096||map.length>1024)throw Error('Invalid scale specification size');
 return {bytes,map};
}
export function inspectScale(dsp,spec){
 const {bytes,map}=checked(spec),ptr=dsp.tuning_preview_begin(bytes.length);
 if(!ptr)throw Error('Scale preview buffer unavailable');
 new Uint8Array(dsp.memory.buffer,ptr,bytes.length).set(bytes);
 const count=dsp.tuning_preview_commit();if(!count)throw Error('Invalid or unsupported scale text.');
 const mapPtr=dsp.tuning_map_preview_begin(map.length);
 if(map.length){if(!mapPtr)throw Error('Keyboard map preview buffer unavailable');new Uint8Array(dsp.memory.buffer,mapPtr,map.length).set(map);}
 if(!dsp.tuning_map_preview_configure(spec.note,spec.hz))throw Error('Invalid tuning reference or map.');
 return {count,values:Array.from({length:128},(_,n)=>{const cv=dsp.tuning_preview_cv(n);return Number.isFinite(cv)?cv:null;})};
}
export function encodeScale(dsp,spec){
 inspectScale(dsp,spec);
 return JSON.stringify({schema:'signalweft.scale',version:1,scale:spec.scale,keyMap:spec.keyMap,note:spec.note,hz:spec.hz},null,2)+'\n';
}
export function decodeScale(dsp,text){
 if(typeof text!=='string'||text.length>MAX_FILE||encoder.encode(text).length>MAX_FILE)throw Error('Scale file too large');
 const f=parseStrictJson(text);
 if(!exact(f,['schema','version','scale','keyMap','note','hz'])||f.schema!=='signalweft.scale'||f.version!==1)throw Error('Unsupported scale file');
 const spec={scale:f.scale,keyMap:f.keyMap,note:f.note,hz:f.hz};inspectScale(dsp,spec);return spec;
}
