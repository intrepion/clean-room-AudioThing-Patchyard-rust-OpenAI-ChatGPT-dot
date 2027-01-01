import {CABLE_COLORS,validCableLabel} from './patch-file.js';
export const CABLE_PAGE_SIZE=24;
export const cableKey=c=>[c.from,c.out,c.to,c.in].join(':');
// Build a bounded, stable view keyed by authored endpoints, not row index.
export function cableTable(model,catalog,query='',requestedPage=0){
 if(!Array.isArray(model.nodes)||model.nodes.length>256||!Array.isArray(model.cables)||model.cables.length>1024||
  !Array.isArray(catalog)||typeof query!=='string'||query.length>256||!Number.isSafeInteger(requestedPage))return null;
 const nodes=new Map(model.nodes.map(n=>[n.id,n])),names=new Map(catalog.map(m=>[m.code,m.name]));
 if(nodes.size!==model.nodes.length)return null;
 const seen=new Set(),rows=[],terms=query.trim().toLowerCase().split(/\s+/).filter(Boolean);
 for(const c of model.cables){
  const a=nodes.get(c.from),b=nodes.get(c.to),key=cableKey(c);
  if(!a||!b||!names.has(a.code)||!names.has(b.code)||seen.has(key))return null;
  seen.add(key);
  const source=names.get(a.code)+' '+a.id+' output '+(c.out+1),destination=names.get(b.code)+' '+b.id+' input '+(c.in+1);
  const label=source+' → '+destination,search=(label+' '+(c.label??'')).toLowerCase();
  if(terms.every(t=>search.includes(t)))rows.push({key,label,cable:c});
 }
 const total=rows.length,pages=Math.max(1,Math.ceil(total/CABLE_PAGE_SIZE)),page=Math.min(pages-1,Math.max(0,requestedPage));
 return {rows:rows.slice(page*CABLE_PAGE_SIZE,(page+1)*CABLE_PAGE_SIZE),total,pages,page};
}

function selectedCableKeys(model,keys){
 if(!Array.isArray(keys)||!keys.length||keys.length>1024||!Array.isArray(model.cables)||model.cables.length>1024)return null;
 const selected=new Set(keys),present=new Set(model.cables.map(cableKey));
 if(selected.size!==keys.length||present.size!==model.cables.length||keys.some(k=>!present.has(k)))return null;
 return selected;
}
// Detached cable metadata transaction. Omitted properties do not change.
export function bulkCableMetadata(model,keys,edits){
 const selected=selectedCableKeys(model,keys);if(!selected||!edits||typeof edits!=='object'||Array.isArray(edits))return null;
 const fields=Object.keys(edits);if(!fields.length||fields.some(k=>k!=='label'&&k!=='color'))return null;
 const label=edits.label,color=edits.color;
 if(Object.hasOwn(edits,'label')&&(typeof label!=='string'||label!==''&&!validCableLabel(label)))return null;
 if(Object.hasOwn(edits,'color')&&(typeof color!=='string'||color!=='auto'&&!Object.hasOwn(CABLE_COLORS,color)))return null;
 return model.cables.map(c=>{
  if(!selected.has(cableKey(c)))return c;
  const next={...c};
  if(Object.hasOwn(edits,'label')){if(label)next.label=label;else delete next.label;}
  if(Object.hasOwn(edits,'color')){if(color==='auto')delete next.color;else next.color=color;}
  return next;
 });
}

// Detached exact signed scaling. A single out-of-range value rejects the
// entire operation; unselected edges and presentation are unchanged.
export function bulkCableGain(model,keys,factor){
 const selected=selectedCableKeys(model,keys);
 if(!selected||typeof factor!=='number'||!Number.isFinite(factor)||Math.abs(factor)>2)return null;
 const result=[];
 for(const c of model.cables){
  if(!selected.has(cableKey(c))){result.push(c);continue;}
  const gain=(c.gain??1)*factor;
  if(!Number.isFinite(gain)||Math.abs(gain)>2)return null;
  result.push({...c,gain:gain===0?0:gain});
 }
 return result;
}

export function bulkCableRemoval(model,keys){
 const selected=selectedCableKeys(model,keys);
 return selected?model.cables.filter(c=>!selected.has(cableKey(c))):null;
}
