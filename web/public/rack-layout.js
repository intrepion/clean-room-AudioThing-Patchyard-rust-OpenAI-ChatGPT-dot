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
