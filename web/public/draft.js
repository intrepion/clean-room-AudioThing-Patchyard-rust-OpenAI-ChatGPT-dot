import {encodePatch,decodePatch,MAX_PATCH_BYTES} from './patch-file.js';
export const DRAFT_KEYS=['signalweft.draft.v1.a','signalweft.draft.v1.b'];
export function readDrafts(storage,modules,validate){
 const valid=[],invalid=[];
 for(let slot=0;slot<DRAFT_KEYS.length;slot++){
  const raw=storage.getItem(DRAFT_KEYS[slot]);if(raw===null)continue;
  try{
   if(raw.length>MAX_PATCH_BYTES*2)throw Error('Draft too large');
   const d=JSON.parse(raw);
   if(d.version!==1||!Number.isSafeInteger(d.revision)||d.revision<1||typeof d.file!=='string')throw Error('Invalid draft record');
   const result=decodePatch(d.file,modules,validate);
   valid.push({slot,revision:d.revision,file:d.file,...result});
  }catch{invalid.push(slot);}
 }
 valid.sort((a,b)=>b.revision-a.revision||b.slot-a.slot);
 return {current:valid[0]??null,previous:valid[1]??null,invalid};
}
// Alternate slots, preserving the previous valid revision if a write fails.
export function writeDraft(storage,state,model,metadata){
 const file=encodePatch(model,metadata);
 if(state.current?.file===file)return state;
 if(!state.current&&state.invalid.length)throw Error('Unreadable draft preserved; export your patch instead');
 const slot=state.current?1-state.current.slot:0;
 const revision=(state.current?.revision??0)+1;
 if(!Number.isSafeInteger(revision))throw Error('Draft revision limit reached');
 storage.setItem(DRAFT_KEYS[slot],JSON.stringify({version:1,revision,file}));
 return {current:{slot,revision,file},previous:state.current,invalid:[]};
}
