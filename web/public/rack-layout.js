const validCoordinate=v=>Number.isInteger(v)&&v>=0&&v<=8192;
// Preserve routing and identity. Collapsed subracks must be expanded first.
function selectedAnchors(model,ids,min){
 if(!Array.isArray(ids)||ids.length<min||ids.length>256||!Array.isArray(model.nodes)||model.nodes.length>256)return null;
 const selected=new Set(ids);
 if(selected.size!==ids.length||(model.groups??[]).some(g=>g.collapsed&&g.nodes.some(id=>selected.has(id))))return null;
 const nodes=model.nodes.filter(n=>selected.has(n.id));
 if(nodes.length!==ids.length||new Set(nodes.map(n=>n.id)).size!==ids.length||nodes.some(n=>!validCoordinate(n.x)||!validCoordinate(n.y)))return null;
 return nodes.map(({id,x,y})=>({id,x,y}));
}
export function alignAnchors(model,ids,axis,edge){
 if(!['x','y'].includes(axis)||!['low','mid','high'].includes(edge))return null;
 const nodes=selectedAnchors(model,ids,2);if(!nodes)return null;
 const values=nodes.map(n=>n[axis]),min=Math.min(...values),max=Math.max(...values);
 const value=edge==='low'?min:edge==='high'?max:Math.round((min+max)/2);
 return nodes.map(n=>({...n,[axis]:value}));
}

// Anchor distribution preserves endpoints and other-axis coordinates. It does
// not claim card non-overlap when the selected endpoint span is too narrow.
export function distributeAnchors(model,ids,axis){
 if(!['x','y'].includes(axis))return null;
 const nodes=selectedAnchors(model,ids,3);if(!nodes)return null;
 const ordered=[...nodes].sort((a,b)=>a[axis]-b[axis]||a.id-b.id);
 const lo=ordered[0][axis],hi=ordered.at(-1)[axis];
 if(lo===hi)return null;
 const values=new Map(ordered.map((n,i)=>[n.id,Math.round(lo+(hi-lo)*i/(ordered.length-1))]));
 return nodes.map(n=>({...n,[axis]:values.get(n.id)}));
}

export const MOVEMENT_GRID=20;
// Snap translation, not each card; relative offsets remain rigid. The caller
// applies the existing whole-group bound and handles cancellation.
export function snapTranslation(dx,dy,enabled){
 if(!Number.isFinite(dx)||!Number.isFinite(dy)||typeof enabled!=='boolean')return null;
 if(!enabled)return [dx,dy];
 const snap=value=>Math.sign(value)*Math.round(Math.abs(value)/MOVEMENT_GRID)*MOVEMENT_GRID||0;
 return [snap(dx),snap(dy)];
}
export function keyboardMovementStep(fine,enabled){
 return fine?1:enabled?MOVEMENT_GRID:10;
}

const LAYOUT_GAP=20,LAYOUT_LIMIT=8192;
const sizeOK=n=>Number.isInteger(n)&&n>0&&n<=LAYOUT_LIMIT;
const rectOK=r=>r&&validCoordinate(r.x)&&validCoordinate(r.y)&&sizeOK(r.width)&&sizeOK(r.height);
// The selected induced DAG is placed in depth columns. Use a conservative
// rectangular footprint to avoid unselected card rectangles; reject if it
// cannot fit rather than moving unrelated modules or stacking cards.
export function previewDagLayout(model,ids,sizes,obstacles){
 const anchors=selectedAnchors(model,ids,2);
 if(!anchors||!Array.isArray(sizes)||sizes.length!==anchors.length||!Array.isArray(obstacles)||obstacles.length>256||obstacles.some(o=>!rectOK(o)))return null;
 if(!Array.isArray(model.cables)||model.cables.length>1024)return null;
 const ordered=[...anchors].sort((a,b)=>a.id-b.id),nodes=new Set(ordered.map(n=>n.id)),dimensions=new Map(sizes.map(s=>[s.id,s]));
 if(dimensions.size!==nodes.size||ordered.some(n=>{const s=dimensions.get(n.id);return !s||!sizeOK(s.width)||!sizeOK(s.height);}))return null;
 const next=new Map(ordered.map(n=>[n.id,[]])),indegree=new Map(ordered.map(n=>[n.id,0])),depth=new Map(ordered.map(n=>[n.id,0]));
 for(const {from,to} of model.cables){
  if(!nodes.has(from)||!nodes.has(to))continue;
  next.get(from).push(to);indegree.set(to,indegree.get(to)+1);
 }
 const queue=ordered.filter(n=>indegree.get(n.id)===0).map(n=>n.id);
 for(let i=0;i<queue.length;i++){
  const id=queue[i];
  for(const other of next.get(id)){
   depth.set(other,Math.max(depth.get(other),depth.get(id)+1));const d=indegree.get(other)-1;indegree.set(other,d);
   if(d===0)queue.push(other);
  }
 }
 if(queue.length!==ordered.length)return null;
 const columns=Array.from({length:1+Math.max(...depth.values())},()=>[]);
 for(const n of ordered)columns[depth.get(n.id)].push(n.id);
 const layout=[];let x=0,height=0;
 for(const col of columns){
  let y=0,maxWidth=0;
  for(const id of col){const s=dimensions.get(id);layout.push({id,x,y});y+=s.height+LAYOUT_GAP;maxWidth=Math.max(maxWidth,s.width);}
  height=Math.max(height,y-LAYOUT_GAP);x+=maxWidth+LAYOUT_GAP;
 }
 const width=x-LAYOUT_GAP;
 if(width>LAYOUT_LIMIT||height>LAYOUT_LIMIT)return null;
 const fits=(x,y)=>x>=0&&y>=0&&x+width<=LAYOUT_LIMIT&&y+height<=LAYOUT_LIMIT&&obstacles.every(o=>
  x+width+LAYOUT_GAP<=o.x||o.x+o.width+LAYOUT_GAP<=x||y+height+LAYOUT_GAP<=o.y||o.y+o.height+LAYOUT_GAP<=y);
 let ox=Math.min(...anchors.map(n=>n.x)),oy=Math.min(...anchors.map(n=>n.y));
 if(!fits(ox,oy)){
  const xs=[...new Set([0,...obstacles.map(o=>o.x+o.width+LAYOUT_GAP)])].sort((a,b)=>a-b);
  const ys=[...new Set([0,...obstacles.map(o=>o.y+o.height+LAYOUT_GAP)])].sort((a,b)=>a-b);
  let found=false;
  search:for(const y of ys)for(const x of xs)if(fits(x,y)){ox=x;oy=y;found=true;break search;}
  if(!found)return null;
 }
 const positions=new Map(layout.map(n=>[n.id,{x:n.x+ox,y:n.y+oy}]));
 return anchors.map(n=>({id:n.id,...positions.get(n.id)}));
}
