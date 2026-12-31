// Bounded static grid for the authored Euclidean parameters; no audio/device
// data, shared clock state, or automatic preview playback.
export function euclideanPreview(steps,pulses,rotation){
 if(![steps,pulses,rotation].every(Number.isInteger)||steps<1||steps>64||pulses<0||pulses>64||rotation<0||rotation>63)return null;
 const effective=Math.min(steps,pulses),grid=Array(steps).fill(false);
 for(let i=0;i<steps;i++)if((i*effective)%steps<effective)grid[(i+rotation)%steps]=true;
 return {steps,pulses:effective,rotation:rotation%steps,grid};
}
