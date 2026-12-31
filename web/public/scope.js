// In-memory stereo monitor only; no microphone, disk, or network access.
export function createMonitor(context,source,size=2048){
 const splitter=context.createChannelSplitter(2);
 const channels=[context.createAnalyser(),context.createAnalyser()];
 for(let i=0;i<2;i++){channels[i].fftSize=size;channels[i].smoothingTimeConstant=0;splitter.connect(channels[i],i);}
 source.connect(splitter);
 const time=channels.map(c=>new Float32Array(c.fftSize));
 return {channels,time,rate:context.sampleRate,readTime(){for(let i=0;i<2;i++)channels[i].getFloatTimeDomainData(time[i]);return time;}};
}
export function peakOf(samples){
 let peak=0;for(let i=0;i<samples.length;i++)peak=Math.max(peak,Math.abs(samples[i]));return peak;
}
export function drawScope(canvas,channels){
 const ctx=canvas.getContext('2d');if(!ctx)return;
 const w=canvas.width,h=canvas.height;ctx.fillStyle='#111b20';ctx.fillRect(0,0,w,h);
 ctx.strokeStyle='#31464d';ctx.lineWidth=1;ctx.beginPath();
 for(let i=0;i<=8;i++){ctx.moveTo(i*w/8,0);ctx.lineTo(i*w/8,h);}
 for(let i=0;i<=4;i++){ctx.moveTo(0,i*h/4);ctx.lineTo(w,i*h/4);}
 ctx.stroke();
 if(!channels)return;
 for(let ch=0;ch<2;ch++){
  const samples=channels[ch],center=h*(ch===0?.25:.75),scale=h*.23/.2;
  ctx.strokeStyle=ch===0?'#8ae7c3':'#e7d9a2';ctx.lineWidth=1.5;ctx.beginPath();
  for(let x=0;x<w;x++){
   const sample=samples[Math.round(x*(samples.length-1)/Math.max(1,w-1))];
   const y=center-Math.max(-.2,Math.min(.2,sample))*scale;
   if(x===0)ctx.moveTo(x,y);else ctx.lineTo(x,y);
  }
  ctx.stroke();
 }
}
// Rust/WASM FFT buffers are allocated once; re-create views after potential WASM memory growth.
export function createWaveformReader(dsp){
 const size=dsp.spectrum_fft_size(),ptr=dsp.spectrum_input_ptr();
 return {analyze(channels,rate){return channels.map(channel=>{
  if(channel.length!==size)throw Error('Invalid waveform window');
  new Float32Array(dsp.memory.buffer,ptr,size).set(channel);
  if(!dsp.waveform_analyze(rate))return null;
  const [min,max,mean,rms,peak,frequency,periods]=Array.from({length:7},(_,i)=>dsp.waveform_metric(i));
  return {min,max,mean,rms,peak,frequency:frequency>=0?frequency:null,periods};
 });}};
}
export function createCorrelationReader(dsp){
 const size=dsp.spectrum_fft_size(),left=dsp.spectrum_input_ptr(),right=dsp.waveform_right_ptr();
 return channels=>{
  if(channels.length!==2||channels.some(c=>c.length!==size))throw Error('Invalid stereo window');
  new Float32Array(dsp.memory.buffer,left,size).set(channels[0]);
  new Float32Array(dsp.memory.buffer,right,size).set(channels[1]);
  const value=dsp.waveform_correlation();
  return value>=-1&&value<=1?value:null;
 };
}
export function createSpectrumReader(dsp){
 const size=dsp.spectrum_fft_size(),count=dsp.spectrum_bins();
 const input=dsp.spectrum_input_ptr(),bins=[new Float32Array(count),new Float32Array(count)];
 const peaks=[{bin:-1,amplitude:0},{bin:-1,amplitude:0}],held=[new Float32Array(count),new Float32Array(count)];
 let hold=false,window=0;
 function resetHold(){for(const h of held)h.fill(0);}
 return {size,count,bins,peaks,held,resetHold,setHold(enabled){if(Boolean(enabled)!==hold){hold=Boolean(enabled);resetHold();}},setWindow(code){if(!Number.isInteger(code)||code<0||code>3||!dsp.spectrum_window(code))throw Error('Invalid spectral window');if(code!==window){window=code;resetHold();}},analyze(channels){
  for(let i=0;i<2;i++){
   if(channels[i].length!==size)throw Error('Unexpected FFT window length');
   new Float32Array(dsp.memory.buffer,input,size).set(channels[i]);
   const ptr=dsp.spectrum_analyze();
   bins[i].set(new Float32Array(dsp.memory.buffer,ptr,count));
   peaks[i].bin=dsp.spectrum_peak_bin();peaks[i].amplitude=dsp.spectrum_peak_amplitude();
   if(hold)for(let k=0;k<count;k++)held[i][k]=Math.max(held[i][k],bins[i][k]);
  }
  return bins;
 }};
}
export const dbfs=value=>20*Math.log10(Math.max(1e-9,value));
export function drawSpectrum(canvas,bins,rate,held,band){
 const ctx=canvas.getContext('2d');if(!ctx)return;
 const w=canvas.width,h=canvas.height;ctx.fillStyle='#111b20';ctx.fillRect(0,0,w,h);
 ctx.strokeStyle='#31464d';ctx.beginPath();
 for(let i=0;i<=6;i++){ctx.moveTo(0,i*h/6);ctx.lineTo(w,i*h/6);}
 for(let i=0;i<=8;i++){ctx.moveTo(i*w/8,0);ctx.lineTo(i*w/8,h);}ctx.stroke();
 if(!bins)return;
 const min=20,nyquist=rate/2,ratio=nyquist/min;
 for(const [series,isHold] of (held?[[held,true],[bins,false]]:[[bins,false]]))for(let ch=0;ch<2;ch++){
  const values=series[ch];ctx.strokeStyle=ch===0?'#8ae7c3':'#e7d9a2';ctx.lineWidth=isHold?1:1.5;ctx.globalAlpha=isHold ? .45 : 1;ctx.beginPath();
  for(let x=0;x<w;x++){
   const a=Math.max(1,Math.floor(min*ratio**(x/w)/nyquist*(values.length-1)));
   const b=Math.min(values.length-1,Math.max(a,Math.floor(min*ratio**((x+1)/w)/nyquist*(values.length-1))));
   let peak=0;for(let i=a;i<=b;i++)peak=Math.max(peak,values[i]);
   const y=h*(-Math.max(-90,Math.min(0,dbfs(peak))))/90;
   if(x===0)ctx.moveTo(x,y);else ctx.lineTo(x,y);
  }
  ctx.stroke();
 }
 ctx.globalAlpha=1;
 if(band){
  ctx.strokeStyle='#e7d9a2';ctx.setLineDash([4,4]);ctx.beginPath();
  for(const hz of [band.lowHz,band.highHz])if(hz>=min&&hz<=nyquist){
   const x=w*Math.log(hz/min)/Math.log(ratio);ctx.moveTo(x,0);ctx.lineTo(x,h);
  }
  ctx.stroke();ctx.setLineDash([]);
 }
}
// One rolling pixel column at a time; no retained raw audio or spectrum frames.
export function spectrogramColor(db){
 const t=Math.max(0,Math.min(1,(db+90)/90));
 return t<.5?[Math.round(16+28*t),Math.round(27+200*t),Math.round(32+130*t)]
  :[Math.round(30+448*(t-.5)),Math.round(127+240*(t-.5)),Math.round(97+130*(t-.5))];
}
export function createSpectrogram(canvas){
 const ctx=canvas.getContext('2d'),w=canvas.width,h=canvas.height;
 const column=ctx.createImageData(1,h);
 const palette=Array.from({length:91},(_,i)=>spectrogramColor(i-90));
 let frames=0;
 function clear(){ctx.fillStyle='#111b20';ctx.fillRect(0,0,w,h);frames=0;}
 clear();
 return {clear,get frames(){return frames;},push(bins,rate){
  ctx.drawImage(canvas,1,0,w-1,h,0,0,w-1,h);
  const nyquist=rate/2,ratio=nyquist/20;
  for(let y=0;y<h;y++){
   const a=Math.max(1,Math.floor(20*ratio**((h-1-y)/h)/nyquist*(bins.length-1)));
   const b=Math.min(bins.length-1,Math.max(a,Math.floor(20*ratio**((h-y)/h)/nyquist*(bins.length-1))));
   let peak=0;for(let k=a;k<=b;k++)peak=Math.max(peak,bins[k]);
   const color=palette[Math.round(Math.max(-90,Math.min(0,dbfs(peak)))+90)];
   column.data[y*4]=color[0];column.data[y*4+1]=color[1];column.data[y*4+2]=color[2];column.data[y*4+3]=255;
  }
  ctx.putImageData(column,w-1,0);frames=Math.min(frames+1,w);
 }};
}

