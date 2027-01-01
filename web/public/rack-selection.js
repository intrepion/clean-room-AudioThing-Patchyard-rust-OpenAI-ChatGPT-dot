// Selection is derived from authored identities, never the current signal state.
// It is detached, bounded by the existing patch limits, and handles cycles.
export function graphSelection(model,seeds,mode){
 if(!['adjacent','upstream','downstream','connected'].includes(mode))return null;
 if(!Array.isArray(seeds)||!seeds.length||seeds.length>256)return null;
 if(!Array.isArray(model.nodes)||model.nodes.length>256||!Array.isArray(model.cables)||model.cables.length>1024)return null;
 const ids=model.nodes.map(n=>n.id),known=new Set(ids),found=new Set(seeds);
 if(known.size!==ids.length||found.size!==seeds.length||seeds.some(id=>!known.has(id)))return null;
 const links=new Map(ids.map(id=>[id,[]]));
 for(const {from,to} of model.cables){
  if(!known.has(from)||!known.has(to))return null;
  if(mode!=='upstream')links.get(from).push(to);
  if(mode!=='downstream')links.get(to).push(from);
 }
 const queue=[...seeds];
 for(let i=0;i<queue.length;i++){
  for(const id of links.get(queue[i])){
   if(found.has(id))continue;
   found.add(id);
   if(mode!=='adjacent')queue.push(id);
  }
 }
 return ids.filter(id=>found.has(id));
}

// Choose a known authored type and either replace or extend current selection.
export function kindSelection(model,code,seeds,extend){
 if(!Number.isInteger(code)||code<0||typeof extend!=='boolean')return null;
 if(!Array.isArray(model.nodes)||model.nodes.length>256||!Array.isArray(seeds)||seeds.length>256)return null;
 const ids=model.nodes.map(n=>n.id),known=new Set(ids),prior=new Set(seeds);
 if(known.size!==ids.length||prior.size!==seeds.length||seeds.some(id=>!known.has(id)))return null;
 if(!model.nodes.some(n=>n.code===code))return null;
 return model.nodes.filter(n=>n.code===code||(extend&&prior.has(n.id))).map(n=>n.id);
}
