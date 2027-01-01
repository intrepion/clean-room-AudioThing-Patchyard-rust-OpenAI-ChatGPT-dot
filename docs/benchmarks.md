# Release-build measurements

## v0.32.0 graph baseline (Omarchy ARM64, December 30, 2026)
Run `cargo build --release --locked --example graph_bench -p signalweft-dsp`, followed by `target/release/examples/graph_bench` three times serially.

Synthetic workload: four oscillators, four LFO-modulated filters, a stereo mixer, and stereo monitor. 14 nodes at 48 kHz, 128 frames/block, 256 warm-up blocks, and 10,000 timed blocks. No audio device, input recording, or file output.

| Run | p50 | p95 | p99 | max |
| --- | ---: | ---: | ---: | ---: |
| 1 | 27.542 µs | 29.541 µs | 52.000 µs | 62.917 µs |
| 2 | 27.625 µs | 29.416 µs | 51.875 µs | 66.250 µs |
| 3 | 27.625 µs | 29.625 µs | 51.958 µs | 65.375 µs |

The worst measured p99 occupied 1.95% of the nominal 2.667 ms block interval. The stripped benchmark executable is 398,232 bytes, not a product package size. These wall-clock measurements do not include actual audio driver, UI, scheduling, or plug-in overhead, and do not prove real-time performance or underrun rates.

## v0.126.0 internal release-build checkpoint (Omarchy ARM64, December 31, 2026)

Same uninstrumented optimized stable Rust, serial 48 kHz / 128-frame workload as v0.32; additional 256-node/1,012-edge routing graph with a bounded synthetic DC input. Both run faster than the nominal 2.667 ms callback interval in these measurements. No physical audio or MIDI, display capture, or recorded material.

| Workload | Run | p50 (µs) | p95 (µs) | p99 (µs) | max (µs) |
| --- | ---: | ---: | ---: | ---: | ---: |
| 14 nodes | 1 | 30.167 | 33.083 | 55.042 | 71.959 |
| 14 nodes | 2 | 30.167 | 31.542 | 53.209 | 62.834 |
| 14 nodes | 3 | 30.125 | 31.750 | 53.250 | 62.209 |
| 256 nodes | 1 | 652.917 | 662.876 | 673.251 | 698.251 |
| 256 nodes | 2 | 641.376 | 659.251 | 665.667 | 706.418 |
| 256 nodes | 3 | 640.917 | 660.209 | 667.500 | 679.793 |

Worst p99 was 2.06% and 25.25% of the nominal interval, respectively. Relative to v0.32, the small graph p50 is about 9% higher; continue tracking this rather than assuming every change is a speedup. The 256-node, 1,014-edge *topology construction* benchmark (separate from rendering) measured 225.970 ms serial vs 0.560 ms batch (403.6×). Exact graph order and gains match.

`python3 scripts/measure-release.py` runs the built examples directly and reports Linux process resource usage. In one extra serial run, graph_bench took 0.315 s wall / 0.306 s CPU and large_render took 0.692 s wall / 0.674 s CPU; kernel-reported peak RSS was 13,056 KiB each, including process startup (not isolated engine allocation). These intentionally run flat-out, not at device cadence.

| Component | Stripped binary / build bytes | Private compressed archive bytes | Unique normal Cargo tree nodes (including root) |
| --- | ---: | ---: | ---: |
| DSP library | not a package | — | 1 |
| WASM | 182,985 | — | 2 |
| Desktop Linux ARM64 | 5,773,936 | 2,533,885 | 116 |
| Optional CLAP Linux ARM64 | 463,592 | 227,824 | 3 |
| Optional patch service | 3,691,552 | — | 79 |

Web offline output totals 275,569 bytes including files and generated service worker. Rust dependency counts exclude build/dev-only dependencies and dynamic system libraries. The exact extracted desktop package passed offscreen GL readback (six colors), and the exact extracted CLAP passed the independent C ABI host. The release service passed the real loopback restart and authorization rehearsal. No archives were uploaded or published. GPU utilization, input latency, driver underruns, actual physical device and DAW playback, and cross-platform release packages remain unmeasured.

Reproduce with `cargo build --locked --release -p signalweft-dsp --example graph_bench --example large_render --example graph_batch`, run each example serially, and `python3 scripts/measure-release.py`. The private package scripts are `scripts/package-linux.sh` and `scripts/package-clap-linux.sh` (the latter requires the pinned official CLAP headers).

### v0.134 oscillator batch regression (Omarchy ARM64, 2026-12-31)
Exact code commit `0e146e5`, uninstrumented release, same existing workloads: 14 nodes/128 frames/48 kHz, 10,000 blocks p50 31.459 µs, p95 33.917 µs, p99 55.542 µs, max 73.708 µs; 256 nodes/1,012 edges/128 frames/48 kHz, 1,000 blocks p50 0.643 ms, p95 0.664 ms, p99 0.675 ms, max 0.774 ms. Nominal block interval 2.667 ms. Process peak RSS 14,032 KiB for both examples. Single runs, not a device-underrun guarantee, and existing workloads do not benchmark every new oscillator individually. Source-file DSP coverage 6,546/6,734 lines (97.21%) and 1,001/1,236 branches (80.99%), including embedded test bodies; 10/10 focused mutants killed.

### v0.141 mixed oscillator and nonlinear quality workload (Omarchy ARM64, 2026-12-31)
Run `cargo run --locked --release -p signalweft-dsp --example oscillator_quality`.
33 nodes / 48 edges: eight seven-voice unison oscillators, eight 16-partial additive oscillators, alternating soft shapers and folders with drive 4, and a stereo monitor. 128 frames/block, 1,000 measured blocks per configuration; warmed up 64 blocks. Uninstrumented, synthetic, no device.

| Rate | Quality | p50 | p95 | p99 | Max |
|---|---|---:|---:|---:|---:|
| 48 kHz | Off | 0.192 ms | 0.218 ms | 0.223 ms | 0.234 ms |
| 48 kHz | 4× | 0.396 ms | 0.424 ms | 0.430 ms | 0.440 ms |
| 96 kHz | Off | 0.181 ms | 0.208 ms | 0.211 ms | 0.217 ms |
| 96 kHz | 2× | 0.298 ms | 0.325 ms | 0.329 ms | 0.367 ms |

