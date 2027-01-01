// Verify the exact static distribution and offline cache identity, without a browser.
import {readdir,readFile,mkdtemp,writeFile,mkdir,rm} from 'node:fs/promises';
import {createHash} from 'node:crypto';
import {join} from 'node:path';
import {tmpdir} from 'node:os';
import assert from 'node:assert/strict';
const TOTAL=2*1024*1024,MAX_WASM=1280*1024,MAX_FILE=1024*1024,MAX_FILES=128;
const digest=bytes=>createHash('sha256').update(bytes).digest('hex');
async function entries(root,prefix=''){
 const out=[];
 for(const e of await readdir(join(root,prefix),{withFileTypes:true})){
  const path=prefix+e.name;
  assert.match(e.name,/^[A-Za-z0-9_.-]+$/);assert.notEqual(e.name,'.');assert.notEqual(e.name,'..');
  if(e.isDirectory())out.push(...await entries(root,path+'/'));
  else{assert(e.isFile(),'Non-regular distribution member');out.push(path);}
  assert(out.length<=MAX_FILES,'Distribution member count exceeded');
 }
 return out;
}
export async function verifyDist(root,base){
 assert(base==='/'||base==='/clean-room-AudioThing-Patchyard-rust-OpenAI-ChatGPT-dot/');
 const names=(await entries(root)).sort(),paths=names.filter(n=>n!=='sw.js');
 assert(names.includes('sw.js')&&names.includes('index.html')&&names.includes('generated/dsp.wasm'));
 const hash=createHash('sha256'),files=[];let total=0;
 for(const path of names){
  const bytes=await readFile(join(root,path));total+=bytes.length;
  assert(bytes.length<=(path.endsWith('.wasm')?MAX_WASM:MAX_FILE),'Distribution file budget exceeded: '+path);
  assert(!/\.(wav|mp3|flac|ogg|aiff|aif|mp4|mid|midi)$/i.test(path),'Unexpected packaged media');
  files.push({path,bytes:bytes.length,sha256:digest(bytes)});
  if(path!=='sw.js'){hash.update(path+'\0'+bytes.length+'\0');hash.update(bytes);}
 }
 assert(total<=TOTAL,'Distribution byte budget exceeded');
 const worker=await readFile(join(root,'sw.js'),'utf8');
 const build=hash.digest('hex');
 assert(worker.includes('const BUILD='+JSON.stringify(build)+';'),'Offline digest mismatch');
 assert(worker.includes('const PATHS='+JSON.stringify(paths)+';'),'Offline file list mismatch');
 const html=await readFile(join(root,'index.html'),'utf8');
 for(const path of paths.filter(n=>n.startsWith('_astro/'))){
  assert(html.includes(base+path)||path.endsWith('.map'),'Unreferenced Astro asset: '+path);
 }
 assert(files.find(f=>f.path==='generated/dsp.wasm').bytes>8,'Invalid WASM payload');
 return {schema:'signalweft.web-build',version:1,base,build,total,files};
}
async function selfTest(){
 const root=await mkdtemp(join(tmpdir(),'signalweft-dist-fixture-'));
 try{
  await mkdir(join(root,'generated'));await mkdir(join(root,'_astro'));
  const map={'_astro/index.abcdef.js':'fixture','generated/dsp.wasm':'fixture wasm','index.html':'<script src="/_astro/index.abcdef.js"></script>'};
  const paths=Object.keys(map).sort(),hash=createHash('sha256');
  for(const path of paths){const bytes=Buffer.from(map[path]);await writeFile(join(root,path),bytes);hash.update(path+'\0'+bytes.length+'\0');hash.update(bytes);}
  const worker='const BUILD='+JSON.stringify(hash.digest('hex'))+';\nconst PATHS='+JSON.stringify(paths)+';';
  await writeFile(join(root,'sw.js'),worker);
  assert.equal((await verifyDist(root,'/')).files.length,4);
  await writeFile(join(root,'index.html'),'tampered');
  await assert.rejects(verifyDist(root,'/'),/digest mismatch/);
  await writeFile(join(root,'index.html'),map['index.html']);
  await writeFile(join(root,'recording.wav'),'synthetic invalid file');
  await assert.rejects(verifyDist(root,'/'),/packaged media/);
 }finally{await rm(root,{recursive:true,force:true});}
 console.log('Static distribution verifier synthetic checks passed');
}
if(process.argv.includes('--self-test'))await selfTest();
else console.log(JSON.stringify(await verifyDist('dist',process.env.SIGNALWEFT_BASE||'/'),null,2));
