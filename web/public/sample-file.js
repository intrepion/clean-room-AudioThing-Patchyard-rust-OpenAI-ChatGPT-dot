// A user-selected WAV stays in session RAM; never part of a patch or network request.
export const MAX_WAV_BYTES=2*1024*1024;
export function attachSample(dsp,ids,asset){
 if(!asset)return;
 if(Array.isArray(asset)){
  const seen=new Set();
  for(const item of asset){if(seen.has(item.id))throw Error('Duplicate sample attachment');seen.add(item.id);attachSample(dsp,ids,item);}
  return;
 }
 const id=ids.get(asset.id),bytes=asset.bytes;
 if(!id||!(bytes instanceof Uint8Array)||bytes.length<12||bytes.length>MAX_WAV_BYTES)throw Error('Invalid sample attachment');
 const ptr=dsp.patch_sample_begin(bytes.length);
 if(!ptr)throw Error('Sample exceeds staging limit');
 new Uint8Array(dsp.memory.buffer,ptr,bytes.length).set(bytes);
 if(!dsp.patch_sample_commit(id))throw Error('Invalid or oversized supported PCM WAV sample');
}

// Decode only into a separate WASM instance; the original attachment remains
// unchanged until the caller explicitly applies a newly encoded PCM16 copy.
export function openSamplePreview(module,bytes){
 if(!(bytes instanceof Uint8Array)||bytes.length<12||bytes.length>MAX_WAV_BYTES)throw Error('Invalid sample preview');
 const dsp=new WebAssembly.Instance(module).exports,ptr=dsp.patch_sample_begin(bytes.length);
 if(!ptr)throw Error('Sample exceeds staging limit');
 new Uint8Array(dsp.memory.buffer,ptr,bytes.length).set(bytes);
 if(!dsp.sample_preview_commit())throw Error('Invalid supported PCM WAV sample');
 const frames=dsp.sample_preview_frames(),rate=dsp.sample_preview_rate();
 const validate=(start,end)=>{
  if(!Number.isInteger(start)||!Number.isInteger(end)||start<0||start>=end||end>frames)throw Error('Choose a nonempty frame range.');
 };
 const validateFades=(start,end,fadeIn,fadeOut)=>{
  if(!Number.isInteger(fadeIn)||!Number.isInteger(fadeOut)||fadeIn<0||fadeOut<0||fadeIn+fadeOut>end-start)throw Error('Fade lengths must fit the selected frame range.');
 };
 return {frames,rate,preview(start,end,normalize=false,bins=160,fadeIn=0,fadeOut=0,reverse=false,channelMode=0,removeDc=false,seam=0,targetRate=rate,bits=16){
  validate(start,end);
  if(![16,24,32].includes(bits))throw Error("Invalid edited WAV encoding");
  if(!Number.isInteger(seam)||seam<0||seam>Math.floor((end-start)/2))throw Error("Invalid loop seam length");
  if(!Number.isInteger(targetRate)||targetRate<8000||targetRate>192000)throw Error("Invalid target sample rate");
  const converted=Math.max(1,Math.round((end-start-seam)*targetRate/rate));
  if(converted>262144)throw Error("Rate conversion exceeds sample frame limit");
  if((bits===32?58:44)+converted*(bits/4)>MAX_WAV_BYTES)throw Error("Edited WAV exceeds byte limit");
  validateFades(0,converted,fadeIn,fadeOut);
  if(!Number.isInteger(channelMode)||channelMode<0||channelMode>4)throw Error("Invalid sample channel mode");
  if(!Number.isInteger(bins)||bins<1||bins>512)throw Error('Invalid waveform resolution');
  let prepared=Boolean(removeDc||seam);
  const ok=seam?dsp.sample_preview_seam_prepare(start,end,channelMode,Number(Boolean(removeDc)),Number(Boolean(reverse)),seam):dsp.sample_preview_dc_prepare(start,end,channelMode,Number(Boolean(removeDc)));
  if(!ok)throw Error("Sample transform preparation failed");
  const dcMean=[dsp.sample_preview_dc_stat(0),dsp.sample_preview_dc_stat(1)],dcScale=dsp.sample_preview_dc_stat(2);
  if(prepared){end-=start+seam;start=0;channelMode=0;if(seam)reverse=false;}
  if(targetRate!==rate){
   const n=dsp.sample_preview_resample_prepare(start,end,channelMode,Number(Boolean(reverse)),targetRate,Number(prepared));
   if(n!==converted)throw Error("Rate conversion failed");
   start=0;end=n;channelMode=0;reverse=false;prepared=true;
  }
  const peak=dsp.sample_preview_channel_peak(start,end,fadeIn,fadeOut,Number(Boolean(reverse))+2*channelMode+(prepared?10:0)),gain=normalize&&peak>0?(bits===32?1:bits===24?8388607/8388608:32767/32768)/peak:1;
  const count=Math.min(bins,end-start),channels=[[],[]];
  for(let i=0;i<count;i++){
   const a=start+Math.floor((end-start)*i/count),b=start+Math.floor((end-start)*(i+1)/count);
   for(let c=0;c<2;c++)channels[c].push([dsp.sample_preview_channel_bound(start,end,a,b,c*2+(reverse?4:0)+8*channelMode+(prepared?40:0),fadeIn,fadeOut)*gain,dsp.sample_preview_channel_bound(start,end,a,b,c*2+1+(reverse?4:0)+8*channelMode+(prepared?40:0),fadeIn,fadeOut)*gain]);
  }
  return {peak,gain,channels,dcMean,dcScale,editedFrames:end-start,editedRate:targetRate};
 },edit(start,end,normalize=false,fadeIn=0,fadeOut=0,reverse=false,channelMode=0,removeDc=false,seam=0,targetRate=rate,bits=16){
  validate(start,end);
  if(![16,24,32].includes(bits))throw Error("Invalid edited WAV encoding");
  if(!Number.isInteger(seam)||seam<0||seam>Math.floor((end-start)/2))throw Error("Invalid loop seam length");
  if(!Number.isInteger(targetRate)||targetRate<8000||targetRate>192000)throw Error("Invalid target sample rate");
  const converted=Math.max(1,Math.round((end-start-seam)*targetRate/rate));
  if(converted>262144)throw Error("Rate conversion exceeds sample frame limit");
  if((bits===32?58:44)+converted*(bits/4)>MAX_WAV_BYTES)throw Error("Edited WAV exceeds byte limit");
  validateFades(0,converted,fadeIn,fadeOut);
  if(!Number.isInteger(channelMode)||channelMode<0||channelMode>4)throw Error("Invalid sample channel mode");
  let prepared=Boolean(removeDc||seam);
  const ok=seam?dsp.sample_preview_seam_prepare(start,end,channelMode,Number(Boolean(removeDc)),Number(Boolean(reverse)),seam):dsp.sample_preview_dc_prepare(start,end,channelMode,Number(Boolean(removeDc)));
  if(!ok)throw Error("Sample transform preparation failed");
  if(prepared){end-=start+seam;start=0;channelMode=0;if(seam)reverse=false;}
  if(targetRate!==rate){
   const n=dsp.sample_preview_resample_prepare(start,end,channelMode,Number(Boolean(reverse)),targetRate,Number(prepared));
   if(n!==converted)throw Error("Rate conversion failed");
   start=0;end=n;channelMode=0;reverse=false;prepared=true;
  }
  const ptr=dsp.sample_preview_precision_edit(start,end,Number(Boolean(normalize))+(reverse?2:0)+4*channelMode+(prepared?20:0),fadeIn,fadeOut,bits),length=dsp.sample_preview_edit_len();
  if(!ptr||length!==(bits===32?58:44)+(end-start)*(bits/4)||length>MAX_WAV_BYTES)throw Error('Sample edit failed');
  return new Uint8Array(dsp.memory.buffer,ptr,length).slice();
 },suggestOnsets(window,threshold,minGap){
  if(!Number.isInteger(window)||window<32||window>2048||!Number.isFinite(threshold)||threshold<.001||threshold>1||!Number.isInteger(minGap)||minGap<1||minGap>262144)throw Error('Invalid onset settings');
  const count=dsp.sample_preview_suggest_onsets(window,threshold,minGap);
  if(count<0||count>32)throw Error('Onset analysis failed');
  const result=Array.from({length:count},(_,i)=>dsp.sample_preview_onset_at(i));
  if(result.some((n,i)=>!Number.isInteger(n)||n<0||n>=frames||(i>0&&n-result[i-1]<minGap)))throw Error('Invalid onset result');
  return result;
 },exportAiff(start,end,normalize=false,fadeIn=0,fadeOut=0,reverse=false,channelMode=0,removeDc=false,seam=0,targetRate=rate,bits=16){
  if(![16,24].includes(bits))throw Error("AIFF export supports PCM16 or PCM24.");
  const wav=this.edit(start,end,normalize,fadeIn,fadeOut,reverse,channelMode,removeDc,seam,targetRate,bits);
  const ptr=dsp.sample_preview_aiff_export(),length=dsp.sample_preview_edit_len();
  if(!ptr||length!==wav.length+10||length>MAX_WAV_BYTES)throw Error("AIFF export failed");
  return new Uint8Array(dsp.memory.buffer,ptr,length).slice();
 }};
}