Nominal block intervals are 2.667 ms and 1.333 ms respectively. Quality is optional because it costs more CPU and adds FIR delay; the fixture's >80% reduction in folded harmonic energy is an independent numerical test, not a claim regarding all signals. Source-file DSP coverage 7,116/7,315 lines (97.28%), 1,088/1,326 branches (82.05%), including embedded unit test bodies; all 10 focused semantic mutants killed.

### v0.150 modulation and envelope batch regression (Omarchy ARM64, 2026-12-31)
Exact code commit `affb5cf`. Uninstrumented existing workloads, 48 kHz, 128 frames: 14 nodes, 10,000 blocks p50 32.166 µs, p95 34.874 µs, p99 56.707 µs, max 373.120 µs; 256 nodes / 1,012 edges, 1,000 blocks p50 0.641 ms, p95 0.661 ms, p99 0.667 ms, max 0.676 ms. Nominal block interval 2.667 ms. Each process peak RSS 13,488 KiB. These regressions are not per-module or real audio-device latency measurements. DSP source-file coverage 7,856/8,060 lines (97.47%) and 1,213/1,458 branches (83.20%), including embedded unit test bodies; 10/10 focused semantic mutants killed. Browser automation verified the new modulation/envelope editor, seed and policy controls, and silent patch roundtrip on both URL layouts.

### v0.160 filter and dynamics regression (Omarchy ARM64, 2026-12-31)
Exact code commit `0eb4071`. Uninstrumented existing workloads, 48 kHz, 128 frames: 14 nodes, 10,000 blocks p50 32.376 µs, p95 35.085 µs, p99 56.711 µs, max 65.253 µs; 256 nodes / 1,012 edges, 1,000 blocks p50 0.643 ms, p95 0.660 ms, p99 0.670 ms, max 0.708 ms. Nominal block interval 2.667 ms; each process peak RSS 14,000 KiB. DSP source-file coverage 8,703/8,966 lines (97.07%) and 1,346/1,628 branches (82.68%), including embedded test bodies; all 10 focused semantic mutants killed. These are existing regression workloads, not per-new-module or real audio-device latency measurements. The new filter and dynamics editor roundtrip passed on both URL layouts.

### v0.166 hybrid convolution performance (Omarchy ARM64, 2026-12-31)
`cargo run --locked --release -p signalweft-dsp --example convolution_bench`: synthetic stereo 8,192-tap IR, 48 kHz, 256 blocks of 128 frames. Independent direct reference p50 0.999 ms, p99 1.020 ms; actual hybrid render rack p50 0.052 ms, p99 0.076 ms (~13.5× p99 speedup despite rack overhead). Maximum f32 output error 0 in this fixture. Internal direct-versus-partitioned tests cover non-multiple lengths and 16,384 taps. Nominal interval 2.667 ms. No real audio device, recording, or external material was involved; these are not system-wide latency guarantees.

### Granular and stereo room chain (v0.181.0)

Omarchy ARM64, uninstrumented release, no other build or browser workload during measurement. Run `cargo build --locked --release -p signalweft-dsp --example room_bench && target/release/examples/room_bench`. A deterministic six-node graph uses white noise, granular history, stereo network reverb, dispersive spring reverb, linked stereo compressor, and stereo monitor. Warmup: 512 blocks. Measurement: 10,000 blocks at 48 kHz, 128 frames, one serial render thread. No audio device or recording.

| Configuration | p50 | p95 | p99 | Maximum | Total |
|---|---:|---:|---:|---:|---:|
| Default controls | 19.791 µs | 21.625 µs | 43.873 µs | 50.998 µs | 204.303 ms |
| Eight overlapping 60 ms grains, +7 semitones, 20 s modulated room, reflections and diffusion | 31.166 µs | 36.707 µs | 53.623 µs | 75.664 µs | 319.026 ms |

Dense p99 is 2.01% of the 2.667 ms block deadline on this machine; this is a synthetic CPU-only render measurement, not device latency or a real-time guarantee.

### Multiband limiter and stereo utility chain (v0.187.0)

Omarchy ARM64, uninstrumented release, serial and otherwise idle. Run `cargo build --locked --release -p signalweft-dsp --example dynamics_bench && target/release/examples/dynamics_bench`. Five nodes: seeded white noise, three-band lookahead limiter with unequal band ceilings and a final output limit, noise gate, low-side mono balance, and stereo monitor. 512-block warmup and 10,000 measured 128-frame blocks per configuration at 48 kHz, no device or recording.

| Configuration | p50 | p95 | p99 | Maximum | Measured total |
|---|---:|---:|---:|---:|---:|
| Sample peaks only | 20.250 µs | 21.416 µs | 44.042 µs | 51.792 µs | 207.755 ms |
| Quarter-frame cubic estimate | 22.875 µs | 24.334 µs | 46.999 µs | 50.541 µs | 234.941 ms |

Estimator p99 used 1.76% of a 2.667 ms block deadline; median cost grew 13.0%. Both configurations together used 0.455 s process CPU, 0.467 s elapsed, and 10,848 KiB peak RSS. Benchmark executable 478,104 bytes, not a distribution package or device-latency measurement.

### Polyphonic sample slicing (v0.192.0)

Omarchy ARM64, uninstrumented release, serial with no concurrent build or browser workload. Run `cargo build --locked --release -p signalweft-dsp --example sampler_bench && target/release/examples/sampler_bench`. A mathematical PCM ramp (16,384 stereo source frames), 500 Hz pulse gate, eight equal slices, and stereo monitor exercise frequent retriggers and voice stealing. 512-block warmup then 10,000 blocks at 48 kHz/128 frames per configuration. No user recording or audio device.

| Voice limit | p50 | p95 | p99 | Maximum | Measured total |
|---|---:|---:|---:|---:|---:|
| 1 | 3.709 µs | 3.875 µs | 4.208 µs | 30.374 µs | 38.417 ms |
| 16 | 7.291 µs | 7.458 µs | 12.291 µs | 32.124 µs | 74.992 ms |

16-voice p99 was 0.46% of the 2.667 ms block deadline. Combined process CPU 0.117 s, elapsed 0.121 s, and peak RSS 10,416 KiB. This is synthetic graph-render cost, not device latency or a worst-case realtime guarantee.

