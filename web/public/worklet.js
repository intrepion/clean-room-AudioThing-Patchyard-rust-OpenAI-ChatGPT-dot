import {compilePatch} from './rack-bridge.js';
import {attachSample} from './sample-file.js';
class SignalVoice extends AudioWorkletProcessor {
  constructor(options) {
    super();
    this.dsp=new WebAssembly.Instance(options.processorOptions.module).exports;
    this.ids=compilePatch(this.dsp,options.processorOptions.patch,sampleRate);
    attachSample(this.dsp,this.ids,options.processorOptions.sampleAsset);
    this.deEssers=options.processorOptions.patch.nodes.filter(n=>n.code===110).map(n=>[n.id,this.ids.get(n.id)]);
    this.budget=Array.from({length:11},(_,i)=>this.dsp.patch_budget_metric(i));
    this.dsp.patch_level(options.processorOptions.gain);
    // Resolve target IDs and point order once, outside the render loop.
    this.automation=(options.processorOptions.automation??[]).map(e=>({frame:e.frame,controls:e.controls.map(c=>({id:this.ids.get(c.id)||0,parameter:c.parameter,value:c.value}))}));
    this.frame=0;this.nextEvent=0;this.retired=false;
    this.port.onmessage=({data})=>{
      if(data.retire===true){this.retired=true;return;}
      if(data.meter){
        const frames=this.dsp.patch_take_meter();
        if(data.meter==='read')this.port.postMessage({meterGeneration:data.meterGeneration,meter:{frames,peak:[this.dsp.patch_meter(0,0),this.dsp.patch_meter(1,0)],rms:[this.dsp.patch_meter(0,1),this.dsp.patch_meter(1,1)],clipped:[this.dsp.patch_meter(0,2),this.dsp.patch_meter(1,2)]},processor:Array.from({length:9},(_,i)=>this.dsp.patch_processor_metric(i)),budget:this.budget,deEssers:this.deEssers.map(([id,engine])=>[id,this.dsp.patch_deesser_reduction_db(engine)])});
      }
      if(data.gain!==undefined)this.dsp.patch_level(data.gain);
      if(data.cable){const c=data.cable;this.dsp.patch_gain(this.ids.get(c.from)||0,c.out,this.ids.get(c.to)||0,c.in,c.gain);}
      if(data.id!==undefined&&data.hz!==undefined)this.dsp.patch_control_live(this.ids.get(data.id)||0,0,data.hz);
      if(data.control)this.dsp.patch_control_live(this.ids.get(data.id)||0,data.control.id,data.control.value);
    };
    this.port.postMessage({ready:true});
  }
  process(inputs,outputs){
    if(this.retired)return false;
    const channels=outputs[0];
    if(!channels?.length)return true;
    const source=inputs[0],started=globalThis.performance?.now?.();
    for(let i=0;i<channels[0].length;i++){
      while(this.nextEvent<this.automation.length&&this.automation[this.nextEvent].frame===this.frame){
        const controls=this.automation[this.nextEvent++].controls;
        for(let j=0;j<controls.length;j++){
          const c=controls[j];this.dsp.patch_control_live(c.id,c.parameter,c.value);
        }
      }
      this.frame++;
      const left=source?.length?this.dsp.patch_input_frame(source[0]?.[i]??0,source[1]?.[i]??0):this.dsp.patch_left(),right=this.dsp.patch_right();
      channels[0][i]=left;
      if(channels.length>1)channels[1][i]=right;
    }
    const end=globalThis.performance?.now?.();
    const elapsed=Number.isFinite(started)&&Number.isFinite(end)&&end>started?Math.round((end-started)*1e6):-1;
    this.dsp.patch_processor_block(channels[0].length,elapsed);
    return true;
  }
}
registerProcessor('signalweft-voice',SignalVoice);
