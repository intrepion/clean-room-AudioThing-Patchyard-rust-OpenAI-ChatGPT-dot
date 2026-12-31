// A convex, complementary gain crossfade retains the configured monitor ceiling.
// No signal capture or device operation occurs in this helper.
export const SWAP_SECONDS=.02;
export function scheduleGraphCrossfade(oldGain,newGain,now){
 if(!Number.isFinite(now)||now<0)throw Error('Invalid graph swap clock');
 const start=now+.01,end=start+SWAP_SECONDS;
 for(const [param,from,to] of [[oldGain,1,0],[newGain,0,1]]){
  param.cancelScheduledValues(now);
  param.setValueAtTime(from,now);
  param.setValueAtTime(from,start);
  param.linearRampToValueAtTime(to,end);
 }
 return end;
}
export function resetGraphCrossfade(oldGain,newGain,now){
 for(const [param,value] of [[oldGain,1],[newGain,0]]){
  param.cancelScheduledValues(now);param.setValueAtTime(value,now);
 }
}