### Pattern and cellular sequencing (v0.199.0)

Omarchy ARM64, release, serial and otherwise idle. Run `cargo build --locked --release -p signalweft-dsp --example sequencer_bench && target/release/examples/sequencer_bench`. Four nodes: mathematical pulse clock, authored two-bank pattern with ratchets, probability and independent lane divisions, seeded cellular grid, and stereo monitor. 512-block warmup and 10,000 measured 128-frame blocks at 48 kHz. No musical recording or audio device.

| Clock rate | p50 | p95 | p99 | Maximum | Total |
|---|---:|---:|---:|---:|---:|
| 40 Hz | 3.458 µs | 3.708 µs | 3.917 µs | 29.916 µs | 35.824 ms |
| 2,000 Hz | 4.124 µs | 4.375 µs | 4.708 µs | 28.291 µs | 42.425 ms |

Stress-clock p99 uses 0.18% of the 2.667 ms block deadline. Both runs together consumed 0.081 s process CPU, 0.083 s elapsed, and 10,848 KiB peak RSS. This is a deterministic synthetic render benchmark, not an audio device latency measurement.

### MIDI split layers and timestamped packet capture (v0.208.0)

Omarchy ARM64, uninstrumented release, serial without a concurrent test or build. Run `cargo build --locked --release -p signalweft-dsp --example midi_bench && target/release/examples/midi_bench`. One or 16 independent MIDI note/gate and packet-output pairs; repeated synthetic note-on/off events at block boundaries, each packet checked for exact frame, bytes, and queue exhaustion. 48 kHz, 128-frame blocks, 512 warm-up blocks, 10,000 timed blocks. Total includes warm-up.

| Layer pairs | p50 | p95 | p99 | Maximum | Total |
|---|---:|---:|---:|---:|---:|
| 1 | 2.458 µs | 2.583 µs | 2.792 µs | 25.001 µs | 25 ms |
| 16 | 20.875 µs | 21.417 µs | 42.042 µs | 46.792 µs | 213 ms |

Combined process CPU 0.235 s, elapsed 0.241 s, and peak RSS 5,984 KiB. The 16-layer p99 is 1.58% of the 2.667 ms block interval. No sound, MIDI hardware, or external transmission; this is a software workload, not device latency.

### Portable subgraph authoring (v0.214.0)

Omarchy ARM64, Node 26, release WASM, serial with no concurrent build or browser workload. After `cd web && npm run build`, run `node bench/subgraphs.mjs`. A 128-module, 127-edge synthetic gain chain; decode versioned subgraph text, validate exact WASM topology, clone the existing patch, search a rigid translation, remap IDs, append, and compile the combined graph. Each size uses 20 warmups, then 200 measured edits, verified for module/cable counts and relative positions.

| Copied group size | Text bytes | p50 | p95 | p99 | Maximum |
|---|---:|---:|---:|---:|---:|
| 16 | 3,174 | 0.606 ms | 0.700 ms | 0.774 ms | 0.937 ms |
| 64 | 12,817 | 0.907 ms | 1.017 ms | 1.104 ms | 1.129 ms |

Combined process CPU 0.450 s, wall 0.375 s, peak RSS 83,648 KiB (includes Node and WASM runtime). This measures detached data preparation and validation, not browser layout or audio callback latency.

### Local patch bundles (v0.224)

Omarchy ARM64, release WASM and Node, serial. Run `cd web && npm run build && node bench/bundles.mjs`; 5 warmups and 20 measurements, synthetic PCM16 stereo at 48 kHz, SHA-256 plus WAV validation. 16,384 frames: 88,728-byte bundle, export p50 1.577 ms / p95 2.432 ms; import p50 4.726 ms / p95 5.883 ms. 262,144 frames: 1,399,450-byte bundle, export p50 24.809 ms / p95 25.352 ms; import p50 72.145 ms / p95 74.150 ms. No playback, device, or external media.

## Wide fan-out graph limit (v0.249–v0.250; Omarchy ARM64)

The same deterministic fixture contains exactly 256 nodes and 1,024 edges, including 127-way external-input fan-out, a second 127-node layer, and a stereo output. The separately instrumented allocator test recorded 489 compile allocations, 208,304 retained bytes, 209,328 peak tracked bytes, zero allocations/frees during 16,384 frames, and complete tracked release at both 44.1 and 96 kHz. The 8 MiB tracked compile peak bound is enforced in CI; it is not total process RSS.

Build the noninstrumented benchmark independently:
`cargo build --locked --release -p signalweft-dsp --example wide_bench`,
then `python3 scripts/measure-release.py --wide` for three serial runs.

| Rate | p50 range | p95 range | p99 range | Worst max | Nominal block |
|---|---:|---:|---:|---:|---:|
| 44.1 kHz | 354.042–369.334 µs | 396.084–403.209 µs | 421.001–427.625 µs | 451.375 µs | 2,902.494 µs |
| 96 kHz | 364.250–371.626 µs | 401.167–405.084 µs | 427.584–442.834 µs | 457.834 µs | 1,333.333 µs |

Three 500-block runs per rate, 128 frames/block, checksum `4b370ac211822e00` for the final steady-state block. Wall 0.394–0.410 s, process CPU 0.385–0.400 s, and peak RSS 14,032–14,544 KiB per two-rate run. Worst p99 occupied 14.7% and 33.2% of the nominal block interval respectively; this uninstrumented release fixture runs flat-out without audio devices and is not a device latency or underrun guarantee.

### Resonator and stereo effects chain (v0.264.0, Omarchy ARM64)

Build `cargo build --locked --release -p signalweft-dsp --example resonator_bench` and run `target/release/examples/resonator_bench`. Ten-node synthetic chain: numeric stereo input, plucked-string, driven-waveguide and modal resonators, linked expander, de-esser, dynamic EQ, diffusion, harmonic exciter, and output. Explicit abstract impulses/pressure pulses, no music or devices; 512 warmup blocks and 1,000 measured 128-frame blocks per rate. One uninstrumented serial confirmation:

