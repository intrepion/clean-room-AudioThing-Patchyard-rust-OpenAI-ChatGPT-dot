import {parseStrictJson} from './strict-json.js';
import {encodePatch,decodePatch,patchMetadata,SCHEMA,VERSION} from './patch-file.js';
import {controlsFor} from './module-controls.js';
export const LIBRARY_KEY='signalweft.presets.v1';
export const LIBRARY_PREVIOUS_KEY='signalweft.presets.previous.v1';
const MAX_ENTRIES=64,MAX_SIZE=2*1024*1024;
export function newLibrary(){return {version:1,entries:[],recent:[]};}
export function readLibrary(storage){
 const raw=storage.getItem(LIBRARY_KEY);if(raw===null)return newLibrary();
 if(raw.length>MAX_SIZE)throw Error('Preset library too large');
 const value=parseStrictJson(raw);
 if(value.version!==1||!Array.isArray(value.entries)||value.entries.length>MAX_ENTRIES)throw Error('Invalid preset library');
 const names=new Set();
 const entries=value.entries.map(entry=>{
  if(typeof entry.file!=='string')throw Error('Invalid preset entry');
  const doc=parseStrictJson(entry.file);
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
  const doc=parseStrictJson(entry.file);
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

// Explicit portable library transfer. Tags and favorites travel with patches;
// local data is never overwritten by a different preset with the same name.
export const MAX_LIBRARY_BYTES=MAX_SIZE;
const exactObject=(v,keys)=>v&&typeof v==='object'&&Object.getPrototypeOf(v)===Object.prototype&&Object.keys(v).length===keys.length&&keys.every(k=>Object.hasOwn(v,k));
const bytes=text=>new TextEncoder().encode(text).length;
export function exportPresetBundle(library){
 const text=JSON.stringify({schema:'signalweft.preset-library',version:1,entries:library.entries.map(e=>({file:e.file,favorite:e.favorite===true})),recent:library.recent});
 if(library.entries.length>MAX_ENTRIES||bytes(text)>MAX_SIZE)throw Error('Preset bundle exceeds size limit');
 return text;
}
// Parse once, with the existing strict schema and patch validation. A review
// can classify conflicts without changing storage or the current patch.
function decodePresetBundle(raw,modules,validate){
 if(typeof raw!=='string'||raw.length>MAX_SIZE||bytes(raw)>MAX_SIZE)throw Error('Preset bundle exceeds size limit');
 const doc=parseStrictJson(raw);
 if(!exactObject(doc,['schema','version','entries','recent'])||doc.schema!=='signalweft.preset-library'||doc.version!==1||!Array.isArray(doc.entries)||doc.entries.length>MAX_ENTRIES||!Array.isArray(doc.recent)||doc.recent.length>10)throw Error('Invalid preset bundle');
 const incoming=new Set(),names=new Set(),entries=[];
 for(const entry of doc.entries){
  if(!exactObject(entry,['file','favorite'])||typeof entry.file!=='string'||typeof entry.favorite!=='boolean')throw Error('Invalid preset bundle entry');
  const {metadata,patch}=decodePatch(entry.file,modules,validate),name=metadata.name.toLowerCase(),file=encodePatch(patch,metadata);
  if(incoming.has(name))throw Error('Duplicate preset names in bundle');
  incoming.add(name);names.add(metadata.name);entries.push({metadata,file,favorite:entry.favorite});
 }
 if(doc.recent.some(n=>typeof n!=='string'||!names.has(n))||new Set(doc.recent).size!==doc.recent.length)throw Error('Invalid preset recent list');
 return {entries,recent:doc.recent};
}
function mergeDecoded(library,incoming,modules,validate){
 const entries=library.entries.map(e=>({...e})),canonicalNames=new Map(),rows=[];
 for(const entry of incoming.entries){
  const {metadata,file}=entry,name=metadata.name.toLowerCase(),existing=entries.find(e=>e.metadata.name.toLowerCase()===name);
  if(existing){
   const old=decodePatch(existing.file,modules,validate);
   if(encodePatch(old.patch,old.metadata)!==file){rows.push({name:metadata.name,status:'conflict'});continue;}
   existing.favorite=existing.favorite||entry.favorite;canonicalNames.set(metadata.name,existing.metadata.name);rows.push({name:metadata.name,status:'duplicate'});
  }else{
   entries.push(entry);canonicalNames.set(metadata.name,metadata.name);rows.push({name:metadata.name,status:'new'});
  }
 }
 const recent=[...new Set([...library.recent,...incoming.recent.flatMap(n=>canonicalNames.has(n)?[canonicalNames.get(n)]:[])])].slice(0,10);
 const candidate={version:1,entries,recent},capacityExceeded=entries.length>MAX_ENTRIES||bytes(JSON.stringify(candidate))>MAX_SIZE;
 return {rows,capacityExceeded,candidate:capacityExceeded||rows.some(r=>r.status==='conflict')?null:candidate};
}
export function reviewPresetBundle(library,raw,modules,validate){
 return mergeDecoded(library,decodePresetBundle(raw,modules,validate),modules,validate);
}
export function mergePresetBundle(library,raw,modules,validate){
 const review=reviewPresetBundle(library,raw,modules,validate),conflict=review.rows.find(r=>r.status==='conflict');
 if(conflict)throw Error('Preset name conflict: '+conflict.name+'. Local library unchanged.');
 if(review.capacityExceeded)throw Error('Merged preset library exceeds capacity');
 return review.candidate;
}

// Rename only the chosen immutable library entry, never the currently loaded
// graph. Preserve favorites and recent order while validating the old patch.
export function renamePreset(library,name,replacement,modules,validate){
 const entry=library.entries.find(e=>e.metadata.name===name);
 if(!entry)throw Error('Preset no longer exists');
 const {patch,metadata}=decodePatch(entry.file,modules,validate),next=patchMetadata(replacement,metadata.tags);
 if(library.entries.some(e=>e!==entry&&e.metadata.name.toLowerCase()===next.name.toLowerCase()))throw Error('Choose a unique preset name');
 if(next.name===name)return library;
 const updated={...entry,metadata:next,file:encodePatch(patch,next)};
 return {...library,entries:library.entries.map(e=>e===entry?updated:e),recent:library.recent.map(n=>n===name?next.name:n)};
}

// Compare observed serialized storage before replacing a library. This detects
// stale independent tabs; it is not a cross-process locking protocol.
export function writeLibraryChecked(storage,expectedRaw,library){
 if(storage.getItem(LIBRARY_KEY)!==expectedRaw)throw Error('Preset library changed in another tab; reload or export your patch first');
 // Validate serialization before touching either slot. The previous valid
 // current is retained even if the primary write then encounters quota.
 const text=JSON.stringify(library);
 if(library.entries.length>MAX_ENTRIES||bytes(text)>MAX_SIZE)throw Error('Preset library is full');
 if(expectedRaw!==null&&expectedRaw!==text)storage.setItem(LIBRARY_PREVIOUS_KEY,expectedRaw);
 storage.setItem(LIBRARY_KEY,text);
 return storage.getItem(LIBRARY_KEY);
}
function checkedLibraryRaw(raw,modules,validate){
 if(raw===null)throw Error('No previous preset library');
 const library=readLibrary({getItem:()=>raw});
 for(const entry of library.entries)decodePatch(entry.file,modules,validate);
 return library;
}
export function reviewPreviousPresetLibrary(storage,modules,validate){
 const raw=storage.getItem(LIBRARY_PREVIOUS_KEY),currentRaw=storage.getItem(LIBRARY_KEY),library=checkedLibraryRaw(raw,modules,validate);
 let currentReadable=true;
 if(currentRaw!==null){try{checkedLibraryRaw(currentRaw,modules,validate);}catch{currentReadable=false;}}
 return {raw,currentRaw,library,currentReadable};
}
export function restorePreviousPresetLibrary(storage,review,modules,validate,allowUnreadable=false){
 if(storage.getItem(LIBRARY_KEY)!==review.currentRaw||storage.getItem(LIBRARY_PREVIOUS_KEY)!==review.raw)throw Error('Preset storage changed; review again');
 const fresh=reviewPreviousPresetLibrary(storage,modules,validate);
 if(!fresh.currentReadable&&!allowUnreadable)throw Error('Export unreadable current data before explicitly replacing it');
 if(fresh.currentReadable&&fresh.currentRaw!==null&&fresh.currentRaw!==fresh.raw)storage.setItem(LIBRARY_PREVIOUS_KEY,fresh.currentRaw);
 storage.setItem(LIBRARY_KEY,fresh.raw);
 return {library:fresh.library,raw:fresh.raw};
}
export function replacePreset(library,name,model,tags,modules,validate){
 const entry=library.entries.find(e=>e.metadata.name===name);
 if(!entry)throw Error('Preset no longer exists');
 const metadata=patchMetadata(name,tags),file=encodePatch(model,metadata);
 decodePatch(file,modules,validate);
 return {...library,entries:library.entries.map(e=>e===entry?{...e,metadata,file}:e)};
}

export function retagPreset(library,name,tags,modules,validate){
 const entry=library.entries.find(e=>e.metadata.name===name);
 if(!entry)throw Error('Preset no longer exists');
 const {patch}=decodePatch(entry.file,modules,validate),metadata=patchMetadata(name,tags);
 return {...library,entries:library.entries.map(e=>e===entry?{...e,metadata,file:encodePatch(patch,metadata)}:e)};
}

export function duplicatePreset(library,name,replacement,modules,validate){
 const entry=library.entries.find(e=>e.metadata.name===name);
 if(!entry)throw Error('Preset no longer exists');
 const {patch,metadata}=decodePatch(entry.file,modules,validate);
 return savePreset(library,patch,patchMetadata(replacement,metadata.tags));
}

export function exportSelectedPresets(library,names){
 if(!Array.isArray(names)||!names.length||names.length>MAX_ENTRIES)throw Error('Select at least one preset');
 const selected=new Set(names),entries=library.entries.filter(e=>selected.has(e.metadata.name));
 if(selected.size!==names.length||entries.length!==selected.size)throw Error('Preset export selection changed');
 return exportPresetBundle({...library,entries,recent:library.recent.filter(n=>selected.has(n))});
}

// All conflict decisions must be explicit. Local conflicting entries are
// either retained unchanged or the incoming one is given a unique new name.
export function resolvePresetBundle(library,raw,choices,modules,validate){
 const incoming=decodePresetBundle(raw,modules,validate),review=mergeDecoded(library,incoming,modules,validate);
 const conflicts=review.rows.filter(r=>r.status==='conflict').map(r=>r.name);
 if(!Array.isArray(choices)||choices.length!==conflicts.length)throw Error('Choose a resolution for every conflict');
 const choicesByName=new Map(choices.map(c=>[c.name,c]));
 if(choicesByName.size!==choices.length||choices.some(c=>!conflicts.includes(c.name)))throw Error('Invalid conflict resolution identities');
 const reserved=new Set([...library.entries,...incoming.entries].map(e=>e.metadata.name.toLowerCase())),renameMap=new Map(),entries=[];
 for(const entry of incoming.entries){
  const name=entry.metadata.name,choice=choicesByName.get(name);
  if(!choice){entries.push(entry);renameMap.set(name,name);continue;}
  if(choice.action==='keep')continue;
  if(choice.action!=='rename'||typeof choice.replacement!=='string')throw Error('Choose keep or rename for '+name);
  const {patch,metadata}=decodePatch(entry.file,modules,validate),next=patchMetadata(choice.replacement,metadata.tags),key=next.name.toLowerCase();
  if(reserved.has(key))throw Error('Replacement name conflict: '+next.name);
  reserved.add(key);renameMap.set(name,next.name);entries.push({...entry,metadata:next,file:encodePatch(patch,next)});
 }
 const result=mergeDecoded(library,{entries,recent:incoming.recent.flatMap(name=>renameMap.has(name)?[renameMap.get(name)]:[])},modules,validate);
 if(!result.candidate)throw Error('Resolved preset library exceeds capacity or still conflicts');
 return result.candidate;
}
