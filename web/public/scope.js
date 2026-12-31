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
