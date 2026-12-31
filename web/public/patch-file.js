import {copyPatch} from './snapshots.js';
export const SCHEMA='signalweft.patch';
export const VERSION=1;
export const MAX_PATCH_BYTES=512*1024;
export function patchMetadata(name='Untitled patch',tags=[]){
 const title=name.trim();
 if(!title||title.length>80||/[\u0000-\u001f]/.test(title))throw Error('Enter a patch name of 1 to 80 characters');
 const clean=[...new Set(tags.map(t=>t.trim().toLowerCase()).filter(Boolean))];
 if(clean.length>12||clean.some(t=>t.length>32||/[\u0000-\u001f]/.test(t)))throw Error('Use up to 12 tags of at most 32 characters');
 return {name:title,tags:clean};
}
export function encodePatch(model,metadata){
 const text=JSON.stringify({schema:SCHEMA,version:VERSION,metadata:patchMetadata(metadata.name,metadata.tags),patch:copyPatch(model)},null,2)+'\n';
 if(new TextEncoder().encode(text).length>MAX_PATCH_BYTES)throw Error('Patch file exceeds size limit');
 return text;
}
export function patchFilename(name){
 const safe=name.normalize('NFKD').replace(/[^a-zA-Z0-9_-]+/g,'-').replace(/^-+|-+$/g,'').slice(0,60);
 return (safe||'signalweft-patch')+'.signalweft.json';
}
