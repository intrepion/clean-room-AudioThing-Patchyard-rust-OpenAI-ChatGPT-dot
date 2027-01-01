import {parseStrictJson} from './strict-json.js';
import {copyPatch} from './snapshots.js';
import {validateTransport,validateMidiTimeline} from './rack-bridge.js';
import {validSampleReference,acceptsSampleKind} from './sample-file.js';
export const SCHEMA='signalweft.patch';
export const VERSION=1;
export const MAX_PATCH_BYTES=512*1024;
export const CABLE_COLORS=Object.freeze({amber:'#e7d9a2',mint:'#8ae7c3',sky:'#8fcbf1',violet:'#c0a2f5',rose:'#f09da5',slate:'#b6c5c9'});
export function validCableLabel(label){
 return typeof label==='string'&&[...label].length>=1&&[...label].length<=64&&!/[\u0000-\u001f\u007f-\u009f\u202a-\u202e\u2066-\u2069\ud800-\udfff]/u.test(label);
}
export function patchMetadata(name='Untitled patch',tags=[]){
 const title=name.trim();
 if(!title||title.length>80||/[\u0000-\u001f]/.test(title))throw Error('Enter a patch name of 1 to 80 characters');
 const clean=[...new Set(tags.map(t=>t.trim().toLowerCase()).filter(Boolean))];
 if(clean.length>12||clean.some(t=>t.length>32||/[\u0000-\u001f]/.test(t)))throw Error('Use up to 12 tags of at most 32 characters');
 return {name:title,tags:clean};
}
export function encodePatch(model,metadata){
 const text=JSON.stringify({schema:SCHEMA,version:VERSION,metadata:patchMetadata(metadata.name,metadata.tags),patch:copyPatch(model)},null,2)+'\n';
 if(new TextEncoder().encode(text).length>MAX_PATCH_BYTES)throw Error('Patch file exceeds size limit');
 return text;
}
export function patchFilename(name){
 const safe=name.normalize('NFKD').replace(/[^a-zA-Z0-9_-]+/g,'-').replace(/^-+|-+$/g,'').slice(0,60);
 return (safe||'signalweft-patch')+'.signalweft.json';
}

