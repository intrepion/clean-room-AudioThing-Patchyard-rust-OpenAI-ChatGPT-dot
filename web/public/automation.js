import {macroEdits} from './macros.js';
const MAX_POINTS=128;
const validPoint=(model,p)=>Number.isInteger(p.slot)&&!!model.macros?.[p.slot]&&Number.isFinite(p.seconds)&&p.seconds>=0&&p.seconds<=600&&Number.isFinite(p.value)&&p.value>=0&&p.value<=1;
export function addPoint(model,point){
 if(!validPoint(model,point))return false;
 const points=model.automation??=[];
 if(points.length>=MAX_POINTS||points.some(p=>p.slot===point.slot&&p.seconds===point.seconds))return false;
 points.push({slot:point.slot,seconds:point.seconds,value:point.value});
 points.sort((a,b)=>a.seconds-b.seconds||a.slot-b.slot);
 return true;
}
export const pointKey=p=>p.slot+':'+p.seconds;
// A point is identified by its lane and authored timestamp, never by list
// position. Moving or editing is atomic with respect to duplicate times.
export function editPoint(model,key,replacement){
 if(!validPoint(model,replacement))return false;
 const points=model.automation??[],index=points.findIndex(p=>pointKey(p)===key);
 if(index<0||points.some((p,i)=>i!==index&&p.slot===replacement.slot&&p.seconds===replacement.seconds))return false;
 const draft=points.map((p,i)=>i===index?{slot:replacement.slot,seconds:replacement.seconds,value:replacement.value}:p);
 draft.sort((a,b)=>a.seconds-b.seconds||a.slot-b.slot);model.automation=draft;return true;
}
export function removePoint(model,key){
 const points=model.automation??[],index=points.findIndex(p=>pointKey(p)===key);
 if(index<0)return false;
 model.automation=points.filter((_,i)=>i!==index);return true;
}
export function compileAutomation(model,modules,rate){
 if(!Number.isFinite(rate)||rate<8000||rate>384000)throw Error('Invalid automation sample rate');
 if(!(model.automation??[]).length)return [];
 if(model.automation.length>MAX_POINTS)throw Error('Too many automation points');
 const seen=new Set(),events=[];
 for(const point of model.automation){
  if(!validPoint(model,point))throw Error('Invalid automation point');
  const frame=Math.round(point.seconds*rate),key=point.slot+':'+point.seconds;
  if(seen.has(key))throw Error('Duplicate automation point');seen.add(key);
  const controls=macroEdits(model,modules,point.slot,point.value);
  if(!controls)throw Error('Invalid automation mapping');
  events.push({frame,seconds:point.seconds,slot:point.slot,controls});
 }
 return events.sort((a,b)=>a.frame-b.frame||a.seconds-b.seconds||a.slot-b.slot);
}
