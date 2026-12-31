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