export function peakText(peak,rate,size){
 return peak.bin<0?'No peak':(peak.bin===0?'DC':(peak.bin*rate/size).toFixed(1)+' Hz')+' / '+dbfs(peak.amplitude).toFixed(1)+' dBFS';
}

// Only aggregate meter windows, never waveform samples. Chronological ring,
// bounded even if the UI is left open indefinitely.
export function createMeterHistory(capacity=60){
 if(!Number.isInteger(capacity)||capacity<1||capacity>60)throw Error('Invalid meter history capacity');
 const ring=new Array(capacity);let next=0,count=0;
 return {
  clear(){ring.fill(undefined);next=0;count=0;},
  push(m){
   if(!m||!Number.isSafeInteger(m.frames)||m.frames<1)return false;
   for(const name of ['peak','rms','clipped']){
    const values=m[name];if(!Array.isArray(values)||values.length!==2||values.some(v=>!Number.isFinite(v)||v<0))return false;
   }
   if(m.clipped.some(v=>!Number.isSafeInteger(v)||v>m.frames))return false;
   ring[next]={frames:m.frames,peak:[...m.peak],rms:[...m.rms],clipped:[...m.clipped]};
   next=(next+1)%capacity;count=Math.min(capacity,count+1);return true;
  },
  readings(){return Array.from({length:count},(_,i)=>{const v=ring[(next-count+i+capacity)%capacity];return {frames:v.frames,peak:[...v.peak],rms:[...v.rms],clipped:[...v.clipped]};});}
 };
}
export function drawMeterHistory(canvas,readings){
 const ctx=canvas.getContext('2d');if(!ctx)return;
 const w=canvas.width,h=canvas.height;ctx.fillStyle='#111b20';ctx.fillRect(0,0,w,h);
 const scale=Math.max(1,...readings.flatMap(r=>[...r.peak,...r.rms]));
 for(let channel=0;channel<2;channel++){
  const bottom=(channel+1)*h/2,span=h/2-6;
  ctx.strokeStyle='#31464d';ctx.beginPath();ctx.moveTo(0,bottom-span/scale);ctx.lineTo(w,bottom-span/scale);ctx.stroke();
  for(let i=0;i<readings.length;i++){
   const value=readings[i],x=w*(60-readings.length+i)/60,width=Math.max(1,w/60-1);
   const peak=span*value.peak[channel]/scale,rms=span*value.rms[channel]/scale;
   ctx.fillStyle=channel===0?'#537a72':'#887d5b';ctx.fillRect(x,bottom-peak,width,peak);
   ctx.fillStyle=channel===0?'#8ae7c3':'#e7d9a2';ctx.fillRect(x,bottom-rms,width,rms);
   if(value.clipped[channel]){ctx.fillStyle='#ff896d';ctx.fillRect(x,bottom-span-4,width,3);}
  }
 }
}

