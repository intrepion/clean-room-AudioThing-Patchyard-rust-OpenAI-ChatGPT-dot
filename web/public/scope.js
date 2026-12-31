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
export function drawSpectrum(canvas,bins,rate,held){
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