// A pinned reference is metadata, not media. Never store a file name or path.
export async function fingerprintSample(bytes){
 if(!(bytes instanceof Uint8Array)||bytes.length<12||bytes.length>MAX_WAV_BYTES)throw Error('Invalid sample fingerprint');
 const digest=new Uint8Array(await crypto.subtle.digest('SHA-256',bytes));
 return {sha256:Array.from(digest,b=>b.toString(16).padStart(2,'0')).join(''),bytes:bytes.length};
}
export function sameSampleReference(a,b){return Boolean(a&&b&&a.sha256===b.sha256&&a.bytes===b.bytes);}
export function validSampleReference(ref){
 return Boolean(ref&&Object.getPrototypeOf(ref)===Object.prototype&&Object.keys(ref).length===2
 &&typeof ref.sha256==='string'&&/^[0-9a-f]{64}$/.test(ref.sha256)&&Number.isInteger(ref.bytes)&&ref.bytes>=12&&ref.bytes<=MAX_WAV_BYTES);
}
export function acceptsSampleKind(name){return ['WAV sample player','Polyphonic WAV sampler','Voltage-controlled WAV scrub','Granular WAV cloud','WAV impulse convolver','Wavetable oscillator'].includes(name);}
export async function verifySampleReferences(patch,assets){
 const items=Array.isArray(assets)?assets:assets?[assets]:[];
 for(const node of patch.nodes){
  if(!node.asset)continue;
  if(!validSampleReference(node.asset))throw Error('Invalid sample reference');
  const asset=items.find(a=>a.id===node.id);
  if(!asset)throw Error('Expected sample missing for module '+node.id+'. Reattach matching WAV or forget its reference.');
  if(!sameSampleReference(node.asset,await fingerprintSample(asset.bytes)))throw Error('Sample fingerprint mismatch for module '+node.id);
 }
}

