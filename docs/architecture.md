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
- **59, Frequency modulation:** pitch, amplitude, and input 3 (bipolar, clamped to ±1). FM depth (control 13, 0–2,000 Hz) scales that input to signed Hz. The instantaneous frequency is limited to ±45% of sample rate, and negative frequency reverses phase motion. Signed Hz offset (control 422, ±20,000 Hz, smoothed when edited live) makes stationary and negative carrier motion directly authorable. A separate fourth input is the rising phase-reset gate (control 21 sets the reset phase), independent of the signed FM input. Existing patches default to zero offset and no reset connection.
- **60, Phase modulation:** pitch, amplitude, and input 3 (bipolar, clamped to ±1). Phase offset (control 14, ±1 cycle) and depth (control 15, 0–4 cycles) affect read phase only, never the carrier clock.

A disconnected amplitude port remains unity. Continuous controls ramp over 5 ms; initial setup is immediate. The new controls are exposed in the web inspector, accepted by the local patch validator, and implemented in the shared Rust render plan. The native catalog lists the modules, but native-specific inspector controls are not yet verified. Frequency/phase modulation can create aliased sidebands; bounded input is not an anti-alias guarantee. The triangle's cubic corner approximation reduced measured folded-harmonic energy by more than 80% in the tested bin-centered fixture while retaining more than 80% fundamental power.

## Additional modulation and quality controls (v0.135–v0.141)

