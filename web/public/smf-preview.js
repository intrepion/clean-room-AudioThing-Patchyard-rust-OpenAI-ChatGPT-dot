
export const MAX_SMF_BYTES=1024*1024;
export function inspectLocalSmf(dsp,bytes){
 if(!(bytes instanceof Uint8Array)||bytes.length<1||bytes.length>MAX_SMF_BYTES)throw Error('Choose a MIDI file no larger than 1 MiB.');
 const ptr=dsp.smf_preview_begin(bytes.length);if(!ptr)throw Error('MIDI preview buffer unavailable.');
 new Uint8Array(dsp.memory.buffer,ptr,bytes.length).set(bytes);
 if(!dsp.smf_preview_commit())throw Error('Invalid or unsupported MIDI file (format 0/1 PPQ, up to 24 hours).');
 const info=i=>Number(dsp.smf_preview_info(i)),format=info(0),tracks=info(1),ppq=info(2),events=info(3),ignored=info(4),durationMicros=info(5),lanes=[];
 for(let track=0;track<tracks;track++)for(let channel=0;channel<16;channel++){const count=dsp.smf_preview_lane_count(track,channel);if(count)lanes.push({track,channel,count});}
 return {format,tracks,ppq,events,ignored,durationMicros,lanes};
}
