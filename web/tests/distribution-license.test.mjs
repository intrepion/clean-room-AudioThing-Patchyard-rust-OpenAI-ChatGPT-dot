import {readFile} from 'node:fs/promises';
import {test} from 'node:test';
import assert from 'node:assert/strict';
test('distributed first-party MIT license is exact and part of the offline manifest',async()=>{
 const expected=await readFile(new URL('../../LICENSE',import.meta.url));
 const actual=await readFile(new URL('../dist/generated/LICENSE.txt',import.meta.url));
 assert.deepEqual(actual,expected);
 const worker=await readFile(new URL('../dist/sw.js',import.meta.url),'utf8');
 assert(worker.includes('"generated/LICENSE.txt"'));
 const html=await readFile(new URL('../dist/index.html',import.meta.url),'utf8');
 assert.match(html,/href="(?:\/|\/clean-room-AudioThing-Patchyard-rust-OpenAI-ChatGPT-dot\/)generated\/LICENSE\.txt"/);
});
