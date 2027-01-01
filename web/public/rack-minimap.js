// Model-space transform; CSS zoom affects the viewport, not the rack geometry.
export function minimapTransform(sceneWidth,sceneHeight,width,height){
 if(![sceneWidth,sceneHeight,width,height].every(v=>Number.isFinite(v)&&v>0))return null;
 const scale=Math.min(width/sceneWidth,height/sceneHeight);
 return {scale,ox:(width-sceneWidth*scale)/2,oy:(height-sceneHeight*scale)/2,sceneWidth,sceneHeight};
}
export function minimapPoint(transform,x,y){
 if(!transform||!Number.isFinite(x)||!Number.isFinite(y))return null;
 const {scale,ox,oy,sceneWidth,sceneHeight}=transform;
 return [Math.max(0,Math.min(sceneWidth,(x-ox)/scale)),Math.max(0,Math.min(sceneHeight,(y-oy)/scale))];
}
export function centeredScroll(transform,x,y,zoom,width,height){
 const point=minimapPoint(transform,x,y);
 if(!point||![zoom,width,height].every(v=>Number.isFinite(v)&&v>0))return null;
 return [Math.max(0,Math.min(Math.max(0,transform.sceneWidth*zoom-width),point[0]*zoom-width/2)),Math.max(0,Math.min(Math.max(0,transform.sceneHeight*zoom-height),point[1]*zoom-height/2))];
}
