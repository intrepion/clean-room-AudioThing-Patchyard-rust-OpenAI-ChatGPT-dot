import {controlsFor} from './module-controls.js';
export const newMacros=()=>Array.from({length:4},()=>({value:0,mappings:[]}));
const descriptor=(model,modules,id,parameter)=>{
 const node=model.nodes.find(n=>n.id===id);
 return node&&controlsFor(modules[node.code].name).find(c=>c.id===parameter&&!c.toggle&&!c.restart);
};
export const MACRO_CURVES=Object.freeze(['linear','ease-in','ease-out','smoothstep']);
export function macroResponse(value,curve='linear',invert=false){
 if(!Number.isFinite(value)||value<0||value>1||!MACRO_CURVES.includes(curve)||typeof invert!=='boolean')return null;
 const x=invert?1-value:value;
 switch(curve){
  case 'ease-in':return x*x;
  case 'ease-out':return 1-(1-x)*(1-x);
  case 'smoothstep':return x*x*(3-2*x);
  default:return x;
 }
}
const validResponse=mapping=>(!Object.hasOwn(mapping,'curve')||MACRO_CURVES.includes(mapping.curve))&&(!Object.hasOwn(mapping,'invert')||typeof mapping.invert==='boolean');
// Exactly one macro owner per target; a transfer is an explicit atomic edit.
export function mappingOwner(model,id,parameter){
 const slot=(model.macros??[]).findIndex(m=>m.mappings.some(e=>e.id===id&&e.parameter===parameter));
 return slot<0?null:slot;
}
export function transferMapping(model,modules,target,id,parameter){
 const owner=mappingOwner(model,id,parameter),destination=model.macros?.[target];
 if(owner===null||owner===target||!Number.isInteger(target)||!destination||destination.mappings.length>=64)return false;
 const original=model.macros[owner],index=original.mappings.findIndex(e=>e.id===id&&e.parameter===parameter),mapping=original.mappings[index];
 const c=descriptor(model,modules,id,parameter);
 if(!c||!validResponse(mapping)||![mapping.from,mapping.to].every(v=>Number.isFinite(v)&&v>=c.min&&v<=c.max))return false;
 destination.mappings.push({...mapping});original.mappings.splice(index,1);
 return true;
}
export function addMapping(model,modules,slot,mapping){
 const macro=model.macros?.[slot],{id,parameter,from,to}=mapping;
 const c=descriptor(model,modules,id,parameter);
 if(!macro||!c||!validResponse(mapping)||macro.mappings.length>=64||![from,to].every(v=>Number.isFinite(v)&&v>=c.min&&v<=c.max))return false;
 if(mappingOwner(model,id,parameter)!==null)return false;
 macro.mappings.push({id,parameter,from,to,...(Object.hasOwn(mapping,'curve')?{curve:mapping.curve}:{}),...(Object.hasOwn(mapping,'invert')?{invert:mapping.invert}:{})});return true;
}
export function pruneMappings(model){
 for(const macro of model.macros??[])macro.mappings=macro.mappings.filter(m=>model.nodes.some(n=>n.id===m.id));
}
export function macroEdits(model,modules,slot,value){
 const macro=model.macros?.[slot];
 if(!macro||!Number.isFinite(value)||value<0||value>1)return null;
 const edits=[];
 for(const m of macro.mappings){
  const c=descriptor(model,modules,m.id,m.parameter);
  if(!c||!validResponse(m)||![m.from,m.to].every(v=>Number.isFinite(v)&&v>=c.min&&v<=c.max))return null;
  const position=macroResponse(value,m.curve??'linear',m.invert??false);
  if(position===null)return null;
  const raw=m.from+(m.to-m.from)*position;
  const quantized=Math.min(c.max,Math.max(c.min,c.min+Math.round((raw-c.min)/c.step)*c.step));
  edits.push({id:m.id,parameter:m.parameter,value:Number(quantized.toFixed(8))});
 }
 return edits;
}
export function applyMacro(model,modules,slot,value){
 const edits=macroEdits(model,modules,slot,value);if(!edits)return null;
 model.macros[slot].value=value;
 for(const e of edits){const n=model.nodes.find(n=>n.id===e.id);(n.controls??={})[e.parameter]=e.value;}
 return edits;
}

// A detached bounded overview in slot and authored order, with target names
// sourced from the existing descriptor catalog and not arbitrary patch text.
export function macroMappingRows(model,modules){
 if(!Array.isArray(model.macros)||model.macros.length!==4)return null;
 const rows=[],seen=new Set();
 for(let slot=0;slot<model.macros.length;slot++){
  const macro=model.macros[slot];
  if(!Array.isArray(macro.mappings)||macro.mappings.length>64)return null;
  const edits=macroEdits(model,modules,slot,macro.value);if(!edits)return null;
  for(let i=0;i<macro.mappings.length;i++){
   const m=macro.mappings[i],n=model.nodes.find(n=>n.id===m.id),c=descriptor(model,modules,m.id,m.parameter),key=m.id+':'+m.parameter;
   if(seen.has(key))return null;seen.add(key);
   rows.push({slot,id:m.id,parameter:m.parameter,module:modules[n.code].name,label:c.label,from:m.from,to:m.to,curve:m.curve??'linear',invert:m.invert??false,value:edits[i].value});
  }
 }
 return rows;
}

// Edit an existing target without transferring it or changing any authored
// control value. Both endpoints and response validate before replacing one row.
export function editMapping(model,modules,slot,id,parameter,replacement){
 const macro=model.macros?.[slot],owner=mappingOwner(model,id,parameter);
 if(!macro||owner!==slot||!replacement)return false;
 const c=descriptor(model,modules,id,parameter),{from,to,curve,invert}=replacement;
 if(!c||!validResponse(replacement)||![from,to].every(v=>Number.isFinite(v)&&v>=c.min&&v<=c.max))return false;
 const index=macro.mappings.findIndex(m=>m.id===id&&m.parameter===parameter);
 macro.mappings[index]={id,parameter,from,to,...(Object.hasOwn(replacement,'curve')?{curve}:{}),...(Object.hasOwn(replacement,'invert')?{invert}:{})};return true;
}
