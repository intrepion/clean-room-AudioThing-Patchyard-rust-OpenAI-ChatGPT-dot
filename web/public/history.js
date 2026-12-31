import {copyPatch} from './snapshots.js';
const same=(a,b)=>JSON.stringify(a)===JSON.stringify(b);
export class PatchHistory {
 constructor(model,limit=64){
  this.limit=Math.max(1,Math.min(64,Math.floor(limit)||1));
  this.current=copyPatch(model);this.past=[];this.future=[];
 }
 get canUndo(){return this.past.length>0;}
 get canRedo(){return this.future.length>0;}
 record(model){
  const candidate=copyPatch(model);
  if(same(this.current,candidate))return false;
  this.past.push(this.current);
  if(this.past.length>this.limit)this.past.shift();
  this.current=candidate;this.future=[];return true;
 }
 move(direction,validate){
  if(direction!=='undo'&&direction!=='redo')return null;
  const source=direction==='undo'?this.past:this.future;
  const dest=direction==='undo'?this.future:this.past;
  if(!source.length)return null;
  const candidate=copyPatch(source.at(-1));
  try{validate(candidate);}catch{return null;}
  source.pop();dest.push(this.current);this.current=copyPatch(candidate);
  return candidate;
 }
}
