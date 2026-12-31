import {parseStrictJson} from './strict-json.js';
// Explicit, offline, file-only transfer review. No server URL, credential,
// network call, device state, or automatic synchronization is accepted.
import {decodePatch} from './patch-file.js';
export const MAX_TRANSFER_BYTES=1_100_000;
const fields=['schema','version','sourceId','sourceRevision','documentJson'];
export function inspectTransfer(text,modules,validate){
 if(typeof text!=='string'||text.length>MAX_TRANSFER_BYTES||new TextEncoder().encode(text).length>MAX_TRANSFER_BYTES)throw Error('Transfer exceeds size limit');
 const t=parseStrictJson(text);
 if(!t||Object.getPrototypeOf(t)!==Object.prototype||Object.keys(t).length!==fields.length||fields.some(k=>!Object.hasOwn(t,k))||
 t.schema!=='signalweft.patch-transfer'||t.version!==1||typeof t.sourceId!=='string'||!/^[A-Za-z0-9_-]{1,64}$/.test(t.sourceId)||
 typeof t.sourceRevision!=='string'||!/^[1-9][0-9]{0,18}$/.test(t.sourceRevision)||BigInt(t.sourceRevision)>9223372036854775807n||
 typeof t.documentJson!=='string')throw Error('Invalid portable patch transfer');
 const decoded=decodePatch(t.documentJson,modules,validate);
 return {sourceId:t.sourceId,sourceRevision:t.sourceRevision,documentJson:t.documentJson,...decoded};
}
export function prepareReview(text,local,modules,validate){
 const candidate=inspectTransfer(text,modules,validate);
 return Object.freeze({sourceId:candidate.sourceId,sourceRevision:candidate.sourceRevision,documentJson:candidate.documentJson,
 metadata:{...candidate.metadata,tags:[...candidate.metadata.tags]},localDocument:local.document,localDrafts:[...local.drafts],attachmentGeneration:local.attachmentGeneration});
}
export function reviewedPatch(review,local,modules,validate){
 if(!review||local.document!==review.localDocument||local.attachmentGeneration!==review.attachmentGeneration||
 local.drafts.length!==review.localDrafts.length||local.drafts.some((v,i)=>v!==review.localDrafts[i]))
  throw Error('Local patch or saved draft changed; review the transfer again');
 return decodePatch(review.documentJson,modules,validate);
}
