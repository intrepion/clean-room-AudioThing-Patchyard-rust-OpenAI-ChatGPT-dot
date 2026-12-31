const MAX_SNAPSHOTS=16;
// Only patch data; never include device permission, active audio, history, or UI selection.
export function copyPatch(model){
 return structuredClone({next:model.next,nodes:model.nodes,cables:model.cables,macros:model.macros,automation:model.automation??[],...(model.transport===undefined?{}:{transport:model.transport}),...(model.midi===undefined?{}:{midi:model.midi}),...(model.groups===undefined?{}:{groups:model.groups})});
}
function freezeTree(value){
 if(value&&typeof value==='object'){for(const v of Object.values(value))freezeTree(v);Object.freeze(value);}
 return value;
}
export function captureSnapshot(snapshots,model,name){
 const title=name.trim();
 if(!title||title.length>80||snapshots.length>=MAX_SNAPSHOTS||snapshots.some(s=>s.name.toLowerCase()===title.toLowerCase()))return false;
 snapshots.push(freezeTree({name:title,patch:copyPatch(model)}));return true;
}
export function deleteSnapshot(snapshots,index){
 if(!Number.isInteger(index)||index<0||index>=snapshots.length)return false;
 snapshots.splice(index,1);return true;
}
export function snapshotDifference(snapshot,model){
 const previous=snapshot.patch;
 const equivalent=(a,b)=>JSON.stringify(a)===JSON.stringify(b);
 const changed=previous.nodes.filter(n=>!equivalent(n,model.nodes.find(m=>m.id===n.id))).length;
 const added=model.nodes.filter(n=>!previous.nodes.some(m=>m.id===n.id)).length;
 return {nodes:previous.nodes.length,cables:previous.cables.length,
  changed:changed+added,connectionsChanged:!equivalent(previous.cables,model.cables),
  groupsChanged:!equivalent(previous.groups??[],model.groups??[]),macrosChanged:!equivalent(previous.macros,model.macros),automationChanged:!equivalent(previous.automation,model.automation??[])};
}
// Prepare a detached candidate; commit it only after graph and automation validation.
export function recallSnapshot(snapshot,validate){
 try{
  const candidate=copyPatch(snapshot.patch);
  validate(candidate);
  return candidate;
 }catch{return null;}
}

// Intermediate blends keep the left presentation and stable node/cable identities.
// Never interpolate a discrete, restart-only, asset, bypass, or timeline change.
import {controlsFor,controlValue} from './module-controls.js';
export function blendSnapshots(left,right,t,modules,validate){
 if(!left?.patch||!right?.patch||!Number.isFinite(t)||t<0||t>1)throw Error('Choose two snapshots and a blend between 0 and 100%.');
 const a=copyPatch(left.patch),b=copyPatch(right.patch),same=(x,y)=>JSON.stringify(x)===JSON.stringify(y);
 if(t===0||t===1){const endpoint=t===0?a:b;validate(endpoint);return endpoint;}
 validate(a);validate(b);
 if(a.nodes.length!==b.nodes.length||a.cables.length!==b.cables.length||
    !same(a.automation,b.automation)||!same(a.transport,b.transport)||!same(a.midi,b.midi)||
    !same(a.macros.map(m=>m.mappings),b.macros.map(m=>m.mappings)))throw Error('Blend requires matching topology, automation, transport, MIDI, and macro mappings.');
 const mix=(x,y)=>x+(y-x)*t;
 for(let i=0;i<a.nodes.length;i++){
  const n=a.nodes[i],other=b.nodes[i];
  if(n.id!==other.id||n.code!==other.code||Boolean(n.bypassed)!==Boolean(other.bypassed)||!same(n.asset,other.asset))throw Error('Blend cannot change module identity, bypass, or sample references.');
  for(const control of controlsFor(modules[n.code].name)){
   const from=controlValue(n,control),to=controlValue(other,control);
   if(from===to)continue;
   if(control.toggle||control.integer||control.restart)throw Error('Non-interpolable control: '+control.label+'. Use an exact endpoint.');
   (n.controls??={})[control.id]=mix(from,to);
  }
 }
 for(let i=0;i<a.cables.length;i++){
  const c=a.cables[i],other=b.cables[i];
  if(c.from!==other.from||c.out!==other.out||c.to!==other.to||c.in!==other.in)throw Error('Blend cannot change cable endpoints.');
  const from=c.gain??1,to=other.gain??1;if(from!==to)c.gain=mix(from,to);
 }
 for(let i=0;i<a.macros.length;i++)a.macros[i].value=mix(a.macros[i].value,b.macros[i].value);
 a.next=Math.max(a.next,b.next);
 validate(a);return a;
}
