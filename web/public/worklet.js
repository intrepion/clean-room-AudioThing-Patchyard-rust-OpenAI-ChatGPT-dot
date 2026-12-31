import {compilePatch} from './rack-bridge.js';
class SignalVoice extends AudioWorkletProcessor {
  constructor(options) {
    super();
    this.dsp=new WebAssembly.Instance(options.processorOptions.module).exports;
    this.ids=compilePatch(this.dsp,options.processorOptions.patch,sampleRate);
    this.dsp.patch_level(options.processorOptions.gain);
    this.port.onmessage=({data})=>{
      if(data.gain!==undefined)this.dsp.patch_level(data.gain);
      if(data.cable){const c=data.cable;this.dsp.patch_gain(this.ids.get(c.from)||0,c.out,this.ids.get(c.to)||0,c.in,c.gain);}
      if(data.id!==undefined&&data.hz!==undefined)this.dsp.patch_control_live(this.ids.get(data.id)||0,0,data.hz);
      if(data.control)this.dsp.patch_control_live(this.ids.get(data.id)||0,data.control.id,data.control.value);
    };
    this.port.postMessage({ready:true});
  }
  process(_inputs,outputs){
    const channels=outputs[0];
    if(!channels?.length)return true;
    for(let i=0;i<channels[0].length;i++){
      const left=this.dsp.patch_left(),right=this.dsp.patch_right();
      channels[0][i]=left;
      if(channels.length>1)channels[1][i]=right;
    }
    return true;
  }
}
registerProcessor('signalweft-voice',SignalVoice);
