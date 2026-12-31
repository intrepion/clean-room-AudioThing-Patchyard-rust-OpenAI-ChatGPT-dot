import {compareMidiTime} from './midi-timing.js';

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

// One reviewed lane, original channel preserved. No device output or playback.
export function selectSmfLane(dsp,review,track,channel,id,endMs,kind){
 if(!review||!Number.isInteger(track)||!Number.isInteger(channel)||!review.lanes.some(l=>l.track===track&&l.channel===channel)||!Number.isInteger(id)||id<1||!Number.isInteger(endMs)||endMs<0||endMs>600000||!['MIDI note / gate','Polyphonic voice bank','MIDI CC mapping'].includes(kind))throw Error('Choose a valid MIDI lane, target, and end time.');
 if(Number(dsp.smf_preview_info(3))!==review.events)throw Error('MIDI review changed. Review again.');
 const events=[];let clipped=0;
 for(let i=0;i<review.events;i++){
  const f=j=>Number(dsp.smf_preview_packet(i,j)),status=f(1);
  if(f(0)!==track||(status&15)!==channel)continue;
  const numerator=f(5),ppq=f(6);
  if(numerator>endMs*1000*ppq){clipped++;continue;}
  events.push({id,ms:Math.floor(numerator/(ppq*1000)),status,a:f(2),b:f(3),length:f(4),time:{numerator,ppq}});
 }
 if(!events.length)throw Error('No supported packets in selected window.');
 const cleanup=clipped>0&&kind!=='MIDI CC mapping';
 if(cleanup)events.push({id,ms:endMs,status:0xb0|channel,a:120,b:0,length:3});
 if(events.length>128)throw Error('Selected window exceeds the 128-event timeline limit.');
 events.sort(compareMidiTime);return {events,clipped,cleanup};
}