- **61, Additive oscillator:** up to 16 normalized analytic partials (control 16; fractional counts fade the next harmonic). A sine recurrence and per-harmonic 40–45%-of-sample-rate taper bound CPU work and avoid introducing partials above the chosen cutoff.
- **Soft waveshaper and Wavefolder:** restart-only control 17 enables automatic quality mode. At ≤48 kHz it interpolates and shapes 4 substeps per frame, at >48–96 kHz 2 substeps, and above 96 kHz it uses the original path. A normalized Hann-windowed sinc decimation filter introduces eight host frames of FIR delay (plus interpolation's fractional delay) and attenuates the high-frequency dry and wet signal. It is not a perfect reconstruction filter or delay-compensated mixing system. Controls 18 and 19 set drive and mix; all three are patch preparation controls, never audio-thread allocation or live automation.
- **62, Sub oscillator:** sine source one to three octaves below base pitch (control 20), with phase-continuous glide.
- **Sine, Additive, and Sub:** the third input is an optional reset gate (rising edge ≥0.5), and control 21 sets the phase for the next rising edge in cycles; 1 wraps to 0. Existing cables and module IDs remain unchanged. Unlike Hard sync, these intentional phase resets are not discontinuity-smoothed.
- **63, Unison:** up to seven sine voices, fractional symmetric-pair fades, normalized gain, and up to 100 cents detune (controls 22 and 23). Dormant voices advance continuously, and steady detune ratios are cached.
- **64, Mid/side matrix:** two true stereo inputs and outputs. Four independently signed coefficients (controls 24–27, each ±2) govern mid gain, side gain, mid-to-side, and side-to-mid. Identity by default; negative side gain swaps channels, zero side gain collapses to mono, and cross terms allow controlled conversion between bases.
- **65, Pink noise:** deterministic 16-row octave-rate held random bank plus a white row, with seed derived from stable node ID. Fixed work and storage; equal approximate power per octave over the tested band, not a reference metrology-grade noise generator.

No external audio or music was used in testing. Native catalog support follows shared descriptors; native inspector parity remains outstanding.

## Random modulation and envelope authoring (v0.142–v0.150)

- **66, Random stepped voltage; 67, Random smooth voltage:** same seed and 0.01–40 Hz sample-clock knot sequence, held versus cubic-smoothed values. The integer seed (0–65,535) is restart-only, rate is ramped, and fractional periods preserve phase. The default seed is 1; specify different seeds for independent authored sources.
- **68, Random trigger:** seeded Bernoulli decisions at clock opportunities, not a Poisson process. Rate and chance (0–1) determine expected trigger rate; a 1–20 ms pulse is safely shorter than the minimum opportunity period (25 ms). Opportunity draws advance at both chance endpoints, and controls change future events without retriggering the clock.
- **69, Multi-segment envelope:** up to four authored targets (0–1) and durations (0–30 seconds). A gate rise starts an authored sequence; after the final point, the level holds. Optional loop while held finishes the current cycle after gate release. Loop restarts from the previous endpoint. Retrigger policy 0 resets to zero, 1 starts from the current level, and 2 ignores rising edges during an active cycle. Zero-duration stages cannot create an unbounded render loop.
- **Existing ADSR:** attack and release curves blend from the legacy linear behavior to normalized exponential approach, retaining exact stage endpoints and release from the current level. Attack, decay, sustain, and release controls are restart-only. The new **70, Dual ADSR envelope** has two independent gates, independent controls, and two control outputs; these are intentionally not marked as a stereo pair.
- **Envelope gate threshold/hysteresis:** separate rising and falling thresholds, with the falling threshold clamped to a minimum of 0.01 so zero always releases; the historical 0.5/0 default remains. Dual A/B thresholds are independently authored. Nonfinite gate inputs are low.
- **71, Transient detector:** positive difference between 1 ms and 20 ms absolute-amplitude followers, normalized threshold, sample-clock holdoff, and 1–20 ms trigger pulse. Output 1 is the trigger, output 2 is the continuous novelty voltage, not a stereo pair. A crossing inside holdoff is ignored rather than queued; steady input does not continuously trigger.

All randomness is generated mathematically from explicit or stable seeds. No protected music, recordings, system randomness, or actual devices are involved in these tests. New controls are exposed in the web inspector and validated in the local service. Native catalog discovery uses shared descriptors, and platform-specific inspector parity remains unverified.

## Detection, filters, and dynamics (v0.151–v0.160)

- **72, Peak and RMS detector:** normalized instantaneous peak with exponential release, plus independently smoothed mean-square-to-RMS measurement. Controls 62/63 are time constants in ms. Clamps inputs to normalized magnitude; independent output ports are peak and RMS, not stereo.
- **73, CV rectifier:** full-wave, positive half-wave, or negative half-wave as positive magnitude, selected by restart-only integer control 64. **74, CV comparator:** compares A minus B minus offset; symmetric hysteresis around the reference, direct high and complementary low outputs. Controls 65–66, non-stereo CV sockets.
- **75, Ladder filter:** four trapezoidal one-poles with linear feedback solved algebraically in the current sample; low, band, and high modes. Controls 67–69, cutoff CV, feedback ≤3.5, internal/output bounds. No claim of reproducing a specific analog circuit or proprietary model.
- **76, Notch filter; 77, All-pass filter:** state-variable responses from input minus band/Q and input minus twice band/Q. In the linear regime the notch cancels at the center and the all-pass preserves magnitude with frequency-dependent phase.
- **78, Parallel resonators:** two independently tuned unity-peak bandpass outputs with common audio input and octave CV; controls 70–73. **79, Resonator bank:** four parallel bands with average output, independent frequencies, shared damping (Q decreases as damping increases), and wet/dry mix (74–79).
- **80, Formant filter:** five original illustrative mathematical vowel-like three-band profiles (open, bright, narrow, round, deep), independently weighted resonators, octave shift, and mix (80–82). These are synthetic spectral shapes, not copied presets or recorded speech.
- **81, Crossover band split:** first-order complementary low and high outputs with live cutoff and octave CV (83). They sum exactly to the bounded input; this is a shallow crossover, not a steep brickwall filter.
- **82, Multiband dynamics:** two serial complementary splits and three independent non-sidechained compressor envelopes, live crossover/mix, restart-only thresholds, ratios, and shared attack/release (84–94). Unity ratio reconstructs the normalized input; higher ratios deliberately modify the summed response.
- **83, Transient shaper:** original normalized fast/slow absolute envelope difference with independent signed attack and tail amounts plus dry/wet mix (95–97). Default unity; ramps avoid abrupt control jumps.

User-visible web controls and shared service validation are implemented for these modules. Native-specific control layouts remain a separate verification task. All fixtures use synthetic mathematical signals; no external audio or device capture.

## Nonlinear coloration and local impulse responses (v0.161–v0.168)

- Soft waveshaper control 98 selects original tanh, rational, smooth cubic, or normalized arctan transfer functions; the tanh default and optional oversampling remain intact. **84, Asymmetric diode shaper** adds polarity-dependent exponential knees and signed asymmetry control 99, plus the existing oversampling, drive, and mix. This is an original mathematical curve, not an electronic circuit model.
- **85, Tape coloration:** bounded biased saturation, a 2 ms memory proxy, rate-aware tone rolloff, and mix (100–104). **86, Amplifier tone stack:** 45 Hz input highpass, tanh drive, three complementary tone bands at 300/2,400 Hz, level, and mix (105–110). These are original phenomenological DSP approximations, not models of named hardware or proprietary presets.
- **87, WAV impulse convolver:** explicit caller-selected 8-, 16-, 24-, or 32-bit PCM mono/stereo IR, independent diagonal L/R convolution, per-channel L1 normalization (only when the sum exceeds unity), approximate fractional-time tap mapping at mismatched rates, and mix 111. No IR is a transparent bypass. A short IR uses direct convolution; longer IRs use a 128-tap direct head and 256-point FFT overlap-add tail scheduled ahead, with no additional block latency. Maximum 16,384 resampled taps per node and 32,768 per plan. The local WAV picker allows one attachment per session; it never writes the file into a patch, share link, server, or persistent storage. No automatic playback or capture.
- **88, Stereo cabinet filter:** independent two-stage high/low cutoff filters with normalized body resonator and dry/wet blend (112–116); no sampled cabinet response. **89, Rotary stereo modulation:** mono input, opposing fractional delays and complementary amplitude shading with phase-continuous speed, depth, and mix (117–119). Uses a bounded 6 ms delay line accounted by the plan resource cap.

All audio fixtures are synthetic mathematical signals. New modules expose shared descriptors in native clients; the web controls and local service validator are implemented. Platform-specific native inspectors and real audio-device testing remain separate work.

## Delay and spectrum effects (v0.169–v0.175)

- **90, Multi-tap delay:** four independently configured signed levels and fractional tap times sharing one two-second delay line (120–128). Tempo mode selects free milliseconds, local authored BPM, or shared transport tempo; each tap selects one of eleven beat fractions (1/8, 1/6, 1/4, 1/3, 1/2, 3/4, 1, 1.5, 2, 3, 4 beats). At slow tempos the delay is capped at two seconds, and BPM changes retarget over five ms. Web patches author local BPM directly; shared transport synchronization is supported by the Rust plan.
- **91, Reverse-buffer echo:** two preallocated windows of 50–2,000 ms, reversing the preceding window, with optional 0–10 ms edges and bounded signed feedback. Changing window or edge length requires restart. **92, Wow and flutter delay:** independent slow and fast sinusoidal fractional-delay modulation, 25 ms bounded line, live base/rate/depth/mix. No proprietary tape or recordings.
- **93, Spectral freeze:** gated capture on the next 512-frame hop, 1,024-point square-root Hann STFT overlap-add, measured normalized complex phase advance, retained magnitudes, and 5 ms onset/adjustable release. A gate that releases before capture cancels it. Fixed storage is accounted in the plan budget. This is an approximation, especially for rapidly changing spectra.
- **94, Stereo pitch shifter:** two crossfaded fractional-delay heads per channel, shared phase, ±12 semitone shift and 20–80 ms restart-only window. Independent L/R audio paths and live mix; zero shift still has a wet-path delay of approximately half a window. Window sidebands and phase coloration are possible.
- **95, Single-sideband frequency shifter:** original 127-tap Hann-windowed FIR Hilbert transformer and signed quadrature shift ±2,000 Hz. Wet path has 63 samples of delay. Finite passband/image rejection and aliasing near Nyquist are limitations, not transparent all-frequency guarantees. Tests use bin-centred mathematical tones.

All new controls are patch-validated; the native render plan verifies valid and invalid dispatch, and web/actual WASM exercise the DSP. No real audio device, external music, or recording is involved.

## Granular, room, and stereo dynamics (v0.176–v0.181)

- **Granular history (existing module):** selectable two/four/eight Hann overlaps, normalized constant reconstruction, 5–200 ms grain length, ±12 semitones latched per new grain, smooth wet mix, and live capture freeze. Grain count/length are preparation-only; no allocation in the callback. The source is graph-signal history, not a device or recording.
- **Stereo network reverb:** independent four-tap early reflections, room scale 0.5–1.5, adjustable wall absorption, bounded early delay storage, 0.1–30 second decay, and live diffusion, 0–4 ms quadrature modulation, 0.03–2 Hz rate, and wet controls. Freeze cuts new wet injection immediately, ramps network damping/feedback/modulation over 5 ms, and uses 0.99999 feedback to limit drift. Dry signal remains available; near-unit feedback is not a claim of indefinite lossless preservation.
- **96, Dispersive spring reverb:** original stereo predelays and four alternating-coefficient all-pass stages per channel, with bounded feedback, damping, dispersion, and wet gain. This is spring-inspired dispersion rather than a measured hardware or physical model. Both channels retain independent signal paths. Storage is counted in the same 32 MiB plan budget.
- **97, Linked stereo compressor:** the larger magnitude of L/R drives one gain per stereo frame, preserving channel balance. Explicit external detector mode accepts a third mono sidechain socket; when off, the third input is ignored. Six preparation-only controls avoid abrupt changes. The existing mono compressor is unchanged.

Exact native and WASM synthetic fixtures check tap timing, unity overlap, octave translation, all-pass impulse energy, long-tail stability, and linked gain with and without a sidechain. Patch validation rejects non-binary freezes, fractional overlap modes, out-of-range controls, and automation for restart-only controls.

## Dynamics, graph buffers, and sample playback (v0.182–v0.187)

- **98, Multiband lookahead limiter:** two complementary first-order crossovers, three independent 5 ms peak windows, and a final 5 ms output window. Four-point cubic interpolation estimates peaks at quarter-frame intervals before gain selection; it is not a certified true-peak meter and does not guarantee the reconstructed analog waveform's ceiling. The 10 ms total sample latency, four storage allocations, and final sample clamp are explicit. Band/output ceilings, release, and estimator selection are preparation-only; crossovers are live.
- **99, Noise gate / hold:** threshold, fractional Schmitt hysteresis, retriggerable hold, linear attack/release, and a closed gain ramp. **100, Stereo balance / bass mono:** attenuation-only balance and complementary low-side removal, preserving the mono sum before balance and overload clipping. Live controls use deterministic sample clocks.
- **101, Graph buffer recorder:** stereo passthrough and preallocated capacity of min(5 seconds, 262,144 frames) counted against the plan's 32 MiB storage budget. Explicit caller arm, stop, and clear, with read access only when stopped; no patch field or automation can arm it. Browser capture uses a fresh offline WASM graph at 48 kHz, refuses device-input modules, and produces an explicitly requested session-only PCM16 sample-player attachment (clipped to ±1). Cancel discards partial data; nothing monitors, uploads, or persists. Tests use mathematical constants, not devices or external recordings.
- **WAV sample player (existing module):** two normalized A/B loop markers sorted into source bounds (coincident selects at least one sample); optional linear overlap crossfade up to one-quarter of the region, followed by skipping the already blended head. Rate conversion uses integer source-position numerator and wraps modulo the effective loop period. Reverse traversal retains interpolation and crossfade logic. Rising edge can restart, ignore while active, or toggle playback. All authored playback controls are preparation-only, survive sample attachment, and never persist media.

## Sample authoring and asset library (v0.188–v0.192)

- Shared strict Rust PCM decoder supports half-open trim ranges, stereo min/max waveform bins (browser cap 512), shared peak normalization, and canonical stereo PCM16 encoding at source rate. Preview leaves attachment and original bytes intact; Apply is an explicit session-only copy.
- **102, Polyphonic WAV sampler:** one shared immutable source, 1–16 fixed voice slots, allocation-free rising-edge triggers and deterministic oldest-voice stealing. Output uses fixed 1/voice-limit headroom and a live level ramp. Equal source slices (up to 64, limited to frame count) partition the source; slice CV is normalized, pitch is base semitones plus octave CV, latched per trigger with ±4 octave bound and 16-bit fractional source-position advance. Interpolation never reads the adjacent slice.
- Optional asset references store SHA-256 and byte count only. They are explicit pins, validated in the browser and patch service. Missing or mismatched references block playback/offline renders before any engine is connected; forget or reattach matching bytes. Actual sample content and local names never enter patch files, network requests, or durable storage.
- Session library retains at most 64 unique PCM files or 16 MiB encoded bytes, deduplicated by SHA-256; names/fingerprints are searchable. Multiple attached modules share library byte arrays, with decoded render data still subject to the preexisting shared 262,144-frame sample budget and separate convolution kernel limits. In-use entries cannot be removed; detach first. Patch replacement clears attachments but leaves the session library available for explicit reattachment. Reload clears library bytes and all attachments. This is an in-memory library, not streaming long media.

## Authored patterns and cellular sequencing (v0.193–v0.199)

- **103, Accent pattern sequencer:** two external inputs (clock and reset), two outputs (octave pitch CV and accented gate). Two eight-step banks have independent pitch, accent/rest, absolute gate duration, destination glide, ratchet count, probability, and cycle condition. Defaults are all rests and zero pitch, with no built-in melody or rhythm.
- Nonzero accents map to 0.6–1.0 so a shared Schmitt-trigger input accepts them. Glide is a sample-linear ramp from current pitch, with exact target landing and immediate first note after reset. Ratchets divide the authored gate duration into integer sample cells; each repeated cell contains a high and a low interval, with effective ratchet count reduced for very short durations. An early gate-lane clock or reset terminates the old burst.
- Conditions are zero-based gate-cycle predicates independent of pitch-lane clocks (always, even, odd, first, every fourth). Seeded probability follows a deterministic bounded draw; reset repeats the draw sequence. Independent pitch length and clock divisor, plus gate clock divisor, support polymetric lanes. Pitch length zero follows the active gate bank. Condition cycle count follows gate-lane wraps.
- Chain modes A, B, A→B, or B→A with 1–8 repeats per bank. Pending bank switch occurs on the next gate-lane tick, not immediately after the last step starts; resets pitch step index, while independent pitch timing continues. Copy A→B, swap, and clear B are ordinary reversible rack edits. Controls are preparation-only to avoid partially changing a running pattern. Browser authoring folds into a compact details panel.
- **104, Cellular grid sequencer:** authored 64-bit seed, eight editable rows, selected scan row, finite or wrapping edges, absolute gate width, gate and normalized board population outputs. Conventional B3/S23 cellular rule independently implemented; each eight-clock scan evolves once before reading the next generation. Reset (including simultaneous clock) restores the exact seed. Empty seed is silent. Browser grid editor stores only row masks and authoring options.

## Host timeline and MIDI (v0.200–v0.204)

- Shared host transport has a preallocated 128-event absolute-render-frame tempo queue. Events apply before the scheduled clock tick without changing integer phase or repeatedly rounding beat lengths. An optional strict patch timeline stores initial BPM, running state, and unique integer-millisecond tempo changes; native/WASM rendering compiles those to actual sample frames. Browser authoring applies on next playback. CLAP's preexisting host snapshot/increment handling remains intact.
- **105, MIDI realtime clock:** complete one-byte F8/FA/FB/FC decode and 24 PPQN pulse/phase outputs. Start resets, stop suppresses pending pulses, continue preserves phase, and ticks while stopped are ignored. Multiple pulses delivered within one render frame coalesce while phase advances for each. Native bounded queue safely packs one-byte messages, and host/WASM APIs are available. Native device input still ignores system timing by default; no hardware device connection is claimed.
- **106, MIDI CC mapping:** channel/controller and min/max CV, event pulse output, one-shot explicit host learn, assignment query, and offline typed CC learn inspector. Valid CC 0–119; existing CC74 maps through timbre as well. No device is opened or enumerated by the inspector.
- Per-node source channel bitmask and optional rewrite destination (16 preserves source), applied to notes, pressure, bend, CC, and incoming silence messages. Route edits clear held notes or CC state from prior assignments. Mapping multiple sources to one channel deliberately merges their note identities; preserve source channels for MPE. No claim of new physical MIDI I/O verification.
- Optional MIDI expression timeline contains at most 128 individually validated note, pressure, bend, and CC packets targeting compatible graph nodes. Integer millisecond positions become absolute render frames; equal-frame packets retain authored order and route before rendering. Editor, undo/redo, exports, and offline rendering use the shared data, with no stored device permissions or default note content.

## Fractional MIDI tuning (v0.205)

MIDI note/gate and polyphonic banks expose octave divisions (1–128; default 12) and a fractional scale-degree offset (±12). Adjacent degrees interpolate logarithmic frequency, including Scala nonuniform intervals when a native caller supplies a scale. Degree offsets clamp at the MIDI endpoints; ordinary pitch-bend retains semitone semantics. Changing tuning refreshes held pitches without resetting phase or gates. No scale catalog or external device is required.

## Note ranges and layers (v0.206)

Each mono or polyphonic MIDI route has two inclusive note endpoints (0–127), interpreted in ascending order so either endpoint may be edited first. Notes, releases, and poly pressure follow the same filter; channel-wide expression remains routed by channel. An explicit host/WASM broadcast delivers one valid event to independent, possibly overlapping ranges. Changing a range clears prior held notes on that module. No external device is used.

## Timestamped software MIDI output (v0.207)

Module 107 takes octave pitch and gate CV and captures MIDI note packets into a bounded 128-entry ring. Held pitch changes release the former note before the new note at the same absolute render frame. Channel and velocity are configurable only while idle and drained. Overflow atomically replaces queued packets with an all-notes-off packet and blocks new notes until it is consumed and a low gate is observed. The WASM/native host can inspect and drain packets; the browser previews the first second of an authored, media-free, automation-free graph. No output device or transmission is implemented or authorized by the preview.

## MIDI disconnect recovery (v0.208)

An explicit native/WASM recovery operation resets the selected input target's held voices, bend/pressure/timbre state, pending CC learn/pulses, or realtime clock state, retaining its authored settings. Only that target's queued timeline events are cleared. A packet output instead emits a timestamped panic packet and waits for a fresh low-to-high gate after the panic is drained. A failed or closed desktop MIDI queue clears stale state and remains failed; a fresh synthetic queue demonstrates independent reconnection without replaying old packets. No physical device reopening is attempted automatically.

## Inline cable control (v0.209)

Signed gain is editable as a slider or an exact numeric value. One-click polarity inversion, silence, and unity reset retain the same cable identity, update the current software graph when monitoring, and create one undo entry per committed edit. Invalid changes leave the authored gain intact.

## Cable presentation (v0.210)

Optional named colors and readable labels are patch data rather than DSP controls. Six fixed colors avoid executable or arbitrary CSS; labels are bounded to 64 Unicode scalar values with control and bidi override characters rejected. Cable polarity remains visible through dashes even with an explicit color. Labels render as plain SVG text with a high-contrast outline. Imports, snapshots, history, duplicate cables, and the patch service preserve the metadata; processor insertion retains it on the downstream edge.

## Group selection and rigid movement (v0.211)

Ctrl, Command, or Shift-click adds/removes cards from an ephemeral selection; the accessible list provides equivalent touch/keyboard access. Drag uses captured origin coordinates and a common clamped delta, so relative positions cannot shear at workspace boundaries. Keyboard arrows move the selected set together. Pointer cancellation restores origins; the completed movement is one history operation, while selection itself is not persisted.

## Layout-preserving duplication (v0.212)

Duplicating selected modules creates a detached subgraph and searches for one free translated placement for the whole layout. It allocates fresh IDs, remaps every internal cable (including gain and presentation), and can explicitly duplicate authored MIDI events with stable timestamps and remapped targets. No external cables, macro mappings, sample asset references, device permissions, or active process state are copied. The original and candidate remain separate until capacity and graph validation succeed.

## Visual subrack encapsulation (v0.213)

Named, disjoint groups of at least two modules can collapse into a compact subrack card. Boundary sockets retain their original module/port identities; internal-only sockets and cables hide while externally connected or unconnected sockets remain accessible. Expansion restores original layout and controls, moving a collapsed group translates its members rigidly, and dissolution changes only presentation. Patch import, server validation, history, snapshots, and draft recovery preserve a bounded group list; removing a member prunes undersized groups. The actual DSP graph is identical.

## Portable validated subgraph clipboard (v0.214)

The group panel copies selected internal modules and cables (optionally their authored MIDI events) into bounded, versioned, human-readable subgraph text. Copying to the system clipboard is an explicit action; pasting uses a user-supplied text field and never reads the clipboard automatically. A pasted fragment is checked using the same strict patch decoder and render-plan compiler, then placed into a detached candidate with fresh IDs and a shared translation. Invalid references, malformed data, unsupported controls, excess capacity, media attachments, and invalid topology cannot partially modify the active patch. No device or session state is copied.

## Dry bypass and reconnect removal (v0.215)

An explicit shared Rust capability identifies mono or stereo dry processor paths. Bypass preserves the existing module, control settings, and cables while routing corresponding input samples directly to outputs; processor state remains frozen. Unit feedback delays, recorders, sources, sinks, and incompatible channel converters are excluded. An optional removal transaction composes matching cable gains, preserves downstream presentation, prunes removed ownership, and rejects ambiguous edges, invalid gain, resource overflow, or invalid topology. Auxiliary control and sidechain cables are intentionally discarded by removal.

## Prepared graph crossfade (v0.216)

Monitoring remains opt-in, and structural edits stop it by default. An additional unchecked-by-default option keeps supported media-free graph edits (add/remove, connect/disconnect, insert, dry bypass, and reconnect removal) in the same audio context: validate a detached graph at the current sample rate, wait for worklet readiness, then schedule complementary 20 ms linear gains through a shared monitor bus. Commit only after the audio clock reaches the fade endpoint; retire the old worklet and reset meter generation. A stale patch, failed processor, suspended clock, or changed context aborts and preserves the prior authored graph. Sample, recorder, and device-input graphs require stopping first. The new graph begins its own timeline; this does not promise uninterrupted phase, state transfer, or device-latency guarantees.

## Preset content search (v0.217)

The local preset browser indexes only known catalog module names and explicitly authored numeric controls (including legacy frequency values), with cached per-entry rows. Free-text search includes titles, tags, module names, parameter labels, and values; exact module and parameter filters require both to match the same module instance. Malformed content is not indexed or executed, and loading still uses strict patch validation.

## Portable preset library (v0.218)

An explicit versioned bundle transfers local preset files, their tags, favorite flags, and bounded recent names between browsers/devices. No remote synchronization or account is required. Import checks byte/count limits, exact bundle fields, every embedded patch and its graph, duplicate names, and recent references. Identical presets merge favorite flags; conflicting named presets reject the entire import rather than overwrite local work. Imported libraries are committed only after validation and capacity checks; the current patch, audio state, and session sample bytes remain untouched.

## Snapshot interpolation (v0.219)

Two session snapshots can produce an explicitly applied, validated intermediate patch. Continuous live control values, signed cable gains, and macro knob values interpolate linearly. Intermediate points require matching node identities, cable endpoints, bypass/sample references, macro mappings, automation, transport, and MIDI timelines; differing toggle, integer, or restart-only controls are rejected instead of silently switching. Exact endpoints recall the complete corresponding snapshot. Intermediate presentation uses the first snapshot's layout and labels, and application stops monitoring and creates one undo entry.

## Macro response curves (v0.220)

Each mapping optionally stores a bounded response curve (linear, quadratic ease-in, quadratic ease-out, or smoothstep) and an independent inversion flag. The default remains linear and non-inverted for existing files. Response evaluation precedes range interpolation and existing control-step quantization; the same evaluator drives manual knobs and exact-frame automation. Strict browser and Rust service validation reject unknown curves and non-boolean inversion.

## Macro ownership feedback (v0.221)

The mapping editor reports whether a target is unassigned, owned by the selected macro, or owned by another macro. The add action is disabled for an occupied target. Explicit transfer moves the existing range, curve, and inversion to the selected macro in a single reversible action without changing the current control value; automated mappings take effect on the next playback. Capacity or invalid-target failures leave both owners unchanged.

## Automation lanes (v0.222)

Four visible macro lanes place point markers according to their authored time and normalized value. Selection is identified by lane and time rather than list position, and the selection form can edit a point's lane, timestamp, or value, or remove it. Duplicate time/lane pairs and invalid values reject atomically; sorted sample-frame compilation remains unchanged. Explicit edits are undoable, and automation applies on next playback. The parallel list remains an accessible alternative when visual points overlap.

## Keyboard rack and automation navigation (v0.223)

Alt+arrow focuses the nearest visible rack card in the requested direction; Ctrl/Command+A selects all modules while focus is on a rack header/socket, ordinary arrows translate a selection, and Escape cancels a pending cable or clears selected modules. Automation markers and equivalent list controls support arrow-key time/value nudges, Shift for finer increments, Delete/Backspace for explicit point removal, and focus restoration to the edited, next, or add-point control. Text fields keep native editing behavior. All cursor-driven data changes use existing validation and undo transactions.

## Self-contained local patch bundles (v0.224)

The separate, explicitly requested bundle export includes only the authored patch and currently attached, user-selected PCM WAV bytes; it pins each attachment in the exported copy using SHA-256 and byte length. Ordinary patch files and preset libraries remain metadata-only. Bundles have a distinct versioned schema, bounded 24 MiB encoded size, 64 attachments, and 16 MiB decoded aggregate; import validates canonical WAV encoding, target ownership, hashes, patch schema, actual shared WASM decoding/resource limits, and missing references before replacing the rack. Imported WAVs remain session-only; staging merges them into the bounded existing media library without exposing original filenames or paths. Monitoring remains silent. The bundle can contain private audio, so no share-link or automatic upload is provided.

## Processor telemetry (v0.225)

Shared Rust counters record completed blocks, rendered frames, minimum/maximum block lengths, and optional caller-measured durations without retaining samples or allocating in the callback. Timed and untimed block counts remain separate; deadline comparisons use the exact block length and sample rate, and over-budget measurements are not claimed as hardware underruns. Native output publishes coherent counters with its meter mailbox; the browser worklet reports timing only when a usable host clock is available. Offline block APIs account automatically, while single-sample hosts explicitly report completed blocks. New plans reset telemetry.

## Graph budget diagnostics (v0.226)

The render plan exposes its actual node/cable counts, exact storage category charged to the 32 MiB compiler cap, logical sample frames and effective IR taps against their caps, bypass count, and sample rate. This is explicitly not total allocator or process RSS. Browser preview compiles at 48 kHz without monitoring; playback shows the actual worklet rate and cached graph budget. Native device description includes compiled graph counts and capped storage. Timed block load divides measured processing duration by the corresponding timed subset of block deadlines; if a host clock is unavailable, no CPU utilization is invented.

## Offline reproducibility receipts (v0.227)

An optional, separately downloadable deterministic receipt identifies the exact WASM bytes loaded by the browser, canonical authored patch, rendered WAV, settings, actual frame count, channel/encoding format, and sorted fingerprints of user-attached media. SHA-256 is computed locally; the receipt contains neither filenames nor sample bytes nor timestamps. Rendering preserves sample-clock behavior, cancellation, and no device input. The regular local WAV export does not require a receipt.

## Waveform analysis and cycle counter (v0.228)

An opt-in measurement reads the existing in-memory stereo window, independently reporting extrema, peak, DC mean, and RMS. A mean-centered, hysteretic rising-crossing estimator interpolates crossings, requires at least three consistent periods, rejects too-short/noisy/nonfinite windows and near-Nyquist estimates, and reports no reliable cycle when uncertain. It is a cycle-frequency estimate for periodic signals, not polyphonic pitch recognition. Shared Rust/WASM code performs no allocation or recording.

## Spectral windows and peak hold (v0.229)

The fixed 2,048-sample spectrum supports periodic Hann, rectangular, Hamming, and Blackman windows with coherent-gain amplitude correction and independent DC/Nyquist treatment. Windows reuse preallocated storage and recompute only on selection changes. Optional stereo per-bin maxima are retained in two bounded arrays, rendered as a translucent overlay, and reset on window changes, explicit clearing, disabling peak hold, or stopping monitoring. No raw history or audio samples are retained by peak hold.

## Stereo calibration and measurement (v0.230–v0.232)

- Stereo phase correlation uses a bounded, mean-centered, zero-lag calculation over equally sized finite windows (2–8,192 samples). A constant or silent channel produces no reading, rather than a misleading zero. The browser reuses two fixed WASM input buffers and reports the correlation of its monitored stereo windows; it is not a latency or arbitrary phase-shift estimator.
- Meter history retains at most 60 aggregate pre-monitor windows, each with a frame count, stereo peak/RMS, and clip counts. It is opt-in, labels varying interval lengths as windows, and clears on stop, graph replacement, disabling history, or clip-count reset. It retains no raw samples, recording, or persistent history.
- Module 108, Stereo calibration probe, generates an original mathematical sine with preparation-only controls: enable (off by default), frequency (20–20,000 Hz, limited to 45% of the active sample rate), peak level (0–1, default 0.1), and four routing modes (left, right, aligned stereo, and inverted stereo). No external assets, device inputs, or automatic monitoring are required. The existing waveform, spectrum, phase correlation, and pre-monitor meters measure its output once explicitly connected and enabled. The signal is for testing, not a certified hardware calibration.

- **109, Linked stereo expander:** downward expansion below an adjustable dB threshold. A quadratic knee joins the linear dB curve to unity gain; a maximum attenuation cap prevents excessive reduction. Open attack restores gain, close release reduces gain, and both are sample-rate-scaled. A third socket can explicitly replace the linked peak detector with a mono sidechain. Seven preparation-only controls, zero lookahead, no extra audio buffer, stereo dry bypass, and no automatic audio activation.

- **110, Linked stereo de-esser:** independent high-pass extraction on each channel and shared peak-controlled attenuation of that band. Subtracting only the attenuated high band preserves dry unity at zero reduction and leaves low-frequency content mostly unaffected. Six preparation-only controls, cutoff clamped to 45% of sample rate, bounded gain reduction, no lookahead, and stereo dry bypass. The native plan and WASM expose the latest gain reduction magnitude (0–36 dB); the browser requests it with its existing 250 ms meter snapshot, without retaining audio.

- **111, Linked stereo dynamic EQ:** normalized resonant band at an adjustable center frequency and Q, linked band peak driving a 0–1 activation across a user-defined dB transition span above threshold. Independent attack and release smooth activation; a signed ±18 dB range boosts or cuts that band while the rest of the dry signal is retained. Seven preparation-only controls, Nyquist-safe center, zero lookahead, stereo dry bypass, and no per-sample allocation.

- **112, Stereo allpass diffusion:** two independent cascades of one to four integer-delay allpasses with distinct original delay lengths. Signed coefficient ±0.85, delay scale 0.25–2, and dry/wet mix are preparation-only. Eight lines allocated once at the maximum scale, charged before allocation to the existing 32 MiB plan limit, with bounded writes and outputs. Small-signal impulse energy is preserved at wet-only settings; no cross-channel leakage, zero per-frame allocation, and stereo dry bypass.

- **113, Plucked string resonator:** bounded 50 ms delay-line loop with external excitation, hysteretic rising-gate seeded one-period noise burst, and octave pitch CV. An adjustable T60 feedback coefficient and two-tap damping (low-frequency group-delay compensation) shape decay, pitch is clamped to 22.5% of sample rate, and an unconnected gate does not excite the string. Five preparation-only controls, mono dry bypass, and preflight charge against the existing storage cap. The deterministic impulse and seeded noise tests do not contain or imitate any musical work.

- **114, Driven waveguide resonator:** abstract bow-like positive reflection and reed-like negative reflection, with a pressure-controlled bounded tanh junction and explicit excitation input. Negative reflection uses a half-period traversal; damping group delay is approximately compensated and pitch CV is limited to 12.5% of sample rate. Six preparation-only controls, independent pressure and excitation, mono dry bypass, 50 ms preflight-charged delay line, and no autonomous drive when pressure and excitation are absent. These original synthetic behaviors are not an exact acoustic instrument model.

- **115, Inharmonic modal percussion:** four bounded complex resonators with independently authored ratios, T60 decays, and levels. An explicit external excitation or hysteretic rising gate strikes the modes; octave CV retunes them, above-Nyquist modes disable and clear state, and no audio buffers or samples are needed. Fourteen preparation-only controls, mono dry bypass, and original analytic impulse tests against independent damped sinusoids.

- **116, Stereo harmonic exciter:** independent high-pass extraction, bounded odd/even harmonic residual, and second high-pass stage to suppress low-frequency products. The existing fixed-storage 4×/2× decimator reduces nonlinear aliasing at sample rates up to 96 kHz; its harmonic branch has FIR latency while the dry path remains immediate. Linked optional wet RMS matching uses rate-scaled aggregate power envelopes with a 0.5–2 gain bound, and zero mix/amount is exactly dry. Six preparation-only controls, stereo dry bypass, and no per-sample allocation or recorded material.

- **Sample / bit reducer (existing stable module ID):** six preparation-only controls expose bit depth, hold samples, wet mix, optional triangular dither, seed, and bounded error feedback. Dither is two independent uniform draws in quantization units at hold updates only; feedback residual is limited to half a step and clears on preparation changes. Both are disabled by default, preserving prior patch output exactly. The seeded numerical noise test uses no external audio.

- **117, Subharmonic crossing divider:** a bipolar Schmitt detector counts rising crossings, producing one output cycle per 2–16 input cycles. Odd divisions have a documented ceil-half high duty. A rate-scaled no-crossing timeout silences stalled or DC input and restarts phase on a fresh crossing. Four preparation-only controls, mono dry bypass, no allocation or autonomous oscillator.

- **118, Quadrature oscillator:** shared phase accumulator yields independent sine/cosine outputs, exact 90° separation, octave pitch CV, and hysteretic rising-gate phase reset. Frequency clamps at 45% of sample rate; three preparation-only controls. I/Q sockets do not automatically link as stereo audio, and this generic oscillator contains no authored musical sequence.

- Existing wavetable oscillator: user-selected supported integer PCM WAV can author one to four complete 512-sample cycles (mono or averaged stereo; file rate is ignored). Preparation computes a bounded spectral bank of 1–64 harmonics with shared peak normalization, uses the existing continuous anti-alias levels and phase interpolation, and morphs across successive frames. At most 16 cycles per graph, charged to both the logical sample-frame and bounded-state budgets before replacement. Invalid lengths or budget failures leave the old bank intact. Media remains local, optional pinned references use the existing fingerprint workflow, and the original analytic oscillator is unchanged when no attachment is provided.

- **119, Continuous waveform morph:** one phase accumulator blends adjacent sine, band-limited triangle, saw, and pulse kernels. Pitch CV, bipolar shape CV, and independent reset gate; continuous shape and width edits do not reset phase. Five live-capable controls (reset phase sampled on the following gate). The endpoints match the original kernel behavior, and intermediate positions are a phase-coherent linear blend.

- **120, Ducking stereo delay:** independent left/right delay times, bounded feedback and damping, linked wet-only gain reduction based on either dry stereo peak or an explicitly selected mono sidechain. Threshold and depth define a continuous gain target; attack and release scale with sample rate. Feedback history is not ducked, so echoes recover when the detector falls. Ten preparation-only controls, stereo dry bypass, and both preallocated two-second lines charged to the 32 MiB plan gate.

- **121, Cross-feedback freeze delay:** orthogonal rotation of independently delayed stereo paths, bounded damping and short integer-delay allpass diffusion. The live freeze toggle ramps input injection toward zero, feedback toward unity, and damping toward transparent. The ideal small-signal loop retains energy while frozen; actual f32 buffers and clipping remain bounded, not an indefinite-energy guarantee. Eight controls (only freeze is live), no new render-time allocations, stereo dry bypass, and all four delay lines charged to the existing graph resource cap.

- **122, Stereo chorus ensemble:** two independently excited delay lines with one LFO and independently authored phase spread. Center delay is 12.5–35 ms, depth 0–12 ms, signed feedback ±0.8, and wet/dry mix; all six controls are smoothed live. Bounds ensure interpolation stays within 50 ms history at supported rates, including concurrent parameter ramps. Both lines are charged to the graph budget before allocation, with stereo dry bypass and no render allocations.

- **123, Stereo tremolo / autopan:** a shared phase clock drives linked amplitude modulation or equal-power panning (unity at center, ±3 dB channel gain at extremes). Sine, triangle, and pulse shapes, free rate or tempo-linked 0.25–4 cycles per beat, and independent rising-gate phase reset. Depth zero is exact dry, rate changes preserve phase, rate/depth/reset are live-capable, and mode/shape/division are preparation-only. No delay allocation or additional audio input.

- **124, Tuned comb filter:** fractional delay tuned to 20–4,000 Hz with octave CV and 25%-of-rate ceiling. Independent signed feedforward (±1), feedback (±0.95), damping, and wet amount, all smoothed live; output is dry plus the delayed contribution, with zero mix exactly dry. 50 ms preflight-charged history, bounded writes, mono dry bypass, and exact impulse/notch numerical regression.

- **125, Stereo four-stage phaser:** independent allpass cascades, one LFO with adjustable channel phase spread, rate-limited center/depth, signed bounded feedback, and wet/dry mix. All six controls are smoothed live; each modulated coefficient is Nyquist-safe, state and feedback are bounded, and a static wet-only allpass preserves small-signal energy without channel leakage. Stereo dry bypass and no per-frame allocation.

- **126, Stereo variable-slope filter:** independent dual-output TPT stages share cached coefficients; separate second low- and high-pass stages run continuously to retain state through a 12↔24 dB/oct slope morph. Low/high response blend is linear and phase-sensitive, not a flat crossover. Shared cutoff CV, rate-safe cutoff, five smoothed live controls, and stereo dry bypass. No sample allocations, with exact independent reference cascades.

- **127, Stereo tilt equalizer:** complementary trapezoidal low/high shelves with signed ±24 dB difference and gain normalization for unity magnitude at the prewarped pivot. Independent stereo state and shared cached coefficients, octave pivot CV, three smoothed live controls, and exact zero-tilt/zero-mix dry endpoints. The control is shelf difference, not two independently ±24 dB shelf gains.

- **128, Linked stereo transient shaper:** one shared fast/slow magnitude detector applies the same bounded gain to both channels, preserving pan. Independent attack/sustain emphasis and wet mix smooth live, while fast (0.1–10 ms), slow (15–200 ms), and optional explicit mono sidechain are preparation-only. Default amounts are zero (exact unity), the time ranges ensure fast is always faster, and no audio buffer is retained.

- **129, Linked stereo RMS gate:** one mean-square stereo detector (or explicitly selected mono sidechain), dB open/close thresholds, RMS averaging time, exact linear attack/hold/release, and live closed-floor ramp. A single gain preserves stereo balance, default floor zero is silent when closed, and detector power comparisons avoid per-frame square roots. Eight bounded controls, with only floor live.

- **130, Hysteretic window comparator:** two complementary binary gate outputs, inclusive symmetric entry half-width, an outward exit margin only while inside, and optional center-reference input. Three live controls; no delay, audio-state allocation, or stereo interpretation.

- **131, Asymmetric curve slew:** independent live rise/fall times, selectable linear unit-per-time or exponential time-constant response, explicit track-now gate, and exact zero-time endpoints. Track updates retained state, so removing the gate does not jump to a stale value; the original rate-based slew retains all old behavior.

- **132, Stereo A/B crossfader:** first two inputs are stereo A, last two stereo B. One linked blend and a live linear-to-equal-power law control preserve stereo coherence, with exact A/B endpoints and hard output bounds. Equal-power uses square-root gains for uncorrelated sources, while linear suits correlated sources. Standard automatic pair wiring applies to A; connect B's two sockets individually.

- **133, Dual sample and hold:** values A/B are inputs 1/2, Schmitt rising-edge triggers are inputs 3/4. In shared mode input 3 clocks both lanes and input 4 is ignored. Independent initial held values and mode are preparation-only, invalid input cannot replace a held value, and outputs are CV, not a stereo audio pair.

- **134, Clocked random scale step:** bounded nonempty 12-semitone mask, one to four octaves, signed integer root, and deterministic seed. Schmitt clock advances one uniformly selected rank, holds pitch CV, and sends a one-sample pulse; a reset edge wins over simultaneous clock, sets the lowest selected degree, and restarts the sequence. No authored melody or external scale is embedded.

- **135, Clock multiplier:** measured input period through ten seconds, integer factor 1–8, and bounded timeout 1–8 periods. Subdivision floor indices yield ceiling-aligned pulse frames without cumulative rounding drift, coalesce multiple subdivisions on an impossibly fast clock, and re-align on actual rising edges. Second output indicates measurement lock; reset clears lock and suppresses a simultaneous pulse.

- **136, Hysteretic bipolar logic:** independently latched input comparisons with symmetric hysteresis about a live threshold. AND, OR, XOR, or NAND produces complementary signed -1/+1 gate outputs. Changing the threshold or hysteresis does not couple the input states; invalid samples take the corresponding input low.

- **137, Stereo peak and RMS follower:** stereo-linked peak tracks the larger magnitude while RMS tracks average channel power. Left, right, and mid measurement modes are also available. Independent live peak attack, peak release, and RMS averaging coefficients are cached outside the sample loop; outputs are measurements, not an audio stereo pair.

- **138, Triggered pulse burst:** input 1 rising starts 1–16 one-sample pulses spaced by a sample-rounded 1–1000 ms. An optional retrigger restarts active bursts; otherwise active bursts ignore new triggers. A rising cancel on input 2 takes priority, and output 2 reports whether more pulses remain. Fixed state only.

- **139, Queued trigger delay:** input 1 rising queues an absolute sample deadline in a fixed 16-slot FIFO; input 2 rising cancels all queued and simultaneous events. Delay 0 passes new pulses immediately. After emitting a due event, admission can reuse the freed slot on the same frame. Drops newest on overflow and reports it on output 2; changing the prepare-only time clears pending deadlines rather than mixing timing policies.

- **140, Pulse width and period:** input 1 Schmitt edges produce a coherent previous-cycle pair only after an entire high/low cycle. First output is high time in seconds or a duty fraction, second output is period seconds. Both become zero when invalid, reset, or expired after the bounded timeout. Reset on input 2 suppresses simultaneous clock acquisition.

- **141, CV-addressed signal selector:** inputs 1–3 are signal lanes and input 4 selects a normalized address over three bands. Live symmetric hysteresis protects both boundaries, and optional 5 ms gain-vector transitions retarget from current weights without an abrupt jump. Output 2 reports selected lane immediately as 0, 0.5, or 1. No stereo auto-pairing.

- **142, Clocked sequential switch:** inputs 1–3 are lanes and input 4 is a Schmitt clock. Its rising edges move forward or backward with exact three-lane wrap; the chosen initial lane is available before the first pulse. Optional 5 ms transitions reuse the CV selector's gain-vector smoothing, and the normalized selected-index CV changes immediately.

- **143, Attack hold release envelope:** sample-rounded, independently authored attack, minimum hold, and release times, continuous curvature, optional gate-extended hold, independent retrigger input, and reset/continue/ignore policy. Output 2 reports envelope active state. Zero-duration stages skip without divide-by-zero, and finite bounds keep each value in 0..1.

- **144, Bounded random walk:** independent live step rate, step amount, and exponential slew time; seed is prep-only. Reflection keeps target and smoothed CV inside ±1 without absorbing at the boundaries. Input 1 reset restarts the exact seeded sequence; input 2 hold pauses phase/random draws while the current output can finish settling. Outputs are smoothed and raw target CV.

- **145, Stereo precedence microdelay:** signed delay chooses the late channel, with independent original dry channels, fractional interpolation down to zero, and a live original-mid anchor that optionally restores a stable mono wet component. Wet mix, offset, and anchor ramp live. Two preallocated 40 ms lines are counted exactly in the graph storage limit.

- **146, Stereo comb flanger:** two independent preallocated 10 ms lines, relative bounded short comb sweep, shared LFO with phase spread or explicit external bipolar sweep, signed feedback, and live wet mix. Delay at minimum center and maximum depth remains at least one sample, so reads precede writes without a zero-delay loop. Both buffers count against the graph storage cap.

- **147, Stereo band-pass notch morph:** normalized band response and complementary notch share one TPT coefficient set while channel state remains independent. Live response spans both, with half-strength dry response at the midpoint and exact dry endpoint through wet mix. Center frequency uses optional octave CV and a sample-rate-safe ceiling.

- **148, Stereo parametric peaking EQ:** shares the normalized TPT band stage with the band/notch morph, adds the signed gain delta in parallel with the original signal, and reaches the authored dB gain at the center frequency. Frequency/Q/gain/mix ramp live, octave CV is bounded by the rate-dependent ceiling, and zero gain or zero mix gives an exact dry output.

- **149, Stereo dual shelf EQ:** low shelf followed by high shelf, separately authored corner frequencies and signed gains, optional common octave CV, and live wet mix. Corners may cross without changing cascade order; DC and Nyquist gains follow the respective shelf, and zero gains or zero mix return exact dry frames.

- **150, Stereo oversampled waveshaper:** linked drive/bias/mix ramps, selectable mathematical transfers, zero-input bias correction, and independent optional automatic 4×/2× decimation at supported rates (direct above 96 kHz). Dry and wet enter the same oversampling filter, so their relative timing is preserved; the enabled FIR introduces its documented group delay, while direct zero wet mix is exact dry. Boxed fixed history is charged to graph storage.

- **151, Stereo mid-side DC removal:** two independently configurable DC poles, preparation-only L/R, M/S, mid-only, or side-only mode, and live dry/wet mix. Both component filters remain independent; partial modes preserve the untouched component exactly for pure common or opposite-polarity signals.

- **152, Frequency-selective stereo width:** complementary one-pole split of the side component, independent low/high width, original mid, and live common crossover/mix. Equal unity widths or zero wet mix return exact dry; low width zero can center DC/bass while high width remains independently adjustable. Optional octave CV shares the sample-rate-safe crossover.

- **153, Linked stereo automatic gain:** stereo mean-square or opt-in mono sidechain detector, RMS target, independent bounded gain boost/cut, separate reduction/recovery times, and unity target below -80 dBFS detector energy. The common gain preserves stereo balance; live dry/wet mix returns exact dry. It is gain riding, not a peak limiter or analog hardware calibration.

- Shared WAV decoder accepts signed little-endian PCM16, PCM24, and PCM32, validates exact byte rate and block alignment, odd-size chunk padding, source frame cap, and signed extrema, and preserves decoded 24-bit precision in f32. Original media fingerprints remain byte-based; applying an edit still explicitly creates PCM16 output.

- PCM32 integer decoding uses exact signed little-endian parsing followed by f32 normalization; tiny signed LSBs and full-scale extrema are independently tested. The original byte and frame budget remains unchanged, so stereo 32-bit import may reach the byte cap before the frame cap. Edits still explicitly export PCM16.

- Mono/stereo unsigned PCM8 WAV decoding maps 128 to zero and preserves its exact normalized values, including negative full scale and positive 127/128. Frame and RIFF padding validation remain shared with higher-resolution PCM.

- IEEE float32 WAV import accepts normalized finite samples and rejects NaN, infinity, and amplitudes outside ±1. Classic float format chunks with zero extension are supported; any supplied fact frame count is exact. Integer PCM decoding and original byte-based fingerprints remain compatible, and explicit edits remain canonical PCM16 output.

- The WAVE_FORMAT_EXTENSIBLE subset validates complete PCM/float GUID bytes, canonical mono/stereo masks, exact 22-byte extension, and valid bits equal to container size. Unsupported layouts, extra extension data, and compressed subformats are rejected. Existing normalized classic formats and byte fingerprints are unchanged.

- The engine exposes an explicit bounded AIFF-to-WAV conversion API and equivalent isolated WASM export. The strict AIFF subset accepts uncompressed big-endian integer PCM16/24, one or two channels, precisely integral 8–192 kHz extended sample rates, validated COMM/SSND chunk bounds and offset, and zero block size. The canonical output preserves source channel count, bit depth, sample rate, and integer sample bytes after endian conversion. The input remains unchanged. Reference: [Apple AIFF 1.3 specification](https://mmsp.ece.mcgill.ca/Documents/AudioFormats/AIFF/Docs/AIFF-1.3.pdf).

- The browser's AIFF converter never fetches media. It displays source and converted SHA-256 fingerprints and retains only the converted candidate in session memory. Download and graph attachment are distinct actions; attached canonical WAV bytes reuse existing fingerprint and private-bundle verification without serializing the source name or original AIFF.

- The local sample editor previews frame-aligned linear fade-in/out through the same Rust weights used for PCM16 export. Shared peak normalization is calculated after fades, and the original bytes/attachment remain unchanged until Apply. Zero-length fades retain legacy trim/normalize behavior.

- Local sample reversal maps playback-order indices to the selected source range without modifying it. Fades and normalization then use playback order, and the isolated WASM preview and exported PCM16 copy share the same transform.

- Explicit local sample channel operations share the playback-order transform and output stereo PCM16 copies: swap, left-to-both, right-to-both, or average-to-mono. Peak and waveform preview use the transformed channels, then fades and shared normalization. Invalid channel codes are rejected at the WASM boundary.

- Sample DC correction measures the selected range in f64, then prepares a bounded offline f32 buffer with shared protective scaling. Preview and export reuse the corrected buffer, avoiding repeated range scans per waveform bin. No render callback allocation or source mutation is introduced.

- Authored seam edits use bounded linear overlap-add on an explicit offline copy. Preview and export reuse the prepared float buffer, retaining the exact source sample rate and removing exactly the requested number of frames.

- Offline sample rate conversion uses bounded integer frame coordinates, linear upsampling, and area-weighted reduction. Preview and canonical WAV export share the exact output rate and frame count; no render callback resampling allocations are introduced.

- Sample playback controls 580/581 select optional bounded cubic interpolation for one-shot/loop and polyphonic sample voices. It uses four local samples without per-frame allocation, respects independently authored slice/loop boundaries, and retains default linear behavior for old patches. Changes require plan restart.

- Exact offline media compatibility rehearsal extends the two-tree service-worker upgrade test with actual prior-version PCM16 bundle export in a separate ephemeral browser context, verified restoration in the upgraded offline app, and exact new PCM24 bundle roundtrip. Only synthetic local fixtures are used. Run `SIGNALWEFT_MEDIA_UPGRADE=1 scripts/check-offline-upgrade.sh <v0.302-commit>` under the same isolated QA environment.

- One-shot WAV playback control 582 uses a fixed source-rate × 2^(semitones/12) advance with 16-bit fractional precision, computed outside the sample loop. Existing unpitched patches retain exact source/device-rate traversal; explicit pitch changes are restart-only and macro-ineligible.

- Sample playback control 583 selects reflected loop traversal with fixed-point period 2 × (region frames − 1). It preserves old wrapping defaults, bounds cubic neighbors to the reflected region, and explicitly disables wrapping overlap for ping-pong mode.

- Sample controls 584/585 select optional gate-release semantics and bounded duration. Falling edges arm a deterministic integer frame countdown without allocating; both wrapping and reflected playback apply the same stereo gain, and restart cancels release.

- Module 154, voltage-controlled WAV scrub, is an addressable stereo source with CV/gate (not a stereo input pair), bounded region interpolation, optional cubic mode, ramped position/depth/level, and shared sample storage cap. Attachment, graph accounting, and private bundles use the existing local media contract.

- Polyphonic sampler controls 592/593 author per-voice attack and natural-end fade at the device sample rate. Integer voice age and remaining fixed-point slice duration bound the envelope; there are no render allocations or changes to the voice-stealing policy.

- The polyphonic sample module adds an optional fourth velocity port and restart-only curve control 594. Gain is computed at allocation of each fixed voice, not on every sample, and unconnected velocity is exactly unity for old patches.

- Poly sample controls 595/596 position each voice deterministically by fixed slot, with precomputed nonboosting stereo balance gains. This preserves the distinct source channels and neutral defaults without render allocations.

- Module 155, granular WAV cloud, uses a fixed 16-grain pool, deterministic seeded spawn positions, integer pitch phase, triangular windows, and shared sample attachment accounting. Gate release stops spawn scheduling without cutting active windows. Output normalization is bounded independently of the number of active voices.

- Sample copy encoding is selectable between compatible PCM16 and precise signed PCM24. The Rust preview/export pipeline supports format-specific peak normalization, exact RIFF stride and byte rate, bounded size, and a strict WASM encoding selector. Existing PCM16 ABI calls do not change.

- Explicit IEEE float32 sample copy export preserves decoded f32 precision, writes an interoperable exact fact chunk, and validates finite normalized output and total byte limits. Integer export defaults and exact byte layout remain unchanged.

- Explicit AIFF export accepts only the canonical locally rendered stereo PCM16/24 WAV layout, validates its complete bounded data, and converts to the standard big-endian AIFF representation with exact rate and frame count. Existing attachment and private-bundle invariants are unchanged.

- The source marker editor uses a separate bounded local document with exact source identity, strict JSON, deterministic ordering, and half-open frame ranges. This deliberately avoids modifying the shared patch schema or serializing original audio. Explicit import/export preserves markers independently of private media bundles.

- Source onset suggestions use bounded nonoverlapping window RMS and exact frame localization in the isolated preview instance, with explicit settings, ordinal list, and no render-side allocation or automatic marker creation.

- The source waveform navigator uses bounded integer viewport and cursor helpers, cached decimated bins per source viewport, and marker overlays. Frame navigation is keyboard-accessible and selects the existing non-destructive edit range without changing attachments.

- Slice audition is a bounded, explicitly prepared local PCM16 copy with conservative attenuation and its own opt-in player. Rendering, audition playback, downloading, and graph attachment are distinct actions; automated QA never plays the audition or uses audio hardware.

- The integrated sample workflow rehearsal independently verifies exact transformed PCM24 bytes after reverse, mono averaging, and rate reduction, plus distinct local scrub/cloud attachments and explicit marker-file identity after bundle restore. The benchmark compares the actual render paths with a deterministic fixture, not audible monitoring.

- The reusable spectral core uses a fixed 1,024-point real-input transform, periodic square-root Hann windows, and 512-frame overlap-add hops. Identity reconstruction has an explicitly measured 1,024-frame latency, with preallocated transform, history, and output buffers. Future spectral processors must align dry/wet latency and account for bounded graph storage before shipping; this core is not yet a new rack module or a claim of end-to-end latency compensation.

- Module 156, stereo spectral band, uses the fixed-latency overlap-add core independently per channel, with mirrored scalar bin weights, bounded authored pass/reject edges and transition width, and a dry path delayed by exactly 1,024 frames. The mix preserves that latency, so hard graph bypass is intentionally unavailable; bounded state is included in the graph budget. This is not yet automatic alignment of different routes.

- Module 157, stereo spectral gate, uses independently smoothed channel/bin gains with coherent window amplitude thresholds, fixed gain floor, per-hop opening and closing coefficients, and conjugate-symmetric gain application. The dry/wet path retains the core's exact latency and bounded graph allocation. This is an independent-channel spectral gate, not a linked stereo compressor.

- Module 158, stereo spectral magnitude morph, analyzes independent real stereo A/B sources, interpolates bin magnitudes, and selects the A or B phase reference with a bounded fallback for silent bins. B performs only forward analysis to avoid an unused inverse FFT. The wet/dry path shares the fixed 1,024-frame latency and accounts for all preallocated analysis state.

- Module 159, stereo envelope vocoder, uses an original 8/16-band logarithmic resonator bank with a shared mono modulator envelope per band and independent stereo carrier filters. Band range and Q coefficients are prepared outside rendering; attack/release coefficients and conservative normalization are fixed, and wet mix returns immediate dry at zero. No speech recording or external media is required; allocation is included in the graph budget.

- Module 160, stereo selective spectral hold, captures only an authored conjugate-symmetric band on the next shared spectral hop after a gate rises. Phase ratios advance held bins while other bins follow live input, and a bounded hop-rate release blends back to live analysis. It shares fixed latency-aligned dry mixing, separate stereo state, and graph memory accounting.

- Module 161, stereo spectral bin shift, displaces positive FFT bins by a bounded signed integer, reconstructs conjugate symmetry, and applies the exact odd-bin half-hop phase rotation. Out-of-range, DC, and Nyquist bins are omitted for nonzero shift; zero displacement is exact identity. This is sample-rate-dependent frequency displacement, not proportional pitch transposition, and retains the fixed aligned dry/wet latency.

- Module 162, stereo three-band spectral delay, stores a fixed 17-hop history per channel, maps conjugate bins into three explicit bands, permits independent zero-to-16-hop delay and signed feedback, and includes all heap history in the bounded graph resource budget. Zero-hop bands pass immediately through analysis/synthesis without algebraic feedback; wet/dry retain base latency, and authored delays intentionally add hops.

- Module 163, spectral flux detector, uses forward-only analysis and the positive Euclidean distance between consecutive coherent-amplitude spectra. It suppresses startup until valid history, holds a normalized flux control between hops, and outputs a one-frame pulse on positive threshold crossings with authored holdoff. These are two control outputs (not a stereo pair), with bounded state accounting. Abrupt signal removal can create new spectral leakage and is not guaranteed to be pulse-free; fully settled silence has zero novelty.

- Fixed spectral processing latency is declared per module as 1,024 sample frames and exposed through WASM/catalog cards. Module 164, explicit stereo latency alignment, uses a bounded zero-to-16,384-frame ring with exact measured impulse alignment against the spectral identity path. It is manually authored, not automatic graph-wide or external plugin latency compensation; intentional user delays are not included in static latency metadata.

- Spectral graph preparation isolates large constructors in separate stack frames and allocates each channel transform on the heap before rendering. All transform allocations remain charged to the graph budget; no render-time allocation or DSP arithmetic changes. An explicit 1 MiB thread-stack regression compiles every module, including spectral delay and morph, without raising the OS or test-runner stack limit.

- Spectral regression fixtures verify pass/reject complement, identical-source morph, and zero-hop delay reconstruction at five device rates. Block partitioning and resets reproduce exact identity output; oversized spectral history plans are rejected before allocation. The WASM fixture verifies the numerical parallel pass/reject identity under the same fixed latency.

- The optional stereo phase scope displays at most 256 finite points from the latest existing monitor window, projecting mid vertically and side horizontally on a fixed scale. It clears on stop, graph replacement, or disabling correlation, and retains no sample history or additional signal buffers.

- Opt-in spectral band cursors use the current FFT's exact inclusive bin range, with logarithmic visual guides, per-channel maximum-amplitude frequency, and squared-bin-amplitude sum. The sum is explicitly not time-domain power; invalid and empty bands are unavailable. No bin array is persisted.

- Optional spectral measurement download is an explicitly invoked JSON export of the latest valid band aggregate: FFT size, sample rate, window, requested limits, exact bin indices, and left/right peak and squared-amplitude sum. It includes no individual bins, samples, patch or device identifiers, or timestamps. The ephemeral export is disabled on stop, measurement closure, graph swap, or incompatible settings.

- The spectral integration rehearsal authors an original numeric 220 Hz source through the new stereo band, gate, and latency-alignment processors. The same imported patch produces byte-identical offline 48 kHz PCM16 and a deterministic receipt after disabling networking, reloading the installed shell, and re-importing the patch. The regression verifies silent startup latency, nonzero bounded playback, identical stereo channels, and absence of media attachments without enabling audio output.

- Plucked string differential pickup adds an optional, bounded output-only comb at a configurable fraction of the loop period. Zero pickup amount is the exact previous output and avoids the extra read. The string feedback, excitation, and deterministic pitch/decay remain unchanged; no new buffer is allocated.

- Optional seeded pluck excitation smoothing changes the noise burst spectrum without modifying loop damping, pitch, or decay. Zero smoothing follows the previous exact noise stream. Filter state clears per strike, and the single-scalar state requires no additional allocation.

- Inharmonic modal percussion accepts optional fourth-port strike velocity. Unconnected velocity is unity, nonfinite values map to zero, and a connected 0–1 signal scales only the rising-edge gate strike. Independent external excitation, tuning, and decay remain unchanged.

- Optional driven-waveguide pressure smoothing gives the nonlinear junction a sample-rate-correct 0–500 ms time constant. Zero preserves the direct response exactly. A coefficient computed at configuration and a single scalar state implement bounded attack and release without per-sample exponentiation or extra storage.

- Module 165, coupled string resonators, uses two independently tuned delay lines with a convex, symmetric sympathetic-coupling matrix and separate T60-derived feedback gains. The two reads precede both writes, zero coupling exactly isolates channels, and preflight charges both delay buffers before allocating. Optional pitch CV shifts both resonances; no physical input is required.

- Coupled resonators optionally invert the cross coupling without altering the self-feedback coefficient. The row sum of absolute feedback weights is still one before per-path decay; opposite-polarity sympathetic excitation remains bounded. Positive coupling is the default.

- Coupled strings may independently shape the right resonator with a bounded T60 ratio and damping bias. Effective T60 remains 0.05–10 seconds, and damping remains 0–0.99. Neutral settings retain the shared legacy response. Damping affects only its own return and group-delay correction, while the coupling matrix remains nonboosting.

- Physical-model block partition regression renders identical deterministic input through four resonator models at 8, 48, 96, and 384 kHz, comparing whole-stream rendering with uneven 73-frame blocks. The uninstrumented release workload separately measures fixed and changing-CV paths, including new optional pickup, excitation, pressure, and coupling controls.

- Rate-aware declared latency metadata shares the actual limiter buffer calculation. One lookahead stage is 5 ms rounded at the device rate, and the multiband recombination uses two such stages. Unknown latency returns a distinct sentinel, not zero. Impulse regressions cover standard and nonstandard rates; the authoring card labels the reference rate explicitly.

- An explicit, non-render Rust graph diagnostic reports the earliest/latest declared algorithmic buffering through a conservative subset of characterized audio paths. It accounts for current manual alignment, bypasses, and zero-gain cables; unknown effects, variable delay, and feedback propagate an unknown result instead of pretending they have zero delay. This is a topology diagnostic, not phase-delay compensation or a signal timing promise.

- The web buffering inspector invokes the shared Rust diagnostic explicitly for monitor sinks at 44.1/48/96 kHz reference rates. It reports earliest/latest and spread, distinguishes unknown/disconnected paths, invalidates the snapshot on edits, and does not recompile while monitoring. The ABI packs two frame counts with distinct negative status codes.

- Manual alignment suggestions compare individual incoming monitor routes only when each source has a single known declared buffering value. Earlier routes show the exact additional frame count and whether one alignment module can represent it. Mixed, disconnected, or unknown source paths suppress exact guidance; graph editing is never automatic.

- The alignment editor now has a transaction primitive for an explicitly selected cable and positive integral delay. It preserves the original downstream gain, color, and label, creates one normal alignment module, and validates the entire detached candidate including its delay control before committing. Invalid/capped graphs leave the source unchanged.

- Authoring may explicitly apply a single manual alignment suggestion while stopped. The application verifies the authored snapshot, selected rate, and freshly recomputed suggestion before committing the detached route edit. A stale or invalid suggestion leaves the graph unchanged, and the normal undo history can restore the exact previous patch. No insertion occurs merely by inspecting.

- Matching true stereo-pair alignment can be represented by one two-channel alignment module instead of duplicated single-route processors. The transaction accepts complementary left/right sockets from the same stereo source and to the same stereo destination, equal positive delay, and existing nonzero cables. Both original downstream gains/labels/colors survive. Either the complete graph validates or no routes change.

- The buffering inspector additionally offers one explicit shared stereo alignment transaction for complementary known routes with identical delay. It uses one two-channel module, recomputes both suggestions immediately before commit, and preserves the ordinary single-route choices. The two-cable edit is one undo operation and is never performed automatically.

- Explicit 44.1/48/96 kHz comparison exposes the difference between fixed-frame alignment and rate-dependent lookahead. It compiles the same detached authored graph at all three rates only when monitoring is stopped, reports conservative monitor ranges, and does not change any control or cable. The report is invalidated on edits.

- A stopped, explicit buffering comparison may be downloaded as an allowlisted local JSON snapshot of monitor IDs, states, integer frame ranges, and three reference rates. It stores no sound, device information, patch metadata, or graph contents, and is automatically invalidated when the authored graph changes.

- A shared batched declared-latency snapshot computes the same conservative ranges in one pass through execution order and returns entries sorted by stable node ID. Explicit single-node queries retain their early stop. The full-capacity diagnostic benchmark compares repeated queries with the batched snapshot without audio rendering.

- The browser inspector, comparison, and fresh route-application check use one bounded shared-Rust latency snapshot per compiled graph, copying at most 256 ID/range pairs immediately from WASM. Existing single-node queries remain available. A fresh snapshot reflects changed alignment controls and never mutates a previously copied report.

- The dependency-light native rack editor exposes the same conservative Rust path diagnostic on K while stopped at its explicit 48 kHz reference rate. It distinguishes unknown and disconnected paths in the native rendered status bar and title, does not open audio devices or edit the graph, and has synthetic native tests for all status classes.

- Native J cycles the declared path inspection reference among 44.1, 48, and 96 kHz while stopped, and K repeats the selected-node query. This changes neither the graph nor device settings. A native synthetic limiter regression verifies the exact rounded 221/240/480-frame values.

- The mobile C ABI exposes the same declared algorithmic buffering metadata and a stopped/exclusive selected-node query. It shares the packed range encoding with WASM; unknown, disconnected, and invalid remain distinct. It is not called in the render callback, and synthetic native tests verify actual graph changes and invalid handles.

- Swift wraps the shared declared-buffering ABI with typed known/unknown/disconnected/unavailable values. Scene diagnostics compile a temporary stopped engine and use its explicit authored-ID-to-engine-ID mapping, so deleted nodes and nonconsecutive scene IDs cannot select the wrong path. Host smoke tests cover both the real ABI and scene mapping without opening audio.

- The iOS rack view offers an explicit selected-module buffering inspection and three reference-rate choices, disabled during starting or active playback. Its status clearly reports authored module identity and declared values, not device latency. The shared scene and presentation strings have host smoke coverage; actual iOS UI/device validation remains separate.

- Android's JNI bridge and typed Kotlin engine now expose the same stopped-only declared buffering query and static reference-rate metadata. Host smoke tests verify all four result states, native 221/480-frame lookahead, and actual graph transitions. No Android device or audio driver is opened by this bridge test.

- Android's scene inspector builds a detached engine, resolves stable authored IDs through the real mapping, and closes it after the query. The native activity exposes explicit 44.1/48/96 kHz reference selection and a stopped-only selected-module button. Host smoke tests cover IDs with holes and exact declared values; physical Android UI/device validation remains unclaimed.

- The native desktop executable supports `--verify-buffering`, a deterministic device-independent graph probe using a spectral stage, limiter, explicit alignment, and a stereo monitor. It verifies 1,245/1,264/1,504 declared aligned frames at 44.1/48/96 kHz before any window or audio device is opened, enabling exact packaged-binary verification.

- The integrated authoring regression composes directed rack selection, internal macro clipboard preservation, selected timeline time transformations and duplication, dimension-aware layout, local preset rename, and offline reload/reopen. It verifies fresh target identities, exact automation times, graph and patch equality, and absence of automatic audio output. Previous-version offline upgrade and actual editor workload measurements are separate acceptance evidence.

- MIDI mono note/gate responds to channel-scoped CC64 (values ≥64 pedal down). Physical key state and sounding priority are separate; a released pedal removes deferred notes while retaining genuinely held keys in order. Route changes, reconnect recovery, and channel reset clear pedal and held state. All tests use synthetic event packets and no hardware.

- Polyphonic CC64 sustain maintains separate physical-key and sounding-voice states. Pedal-up releases only deferred voices on the affected channel; in an MPE zone, the master pedal also applies to member channels, and an active member pedal retains its own deferred voices. Voice stealing remains bounded, retrigger replaces the same key explicitly, and recovery clears pedal state.

- Typed MIDI channel mode CC123 releases physical keys according to sustain/envelope policy; CC120 immediately silences the addressed channel (MPE master applies to the zone) without affecting unrelated channels. Native queued input and authored numerical WASM events use the same typed route; actual disconnect/failure recovery remains a distinct explicit state clear.

- Sostenuto CC66 captures only keys physically down at the pedal's rising edge. Later note-ons do not inherit a polyphonic capture; master/member captures remain independent in an MPE zone, and sustain can independently retain released voices. Recovery clears both pedal modes.

- RPN 0,0 bend sensitivity honors channel-local MSB/LSB and data entry (semitones and cents, 0–48 semitones). Null RPN and NRPN selection prevent unintended range changes, invalid or out-of-range values leave the previous setting intact, and reconnect recovery clears selectors without changing an authored range. No physical devices are accessed for regression tests.

- MIDI tuning may use a reference note 0–127 and reference frequency 220–880 Hz, preserving legacy A4/440 defaults and existing bounded fractional-degree clamping. Reference settings survive changing equal divisions or applying an authored scale. CV remains log2-relative to 440 Hz, and reference changes retune already-held voices in the shared engine.

- The original compact keyboard map accepts up to 128 whitespace-delimited scale degree indices or x (unmapped), with first slot zero, repeated over the scale period. It is explicitly not Scala KBM. Missing keys return unavailable rather than A4; unmapped key presses neither trigger nor steal a voice. Applying a new mapping drops no-longer-mapped held pitches. Mapping text is bounded to 1,024 bytes.

- The local SMF parser is a bounded reader for format 0 and simultaneous format 1, PPQ only, with explicit end-of-track and checked delta/length values. It retains supported channel packets and numeric tempo entries, skips and counts unsupported events without keeping lyric, program, SysEx, or text payloads, and rejects ambiguous tempo maps. No file is sourced externally, played automatically, or added to a patch by parsing alone. Interoperability scope: https://midi.org/standard-midi-files.

- Local PPQ timestamp conversion advances once through ordered tempo changes and channel events, preserving the exact integer numerator divided by PPQ. Sample-frame rounding is performed once from the absolute rational at the requested valid rate. Numeric tests cover same-tick tempo boundaries, default tempo, alternate rates, dense fractional intervals, and invalid ordering. No performance data is played by conversion.

- Explicit local MIDI review stages a caller-selected file in independent WASM memory; the shared Rust parser returns aggregate format/PPQ, duration, supported and ignored counts, and track/channel lane counts. Review is limited to 1 MiB, 4096 events, 32 tracks, and 24 hours, clears stale results on replacement or rejection, and never starts audio or changes a patch. No text or filename is retained in the report.

- Explicit local MIDI export selects only one caller-authored target's timeline. Shared Rust writes format 0 at a fixed 120 BPM and 30,000 PPQ, nearest tick (maximum half-tick quantization error, roughly 8.33 microseconds), with stable channel packet order, explicit supplied note-offs preserved, and end-of-track. No missing musical passages or automatic notes are created.

- Independent numerical interoperability fixtures cover exact standard SMF header/track bytes, all four variable-length delta widths, two-byte channel pressure, explicit zero-velocity release, and equal-tick ordering. Actual WASM gate timing checks the same exact rational at 44.1, 48, and 96 kHz rather than using the floored legacy millisecond; legacy event timing is checked separately.

- End-to-end local tuning and timestamped event regression stores an authored sparse map/reference, explicitly imports one numerical controller lane into another selected target, and checks complete patch equality after offline draft/preset recovery. Authored target export remains byte-identical while the original file review is deliberately not persisted. No audio or device output is started. Exact prior-version cache migration and uninstrumented workload measurements are separate acceptance evidence.

- The strict bounded portable patch validator now lives in `signalweft-patch-format`, a shared offline library depending only on the existing DSP, serde, and serde_json. The patch service re-exports the unchanged validation contract. Native clients can use the same format without bringing in the server, SQLite, ConnectRPC, or networking.

- Shared validation now returns an immutable typed patch view from a single bounded parse, while preserving the old metadata-only API. It exposes authored IDs, coordinates, module numeric codes, signed cables, presentation, control/transport/event metadata, and an explicit feature inventory. Unsupported-feature handling is a client capability decision, not silent field removal.

- Native topology preparation creates a detached DSP rack and a stable authored-to-runtime ID map, preserves coordinates and signed cable gains, enforces the client node cap, and requires an explicit capability list before preparation. Authored optional fields remain in the validated document for the client to apply or preserve; no assets are loaded during topology preparation.

- Stable authored scalar ID dispatch is now shared directly in `RenderPlan`; the browser ABI delegates to that exact match instead of maintaining a separate native table. Existing per-module finite bounds and target checks stay authoritative, while live smoothing remains a distinct API. Regression checks compare direct controls with shared dispatch and reject absent targets across the stable ID range.

## v0.480 integration

Exact local package, Swift/Kotlin host bridges, fixed CLAP C host, optional portable preparation tests, loopback patch service, and Rust cross-target checks on Windows x64/ARM64, Apple desktop ARM64, iOS device/simulator ARM64, and Android ARM64/x64 passed. These are not real native SDK or device tests. No audio devices were opened or release published.

### Distribution license screening

Use the exact target-specific package dependency inventories, then run `python3 scripts/license-review.py PATH/DEPENDENCIES.json ...` to flag unresolved or missing notice metadata. The conservative expression screen recognizes permissive alternatives, respects AND/OR grouping, and flags unknown expressions or exceptions for manual review. It is not a legal opinion and does not replace redistribution obligations, transitive notice checks, or separate dynamic-library/runtime review. Review missing notices before shipping, and document actual direct and transitive counts per artifact rather than claiming all Cargo.lock entries are linked.

Omarchy target-specific v0.490 local inventories: signalweft-desktop: 120 external (5 direct, 115 transitive), 8 flagged; signalweft-plugin: 1 external (1 direct, 0 transitive), 1 flagged; signalweft-wasm: 0 external (0 direct, 0 transitive), 0 flagged; signalweft-patch-service: 77 external (8 direct, 69 transitive), 3 flagged. Service is an optional local development component, not a release binary; linked system libraries need their own review.

### Pinned upstream notice supplements

Three registry archives omitted license files: dasp_sample 0.11.0, profiling 1.0.18, and spirv 0.4.0+sdk-1.4.341.0. Exact repository revisions were taken from each locked crate's .cargo_vcs_info.json, and upstream license text was obtained directly from those commits. The first two offer the MIT alternative; spirv supplies Apache-2.0. The package script verifies the exact source revision and recorded SHA-256 for every supplemental notice, including provenance. The nine specific historical slash-spelled MIT/Apache alternatives (alsa, downcast-rs, khronos-egl, rustc-hash, scoped-tls, clap-sys, fallible-iterator, fallible-streaming-iterator, fnv) carry both original license texts and are screened only for those exact releases, not by general slash parsing. This is conservative source inventory screening, not legal advice or full system-library redistribution clearance.

The web build also copies the exact root MIT LICENSE before the offline asset digest is produced and provides an app-relative link. The shipped first-party license is distinct from the native Cargo notice inventory; a distribution test compares exact bytes and checks the offline manifest/link.

Omarchy target-specific v0.491 local inventories: signalweft-desktop: 120 external (5 direct, 115 transitive), 0 flagged; signalweft-plugin: 1 external (1 direct, 0 transitive), 0 flagged; signalweft-wasm: 0 external (0 direct, 0 transitive), 0 flagged; signalweft-patch-service: 77 external (8 direct, 69 transitive), 0 flagged. Service is an optional local development component, not a release binary; linked system libraries need their own review.

A disposable browser regression injects a quota write refusal after two valid draft revisions, checks that both persisted bytes remain identical, rejects an unsupported document version without replacing the current rack, and verifies reload returns to the last valid saved revision. It does not modify user storage.

The loopback-only service acceptance retains exact authored scale/reference/map and rational controller timestamp fields across SQLite restart, rejects invalid denominator, stale writes, and read-only mutation, and verifies no unintended revision. This fixture contains only numeric controller data and never opens a device.

Catalog consistency tests now validate every named control panel against the actual Rust/WASM catalog, unique module identities and per-module control IDs, meaningful bounds, and descriptor defaults. Existing tests separately exercise authored minimum/maximum values through the engine.

The loopback-only test harness hosts an independent synthetic sibling application on the same origin with its own cache and draft key. Disposable browser tests verify both service workers and drafts survive app activation and offline navigation, without touching an existing browser profile. This demonstrates sibling namespace coexistence, not isolation against arbitrary same-origin JavaScript.
