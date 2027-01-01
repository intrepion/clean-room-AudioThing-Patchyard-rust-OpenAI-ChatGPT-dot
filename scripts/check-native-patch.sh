#!/usr/bin/env bash
# Private acceptance of exactly extracted Linux archive; no devices, no publishing.
set -euo pipefail
cd "$(dirname "$0")/.."
[[ "$(uname -s)" == Linux ]] || { echo 'Linux host required' >&2; exit 1; }
export WGPU_BACKEND="${WGPU_BACKEND:-gl}"
target="$(cargo metadata --locked --no-deps --format-version 1 | python3 -c 'import json,sys;print(json.load(sys.stdin)["target_directory"])')"
version="$(cargo metadata --locked --no-deps --format-version 1 | python3 -c 'import json,sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"]=="signalweft-desktop"))')"
name="signalweft-$version-linux-$(uname -m)"
scratch="$(mktemp -d)"; trap 'rm -rf -- "$scratch"' EXIT
# Build matching browser catalog and private native archive serially.
(cd web; npm run build)
bash scripts/package-linux.sh
(cd "$target/private-packages"; sha256sum -c "$name.tar.gz.sha256")
tar -xzf "$target/private-packages/$name.tar.gz" -C "$scratch"
exe="$scratch/$name/signalweft-desktop"
(cd "$scratch/$name"; sha256sum -c SHA256SUMS)
node --input-type=module - "$scratch/fixture.json" <<'JS'
import {readFile,writeFile} from 'node:fs/promises';
import {catalog,compilePatch} from './web/public/rack-bridge.js';
import {decodePatch,encodePatch} from './web/public/patch-file.js';
const {instance:{exports:dsp}}=await WebAssembly.instantiate(await readFile('./web/public/generated/dsp.wasm')),modules=catalog(dsp),code=name=>modules.find(m=>m.name===name).code;
const model={next:50,nodes:[{id:12,code:code('Constant control'),x:0,y:0,controls:{4:0.25}},{id:17,code:code('Gain / mute'),x:400,y:500,controls:{2:0.5},bypassed:false},{id:30,code:code('Stereo monitor'),x:8192,y:8192}],cables:[{from:12,out:0,to:17,in:0,gain:-.5,label:'Numeric route',color:'mint'},{from:17,out:0,to:30,in:0,gain:1}],macros:[{value:.5,mappings:[{id:17,parameter:2,from:0,to:1,curve:'linear'}]},...Array.from({length:3},()=>({value:0,mappings:[]}))],automation:[{slot:0,seconds:.001,value:.25}],transport:{bpm:120,playing:true,changes:[{ms:2,bpm:180}]}};
const text=encodePatch(model,{name:'Numeric native acceptance',tags:['local']});
decodePatch(text,modules,m=>compilePatch(dsp,m,48000));await writeFile(process.argv[2],text);
JS
"$exe" --inspect-patch "$scratch/fixture.json"
for rate in 44100 48000 96000; do "$exe" --verify-patch "$scratch/fixture.json" "$rate" >"$scratch/before-$rate"; done
"$exe" --save-patch "$scratch/fixture.json" "$scratch/first.json"
"$exe" --save-patch "$scratch/first.json" "$scratch/second.json"
cmp "$scratch/first.json" "$scratch/second.json"
if "$exe" --save-patch "$scratch/fixture.json" "$scratch/first.json"; then echo 'Unexpected overwrite' >&2; exit 1; fi
cmp "$scratch/first.json" "$scratch/second.json"
for rate in 44100 48000 96000; do "$exe" --verify-patch "$scratch/first.json" "$rate" >"$scratch/after-$rate"; cmp "$scratch/before-$rate" "$scratch/after-$rate"; cat "$scratch/after-$rate"; done
node --input-type=module - "$scratch/first.json" <<'JS'
import {readFile} from 'node:fs/promises';
import {catalog,compilePatch} from './web/public/rack-bridge.js';
import {decodePatch} from './web/public/patch-file.js';
const {instance:{exports:dsp}}=await WebAssembly.instantiate(await readFile('./web/public/generated/dsp.wasm')),modules=catalog(dsp);
const doc=decodePatch(await readFile(process.argv[2],'utf8'),modules,m=>compilePatch(dsp,m,48000));
if(doc.patch.nodes.length!==3||doc.patch.cables[0].gain!==-.5||doc.patch.cables[0].label!=='Numeric route'||doc.patch.automation[0].value!==.25)throw Error('Browser/native patch mismatch');
JS
"$exe" --verify-buffering
printf 'Exact Linux binary size: %s bytes
' "$(stat -c%s "$exe")"
printf 'Private native portable acceptance passed for %s
' "$version"
