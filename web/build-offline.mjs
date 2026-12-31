import {readdir,readFile,writeFile} from 'node:fs/promises';
import {createHash} from 'node:crypto';
import {join} from 'node:path';
const root='dist';
async function files(dir,prefix=''){
 const result=[];
 for(const e of await readdir(dir,{withFileTypes:true})){
  const relative=prefix+e.name;
  if(e.isDirectory())result.push(...await files(join(dir,e.name),relative+'/'));
  else if(e.isFile()&&relative!=='sw.js')result.push(relative);
 }
 return result;
}
const assets=(await files(root)).sort();
const hash=createHash('sha256');
for(const path of assets){
 const bytes=await readFile(join(root,path));
 hash.update(path+'\0'+bytes.length+'\0');hash.update(bytes);
}
const digest=hash.digest('hex');
const worker=`// Generated from the exact Astro build; do not edit.
const BUILD=${JSON.stringify(digest)};
const PATHS=${JSON.stringify(assets)};
const SCOPE=self.registration.scope;
const PREFIX='signalweft:'+SCOPE+':';
const KEY=PREFIX+BUILD;
const assetURLs=new Set(PATHS.map(path=>new URL(path,SCOPE).href));
self.addEventListener('install',event=>{
 event.waitUntil((async()=>{
  const cache=await caches.open(KEY);
  await cache.addAll([...assetURLs].map(url=>new Request(url,{cache:'reload'})));
 })());
});
self.addEventListener('activate',event=>{
 event.waitUntil((async()=>{
  for(const key of await caches.keys())if(key.startsWith(PREFIX)&&key!==KEY)await caches.delete(key);
  await self.clients.claim();
 })());
});
self.addEventListener('fetch',event=>{
 const request=event.request;
 if(request.method!=='GET')return;
 const url=new URL(request.url),scope=new URL(SCOPE);
 if(url.origin!==scope.origin)return;
 const appIndex=(request.mode==='navigate'&&(url.pathname===scope.pathname||url.pathname===scope.pathname+'index.html'));
 const lookup=appIndex?new URL('index.html',SCOPE).href:url.href;
 if(!assetURLs.has(lookup))return;
 event.respondWith((async()=>{
  const cache=await caches.open(KEY);
  // A complete version stays together until the replacement worker activates.
  return await cache.match(lookup)||fetch(request);
 })());
});
`;
await writeFile(join(root,'sw.js'),worker);
console.log('Offline shell:',assets.length,'files, build',digest.slice(0,12));
