import {controlsFor,controlValue} from './module-controls.js';
const clamp=(v,min,max)=>Math.min(max,Math.max(min,v));
// A static probe, not a meter: constant sources use their configured target.
// Other sources are independently swept through a nominal -1 to +1 unit signal.
export function inputRange(model,modules,id,port){
 let min=0,max=0,count=0;
 for(const cable of model.cables){
  if(cable.to!==id||cable.in!==port)continue;
  count++;
  const source=model.nodes.find(n=>n.id===cable.from),meta=modules[source.code],gain=cable.gain??1;
  if(meta.name==='Constant control'){
   const value=controlValue(source,controlsFor(meta.name)[0])*gain;
   min+=value;max+=value;
  }else{min-=Math.abs(gain);max+=Math.abs(gain);}
 }
 return {min,max,count};
}
export function previews(model,modules,id,rate=48000){
 const node=model.nodes.find(n=>n.id===id);if(!node)return [];
 const meta=modules[node.code],panel=controlsFor(meta.name);
 const control=p=>controlValue(node,panel.find(c=>c.id===p));
 const rows=[];
 function row(port,label,unit,transform){
  const range=inputRange(model,modules,id,port);
  rows.push({label,unit,port,...range,low:transform(range.min,range.count),high:transform(range.max,range.count)});
 }
 if(meta.name.endsWith('oscillator')){
  row(0,'Pitch','Hz',v=>clamp(control(0)*2**(clamp(v,-10,10)-(meta.name==='Sub oscillator'?control(20):0)),0,.45*rate));
  row(1,'Amplitude','×',(v,count)=>count?clamp(v,0,1):1);
  if(meta.name==='Hard sync oscillator')row(2,'Sync threshold','',v=>v>=.5?1:0);
  if(['Sine oscillator','Additive oscillator','Sub oscillator'].includes(meta.name))row(2,'Reset threshold','',v=>v>=.5?1:0);
  if(meta.name==='Frequency modulation oscillator')row(2,'Frequency deviation','Hz',v=>clamp(v,-1,1)*control(13));
  if(meta.name==='Phase modulation oscillator')row(2,'Phase offset','cycles',v=>control(14)+clamp(v,-1,1)*control(15));
 }else if(meta.name==='Resonator bank'){
  for(let i=0;i<4;i++)row(1,'Frequency '+(i+1),'Hz',v=>clamp(control(74+i)*2**clamp(v,-10,10),5,.45*rate));
 }else if(meta.name==='Parallel resonators'){
  row(1,'A frequency','Hz',v=>clamp(control(70)*2**clamp(v,-10,10),5,.45*rate));
  row(1,'B frequency','Hz',v=>clamp(control(72)*2**clamp(v,-10,10),5,.45*rate));
 }else if(meta.name==='Crossover band split'){
  row(1,'Crossover','Hz',v=>clamp(control(83)*2**clamp(v,-10,10),5,.4*rate));
 }else if(meta.name==='Ladder filter'){
  row(1,'Cutoff','Hz',v=>clamp(control(67)*2**clamp(v,-10,10),5,.4*rate));
 }else if((meta.name.endsWith('pass filter')||meta.name==='Notch filter')){
  row(1,'Cutoff','Hz',v=>clamp(control(6)*2**clamp(v,-10,10),5,.45*rate));
 }else if(meta.name==='Voltage-controlled amplifier'){
  row(1,'Amplitude','×',(v,count)=>control(5)*(count?clamp(v,0,1):1));
 }
 return rows;
}
