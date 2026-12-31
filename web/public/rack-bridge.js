// Shared, dependency-free browser/WASM graph bridge. Graph edits happen before audio starts.
export function catalog(dsp){
  const decode=new TextDecoder();
  return Array.from({length:dsp.module_count()},(_,code)=>({
    code,name:decode.decode(new Uint8Array(dsp.memory.buffer,dsp.module_name_ptr(code),dsp.module_name_len(code))),
    inputs:dsp.module_inputs(code),outputs:dsp.module_outputs(code),stereoIn:Boolean(dsp.module_stereo_inputs(code)),stereoOut:Boolean(dsp.module_stereo_outputs(code))
  }));
}
export function compilePatch(dsp,model,rate){
  if(!dsp.patch_reset(rate))throw Error('Unsupported sample rate');
  const ids=new Map();
  for(const n of model.nodes){
    if(ids.has(n.id))throw Error('Duplicate module');
    const id=dsp.patch_add(n.code);
    if(!id)throw Error('Module limit or invalid module');
    ids.set(n.id,id);
  }
  for(const c of model.cables){
    if(!dsp.patch_connect(ids.get(c.from)||0,c.out,ids.get(c.to)||0,c.in))throw Error('Invalid connection or feedback without delay');
    if(!dsp.patch_gain(ids.get(c.from),c.out,ids.get(c.to),c.in,c.gain??1))throw Error('Invalid cable gain');
  }
  if(!dsp.patch_compile())throw Error('Patch exceeds engine resource limits');
  for(const n of model.nodes)if(n.hz!==undefined&&!dsp.patch_frequency(ids.get(n.id),n.hz))throw Error('Invalid oscillator frequency');
  return ids;
}
