import {encodePatch,patchMetadata,SCHEMA,VERSION} from './patch-file.js';
import {controlsFor} from './module-controls.js';
export const LIBRARY_KEY='signalweft.presets.v1';
const MAX_ENTRIES=64,MAX_SIZE=2*1024*1024;
export function newLibrary(){return {version:1,entries:[],recent:[]};}
export function readLibrary(storage){
 const raw=storage.getItem(LIBRARY_KEY);if(raw===null)return newLibrary();
 if(raw.length>MAX_SIZE)throw Error('Preset library too large');
 const value=JSON.parse(raw);
 if(value.version!==1||!Array.isArray(value.entries)||value.entries.length>MAX_ENTRIES)throw Error('Invalid preset library');
 const names=new Set();
 const entries=value.entries.map(entry=>{
  if(typeof entry.file!=='string')throw Error('Invalid preset entry');
  const doc=JSON.parse(entry.file);
  if(doc.schema!==SCHEMA||doc.version!==VERSION)throw Error('Unsupported preset file');
  const metadata=patchMetadata(doc.metadata.name,doc.metadata.tags);
  const key=metadata.name.toLowerCase();if(names.has(key))throw Error('Duplicate preset names');names.add(key);
  return {metadata,file:entry.file,favorite:entry.favorite===true};
 });
 const recent=Array.isArray(value.recent)?[...new Set(value.recent.filter(n=>entries.some(e=>e.metadata.name===n)))].slice(0,10):[];
 return {version:1,entries,recent};
}
export function writeLibrary(storage,library){
 const text=JSON.stringify(library);
 if(library.entries.length>MAX_ENTRIES||new TextEncoder().encode(text).length>MAX_SIZE)throw Error('Preset library is full');
 storage.setItem(LIBRARY_KEY,text);
}
export function savePreset(library,model,metadata){
 const file=encodePatch(model,metadata),title=patchMetadata(metadata.name,metadata.tags);
 if(library.entries.length>=MAX_ENTRIES||library.entries.some(e=>e.metadata.name.toLowerCase()===title.name.toLowerCase()))throw Error('Choose a unique preset name or delete an old preset');
 return {...library,entries:[...library.entries,{metadata:title,file,favorite:false}]};
}
export function removePreset(library,name){
 return {...library,entries:library.entries.filter(e=>e.metadata.name!==name),recent:library.recent.filter(n=>n!==name)};
}
// Index only known module names and explicitly authored controls, never
// arbitrary fields from stored text. Cache per immutable preset entry.
const indexCache=new WeakMap();
export function presetContent(entry,modules){
 const cached=indexCache.get(entry);if(cached?.modules===modules)return cached.rows;
 let rows=[];
 try{
  const doc=JSON.parse(entry.file);
  if(doc.schema!==SCHEMA||doc.version!==VERSION||!Array.isArray(doc.patch?.nodes)||doc.patch.nodes.length>256)throw Error('Invalid preset content');
  rows=doc.patch.nodes.flatMap(n=>{
   const kind=modules[n.code];if(!kind||kind.code!==n.code)return [];
   const controls=controlsFor(kind.name).filter(c=>Object.hasOwn(n.controls??{},String(c.id))||c.id===0&&n.hz!==undefined).flatMap(c=>{
    const value=n.controls?.[c.id]??n.hz;return Number.isFinite(value)?[{id:c.id,label:c.label,value}]:[];
   });
   return [{code:kind.code,name:kind.name,controls}];
  });
 }catch{}
 indexCache.set(entry,{modules,rows});return rows;
}
// Each word must occur in a title or tag; tag filters are exact.
export function searchPresets(library,query='',tag='',mode='all',options={}){
 const terms=query.trim().toLowerCase().split(/\s+/).filter(Boolean),filter=tag.trim().toLowerCase();
 const source=mode==='recent'?library.recent.map(name=>library.entries.find(e=>e.metadata.name===name)).filter(Boolean):library.entries;
 return source.filter(e=>{
  if(mode==='favorites'&&!e.favorite)return false;
  const rows=options.modules?presetContent(e,options.modules):[];
  const hasContentFilter=options.kind!==undefined||options.parameter!==undefined;
  if(hasContentFilter&&!rows.some(r=>(options.kind===undefined||r.code===options.kind)&&(options.parameter===undefined||r.controls.some(c=>c.id===options.parameter))))return false;
  const text=[e.metadata.name,...e.metadata.tags,...rows.flatMap(r=>[r.name,...r.controls.flatMap(c=>[c.label,String(c.value)])])].join(' ').toLowerCase();
  return terms.every(t=>text.includes(t))&&(!filter||e.metadata.tags.includes(filter));
 });
}

export function toggleFavorite(library,name){
 return {...library,entries:library.entries.map(e=>e.metadata.name===name?{...e,favorite:!e.favorite}:e)};
}
export function markRecent(library,name){
 if(!library.entries.some(e=>e.metadata.name===name))return library;
 return {...library,recent:[name,...library.recent.filter(n=>n!==name)].slice(0,10)};
}