// Bounded in-memory content-addressed library. Names are local display metadata
// only; entries are not serialized with the patch. One copy per fingerprint.
export function createSampleLibrary({maxEntries=64,maxBytes=16*1024*1024}={}){
 if(!Number.isInteger(maxEntries)||maxEntries<1||maxEntries>64||!Number.isInteger(maxBytes)||maxBytes<12||maxBytes>16*1024*1024)throw Error('Invalid media library limits');
 const entries=new Map();let size=0;
 return {
  add(bytes,name,reference){
   if(!validSampleReference(reference)||!(bytes instanceof Uint8Array)||bytes.length!==reference.bytes)throw Error('Invalid media library entry');
   const existing=entries.get(reference.sha256);
   if(existing){
    if(existing.bytes.length!==bytes.length||!existing.bytes.every((v,i)=>v===bytes[i]))throw Error('Conflicting media fingerprint');
    return existing;
   }
   if(entries.size>=maxEntries||size+bytes.length>maxBytes)throw Error('Session media library limit reached; remove unused WAVs.');
   const entry={bytes:bytes.slice(),name:String(name).slice(0,160),reference:{...reference}};
   entries.set(reference.sha256,entry);size+=bytes.length;return entry;
  },
  get(hash){return entries.get(hash);},
  search(query=''){const q=String(query).trim().toLowerCase();return [...entries.values()].filter(e=>e.name.toLowerCase().includes(q)||e.reference.sha256.includes(q));},
  remove(hash,inUse=[]){if(inUse.includes(hash))return false;const entry=entries.get(hash);if(!entry)return false;size-=entry.bytes.length;return entries.delete(hash);},
  stats(){return {entries:entries.size,bytes:size,maxEntries,maxBytes};}
 };
}

// Explicit local conversion in a fresh engine instance. The returned bytes
// are a new copy; caller retains the original source and chooses attachment.
export function convertAiff(module,source){
 if(!(source instanceof Uint8Array)||source.length<12||source.length>MAX_WAV_BYTES)throw Error('Invalid AIFF source size');
 const dsp=new WebAssembly.Instance(module).exports,ptr=dsp.patch_sample_begin(source.length);
 if(!ptr)throw Error('AIFF exceeds staging limit');
 new Uint8Array(dsp.memory.buffer,ptr,source.length).set(source);
 const output=dsp.sample_aiff_convert(),length=dsp.sample_preview_edit_len();
 if(!output||length<44||length>MAX_WAV_BYTES)throw Error('Invalid or unsupported AIFF source');
 const bytes=new Uint8Array(dsp.memory.buffer,output,length).slice();
 const preview=openSamplePreview(module,bytes);
 return {bytes,frames:preview.frames,rate:preview.rate};
}
