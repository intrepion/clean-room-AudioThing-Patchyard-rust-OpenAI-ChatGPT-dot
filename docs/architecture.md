# Architecture

The reference is the publicly documented workflow of a modular instrument/effects rack, not its implementation. Source references: [product guide](https://www.audiothing.net/instruments/patchyard/docs/), [module library](https://www.audiothing.net/instruments/patchyard/docs/modules/), [patching guide](https://www.audiothing.net/instruments/patchyard/docs/patching/). No source extraction, proprietary DSP models, presets, recordings, branding, or copied artwork. Independently derive algorithms from standard DSP principles and permissively licensed specifications.

* Rust workspace with one lockfile. DSP engine uses sample-clock discrete-time processing, block-size-independent state, preallocated render plans, bounded controls, and no locks, allocation, disk/network I/O, or blocking calls on the audio thread. The absolute sample clock is the deterministic timing reference (not a wall-clock frame timer).
* Web: Astro UI, Rust/WASM in an AudioWorklet, offline patch persistence, explicit audio start, native browser APIs. No third-party UI framework. First-party patch files have versioned schemas.
* Desktop: winit + raw wgpu, platform audio/MIDI adapter; independently measured Linux, Windows, and macOS builds. No embedded browser. Native iOS: Swift/Metal and Core Audio; Android: Kotlin and native audio bridge. Shared Rust engine, platform-specific scheduling and device adapters only.
* Optional server: Axum, ConnectRPC, SQLite for patch library/preset sync or sharing, no requirement for cloud during audio processing. No cloud infrastructure provisioned by default.
* DAW integration: evaluate open plugin standards (CLAP/VST3 and AU/AUv3 where supported), separate optional host/plugin adapters; isolate untrusted plugins and never automatically scan or execute user-installed binaries. Review licenses before adopting dependencies.
* Test generated isolated signals, not copied music. No bundled third-party preset audio. Audio output defaults to silent; enforce limits, explicit input permission and safe feedback topology. Test DSP with numerical tolerances across architectures, deterministic repeatability within one binary, golden independent analytic fixtures, mutation, performance and integration checks.
* Keep core dependency count and CPU/memory usage low. Benchmark allocation-free callbacks, p50/p95/p99/max render times, underruns, memory, package sizes and dependency counts; compare against a documented machine/sample rate/block-size workload. Do not claim parity or real-time support until measured.

## DSP acceptance when connecting the rack to AudioWorklet
- Compare exact deterministic impulse/feedback sequences at 44.1 and 48 kHz across arbitrary partition sizes (including non-power-of-two blocks).
- Respect the actual output buffer length each callback, not a fixed assumption of 128 frames. Validate rendered samples via an offline/muted test rather than merely observing the UI status. Keep monitor disabled by default and verify output bounds.
- Measure compiled plan CPU/block-tail latency and allocated memory separately from the original single-voice WASM bench. A passing browser test does not establish native plugin-host compatibility.

## Large rack topology transaction

The browser and local patch validator build the complete cable transaction, validate ports, duplicate edges, signed gains, and resource counts, then run deterministic Kahn ordering once. A rejection preserves the original graph. In the uninstrumented release workload on Omarchy ARM64 (`cargo run --locked --release -p signalweft-dsp --example graph_batch`), seven runs of 256 modules and 1,014 cables yielded median 226.055 ms for sequential insertion versus 0.572 ms for the batch (395.2× for topology construction only). Exact cable sets, gains, and ordering matched independently. This is not a frame-time or cross-machine benchmark.

## Oscillator ports and control units (v0.129–v0.134)

The original 57 module codes retain their meaning. Four modules are appended:
- **57, Wavetable:** pitch (octaves), amplitude (0–1), and one signal output. The shared 512-sample analytic bank contains seven harmonic levels. The 45%-of-sample-rate cutoff selects safe bands; adjacent levels blend continuously, and periodic reads interpolate linearly. Wave morph (control 12, 0–1) interpolates between the rich bank and its phase-matched fundamental.
- **58, Hard sync:** pitch, amplitude, and input 3 (rising edge at 0.5). A sync reset sets the saw phase to zero and applies a short cubic correction over approximately 0.15 ms. This preserves the previous output at the reset sample, including retriggers; it is not a brickwall band-limited reset.
- **59, Frequency modulation:** pitch, amplitude, and input 3 (bipolar, clamped to ±1). FM depth (control 13, 0–2,000 Hz) scales that input to signed Hz. The instantaneous frequency is limited to ±45% of sample rate, and negative frequency reverses phase motion.
- **60, Phase modulation:** pitch, amplitude, and input 3 (bipolar, clamped to ±1). Phase offset (control 14, ±1 cycle) and depth (control 15, 0–4 cycles) affect read phase only, never the carrier clock.

A disconnected amplitude port remains unity. Continuous controls ramp over 5 ms; initial setup is immediate. The new controls are exposed in the web inspector, accepted by the local patch validator, and implemented in the shared Rust render plan. The native catalog lists the modules, but native-specific inspector controls are not yet verified. Frequency/phase modulation can create aliased sidebands; bounded input is not an anti-alias guarantee. The triangle's cubic corner approximation reduced measured folded-harmonic energy by more than 80% in the tested bin-centered fixture while retaining more than 80% fundamental power.
