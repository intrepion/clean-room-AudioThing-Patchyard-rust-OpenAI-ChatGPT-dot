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
