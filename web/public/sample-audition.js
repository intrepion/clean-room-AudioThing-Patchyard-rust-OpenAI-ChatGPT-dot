import {MAX_WAV_BYTES} from './sample-file.js';
// Canonical local PCM16 copies only. Audition attenuation is deliberately
// separate from the authored sample edit and never touches its source.
export function attenuateAuditionWav(source,level=.2){
 if(!(source instanceof Uint8Array)||source.length<48||source.length>MAX_WAV_BYTES||!Number.isFinite(level)||level<0||level>.2)throw Error('Invalid audition WAV or level');
 const bytes=new Uint8Array(source),v=new DataView(bytes.buffer),ascii=(at,s)=>[...s].every((c,i)=>bytes[at+i]===c.charCodeAt(0));
 const rate=v.getUint32(24,true);
 if(!ascii(0,'RIFF')||!ascii(8,'WAVE')||!ascii(12,'fmt ')||!ascii(36,'data')||v.getUint32(4,true)!==bytes.length-8||v.getUint32(16,true)!==16||v.getUint16(20,true)!==1||v.getUint16(22,true)!==2||rate<8000||rate>192000||v.getUint32(28,true)!==rate*4||v.getUint16(32,true)!==4||v.getUint16(34,true)!==16||v.getUint32(40,true)!==bytes.length-44||(bytes.length-44)%4!==0)throw Error('Expected a canonical stereo PCM16 audition WAV');
 for(let i=44;i<bytes.length;i+=2)v.setInt16(i,Math.round(v.getInt16(i,true)*level),true);
 return bytes;
}
