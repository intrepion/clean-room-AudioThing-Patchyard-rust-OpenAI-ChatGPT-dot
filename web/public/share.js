import {encodePatch,decodePatch} from './patch-file.js';
const PREFIX='#patch=';
export const MAX_SHARE_CHARS=16000;
export function shareFragment(model,metadata){
 const compact=JSON.stringify(JSON.parse(encodePatch(model,metadata)));
 const bytes=new TextEncoder().encode(compact);
 if(bytes.length>Math.floor(MAX_SHARE_CHARS*3/4))throw Error('Patch is too large for a link; download the patch file instead');
 let binary='';for(const b of bytes)binary+=String.fromCharCode(b);
 const token=btoa(binary).replaceAll('+','-').replaceAll('/','_').replace(/=+$/,'');
 if(token.length>MAX_SHARE_CHARS)throw Error('Patch is too large for a link; download the patch file instead');
 return PREFIX+token;
}
export function readShare(fragment,modules,validate){
 if(!fragment.startsWith(PREFIX))return null;
 const token=fragment.slice(PREFIX.length);
 if(!token||token.length>MAX_SHARE_CHARS||!/^[-_A-Za-z0-9]+$/.test(token))throw Error('Invalid or oversized patch link');
 const binary=atob(token.replaceAll('-','+').replaceAll('_','/'));
 const bytes=Uint8Array.from(binary,c=>c.charCodeAt(0));
 return decodePatch(new TextDecoder('utf-8',{fatal:true}).decode(bytes),modules,validate);
}
