const clamp=(x,a,b)=>Math.min(b,Math.max(a,x));
function valid(v){return v&&Number.isInteger(v.frames)&&v.frames>=1&&v.frames<=262144&&Number.isInteger(v.start)&&Number.isInteger(v.end)&&Number.isInteger(v.cursor)&&v.start>=0&&v.end<=v.frames&&v.start<v.end&&v.cursor>=v.start&&v.cursor<v.end;}
function requireView(v){if(!valid(v))throw Error('Invalid source viewport');}
export function makeSourceView(frames){
 const result={frames,start:0,end:frames,cursor:0};requireView(result);return result;
}
export function setSourceCursor(v,frame){
 requireView(v);if(!Number.isInteger(frame))throw Error('Invalid source frame');
 const cursor=clamp(frame,0,v.frames-1),length=v.end-v.start;
 const start=cursor>=v.start&&cursor<v.end?v.start:clamp(cursor-Math.floor(length/2),0,v.frames-length);
 return {...v,start,end:start+length,cursor};
}
export function zoomSourceView(v,inward){
 requireView(v);const old=v.end-v.start,length=clamp(inward?Math.floor(old/2):old*2,1,v.frames);
 const start=clamp(v.cursor-Math.floor(length/2),0,v.frames-length);
 return {...v,start,end:start+length};
}
export function panSourceView(v,direction){
 requireView(v);if(direction!==-1&&direction!==1)throw Error('Invalid source pan');
 const length=v.end-v.start,start=clamp(v.start+direction*Math.max(1,Math.floor(length/2)),0,v.frames-length);
 return {...v,start,end:start+length,cursor:clamp(v.cursor,start,start+length-1)};
}
export function sourceFrameAtFraction(v,fraction){
 requireView(v);if(!Number.isFinite(fraction))throw Error('Invalid source position');
 return v.start+clamp(Math.floor(fraction*(v.end-v.start)),0,v.end-v.start-1);
}
