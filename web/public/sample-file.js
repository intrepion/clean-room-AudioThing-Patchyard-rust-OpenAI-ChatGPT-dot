// A user-selected WAV stays in session RAM; never part of a patch or network request.
export const MAX_WAV_BYTES=2*1024*1024;
export function attachSample(dsp,ids,asset){
 if(!asset)return;
 const id=ids.get(asset.id),bytes=asset.bytes;
 if(!id||!(bytes instanceof Uint8Array)||bytes.length<12||bytes.length>MAX_WAV_BYTES)throw Error('Invalid sample attachment');
 const ptr=dsp.patch_sample_begin(bytes.length);
 if(!ptr)throw Error('Sample exceeds staging limit');
 new Uint8Array(dsp.memory.buffer,ptr,bytes.length).set(bytes);
 if(!dsp.patch_sample_commit(id))throw Error('Invalid or oversized PCM16 WAV sample');
}

// Decode only into a separate WASM instance; the original attachment remains
// unchanged until the caller explicitly applies a newly encoded PCM16 copy.
export function openSamplePreview(module,bytes){
 if(!(bytes instanceof Uint8Array)||bytes.length<12||bytes.length>MAX_WAV_BYTES)throw Error('Invalid sample preview');
 const dsp=new WebAssembly.Instance(module).exports,ptr=dsp.patch_sample_begin(bytes.length);
 if(!ptr)throw Error('Sample exceeds staging limit');
 new Uint8Array(dsp.memory.buffer,ptr,bytes.length).set(bytes);
 if(!dsp.sample_preview_commit())throw Error('Invalid PCM16 WAV sample');
 const frames=dsp.sample_preview_frames(),rate=dsp.sample_preview_rate();
 const validate=(start,end)=>{
  if(!Number.isInteger(start)||!Number.isInteger(end)||start<0||start>=end||end>frames)throw Error('Choose a nonempty frame range.');
 };
 return {frames,rate,preview(start,end,normalize=false,bins=160){
  validate(start,end);
  if(!Number.isInteger(bins)||bins<1||bins>512)throw Error('Invalid waveform resolution');
  const peak=dsp.sample_preview_peak(start,end),gain=normalize&&peak>0?(32767/32768)/peak:1;
  const count=Math.min(bins,end-start),channels=[[],[]];
  for(let i=0;i<count;i++){
   const a=start+Math.floor((end-start)*i/count),b=start+Math.floor((end-start)*(i+1)/count);
   for(let c=0;c<2;c++)channels[c].push([dsp.sample_preview_bound(a,b,c,0)*gain,dsp.sample_preview_bound(a,b,c,1)*gain]);
  }
  return {peak,gain,channels};
 },edit(start,end,normalize=false){
  validate(start,end);
  const ptr=dsp.sample_preview_edit(start,end,Number(Boolean(normalize))),length=dsp.sample_preview_edit_len();
  if(!ptr||length!==44+(end-start)*4||length>MAX_WAV_BYTES)throw Error('Sample edit failed');
  return new Uint8Array(dsp.memory.buffer,ptr,length).slice();
 }};
}