| Rate | p50 | p95 | p99 | Maximum | Bounded buffers | Final checksum |
|---|---:|---:|---:|---:|---:|---|
| 48 kHz | 79.917 µs | 103.458 µs | 104.708 µs | 105.541 µs | 37,188 B | 647d59b1bd058f8b |
| 96 kHz | 70.542 µs | 93.000 µs | 95.374 µs | 96.791 µs | 74,284 B | 2adb8ec444412eef |

The exciter uses fourfold nonlinear oversampling at 48 kHz and twofold at 96 kHz. The p99 represents 3.93% and 7.15% of the respective nominal block intervals. Logical delay storage is not total RSS, and these are not hardware latency guarantees.

### Mutation test compiler pilot (v0.287.0, Omarchy ARM64)

This measures development feedback, not runtime DSP latency. Use a private disk-backed temporary directory with at least 512 MiB free, set `TMPDIR` to it, and run `python3 scripts/mutation-build-bench.py`. The pilot executes the exact first eight semantic mutants on two fresh isolated copies, serially with four Cargo build jobs and stripped debug info. It does **not** replace the full mutation gate.

| Rust incremental compilation | Wall time | Mutants killed |
|---|---:|---:|
| Off | 29.530 s | 8/8 |
| On | 22.963 s | 8/8 |

One paired run, 22.2% faster with incremental compilation on this machine; not a general speed guarantee. Intermediate isolated build storage was approximately 110 MiB in the enabled run. A previous pilot on the almost-full system temporary filesystem failed its incremental baseline with insufficient space, making disk-backed scratch a precondition. The normal full gate still checks every mutant and deletes its isolated working copy.

### Local media import and edit benchmark
Run `cargo run --locked --release -p signalweft-dsp --example sample_edit_bench` serially, with no instrumented coverage or debugger. The example creates 32,768 stereo numeric fixture frames, warms up three times, and times 31 independent decodes and DC/seam/resample/edit passes for each PCM8/16/24/32 and float32 format at 48/96 kHz. It also converts a minimal AIFF16 fixture. Report the median and conservative maximum (nearest-rank p99 for 31 runs), nanoseconds, and output checksum. The data are synthetic numerical probes, not songs or recordings; the test never opens a device.

Omarchy ARM64, uninstrumented serial release run (31 samples/workload):

| Workload | p50 (ms) | p99 (ms) | Checksum |
|---|---:|---:|---:|
| decode_8_pcm_48000 | 0.1603 | 0.1903 | 33025949696 |
| edit_dc_seam_resample_8_pcm_48000 | 0.3116 | 0.3470 | 3617824 |
| decode_16_pcm_48000 | 0.1696 | 0.1973 | 33025949696 |
| edit_dc_seam_resample_16_pcm_48000 | 0.3394 | 0.3674 | 3617824 |
| decode_24_pcm_48000 | 0.1848 | 0.2164 | 33025941760 |
| edit_dc_seam_resample_24_pcm_48000 | 0.3343 | 0.3672 | 3617824 |
| decode_32_pcm_48000 | 0.2014 | 0.2380 | 33025941760 |
| edit_dc_seam_resample_32_pcm_48000 | 0.3351 | 0.3626 | 3617824 |
| decode_32_float_48000 | 0.1948 | 0.2210 | 33025941760 |
| edit_dc_seam_resample_32_float_48000 | 0.3388 | 0.3783 | 3617824 |
| decode_8_pcm_96000 | 0.1603 | 0.1935 | 33025949696 |
| edit_dc_seam_resample_8_pcm_96000 | 0.2213 | 0.2557 | 1809532 |
| decode_16_pcm_96000 | 0.1643 | 0.1905 | 33025949696 |
| edit_dc_seam_resample_16_pcm_96000 | 0.2468 | 0.2799 | 1809532 |
| decode_24_pcm_96000 | 0.1898 | 0.2199 | 33025941760 |
| edit_dc_seam_resample_24_pcm_96000 | 0.2468 | 0.2803 | 1809532 |
| decode_32_pcm_96000 | 0.1997 | 0.2308 | 33025941760 |
| edit_dc_seam_resample_32_pcm_96000 | 0.2468 | 0.2726 | 1809532 |
| decode_32_float_96000 | 0.1948 | 0.2273 | 33025941760 |
| edit_dc_seam_resample_32_float_96000 | 0.2485 | 0.2887 | 1809532 |
| convert_aiff16_48000 | 0.3190 | 0.3752 | 5080404 |

### Sample workflow real-time render comparison
Run `cargo run --locked --release -p signalweft-dsp --example sample_workflow_bench` serially on an otherwise quiet host. It compares 16-voice linear/cubic polyphonic sampling, voltage scrub, and a bounded granular cloud with the same 32,768-frame synthetic stereo source at 48/96 kHz. Each uses 512 warmup and 4,096 timed 128-frame blocks, reporting p50/p95/p99/maximum, wall time, and logical decoded source bytes. The benchmark never opens an audio device; it verifies finite bounded non-silent numeric results. Logical source bytes are not process RSS; separately record OS peak RSS where available.

Measured on Omarchy ARM64, December 31, 2026 (uninstrumented release, serial; identical 262,144 logical sample bytes each):

| Workload | Device rate | p50 (µs) | p95 (µs) | p99 (µs) | Maximum (µs) | Wall (ms) |
|---|---:|---:|---:|---:|---:|---:|
| poly-linear | 48000 | 11.708 | 12.333 | 19.500 | 38.583 | 49.411 |
| poly-cubic | 48000 | 26.708 | 28.333 | 51.208 | 52.417 | 112.665 |
| scrub | 48000 | 5.167 | 5.334 | 6.584 | 29.583 | 21.902 |
| granular | 48000 | 7.666 | 7.709 | 12.583 | 31.417 | 32.300 |
| poly-linear | 96000 | 11.625 | 11.792 | 18.083 | 36.667 | 48.956 |
| poly-cubic | 96000 | 26.584 | 28.292 | 51.000 | 52.833 | 112.130 |
| scrub | 96000 | 5.125 | 5.417 | 6.041 | 29.458 | 21.767 |
| granular | 96000 | 7.625 | 7.709 | 12.458 | 34.042 | 32.250 |

The worst p99 was 0.051208 ms per 128-frame block (below 2% of a 48 kHz block interval, and below 4% at 96 kHz). Cubic interpolation costs more than linear, with both well below the block interval in this synthetic fixture. These are not device-latency or process-RSS measurements.

