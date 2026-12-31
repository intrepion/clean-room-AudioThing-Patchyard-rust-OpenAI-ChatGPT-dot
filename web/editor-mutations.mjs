// Focused defensive semantic mutations in isolated copies of first-party code.
// A test failure, not a syntax/import failure, is required to kill a mutant.
import {cpSync,mkdtempSync,readFileSync,rmSync,writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {spawnSync} from 'node:child_process';
const dir=mkdtempSync(join(tmpdir(),'signalweft-editor-mutants-'));
const cases=[
 ["midi-timing.js","t.ppq>32767","t.ppq>65535","exact MIDI timestamp rejects malformed","exact timestamp PPQ upper bound"],
 ["scale-file.js","f.version!==1","false","standalone scale specification is exact","scale file version guard"],
 ["patch-file.js","new TextEncoder().encode(n.keyMap).length<=1024","n.keyMap.length<=1024","portable keyboard map import enforces","keyboard map exact UTF-8 byte bound"],
 ["patch-file.js","new TextEncoder().encode(n.tuning).length<=4096","n.tuning.length<=4096","portable authored tuning import enforces","authored scale exact UTF-8 byte bound"],
 ["patch-file.js","['MIDI note / gate','Polyphonic voice bank'].includes(modules[n.code].name)&&typeof n.tuning==='string'","true&&typeof n.tuning==='string'","portable authored tuning import enforces","authored scale MIDI target restriction"],
 ["euclidean-preview.js","(i+rotation)%steps","i%steps","Euclidean preview bounded grid","Euclidean cyclic preview rotation"],
 ['automation.js','first+(p.seconds-first)*scale+offset','first+(p.seconds-first)+offset','automation time transform quantizes','automation relative time scale'],
 ['preset-library.js',"if(choice.action==='keep')continue;","if(choice.action==='keep'){entries.push(entry);continue;}",'preset conflict resolution keeps','keep-local conflict safety'],
 ['preset-library.js','recent:library.recent.filter(n=>selected.has(n))','recent:library.recent','selected preset export preserves','selected preset recent isolation'],
 ['preset-compare.js','!equal(first.get(id),value)','false','preset comparison uses explicit','changed authored identity comparison'],
 ['preset-library.js','storage.getItem(LIBRARY_KEY)!==expectedRaw','false','preset replacement preserves identity','stale preset storage guard'],
 ['preset-library.js','recent:library.recent.map(n=>n===name?next.name:n)','recent:library.recent','preset rename preserves immutable','renamed recent identity'],
 ['cable-table.js','model.cables.filter(c=>!selected.has(cableKey(c)))','model.cables.filter(c=>selected.has(cableKey(c)))','bulk cable removal preserves','bulk removal selection isolation'],
 ['cable-table.js','const gain=(c.gain??1)*factor;','const gain=Math.abs(c.gain??1)*factor;','bulk cable gain scales signed','signed bulk cable gain'],
 ['cable-table.js','if(!selected.has(cableKey(c)))return c;','if(false)return c;','bulk cable metadata is atomic','bulk cable selection isolation'],
 ['cable-table.js','terms.every(t=>search.includes(t))','terms.some(t=>search.includes(t))','cable table matches names','all cable search terms'],
 ['rack-minimap.js','Math.min(width/sceneWidth,height/sceneHeight)','Math.max(width/sceneWidth,height/sceneHeight)','minimap geometry is letterboxed','minimap letterbox transform'],
 ['rack-layout.js','depth.get(id)+1','depth.get(id)','DAG layout preview is dimension aware','directed graph depth columns'],
 ['rack-layout.js','Math.sign(value)*Math.round','Math.round','optional movement snap uses','symmetric movement snap'],
 ['rack-layout.js','a[axis]-b[axis]||a.id-b.id','a[axis]-b[axis]||b.id-a.id','anchor distribution is deterministic','stable layout tie order'],
 ['rack-layout.js',"edge==='low'?min","edge==='low'?max",'layout alignment preserves','low edge alignment'],
 ['rack-selection.js',"mode!=='adjacent'","mode==='adjacent'",'authored graph selection traverses','directed selection traversal depth'],
 ["spectral-inspection.js", "readings.push({peakBin:c.peakBin", "readings.push({...c,peakBin:c.peakBin", "aggregate band reports allowlist", "aggregate report field allowlist"],
 ["spectral-inspection.js", "firstBin=Math.ceil(lowHz/binHz)", "firstBin=Math.floor(lowHz/binHz)", "spectral band selection reports", "exact spectral lower-bin bound"],
 ["spectral-inspection.js", "project((l-r)/2)", "project((l+r)/2)", "phase scope projects aligned", "phase scope axis isolation"],
 ['sample-audition.js','const bytes=new Uint8Array(source),','const bytes=source,','slice audition scales','audition nonaliasing copy'],
 ['sample-audition.js','level>.2','level>1','slice audition scales','audition maximum level'],
 ['sample-audition.js','v.getUint16(20,true)!==1','false','slice audition scales','audition canonical PCM format'],
 ['sample-navigator.js','Math.floor(fraction*(v.end-v.start)),0,v.end-v.start-1','Math.floor(fraction*(v.end-v.start)),0,v.end-v.start','source frame navigator keeps','exclusive source cursor bound'],
 ['sample-navigator.js','inward?Math.floor(old/2):old*2','inward?old:old*2','source frame navigator keeps','source viewport inward zoom'],
 ['sample-markers.js','!sameSampleReference(doc.source,ref)','false','source marker files are bounded','marker source identity'],
 ['sample-markers.js','m.end>frames','false','source marker files are bounded','marker source frame range'],
 ['sample-markers.js','!sets.has(id)&&sets.size>=64','false','source marker validation covers','marker session capacity'],
 ['strict-json.js','if(keys.has(key))throw Error','if(false)throw Error','strict JSON scanner','duplicate keys'],
 ['draft.js','rawSlots.some((raw,i)=>raw!==state.rawSlots[i])','false','stale separate draft writers','stale draft protection'],
 ['transfer-review.js','local.attachmentGeneration!==review.attachmentGeneration','false','portable transfer review rejects','attachment identity'],
 ['transfer-review.js','BigInt(t.sourceRevision)>9223372036854775807n','false','portable transfer review rejects','revision bound'],
 ['preset-library.js','if(incoming.has(name))throw Error','if(false)throw Error','portable preset bundles preserve','duplicate preset names'],
];
try{
 for(const item of ['public','src/lib','tests'])cpSync(item,join(dir,item),{recursive:true});
 writeFileSync(join(dir,'package.json'),'{"type":"module"}');
 const run=pattern=>spawnSync(process.execPath,['--test','--test-name-pattern='+pattern,'tests/dsp.test.mjs'],{cwd:dir,encoding:'utf8',timeout:20000});
 for(const [name,anchor,replacement,pattern,label] of cases){
  const path=join(dir,'public',name),source=readFileSync(path,'utf8');
  if(source.split(anchor).length!==2)throw Error('Mutation anchor not unique: '+label);
  const baseline=run(pattern);
  if(baseline.status!==0||!baseline.stdout.includes('ℹ pass 1'))throw Error('Invalid baseline: '+label+'\n'+baseline.stdout+'\n'+baseline.stderr);
  writeFileSync(path,source.replace(anchor,replacement));
  const result=run(pattern);writeFileSync(path,source);
  if(result.status!==1||!result.stdout.includes('AssertionError')||!result.stdout.includes('ℹ fail 1'))throw Error('Mutation survived or failed for unrelated reason: '+label+'\n'+result.stdout+'\n'+result.stderr);
  console.log('KILLED '+label);
 }
 console.log('Killed '+cases.length+'/'+cases.length+' focused editor semantic mutants');
}finally{rmSync(dir,{recursive:true,force:true});}
