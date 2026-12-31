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
