import {decodePatch} from './patch-file.js';
// Canonical explicit authored fields only. Stable IDs need not imply that
// two different patches produce equivalent sound.
function stable(value){
 if(Array.isArray(value))return value.map(stable);
 if(value&&typeof value==='object')return Object.fromEntries(Object.keys(value).sort().map(k=>[k,stable(value[k])]));
 return value;
}
const equal=(a,b)=>JSON.stringify(stable(a))===JSON.stringify(stable(b));
const edgeKey=c=>[c.from,c.out,c.to,c.in].join(':');
function compare(a,b,key){
 const first=new Map(a.map(v=>[key(v),v])),second=new Map(b.map(v=>[key(v),v]));
 const added=[],removed=[],changed=[];
 for(const [id,value] of second){
  if(!first.has(id))added.push(id);else if(!equal(first.get(id),value))changed.push(id);
 }
 for(const id of first.keys())if(!second.has(id))removed.push(id);
 return {added,removed,changed};
}
export function comparePresets(library,firstName,secondName,modules,validate){
 const first=library.entries.find(e=>e.metadata.name===firstName),second=library.entries.find(e=>e.metadata.name===secondName);
 if(!first||!second)throw Error('Choose two existing presets');
 const a=decodePatch(first.file,modules,validate),b=decodePatch(second.file,modules,validate);
 return {nodes:compare(a.patch.nodes,b.patch.nodes,n=>n.id),cables:compare(a.patch.cables,b.patch.cables,edgeKey),
  metadataChanged:!equal(a.metadata.tags,b.metadata.tags),
  sections:['macros','automation','transport','midi','groups'].filter(k=>!equal(a.patch[k],b.patch[k]))};
}
