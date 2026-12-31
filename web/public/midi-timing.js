
// Optional exact PPQ timestamp; legacy integer milliseconds remain valid.
export function midiTime(event){
 const t=event.time;
 if(t===undefined)return [BigInt(event.ms)*1000n,1n];
 if(t===null||typeof t!=='object'||Object.getPrototypeOf(t)!==Object.prototype||Object.keys(t).length!==2||!Number.isSafeInteger(t.numerator)||t.numerator<0||!Number.isInteger(t.ppq)||t.ppq<1||t.ppq>32767||t.numerator>600_000_000*t.ppq||Math.floor(t.numerator/(t.ppq*1000))!==event.ms)throw Error('Invalid exact MIDI timestamp');
 return [BigInt(t.numerator),BigInt(t.ppq)];
}
export function compareMidiTime(a,b){const [an,ad]=midiTime(a),[bn,bd]=midiTime(b),x=an*bd,y=bn*ad;return x<y?-1:x>y?1:0;}
export function midiFrame(event,rate){const [n,d]=midiTime(event),den=d*1000000n;return Number((n*BigInt(rate)+den/2n)/den);}
