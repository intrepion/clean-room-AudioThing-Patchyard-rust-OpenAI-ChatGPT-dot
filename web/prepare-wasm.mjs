import { mkdir, copyFile } from 'node:fs/promises';
await mkdir('public/generated', { recursive: true });
await copyFile('../target/wasm32-unknown-unknown/release/signalweft_wasm.wasm', 'public/generated/dsp.wasm');
await copyFile('../LICENSE', 'public/generated/LICENSE.txt');
