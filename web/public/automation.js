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

// Transform selected points in one lane around their earliest authored time.
// Quantize changed timestamps to microseconds; reject every duplicate or bound
// violation before replacing the timeline.
export function transformPoints(model,keys,scale,offset){
 if(!Array.isArray(keys)||!keys.length||keys.length>MAX_POINTS||!Number.isFinite(scale)||scale<=0||scale>16||!Number.isFinite(offset)||Math.abs(offset)>600)return null;
 const points=model.automation??[],selected=new Set(keys),picked=points.filter(p=>selected.has(pointKey(p)));
 if(selected.size!==keys.length||picked.length!==keys.length||picked.some(p=>p.slot!==picked[0].slot))return null;
 if(scale===1&&offset===0)return [...keys];
 const first=Math.min(...picked.map(p=>p.seconds)),newKeys=[],seen=new Set(),draft=[];
 for(const p of points){
  const edited=selected.has(pointKey(p)),q=edited?{...p,seconds:Math.round((first+(p.seconds-first)*scale+offset)*1e6)/1e6}:p;
  const key=pointKey(q);if(!validPoint(model,q)||seen.has(key))return null;
  seen.add(key);draft.push(q);if(edited)newKeys.push(key);
 }
 draft.sort((a,b)=>a.seconds-b.seconds||a.slot-b.slot);model.automation=draft;return newKeys;
}

export function duplicatePoints(model,keys,offset){
 if(!Array.isArray(keys)||!keys.length||keys.length>MAX_POINTS||!Number.isFinite(offset)||offset===0||Math.abs(offset)>600)return null;
 const points=model.automation??[],selected=new Set(keys),picked=points.filter(p=>selected.has(pointKey(p)));
 if(selected.size!==keys.length||picked.length!==keys.length||points.length+picked.length>MAX_POINTS||picked.some(p=>p.slot!==picked[0].slot))return null;
 const seen=new Set(points.map(pointKey)),copies=[];
 for(const p of picked){
  const q={...p,seconds:Math.round((p.seconds+offset)*1e6)/1e6},key=pointKey(q);
  if(!validPoint(model,q)||seen.has(key))return null;
  seen.add(key);copies.push(q);
 }
 model.automation=[...points,...copies].sort((a,b)=>a.seconds-b.seconds||a.slot-b.slot);return copies.map(pointKey);
}
