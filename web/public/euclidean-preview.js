// Bounded static grid for the authored Euclidean parameters; no audio/device
// data, shared clock state, or automatic preview playback.
export function euclideanPreview(steps,pulses,rotation){
 if(![steps,pulses,rotation].every(Number.isInteger)||steps<1||steps>64||pulses<0||pulses>64||rotation<0||rotation>63)return null;
 const effective=Math.min(steps,pulses),grid=Array(steps).fill(false);
 for(let i=0;i<steps;i++)if((i*effective)%steps<effective)grid[(i+rotation)%steps]=true;
 return {steps,pulses:effective,rotation:rotation%steps,grid};
}

export function euclideanAccentPreview(steps,pulses,rotation,accents,accentRotation){
 const base=euclideanPreview(steps,pulses,rotation);
 if(!base||!Number.isInteger(accents)||accents<0||accents>64||!Number.isInteger(accentRotation)||accentRotation<0||accentRotation>63)return null;
 const active=base.pulses,accentGrid=active?euclideanPreview(active,accents,accentRotation).grid:[],grid=Array(steps).fill(false);
 let index=0;for(let i=0;i<steps;i++)if(base.grid[i])grid[i]=accentGrid[index++];
 return {...base,accents:Math.min(active,accents),accentGrid:grid};
}