import {controlsFor} from './module-controls.js';
import {newMacros,addMapping} from './macros.js';
import {addPoint} from './automation.js';
const integer=(v,min,max)=>Number.isInteger(v)&&v>=min&&v<=max;
const finite=(v,min,max)=>Number.isFinite(v)&&v>=min&&v<=max;
const object=(o,allowed,required=allowed)=>o!==null&&typeof o==='object'&&!Array.isArray(o)&&Object.getPrototypeOf(o)===Object.prototype&&Object.keys(o).every(k=>allowed.includes(k))&&required.every(k=>Object.hasOwn(o,k));
const requireShape=(condition,message)=>{if(!condition)throw Error(message);};
export function validateGroups(groups,ids){
 const used=new Set(),names=new Set();
 requireShape(Array.isArray(groups)&&groups.length<=32,'Invalid subrack groups');
 for(const g of groups){
  requireShape(object(g,['name','nodes','collapsed'])&&validCableLabel(g.name)&&!names.has(g.name)&&typeof g.collapsed==='boolean'&&Array.isArray(g.nodes)&&g.nodes.length>=2&&g.nodes.length<=256,'Invalid subrack group');
  names.add(g.name);
  for(const id of g.nodes){requireShape(ids.has(id)&&!used.has(id),'Invalid or overlapping subrack membership');used.add(id);}
 }
}
// Validate before constructing the candidate. No dynamic keys other than known numeric control IDs.
export function decodePatch(text,modules,validate){
 requireShape(typeof text==='string'&&text.length<=MAX_PATCH_BYTES&&new TextEncoder().encode(text).length<=MAX_PATCH_BYTES,'Patch file exceeds size limit');
 const doc=parseStrictJson(text);
 requireShape(object(doc,['schema','version','metadata','patch'])&&doc.schema===SCHEMA&&doc.version===VERSION,'Unsupported patch schema or version');
 requireShape(object(doc.metadata,['name','tags'])&&typeof doc.metadata.name==='string'&&Array.isArray(doc.metadata.tags)&&doc.metadata.tags.length<=12&&doc.metadata.tags.every(t=>typeof t==='string'),'Invalid patch metadata');
 const metadata=patchMetadata(doc.metadata.name,doc.metadata.tags),p=doc.patch;
 requireShape(object(p,['next','nodes','cables','macros','automation','transport','midi','groups'],['next','nodes','cables','macros','automation'])&&integer(p.next,1,1_000_000_000)&&Array.isArray(p.nodes)&&p.nodes.length<=256&&Array.isArray(p.cables)&&p.cables.length<=1024,'Invalid rack size or structure');
 const patch={next:p.next,nodes:[],cables:[],macros:newMacros(),automation:[]};
 if(Object.hasOwn(p,'transport')){validateTransport(p.transport);patch.transport=structuredClone(p.transport);}
 const ids=new Map();
 for(const n of p.nodes){
  requireShape(object(n,['id','code','x','y','hz','controls','asset','bypassed','tuning','keyMap'],['id','code','x','y'])&&integer(n.id,1,p.next-1)&&!ids.has(n.id)&&integer(n.code,0,modules.length-1)&&modules[n.code]?.code===n.code&&integer(n.x,0,8192)&&integer(n.y,0,8192),'Invalid or duplicate module');
  const panel=controlsFor(modules[n.code].name),node={id:n.id,code:n.code,x:n.x,y:n.y};
  if(Object.hasOwn(n,'bypassed')){requireShape(typeof n.bypassed==='boolean'&&modules[n.code].bypassChannels>0,'Invalid module bypass');node.bypassed=n.bypassed;}
  if(Object.hasOwn(n,'hz')){
   requireShape(panel.some(c=>c.id===0)&&finite(n.hz,40,2000),'Invalid oscillator frequency');node.hz=n.hz;
  }
  if(Object.hasOwn(n,'controls')){
   requireShape(n.controls!==null&&typeof n.controls==='object'&&!Array.isArray(n.controls)&&Object.getPrototypeOf(n.controls)===Object.prototype,'Invalid control object');
   node.controls={};
   for(const [key,value] of Object.entries(n.controls)){
    const control=panel.find(c=>String(c.id)===key);
    requireShape(control&&(control.toggle?(value===0||value===1):finite(value,control.min,control.max)&&(!control.integer||Number.isInteger(value))),'Invalid module control');
    node.controls[key]=value;
   }
  }
  if(Object.hasOwn(n,'tuning')){
   requireShape(['MIDI note / gate','Polyphonic voice bank'].includes(modules[n.code].name)&&typeof n.tuning==='string'&&n.tuning.length>0&&new TextEncoder().encode(n.tuning).length<=4096,'Invalid authored tuning');node.tuning=n.tuning;
  }
  if(Object.hasOwn(n,'keyMap')){
   requireShape(['MIDI note / gate','Polyphonic voice bank'].includes(modules[n.code].name)&&typeof n.keyMap==='string'&&n.keyMap.length>0&&new TextEncoder().encode(n.keyMap).length<=1024,'Invalid keyboard map');node.keyMap=n.keyMap;
  }
  if(Object.hasOwn(n,'asset')){
   requireShape(acceptsSampleKind(modules[n.code].name)&&validSampleReference(n.asset),'Invalid sample asset reference');
   node.asset={...n.asset};
  }
  ids.set(node.id,node);patch.nodes.push(node);
 }
 if(Object.hasOwn(p,'groups')){validateGroups(p.groups,ids);patch.groups=structuredClone(p.groups);}
 const edges=new Set();
 for(const c of p.cables){
  requireShape(object(c,['from','out','to','in','gain','color','label'],['from','out','to','in'])&&ids.has(c.from)&&ids.has(c.to)&&integer(c.out,0,modules[ids.get(c.from).code].outputs-1)&&integer(c.in,0,modules[ids.get(c.to).code].inputs-1)&&(!Object.hasOwn(c,'gain')||finite(c.gain,-2,2))&&(!Object.hasOwn(c,'color')||(typeof c.color==='string'&&Object.hasOwn(CABLE_COLORS,c.color)))&&(!Object.hasOwn(c,'label')||validCableLabel(c.label)),'Invalid cable');
  const key=[c.from,c.out,c.to,c.in].join(':');requireShape(!edges.has(key),'Duplicate cable');edges.add(key);
  patch.cables.push({...c});
 }
 requireShape(Array.isArray(p.macros)&&p.macros.length===4,'Invalid macro bank');
 for(let slot=0;slot<4;slot++){
  const macro=p.macros[slot];
  requireShape(object(macro,['value','mappings'])&&finite(macro.value,0,1)&&Array.isArray(macro.mappings)&&macro.mappings.length<=64,'Invalid macro');
  patch.macros[slot].value=macro.value;
  for(const m of macro.mappings)requireShape(object(m,['id','parameter','from','to','curve','invert'],['id','parameter','from','to'])&&addMapping(patch,modules,slot,m),'Invalid or duplicate macro mapping');
 }
 requireShape(Array.isArray(p.automation)&&p.automation.length<=128,'Invalid automation');
 for(const point of p.automation)requireShape(object(point,['slot','seconds','value'])&&addPoint(patch,point),'Invalid or duplicate automation point');
 if(Object.hasOwn(p,'midi')){patch.midi=structuredClone(p.midi);validateMidiTimeline(patch,modules);}
 validate(patch);
 return {metadata,patch};
}

