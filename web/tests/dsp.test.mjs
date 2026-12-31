import test from 'node:test';
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
test('exact built WASM is deterministic, silent by default and bounded', async () => {
  const bytes = await readFile(new URL('../public/generated/dsp.wasm', import.meta.url));
  const {instance:{exports:dsp}} = await WebAssembly.instantiate(bytes);
  assert.equal(dsp.initialize(48000), 1);
  assert.equal(dsp.sample(), 0);
  assert.equal(dsp.frequency(440), 1);
  assert.equal(dsp.level(.1), 1);
  assert.equal(dsp.level(1), 0);
  const values = Array.from({length:2048}, () => dsp.sample());
  assert.ok(values.every(v => Number.isFinite(v) && Math.abs(v) <= .1));
  assert.ok(values.some(v => v > .08));
  dsp.initialize(48000); dsp.sample(); dsp.frequency(440); dsp.level(.1);
  assert.deepEqual(Array.from({length:2048}, () => dsp.sample()), values);
});
