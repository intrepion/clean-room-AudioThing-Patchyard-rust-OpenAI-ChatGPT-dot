import {encodePatch,patchMetadata,SCHEMA,VERSION} from './patch-file.js';
export const LIBRARY_KEY='signalweft.presets.v1';
const MAX_ENTRIES=64,MAX_SIZE=2*1024*1024;
export function newLibrary(){return {version:1,entries:[]};}
export function readLibrary(storage){
 const raw=storage.getItem(LIBRARY_KEY);if(raw===null)return newLibrary();
 if(raw.length>MAX_SIZE)throw Error('Preset library too large');
 const value=JSON.parse(raw);
 if(value.version!==1||!Array.isArray(value.entries)||value.entries.length>MAX_ENTRIES)throw Error('Invalid preset library');
 const names=new Set();
 return {version:1,entries:value.entries.map(entry=>{
  if(typeof entry.file!=='string')throw Error('Invalid preset entry');
  const doc=JSON.parse(entry.file);
  if(doc.schema!==SCHEMA||doc.version!==VERSION)throw Error('Unsupported preset file');
  const metadata=patchMetadata(doc.metadata.name,doc.metadata.tags);
  const key=metadata.name.toLowerCase();if(names.has(key))throw Error('Duplicate preset names');names.add(key);
  return {metadata,file:entry.file};
 })};
}
export function writeLibrary(storage,library){
 const text=JSON.stringify(library);
 if(library.entries.length>MAX_ENTRIES||new TextEncoder().encode(text).length>MAX_SIZE)throw Error('Preset library is full');
 storage.setItem(LIBRARY_KEY,text);
}
export function savePreset(library,model,metadata){
 const file=encodePatch(model,metadata),title=patchMetadata(metadata.name,metadata.tags);
 if(library.entries.length>=MAX_ENTRIES||library.entries.some(e=>e.metadata.name.toLowerCase()===title.name.toLowerCase()))throw Error('Choose a unique preset name or delete an old preset');
 return {...library,entries:[...library.entries,{metadata:title,file}]};
}
export function removePreset(library,name){
 return {...library,entries:library.entries.filter(e=>e.metadata.name!==name)};
}
// Each word must occur in a title or tag; tag filters are exact.
export function searchPresets(library,query='',tag=''){
 const terms=query.trim().toLowerCase().split(/\s+/).filter(Boolean),filter=tag.trim().toLowerCase();
 return library.entries.filter(e=>{
  const text=[e.metadata.name,...e.metadata.tags].join(' ').toLowerCase();
  return terms.every(t=>text.includes(t))&&(!filter||e.metadata.tags.includes(filter));
 });
}