### Spectral render block benchmark
Run `cargo run --locked --release -p signalweft-dsp --example spectral_bench` serially, without coverage instrumentation or a debugger. It measures actual band, gate, morph, hold, shift, delay, vocoder, flux, and manual alignment graph paths at 48/96 kHz, 128 frames/block, 512 warmup blocks, and 4,096 timed blocks. Report p50/p95/p99/max and wall time, bounded logical state bytes, and the 128-frame processing deadline (2.667 ms at 48 kHz, 1.333 ms at 96 kHz). Numerical inputs are filled outside the measured callback. This measures processing on the tested host only, not physical device latency or total process RSS.

Measured on Omarchy ARM64, Dec 31, 2026, uninstrumented release at source checkpoint v0.347 (a4a78f9), numerical fixture only. Times in microseconds per 128-frame block; memory is logical accounted state, not process RSS.

| Workload | Rate | State bytes | p50 µs | p95 µs | p99 µs | Max µs | Total timed wall ms |
|---|---:|---:|---:|---:|---:|---:|---:|
| band | 48000 | 122992 | 3.208 | 39.166 | 49.624 | 68.581 | 52.136 |
| gate | 48000 | 123016 | 3.208 | 47.874 | 70.956 | 76.790 | 60.918 |
| morph | 48000 | 213144 | 5.000 | 79.956 | 104.581 | 107.039 | 99.821 |
| hold | 48000 | 214264 | 4.333 | 43.332 | 53.291 | 69.539 | 58.603 |
| shift | 48000 | 147552 | 3.250 | 40.458 | 47.499 | 67.540 | 53.415 |
| delay | 48000 | 680120 | 3.333 | 43.457 | 50.832 | 69.498 | 56.827 |
| vocoder | 48000 | 6368 | 31.041 | 35.874 | 56.373 | 58.707 | 131.395 |
| flux | 48000 | 53328 | 2.833 | 15.208 | 16.417 | 39.707 | 25.367 |
| alignment | 48000 | 262176 | 2.750 | 2.833 | 3.125 | 27.583 | 12.254 |
| band | 96000 | 122992 | 3.208 | 39.207 | 46.957 | 65.665 | 51.969 |
| gate | 96000 | 123016 | 3.209 | 47.957 | 59.040 | 76.748 | 60.956 |
| morph | 96000 | 213144 | 5.000 | 80.873 | 104.580 | 113.413 | 99.837 |
| hold | 96000 | 214264 | 4.334 | 42.707 | 49.249 | 71.457 | 58.533 |
| shift | 96000 | 147552 | 3.250 | 40.457 | 46.623 | 66.499 | 53.467 |
| delay | 96000 | 680120 | 3.333 | 43.457 | 61.290 | 83.289 | 56.863 |
| vocoder | 96000 | 6368 | 31.041 | 35.791 | 56.331 | 58.624 | 131.279 |
| flux | 96000 | 53328 | 2.833 | 15.208 | 16.333 | 40.249 | 25.420 |
| alignment | 96000 | 262176 | 2.750 | 2.792 | 3.083 | 26.791 | 12.224 |

Across all 18 paths, p99 ranged from 3.083 to 104.581 µs; the 96 kHz worst p99 was 104.580 µs (7.84% of the 1.333 ms processing interval). The largest accounted state was 680,120 bytes for the delay path. No physical audio device or OS scheduling/driver latency was measured.

### Physical-model fixed and variable-CV workload
Run `cargo run --locked --release -p signalweft-dsp --example physical_models_bench` on an otherwise idle machine. It compares plucked string, driven waveguide, modal percussion, and coupled strings at 48/96 kHz with fixed settings versus enhanced controls and changing numerical CV. Warm up 512 blocks, then 4,096 timed 128-frame blocks per case. The CSV includes bounded delay storage, p50/p95/p99/max, wall time, and a deterministic numeric checksum. No device, existing recording, or musical material is involved. Compare the same workload within a host; bounded storage is not RSS.

Omarchy ARM64, v0.360: 16 workload/rate/settings combinations, p99 4.250–28.418 µs, largest p99 1.60% of its block interval, maximum bounded state 38,416 bytes. Private serial release-run measurements, not a device or universal hardware guarantee.

| Workload | Variant | Rate (Hz) | p99 (µs) | Bounded state (B) |
|---|---|---:|---:|---:|
| plucked-string | fixed | 48000 | 4.292 | 9608 |
| plucked-string | enhanced-cv | 48000 | 11.709 | 9608 |
| driven-waveguide | fixed | 48000 | 28.418 | 9608 |
| driven-waveguide | enhanced-cv | 48000 | 16.209 | 9608 |
| modal-percussion | fixed | 48000 | 4.251 | 0 |
| modal-percussion | enhanced-cv | 48000 | 23.793 | 0 |
| coupled-strings | fixed | 48000 | 4.917 | 19216 |
| coupled-strings | enhanced-cv | 48000 | 9.001 | 19216 |
| plucked-string | fixed | 96000 | 4.250 | 19208 |
| plucked-string | enhanced-cv | 96000 | 11.834 | 19208 |
| driven-waveguide | fixed | 96000 | 21.085 | 19208 |
| driven-waveguide | enhanced-cv | 96000 | 18.210 | 19208 |
| modal-percussion | fixed | 96000 | 4.250 | 0 |
| modal-percussion | enhanced-cv | 96000 | 21.376 | 0 |
| coupled-strings | fixed | 96000 | 4.917 | 38416 |
| coupled-strings | enhanced-cv | 96000 | 9.875 | 38416 |

### Full graph declared-buffering diagnostic
Run `cargo run --locked --release -p signalweft-dsp --example latency_diagnostic_bench` serially. A bounded 256-node graph with 128 monitors is queried one monitor at a time, then once as an all-node snapshot, at three reference rates. The benchmark verifies the results match and measures 101 observations after warm-up. This is an explicit authoring-path calculation, not real-time audio processing.

Omarchy ARM64, v0.371 uninstrumented release diagnostic, 101 measured observations after warm-up. Actual repeated versus batched queries, not audio processing:

