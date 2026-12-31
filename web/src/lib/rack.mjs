export function newRack(catalog){
  const sine=catalog.find(m=>m.name==='Sine oscillator'),out=catalog.find(m=>m.name==='Stereo monitor');
  return {next:3,nodes:[{id:1,code:sine.code,x:32,y:64,hz:220},{id:2,code:out.code,x:280,y:64}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:0,to:2,in:1}]};
}
export function addModule(model,code,catalog){
  if(!catalog.some(m=>m.code===code)||model.nodes.length>=256)return false;
  const index=model.nodes.length;
  model.nodes.push({id:model.next++,code,x:32+(index%4)*248,y:64+Math.floor(index/4)*220});
  return true;
}
export function removeModule(model,id){
  if(!model.nodes.some(n=>n.id===id))return false;
  model.nodes=model.nodes.filter(n=>n.id!==id);
  model.cables=model.cables.filter(c=>c.from!==id&&c.to!==id);
  return true;
}
export function searchModules(catalog,query){
  const q=query.trim().toLowerCase();
  return catalog.filter(m=>m.name.toLowerCase().includes(q));
}
export function moveModule(model,id,x,y){
  const node=model.nodes.find(n=>n.id===id);
  if(!node||!Number.isFinite(x)||!Number.isFinite(y))return false;
  node.x=Math.min(8192,Math.max(0,Math.round(x)));
  node.y=Math.min(8192,Math.max(0,Math.round(y)));
  return true;
}
export function connectCable(model,cable,validate){
  if(model.cables.length>=1024)return false;
  const candidate={...model,cables:[...model.cables,{...cable}]};
  try{validate(candidate);}catch{return false;}
  model.cables=candidate.cables;
  return true;
}
export function disconnectCable(model,index){
  if(!Number.isInteger(index)||index<0||index>=model.cables.length)return false;
  model.cables.splice(index,1);return true;
}