// Fixed-scale mid/side vectors from the current monitor window. At most
// 256 points are drawn, without retaining or exposing raw sample arrays.
export function drawPhaseScope(canvas,channels){
 const ctx=canvas.getContext('2d');if(!ctx)return 0;
 const w=canvas.width,h=canvas.height,originX=w/2,originY=h/2;
 ctx.fillStyle='#111b20';ctx.fillRect(0,0,w,h);
 ctx.strokeStyle='#31464d';ctx.lineWidth=1;ctx.beginPath();
 ctx.moveTo(originX,0);ctx.lineTo(originX,h);ctx.moveTo(0,originY);ctx.lineTo(w,originY);ctx.stroke();
 if(!Array.isArray(channels)||channels.length!==2||!channels.every(c=>c instanceof Float32Array)||channels[0].length!==channels[1].length)return 0;
 const n=channels[0].length,count=Math.min(256,n),span=Math.min(w,h)/2-2;
 const project=v=>Math.max(-1,Math.min(1,v/.2))*span;
 let drawn=0;
 ctx.fillStyle='#8ae7c3';
 for(let i=0;i<count;i++){
  const k=Math.floor(i*n/count),l=channels[0][k],r=channels[1][k];
  if(!Number.isFinite(l)||!Number.isFinite(r))continue;
  const x=originX+project((l-r)/2),y=originY-project((l+r)/2);
  ctx.fillRect(x-1,y-1,2,2);drawn++;
 }
 return drawn;
}