| Rate | Repeated p50 (µs) | Batch p50 (µs) | Repeated p99 (µs) | Batch p99 (µs) | Median speed ratio |
|---|---:|---:|---:|---:|---:|
| 44100 | 58.834 | 1.250 | 84.501 | 1.333 | 47.07× |
| 48000 | 59.126 | 1.250 | 84.417 | 1.458 | 47.30× |
| 96000 | 59.959 | 1.250 | 84.917 | 1.334 | 47.97× |

### Large editor cable table (v0.400)
Run the uninstrumented web build, then `cd web && SIGNALWEFT_CHROMIUM=/path/to/chromium node bench-editor.mjs` on an idle test machine. This launches a disposable muted Chromium process with a dedicated localhost server. Synthetic directed graphs contain 128/256 nodes and 512/1,024 cables, no attached audio, and no physical device access. The tool reports whole import latency, visible cable-list descendant/option counts, and 48 timed query changes after 12 warmups. For a before/after comparison run the identical script with `--baseline` against the exact pre-pagination v0.394 web build; no filter time is claimed for the baseline without search. Browser import elapsed time includes graph validation and canvas work; report it separately from synchronous query and layout-flush measurements. Keep results labeled with the machine and build.

Measured Omarchy ARM64, exact v0.394 baseline and v0.400 candidate, serial disposable muted Chromium:

| Nodes/cables | Visible rows before/after | Descendants before/after | Import ms before/after | Current query p50/p95/p99 ms |
|---|---|---|---|---|
| 128/512 | 512/24 | 85504/4080 | 553.2/132.5 | 41.200/44.500/72.400 |
| 256/1024 | 1024/24 | 171008/4080 | 1083.4/238.6 | 41.600/45.800/53.900 |

One serial import measurement at each size, and 48 query measurements per candidate. Import variability is not a statistical speedup claim. Query p50 remains around 41 ms on this host, so further row-editor optimization could improve interaction latency.

Repeated v0.416 large-rack workload (Omarchy ARM64, disposable muted Chromium):

- 128 nodes/512 cables: 24 rows, 4080 cable-list descendants, 149.9 ms single import, query p50/p95/p99 45.800/50.000/77.000 ms.
- 256 nodes/1024 cables: 24 rows, 4080 cable-list descendants, 247.2 ms single import, query p50/p95/p99 46.400/52.200/63.800 ms.

### Bounded MIDI parsing and dense event dispatch
Run `cargo run --locked --release -p signalweft-dsp --example midi_timing_bench` serially on an otherwise idle host. The 16-track synthetic controller-only file carries 3,825 supported packets, with exact PPQ conversion measured over 512 iterations after 64 warmups. The mono and polyphonic workloads exercise 128 timestamped numerical events in a 128-frame block at 48/96 kHz, including one isolated pitch, sustain, bend, release, and recovery; 4,096 measured iterations after 256 warmups. Plan preparation is outside the timed section. Exact deterministic arrays and checksums are checked without saving or playing a recording. Compare like-for-like p50/p95/p99/max and deadline fractions on the same host.

Measured local v0.447 candidate on Omarchy ARM64 (serial release workload, not a dedicated host):

- SMF parse and rational conversion, 0 Hz, 3825 packets: p50/p95/p99/max 0.0885/0.1122/0.1160/0.1284 ms; 512 iterations, checksum 153000000.
- mono dense dispatch, 48000 Hz, 128 packets: p50/p95/p99/max 0.0060/0.0060/0.0097/0.0302 ms; 4096 iterations, checksum 7476180364936067840.
- poly dense dispatch, 48000 Hz, 128 packets: p50/p95/p99/max 0.0082/0.0083/0.0140/0.0309 ms; 4096 iterations, checksum 10770183119795736832.
- mono dense dispatch, 96000 Hz, 128 packets: p50/p95/p99/max 0.0059/0.0062/0.0113/0.0313 ms; 4096 iterations, checksum 11428942829789660928.
- poly dense dispatch, 96000 Hz, 128 packets: p50/p95/p99/max 0.0081/0.0084/0.0139/0.0332 ms; 4096 iterations, checksum 6418137561260186624.

Native baseline before shared-format integration: exact v0.448 commit da589dd084df9e7e16e08cb8b6572a6afda5d61c, raw Linux ARM64 release desktop binary 6050424 bytes, SHA-256 21fc9e7cd52a24e1ab17d675ad0c50fc2695c16ac52c34a80085593928b72ddc. Build succeeded; this is size/provenance evidence, not new device testing.

Exact v0.464 Linux ARM64 native portable acceptance binary: 6,574,712 bytes (+8.67% versus v0.448). Includes the shared native document preparation and file workflow. Extracted package verification and matching browser decoding passed; no physical devices opened.

### Exact web distribution budget

After each root or Pages build, run `npm run verify:dist` with the same base. It independently hashes the complete static shell and verifies the generated worker's exact file list and build digest, verifies the Astro asset URLs, and enforces a 2 MiB uncompressed total, 1.25 MiB WASM, 1 MiB other member, and 128-file budget. The optional JSON receipt is emitted outside the built distribution, not recursively cached. No media payloads are included in the distributable app. Physical audio, GPU, and browser offline behavior are separate checks.

### Browser cold and offline warm startup

After the exact static build, run `SIGNALWEFT_CHROMIUM=/path/to/chromium node bench-startup.mjs` inside web with the same base path. Five independent disposable browser contexts measure navigation start to the ready, silent engine, followed by an offline reload once the service worker controls the page. The tool checks all page-owned request URLs are in scope, request count is bounded, and the default rack is intact. It reports individual elapsed times, median, unique page-owned request count, and resource timing encoded/transfer-byte totals; service worker background cache prefetch may not appear in page resource timing. Browser launch, live sound, physical sound devices, and a real GPU are not measured.

Omarchy ARM64 v0.487: root: cold median 94.11 ms, offline warm median 68.74 ms, maximum observed requests 37. pages: cold median 85.02 ms, offline warm median 69.35 ms, maximum observed requests 37. Shared machine, not a dedicated performance lab.

### Native desktop headless startup, idle, and completed frame times

Build the uninstrumented release desktop, then run `WGPU_BACKEND=gl python3 scripts/measure-native.py` on Linux. Three serial processes report prepared backend/mesh startup, own-process CPU ticks during a controlled one-second headless idle, 120 completed offscreen frame timings after eight warmups, process CPU time, peak RSS, and exact binary size. The workload includes mesh building, upload, draw submission, and GPU completion, but no swapchain/display pacing or actual window-idle behavior. It does not measure physical GPU utilization or audio devices.

