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