// Measurements refer to discrete one-sided, amplitude-calibrated FFT bins.
// Sum-of-squared-bin-amplitudes is a spectral quantity, NOT time-domain power.
export function measureSpectrumBand(bins,rate,size,lowHz,highHz){
 if(!Array.isArray(bins)||bins.length!==2||!Number.isFinite(rate)||rate<8000||rate>384000||!Number.isInteger(size)||size<2||size>8192||size%2!==0||!bins.every(v=>v instanceof Float32Array&&v.length===size/2+1)||!Number.isFinite(lowHz)||!Number.isFinite(highHz)||lowHz<0||highHz<lowHz||highHz>rate/2)return null;
 const binHz=rate/size,firstBin=Math.ceil(lowHz/binHz),lastBin=Math.floor(highHz/binHz);
 if(firstBin>lastBin)return null;
 const channels=[];
 for(const values of bins){
  let peakBin=null,peakAmplitude=0,sumSquaredAmplitude=0;
  for(let bin=firstBin;bin<=lastBin;bin++){
   const amplitude=values[bin];
   if(!Number.isFinite(amplitude)||amplitude<0)return null;
   if(amplitude>peakAmplitude){peakAmplitude=amplitude;peakBin=bin;}
   sumSquaredAmplitude+=amplitude*amplitude;
  }
  channels.push({peakBin,peakHz:peakBin===null?null:peakBin*binHz,peakAmplitude,sumSquaredAmplitude});
 }
 return {sampleRate:rate,fftSize:size,lowHz,highHz,binHz,firstBin,lastBin,channels};
}

// A deliberately allowlisted aggregate report. No raw samples, bin arrays,
// patch names, device identifiers, timestamps, or other session data.
export function encodeSpectrumBandReport(band,window){
 const windows=['hann','rectangular','hamming','blackman'];
 if(!Number.isInteger(window)||!windows[window]||!band)return null;
 const {sampleRate,fftSize,lowHz,highHz,binHz,firstBin,lastBin,channels}=band;
 if(!Number.isFinite(sampleRate)||sampleRate<8000||sampleRate>384000||!Number.isInteger(fftSize)||fftSize<2||fftSize>8192||fftSize%2!==0||binHz!==sampleRate/fftSize||!Number.isFinite(lowHz)||!Number.isFinite(highHz)||lowHz<0||lowHz>highHz||highHz>sampleRate/2||firstBin!==Math.ceil(lowHz/binHz)||lastBin!==Math.floor(highHz/binHz)||firstBin>lastBin||!Array.isArray(channels)||channels.length!==2)return null;
 const readings=[];
 for(const c of channels){
  if(!c||!Number.isFinite(c.peakAmplitude)||c.peakAmplitude<0||!Number.isFinite(c.sumSquaredAmplitude)||c.sumSquaredAmplitude<c.peakAmplitude*c.peakAmplitude)return null;
  if(c.peakBin===null){if(c.peakHz!==null||c.peakAmplitude!==0||c.sumSquaredAmplitude!==0)return null;}
  else if(!Number.isInteger(c.peakBin)||c.peakBin<firstBin||c.peakBin>lastBin||c.peakHz!==c.peakBin*binHz||c.peakAmplitude<=0)return null;
  readings.push({peakBin:c.peakBin,peakHz:c.peakHz,peakAmplitude:c.peakAmplitude,sumSquaredAmplitude:c.sumSquaredAmplitude});
 }
 return JSON.stringify({schema:'signalweft-spectrum-band-v1',window:windows[window],source:'current-attenuated-monitor',sampleRate,fftSize,lowHz,highHz,binHz,firstBin,lastBin,channels:readings},null,2)+'\n';
}