Omarchy ARM64 v0.488 release headless probe (shared machine):

    headless setup ms 126.779, backend Gl
    headless idle wall ms 1000.150, own CPU ticks Some(0)
    headless completed frame ms p50 0.412 p95 0.468 p99 0.520 max 1.095; no devices opened
    Run 1: wall 1.191s, CPU 0.061s, peak RSS 71200 KiB
    headless setup ms 20.807, backend Gl
    headless idle wall ms 1000.137, own CPU ticks Some(0)
    headless completed frame ms p50 0.580 p95 0.652 p99 0.709 max 1.309; no devices opened
    Run 2: wall 1.109s, CPU 0.049s, peak RSS 73616 KiB
    headless setup ms 27.827, backend Gl
    headless idle wall ms 1000.176, own CPU ticks Some(0)
    headless completed frame ms p50 0.562 p95 0.636 p99 0.705 max 1.262; no devices opened
    Run 3: wall 1.109s, CPU 0.055s, peak RSS 73088 KiB

### Fixed stereo effect release workload

Build `cargo build --locked --release -p signalweft-plugin --features clap --example fixed_effect_bench` and the optional CLAP library, then run `python3 scripts/measure-plugin.py`. Three uninstrumented serial runs measure the host-independent fixed effect over 512 completed blocks at each 44.1/48/96 kHz and 64/128/512/1,024-frame combination, after 64 warm-up blocks. Original constant numeric input verifies bounded, nonzero output and reproducible digests. Report p50/p95/p99 and the nominal block deadline separately from total process CPU time, peak RSS, and native shared-library bytes. This measures the fixed processing path, not real DAW overhead or physical latency; exact CLAP ABI and validator acceptance are separate.

Omarchy ARM64 v0.489: worst observed p99 / nominal deadline 0.392% (fixed effect rate=96000 block=1024 p50_us=18.375 p95_us=19.416 p99_us=41.791 max_us=43.334 deadline_us=10666.667 digest=9.98399925). Shared machine; no physical audio devices.

    CLAP shared library bytes: 674536
    Run 1: wall 0.057s, CPU 0.054s, peak RSS 13392 KiB
    Run 2: wall 0.056s, CPU 0.054s, peak RSS 13904 KiB
    Run 3: wall 0.055s, CPU 0.054s, peak RSS 13904 KiB

## v0.503.0 candidate repeat (Omarchy Linux ARM64)

Five cold and warm offline muted disposable browser runs per layout, served over localhost. Uninstrumented release builds, serial native software GL and numerical fixtures. No audio devices, GPU utilization, physical display, or DAW performance claimed.

| Layout | Cold median (ms) | Warm offline median (ms) | Max cold requests |
| --- | ---: | ---: | ---: |
| Root | 90.94 | 69.02 | 37 |
| Pages | 92.01 | 68.17 | 37 |

Pages static payload 980,947 bytes, WASM 630,698 bytes.

| Normal-edge Cargo target | External transitive | External direct |
| --- | ---: | ---: |
| desktop | 120 | 5 |
| plugin | 1 | 1 |
| wasm | 0 | 0 |
| patch-service | 77 | 8 |

### Native

```text
Binary bytes: 6640248; CPU ticks/sec: 100
headless idle wall ms 1000.189, own CPU ticks Some(0)
headless completed frame ms p50 1.616 p95 2.004 p99 2.688 max 2.868; no devices opened
Run 1: wall 1.293s, CPU 0.530s, peak RSS 115248 KiB
headless idle wall ms 1000.166, own CPU ticks Some(0)
headless completed frame ms p50 1.886 p95 2.305 p99 2.876 max 2.958; no devices opened
Run 2: wall 1.272s, CPU 0.530s, peak RSS 109632 KiB
headless idle wall ms 1000.213, own CPU ticks Some(0)
headless completed frame ms p50 1.738 p95 2.176 p99 2.536 max 2.622; no devices opened
Run 3: wall 1.261s, CPU 0.516s, peak RSS 110144 KiB
```

### Plugin