// Portable clipboard data, distinct from whole patches. No file paths,
// session assets, permissions, history, or external connections are accepted.
export function encodeSubgraph(fragment){
 const text=JSON.stringify({schema:'signalweft.subgraph',version:Object.hasOwn(fragment,'macroMappings')?2:1,fragment},null,2)+'\n';
 requireShape(new TextEncoder().encode(text).length<=MAX_PATCH_BYTES,'Subgraph exceeds size limit');
 return text;
}
export function decodeSubgraph(text,modules,validate){
 requireShape(typeof text==='string'&&text.length<=MAX_PATCH_BYTES&&new TextEncoder().encode(text).length<=MAX_PATCH_BYTES,'Subgraph exceeds size limit');
 const doc=parseStrictJson(text);
 requireShape(object(doc,['schema','version','fragment'])&&doc.schema==='signalweft.subgraph'&&(doc.version===1||doc.version===2),'Unsupported subgraph schema');
 const f=doc.fragment;
 requireShape(object(f,doc.version===2?['nodes','cables','midi','macroMappings']:['nodes','cables','midi'])&&Array.isArray(f.nodes)&&f.nodes.length>0&&f.nodes.length<=256&&Array.isArray(f.cables)&&f.cables.length<=1024&&Array.isArray(f.midi)&&f.midi.length<=128,'Invalid subgraph');
 requireShape(f.nodes.every(n=>object(n,['id','code','x','y','hz','controls','bypassed','tuning','keyMap'],['id','code','x','y'])&&integer(n.id,1,999_999_999)),'Invalid subgraph module');
 const macros=newMacros();
 if(doc.version===2){
  requireShape(Array.isArray(f.macroMappings)&&f.macroMappings.length<=256,'Invalid subgraph macro mappings');
  for(const m of f.macroMappings){
   requireShape(object(m,['slot','id','parameter','from','to','curve','invert'],['slot','id','parameter','from','to'])&&integer(m.slot,0,3),'Invalid subgraph macro assignment');
   const {slot,...mapping}=m;macros[slot].mappings.push(mapping);
  }
 }
 const patch={next:Math.max(...f.nodes.map(n=>n.id))+1,nodes:f.nodes,cables:f.cables,midi:f.midi,macros,automation:[]};
 const accepted=decodePatch(JSON.stringify({schema:SCHEMA,version:VERSION,metadata:{name:'Subgraph',tags:[]},patch}),modules,validate).patch;
 return {nodes:accepted.nodes,cables:accepted.cables,midi:accepted.midi,...(doc.version===2?{macroMappings:accepted.macros.flatMap((m,slot)=>m.mappings.map(mapping=>({...mapping,slot})))}:{})};
}
