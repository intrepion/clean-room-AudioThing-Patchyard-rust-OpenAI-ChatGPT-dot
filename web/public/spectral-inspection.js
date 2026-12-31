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
