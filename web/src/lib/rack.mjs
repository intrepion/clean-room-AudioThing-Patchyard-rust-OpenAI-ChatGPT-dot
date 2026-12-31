export function newRack(catalog){
  const sine=catalog.find(m=>m.name==='Sine oscillator'),out=catalog.find(m=>m.name==='Stereo monitor');
  return {next:3,nodes:[{id:1,code:sine.code,x:32,y:64,hz:220},{id:2,code:out.code,x:280,y:64}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:0,to:2,in:1}]};
}
function freePlacement(nodes){
  // Preserve the original layout when its slot is free; also reuse available
  // slots after removals, and do not obscure a dragged card with a new one.
  for(let attempt=0;attempt<264;attempt++){
    const index=(nodes.length+attempt)%264;
    const x=32+(Math.floor(index/88)*4+index%4)*248,y=64+(Math.floor(index/4)%22)*340;
    if(nodes.every(n=>Math.abs(n.x-x)>=235||Math.abs(n.y-y)>=320))return {x,y};
  }
  return null;
}
export function addModule(model,code,catalog){
  if(!catalog.some(m=>m.code===code)||model.nodes.length>=256||model.next>=1_000_000_000)return false;
  const place=freePlacement(model.nodes);if(!place)return false;
  model.nodes.push({id:model.next++,code,...place});
  return true;
}
// Duplicate a complete selected subgraph, preserving controls and signed internal
// cable gains. External edges, automation ownership, and session media stay original.
export function duplicateSubgraph(model,selected,catalog,validate){
  const unique=new Set(selected);
  if(!unique.size||unique.size!==selected.length||unique.size+model.nodes.length>256)return null;
  const originals=model.nodes.filter(n=>unique.has(n.id));if(originals.length!==unique.size)return null;
  const draft={...model,nodes:model.nodes.map(n=>({...n})),cables:model.cables.map(c=>({...c}))},ids=new Map();
  for(const source of originals){
    if(!addModule(draft,source.code,catalog))return null;
    const target=draft.nodes.at(-1);ids.set(source.id,target.id);
    if(source.hz!==undefined)target.hz=source.hz;
    if(source.controls)target.controls={...source.controls};
  }
  for(const c of model.cables)if(ids.has(c.from)&&ids.has(c.to)){
    if(draft.cables.length>=1024)return null;
    draft.cables.push({...c,from:ids.get(c.from),to:ids.get(c.to)});
  }
  try{validate(draft);}catch{return null;}
  Object.assign(model,draft);return [...ids.values()];
}

export function removeModule(model,id){
  if(!model.nodes.some(n=>n.id===id))return false;
  model.nodes=model.nodes.filter(n=>n.id!==id);
  model.cables=model.cables.filter(c=>c.from!==id&&c.to!==id);
  if(model.midi)model.midi=model.midi.filter(e=>e.id!==id);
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
// An immutable origin snapshot makes pointer movement independent of intermediate
// events and clamps the entire group by one shared translation.
export function groupOrigins(model,ids){
 const unique=new Set(ids);
 if(!unique.size||unique.size!==ids.length)return null;
 const nodes=model.nodes.filter(n=>unique.has(n.id));
 return nodes.length===ids.length?nodes.map(({id,x,y})=>({id,x,y})):null;
}
export function moveGroup(model,origins,dx,dy){
 if(!origins?.length||!Number.isFinite(dx)||!Number.isFinite(dy))return false;
 const ids=new Set(origins.map(o=>o.id));
 if(ids.size!==origins.length||origins.some(o=>!Number.isInteger(o.x)||o.x<0||o.x>8192||!Number.isInteger(o.y)||o.y<0||o.y>8192))return false;
 const targets=origins.map(o=>model.nodes.find(n=>n.id===o.id));
 if(targets.some(n=>!n))return false;
 const clamp=(v,axis)=>Math.max(-Math.min(...origins.map(o=>o[axis])),Math.min(8192-Math.max(...origins.map(o=>o[axis])),Math.round(v)));
 const x=clamp(dx,'x'),y=clamp(dy,'y');
 for(let i=0;i<targets.length;i++){targets[i].x=origins[i].x+x;targets[i].y=origins[i].y+y;}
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
// Validate all proposed changes together; never leave a half-spliced cable.
export function insertOnCable(model,index,code,catalog,validate){
  const original=model.cables[index];
  const kind=catalog.find(m=>m.code===code);
  if(!original||!kind||kind.inputs<1||kind.outputs<1||model.nodes.length>=256||model.cables.length>=1024)return false;
  const draft={...model,nodes:model.nodes.map(n=>({...n})),cables:model.cables.map(c=>({...c}))};
  if(!addModule(draft,code,catalog))return false;
  const node=draft.nodes.at(-1),source=draft.nodes.find(n=>n.id===original.from),dest=draft.nodes.find(n=>n.id===original.to);
  moveModule(draft,node.id,(source.x+dest.x)/2,(source.y+dest.y)/2+200);
  draft.cables.splice(index,1,{from:original.from,out:original.out,to:node.id,in:0,gain:1},{...original,from:node.id,out:0,gain:original.gain??1});
  try{validate(draft);}catch{return false;}
  Object.assign(model,draft);return true;
}
export function connectStereoPair(model,cable,catalog,validate,auto=true){
  const a=model.nodes.find(n=>n.id===cable.from),b=model.nodes.find(n=>n.id===cable.to);
  const source=catalog.find(m=>m.code===a?.code),dest=catalog.find(m=>m.code===b?.code);
  if(!auto||!source?.stereoOut||!dest?.stereoIn||cable.out!==cable.in||cable.out>1)
    return connectCable(model,cable,validate)?1:0;
  const additions=[0,1].map(port=>({...cable,out:port,in:port})).filter(c=>!model.cables.some(e=>e.from===c.from&&e.to===c.to&&e.out===c.out&&e.in===c.in));
  if(!additions.length||model.cables.length+additions.length>1024)return 0;
  const candidate={...model,cables:[...model.cables,...additions]};
  try{validate(candidate);}catch{return 0;}
  model.cables=candidate.cables;return additions.length;
}
