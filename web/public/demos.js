// Original abstract measurement patches: no melodies, recorded audio, or external assets.
import {newMacros,addMapping} from './macros.js';
import {addPoint} from './automation.js';
export function demoPatches(modules){
 const code=name=>{
  const module=modules.find(m=>m.name===name);if(!module)throw Error('Demo module unavailable: '+name);
  return module.code;
 };
 const result=[];
 function patch(name,tags,description,build){
  const model={next:1,nodes:[],cables:[],macros:newMacros(),automation:[]};
  const node=(name,x,y,controls)=>{const n={id:model.next++,code:code(name),x,y};if(controls)n.controls=controls;model.nodes.push(n);return n.id;};
  const cable=(from,to,input=0,gain=1,output=0)=>model.cables.push({from,out:output,to,in:input,gain});
  build(model,node,cable);result.push({metadata:{name,tags},description,patch:model});
 }
 patch('Stereo polarity probe',['stereo','measurement'],'A fixed sine test signal reaches left and right at opposite polarity. Compare the two channels.',
  (_m,n,c)=>{const source=n('Sine oscillator',32,64,{0:220}),out=n('Stereo monitor',280,64);c(source,out,0,.5);c(source,out,1,-.5);});
 patch('Gain calibration probe',['gain','measurement'],'An isolated test oscillator passes through a quarter-gain stage.',
  (_m,n,c)=>{const source=n('Sine oscillator',32,64,{0:440}),gain=n('Gain / mute',280,64,{2:.25}),out=n('Stereo monitor',528,64);c(source,gain);c(gain,out);c(gain,out,1);});
 patch('Cutoff comparison probe',['filter','measurement'],'The dry test waveform occupies the left channel; a low-pass filtered copy occupies the right.',
  (_m,n,c)=>{const source=n('Saw oscillator',32,64,{0:220}),filter=n('Low-pass filter',280,64,{6:500,7:.707}),out=n('Stereo monitor',528,64);c(source,out,0,.25);c(source,filter);c(filter,out,1,.25);});
 patch('CV attenuation probe',['cv','measurement'],'A constant control signal attenuates a test oscillator through its amplitude port.',
  (_m,n,c)=>{const source=n('Sine oscillator',280,64,{0:220}),cv=n('Constant control',32,64,{4:.25}),out=n('Stereo monitor',528,64);c(cv,source,1);c(source,out);c(source,out,1);});
 patch('Feedback stability probe',['delay','measurement'],'A quarter-level test signal passes through a bounded one-sample feedback loop.',
  (_m,n,c)=>{const source=n('Triangle oscillator',32,64,{0:220}),delay=n('One-sample feedback delay',280,64),out=n('Stereo monitor',528,64);c(source,delay,0,.25);c(delay,delay,0,.5);c(delay,out);c(delay,out,1);});
 patch('Macro transition probe',['automation','measurement'],'A constant-frequency test oscillator fades through an automated gain control. No note sequence.',
  (m,n,c)=>{const source=n('Sine oscillator',32,64,{0:220}),gain=n('Gain / mute',280,64,{2:0}),out=n('Stereo monitor',528,64);c(source,gain);c(gain,out);c(gain,out,1);
   addMapping(m,modules,0,{id:gain,parameter:2,from:0,to:.5});addPoint(m,{slot:0,seconds:.1,value:1});addPoint(m,{slot:0,seconds:.3,value:0});});
 return result;
}
