import {compareMidiTime} from '../../public/midi-timing.js';
export function newRack(catalog){
  const sine=catalog.find(m=>m.name==='Sine oscillator'),out=catalog.find(m=>m.name==='Stereo monitor');
  return {next:3,nodes:[{id:1,code:sine.code,x:32,y:64,hz:220},{id:2,code:out.code,x:280,y:64}],cables:[{from:1,out:0,to:2,in:0},{from:1,out:0,to:2,in:1}]};
}
function freePlacement(nodes){
  // Preserve the original layout when its slot is free; also reuse available
  // slots after removals, and do not obscure a dragged card with a new one.
  for(let attempt=0;attempt<264;attempt++){
    const index=(nodes.length+attempt)%264;
    const x=32+(Math.floor(index/80)*4+index%4)*248,y=64+(Math.floor(index/4)%20)*400;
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
// Detached authored module controls, internal edges, optional MIDI events,
// and explicit internal macro assignments. Media and macro values stay local.
export function extractSubgraph(model,selected,copyMidi=false,copyMacros=false){
 const unique=new Set(selected);
 if(!unique.size||unique.size!==selected.length)return null;
 const originals=model.nodes.filter(n=>unique.has(n.id));if(originals.length!==unique.size)return null;
 const minX=Math.min(...originals.map(n=>n.x)),minY=Math.min(...originals.map(n=>n.y));
 const nodes=originals.map(n=>({id:n.id,code:n.code,x:n.x-minX,y:n.y-minY,...(n.hz===undefined?{}:{hz:n.hz}),...(n.bypassed===undefined?{}:{bypassed:n.bypassed}),...(n.controls?{controls:{...n.controls}}:{}),...(n.tuning===undefined?{}:{tuning:n.tuning}),...(n.keyMap===undefined?{}:{keyMap:n.keyMap})}));
 const cables=model.cables.filter(c=>unique.has(c.from)&&unique.has(c.to)).map(c=>({...c}));
 const midi=copyMidi?(model.midi??[]).filter(e=>unique.has(e.id)).map(e=>({...e})):[];
 const macroMappings=copyMacros?(model.macros??[]).flatMap((macro,slot)=>macro.mappings.filter(m=>unique.has(m.id)).map(m=>({...m,slot}))):[];
 return {nodes,cables,midi,...(copyMacros?{macroMappings}:{})};
}
function groupPlacement(existing,nodes){
 const width=Math.max(...nodes.map(n=>n.x)),height=Math.max(...nodes.map(n=>n.y));
 const maxX=8192-width,maxY=8192-height;
 if(maxX<0||maxY<0)return null;
 // Try a complete translated layout; never independently place cards.
 const xs=[...new Set([...Array.from({length:34},(_,i)=>32+248*i).filter(x=>x<=maxX),0,maxX])];
 const ys=[...new Set([...Array.from({length:25},(_,i)=>64+340*i).filter(y=>y<=maxY),0,maxY])];
 const fits=(x,y)=>nodes.every(n=>existing.every(e=>Math.abs(e.x-(n.x+x))>=235||Math.abs(e.y-(n.y+y))>=320));
 for(const y of ys)for(const x of xs)if(fits(x,y))return {x,y};
 return null;
}
// Candidate validation is atomic; accepted copies preserve layout, use new IDs,
// and retain ordering of equal-time MIDI events.
export function appendSubgraph(model,fragment,catalog,validate,options={}){
 const mappings=fragment?.macroMappings??[];
 if(!Array.isArray(mappings)||mappings.length>256)return null;
 if(mappings.length&&(!['preserve','omit'].includes(options.macroPolicy)||options.macroPolicy==='preserve'&&typeof options.addMapping!=='function'))return null;
 if(!fragment?.nodes?.length||fragment.nodes.length+model.nodes.length>256||fragment.cables.length+model.cables.length>1024||
    fragment.midi.length+(model.midi?.length??0)>128||model.next+fragment.nodes.length>1_000_000_000)return null;
 const sourceIds=new Set(fragment.nodes.map(n=>n.id));
 if(sourceIds.size!==fragment.nodes.length||fragment.nodes.some(n=>!catalog.some(m=>m.code===n.code)||!Number.isInteger(n.x)||n.x<0||n.x>8192||!Number.isInteger(n.y)||n.y<0||n.y>8192)||
    fragment.cables.some(c=>!sourceIds.has(c.from)||!sourceIds.has(c.to))||fragment.midi.some(e=>!sourceIds.has(e.id)))return null;
 const place=groupPlacement(model.nodes,fragment.nodes);if(!place)return null;
 const draft=structuredClone(model),ids=new Map();
 for(const source of fragment.nodes){
  const id=draft.next++;ids.set(source.id,id);
  draft.nodes.push({id,code:source.code,x:source.x+place.x,y:source.y+place.y,...(source.hz===undefined?{}:{hz:source.hz}),...(source.bypassed===undefined?{}:{bypassed:source.bypassed}),...(source.controls?{controls:{...source.controls}}:{}),...(source.tuning===undefined?{}:{tuning:source.tuning}),...(source.keyMap===undefined?{}:{keyMap:source.keyMap})});
 }
 for(const c of fragment.cables)draft.cables.push({...c,from:ids.get(c.from),to:ids.get(c.to)});
 if(fragment.midi.length)draft.midi=[...(draft.midi??[]),...fragment.midi.map(e=>({...e,id:ids.get(e.id)}))].sort(compareMidiTime);
 if(options.macroPolicy==='preserve')for(const m of mappings){
  const {slot,...mapping}=m;
  if(!ids.has(m.id)||!Number.isInteger(slot)||slot<0||slot>3||!options.addMapping(draft,catalog,slot,{...mapping,id:ids.get(m.id)}))return null;
 }
 try{validate(draft);}catch{return null;}
 Object.assign(model,draft);return [...ids.values()];
}
export function duplicateSubgraph(model,selected,catalog,validate,copyMidi=false){
 const fragment=extractSubgraph(model,selected,copyMidi);
 return fragment?appendSubgraph(model,fragment,catalog,validate):null;
}

export function removeModule(model,id){
  if(!model.nodes.some(n=>n.id===id))return false;
  model.nodes=model.nodes.filter(n=>n.id!==id);
  model.cables=model.cables.filter(c=>c.from!==id&&c.to!==id);
  if(model.midi)model.midi=model.midi.filter(e=>e.id!==id);
  if(model.groups)model.groups=model.groups.map(g=>({...g,nodes:g.nodes.filter(n=>n!==id)})).filter(g=>g.nodes.length>=2);
  return true;
}
// A collapsed subrack exposes each unconnected or externally connected socket;
// an internal-only socket stays hidden until expansion.
export function boundaryPorts(model,group,catalog){
 const members=new Set(group.nodes),ports=[];
 for(const n of model.nodes.filter(n=>members.has(n.id))){
  const kind=catalog.find(m=>m.code===n.code);if(!kind)continue;
  for(const [side,count] of [['in',kind.inputs],['out',kind.outputs]])for(let index=0;index<count;index++){
   const edges=model.cables.filter(c=>side==='in'?c.to===n.id&&c.in===index:c.from===n.id&&c.out===index);
   if(!edges.length||edges.some(c=>!members.has(side==='in'?c.from:c.to)))ports.push({id:n.id,side,index});
  }
 }
 return ports;
}
// Remove a dry-bypassable processor, composing the matching input/output
// gains. Auxiliary connections are intentionally discarded; no cross-channel
// mapping, ambiguous duplicate, out-of-range gain, or feedback is introduced.
export function removeAndReconnect(model,id,catalog,validate){
 const source=model.nodes.find(n=>n.id===id),channels=catalog.find(m=>m.code===source?.code)?.bypassChannels??0;
 if(!source||!channels)return false;
 const inbound=model.cables.filter(c=>c.to===id&&c.from!==id&&c.in<channels);
 const outbound=model.cables.filter(c=>c.from===id&&c.to!==id&&c.out<channels);
 if(!inbound.length||!outbound.length||model.cables.some(c=>c.from===id&&c.to===id))return false;
 const draft=structuredClone(model);
 removeModule(draft,id);
 const edges=new Set(draft.cables.map(c=>[c.from,c.out,c.to,c.in].join(':')));
 let created=0;
 for(const a of inbound)for(const b of outbound)if(a.in===b.out){
  const gain=(a.gain??1)*(b.gain??1),key=[a.from,a.out,b.to,b.in].join(':');
  if(!Number.isFinite(gain)||Math.abs(gain)>2||edges.has(key)||draft.cables.length>=1024)return false;
  edges.add(key);draft.cables.push({...b,from:a.from,out:a.out,gain:gain===0?0:gain});created++;
 }
 if(!created)return false;
 // Keep remaining macro ownership; discard only mappings of removed node.
 for(const macro of draft.macros??[])macro.mappings=macro.mappings.filter(m=>m.id!==id);
 try{validate(draft);}catch{return false;}
 Object.assign(model,draft);return true;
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

// Insert a manually requested, finite alignment delay on exactly one existing
// cable. The candidate is detached, including the authored delay value, before
// resource/graph validation. No other route, label, or gain is altered.
export function insertAlignmentOnRoute(model,hint,catalog,validate){
 if(!hint||!Number.isInteger(hint.frames)||hint.frames<1||hint.frames>16384)return false;
 const kind=catalog.find(m=>m.name==='Stereo latency alignment'&&m.inputs===2&&m.outputs===2);
 const index=model.cables.findIndex(c=>c.from===hint.from&&c.out===hint.out&&c.to===hint.to&&c.in===hint.in);
 if(!kind||index<0||model.cables.length>=1024||(model.cables[index].gain??1)===0)return false;
 const draft=structuredClone(model),original=draft.cables[index];
 if(!addModule(draft,kind.code,catalog))return false;
 const node=draft.nodes.at(-1);node.controls={641:hint.frames};
 draft.cables.splice(index,1,{from:original.from,out:original.out,to:node.id,in:0,gain:1},{...original,from:node.id,out:0});
 try{validate(draft);}catch{return false;}
 Object.assign(model,draft);return true;
}

// A true stereo pair can use one alignment module rather than two independent
// buffers. Both cables are validated and committed as a single transaction.
export function insertAlignmentOnStereoPair(model,pair,catalog,validate){
 if(!Array.isArray(pair)||pair.length!==2)return false;
 const [a,b]=pair;
 if(!a||!b||!Number.isInteger(a.frames)||a.frames<1||a.frames>16384||a.frames!==b.frames||a.from!==b.from||a.to!==b.to||a.out!==a.in||b.out!==b.in||!([a.out,b.out].sort().join(',')==='0,1'))return false;
 const source=catalog.find(m=>m.code===model.nodes.find(n=>n.id===a.from)?.code),sink=catalog.find(m=>m.code===model.nodes.find(n=>n.id===a.to)?.code),kind=catalog.find(m=>m.name==='Stereo latency alignment'&&m.inputs===2&&m.outputs===2);
 if(!source?.stereoOut||!sink?.stereoIn||!kind||model.cables.length>1022)return false;
 const indexes=pair.map(h=>model.cables.findIndex(c=>c.from===h.from&&c.to===h.to&&c.out===h.out&&c.in===h.in));
 if(indexes.some(i=>i<0||(model.cables[i].gain??1)===0))return false;
 const draft=structuredClone(model);if(!addModule(draft,kind.code,catalog))return false;
 const node=draft.nodes.at(-1);node.controls={641:a.frames};
 draft.cables=draft.cables.flatMap((c,i)=>indexes.includes(i)?[{from:c.from,out:c.out,to:node.id,in:c.in,gain:1},{...c,from:node.id,out:c.in}]:[c]);
 try{validate(draft);}catch{return false;}
 Object.assign(model,draft);return true;
}