```text
CLAP shared library bytes: 674536
fixed effect rate=44100 block=64 p50_us=1.125 p95_us=1.333 p99_us=1.417 max_us=6.708 deadline_us=1451.247 digest=9.98399925
fixed effect rate=44100 block=128 p50_us=2.250 p95_us=2.583 p99_us=2.750 max_us=4.667 deadline_us=2902.494 digest=9.98399925
fixed effect rate=44100 block=512 p50_us=9.084 p95_us=9.916 p99_us=15.042 max_us=394.168 deadline_us=11609.977 digest=9.98399925
fixed effect rate=44100 block=1024 p50_us=18.458 p95_us=20.375 p99_us=25.500 max_us=51.167 deadline_us=23219.955 digest=9.98399925
fixed effect rate=48000 block=64 p50_us=1.208 p95_us=1.375 p99_us=1.458 max_us=4.541 deadline_us=1333.333 digest=9.98399925
fixed effect rate=48000 block=128 p50_us=2.334 p95_us=2.667 p99_us=2.834 max_us=7.583 deadline_us=2666.667 digest=9.98399925
fixed effect rate=48000 block=512 p50_us=9.334 p95_us=10.042 p99_us=13.834 max_us=33.416 deadline_us=10666.667 digest=9.98399925
fixed effect rate=48000 block=1024 p50_us=19.083 p95_us=21.959 p99_us=25.958 max_us=43.417 deadline_us=21333.333 digest=9.98399925
fixed effect rate=96000 block=64 p50_us=1.167 p95_us=1.375 p99_us=1.458 max_us=7.917 deadline_us=666.667 digest=9.98397264
fixed effect rate=96000 block=128 p50_us=2.334 p95_us=2.625 p99_us=2.792 max_us=6.458 deadline_us=1333.333 digest=9.98399925
fixed effect rate=96000 block=512 p50_us=9.292 p95_us=10.041 p99_us=13.208 max_us=15.750 deadline_us=5333.333 digest=9.98399925
fixed effect rate=96000 block=1024 p50_us=18.834 p95_us=20.166 p99_us=21.875 max_us=24.959 deadline_us=10666.667 digest=9.98399925
Run 1: wall 0.057s, CPU 0.056s, peak RSS 14496 KiB
fixed effect rate=44100 block=64 p50_us=1.125 p95_us=1.292 p99_us=1.417 max_us=1.417 deadline_us=1451.247 digest=9.98399925
fixed effect rate=44100 block=128 p50_us=2.291 p95_us=2.584 p99_us=2.750 max_us=16.708 deadline_us=2902.494 digest=9.98399925
fixed effect rate=44100 block=512 p50_us=9.250 p95_us=10.083 p99_us=11.583 max_us=18.084 deadline_us=11609.977 digest=9.98399925
fixed effect rate=44100 block=1024 p50_us=18.667 p95_us=20.916 p99_us=24.958 max_us=26.708 deadline_us=23219.955 digest=9.98399925
fixed effect rate=48000 block=64 p50_us=1.125 p95_us=1.334 p99_us=1.417 max_us=4.333 deadline_us=1333.333 digest=9.98399925
fixed effect rate=48000 block=128 p50_us=2.292 p95_us=2.584 p99_us=2.958 max_us=8.042 deadline_us=2666.667 digest=9.98399925
fixed effect rate=48000 block=512 p50_us=9.083 p95_us=9.875 p99_us=12.583 max_us=24.333 deadline_us=10666.667 digest=9.98399925
fixed effect rate=48000 block=1024 p50_us=18.458 p95_us=19.750 p99_us=24.126 max_us=44.458 deadline_us=21333.333 digest=9.98399925
fixed effect rate=96000 block=64 p50_us=1.125 p95_us=1.333 p99_us=1.375 max_us=3.791 deadline_us=666.667 digest=9.98397264
fixed effect rate=96000 block=128 p50_us=2.292 p95_us=2.583 p99_us=2.667 max_us=6.917 deadline_us=1333.333 digest=9.98399925
fixed effect rate=96000 block=512 p50_us=9.084 p95_us=9.792 p99_us=12.875 max_us=15.208 deadline_us=5333.333 digest=9.98399925
fixed effect rate=96000 block=1024 p50_us=18.875 p95_us=21.500 p99_us=24.417 max_us=26.709 deadline_us=10666.667 digest=9.98399925
Run 2: wall 0.056s, CPU 0.055s, peak RSS 14496 KiB
fixed effect rate=44100 block=64 p50_us=1.125 p95_us=1.334 p99_us=1.416 max_us=1.458 deadline_us=1451.247 digest=9.98399925
fixed effect rate=44100 block=128 p50_us=2.334 p95_us=2.667 p99_us=2.792 max_us=5.583 deadline_us=2902.494 digest=9.98399925
fixed effect rate=44100 block=512 p50_us=9.125 p95_us=10.000 p99_us=12.291 max_us=35.500 deadline_us=11609.977 digest=9.98399925
fixed effect rate=44100 block=1024 p50_us=18.500 p95_us=20.083 p99_us=25.292 max_us=41.833 deadline_us=23219.955 digest=9.98399925
fixed effect rate=48000 block=64 p50_us=1.125 p95_us=1.333 p99_us=1.417 max_us=5.833 deadline_us=1333.333 digest=9.98399925
fixed effect rate=48000 block=128 p50_us=2.292 p95_us=2.584 p99_us=2.709 max_us=5.625 deadline_us=2666.667 digest=9.98399925
fixed effect rate=48000 block=512 p50_us=9.125 p95_us=9.792 p99_us=13.042 max_us=31.542 deadline_us=10666.667 digest=9.98399925
fixed effect rate=48000 block=1024 p50_us=18.541 p95_us=20.209 p99_us=23.459 max_us=41.709 deadline_us=21333.333 digest=9.98399925
fixed effect rate=96000 block=64 p50_us=1.166 p95_us=1.334 p99_us=1.500 max_us=5.792 deadline_us=666.667 digest=9.98397264
fixed effect rate=96000 block=128 p50_us=2.291 p95_us=2.584 p99_us=2.791 max_us=8.584 deadline_us=1333.333 digest=9.98399925
fixed effect rate=96000 block=512 p50_us=9.208 p95_us=10.083 p99_us=14.917 max_us=32.958 deadline_us=5333.333 digest=9.98399925
fixed effect rate=96000 block=1024 p50_us=18.500 p95_us=20.125 p99_us=24.042 max_us=27.417 deadline_us=10666.667 digest=9.98399925
Run 3: wall 0.056s, CPU 0.055s, peak RSS 14496 KiB
```

### Dsp

```text
44100 Hz / 256 nodes / 1024 edges / 128 frames / 500 blocks: p50=334751 ns p95=370168 ns p99=425793 ns max=476168 ns deadline=2902494 ns checksum=4b370ac211822e00
96000 Hz / 256 nodes / 1024 edges / 128 frames / 500 blocks: p50=329043 ns p95=376793 ns p99=416167 ns max=439501 ns deadline=1333333 ns checksum=4b370ac211822e00
wide_bench: wall 0.370 s, CPU 0.364 s, peak RSS 14528 KiB
44100 Hz / 256 nodes / 1024 edges / 128 frames / 500 blocks: p50=337043 ns p95=384709 ns p99=428585 ns max=448085 ns deadline=2902494 ns checksum=4b370ac211822e00
96000 Hz / 256 nodes / 1024 edges / 128 frames / 500 blocks: p50=339459 ns p95=381834 ns p99=435459 ns max=555459 ns deadline=1333333 ns checksum=4b370ac211822e00
wide_bench: wall 0.381 s, CPU 0.375 s, peak RSS 14528 KiB
44100 Hz / 256 nodes / 1024 edges / 128 frames / 500 blocks: p50=332126 ns p95=373168 ns p99=430459 ns max=445210 ns deadline=2902494 ns checksum=4b370ac211822e00
96000 Hz / 256 nodes / 1024 edges / 128 frames / 500 blocks: p50=335709 ns p95=372126 ns p99=434710 ns max=451627 ns deadline=1333333 ns checksum=4b370ac211822e00
wide_bench: wall 0.374 s, CPU 0.368 s, peak RSS 14528 KiB
```
