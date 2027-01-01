# Native plugin contract

## Decision

Use [CLAP](https://github.com/free-audio/clap) first. It is an open stable C ABI with an MIT-licensed specification, independent of a specific DAW. Review pinned upstream tags 1.2.10 (`195b42a004144fab0b3cf95e9c067187d15365b7`) and 1.2.11 (`e0657772aac32bb40ab383d9bc2e342ee77aab6a`). The selected stable Rust bindings, clap-sys 0.6.0 (MIT OR Apache-2.0, zero dependencies), match 1.2.10. The 1.2.11 changes to the core callback ABI are documentation-only, so advertise the binding's actual version. No vendor SDK, DAW, device, or third-party binary is loaded. VST3 and AU require separate license and packaging review.

## Initial effect

One always-stereo f32 input and one stereo output, no note ports, no device I/O, no latency, no tail, and no external access. The fixed shared Rust rack routes each input to its corresponding output. Gain parameter ID 1 starts at zero, is bounded to 0.2, and smooths over samples. The host supplies buffers; processing never captures or persists them. Test only independent mathematical fixtures. Future work adds rack persistence and editing, more parameters, and instrument variants.

## Lifecycle and safety

- Factory exposes immutable descriptor(s), independent instance data, and a fixed port arrangement. Host pointers remain borrowed for the documented lifetime.
- Initialization and activation precede processing. Activation allocates the plan at a validated sample rate and frame range. Start/stop cannot allocate, block, open devices, or perform I/O. Deactivation can retire an active or processing instance only after audio callbacks quiesce.
- Rendering validates frame count and stereo port shape before touching buffers. The adapter will allow only disjoint outputs and either disjoint inputs or exact matching in-place channels; partial overlap is rejected.
- One processing caller owns the mutable core; host parameter reads use an atomic bit mailbox rather than borrowing mutable render state. Invalid events never become graph edits. Unsupported extensions are absent, not dummy implementations.
- Reset clears fixed routing state and gain smoothing, without allocating; it preserves the parameter value. Full stateful graphs need their own real-time reset contract.
- No automatic discovery by loading libraries. Any future host scanning must inspect inert file metadata first, and external loading requires explicit user opt-in.

## Acceptance

Unit tests exercise invalid lifecycle transitions, bounds, route isolation, sample partition equivalence, reset, nonfinite input, gain ceiling, and host transport. The optional adapter will be checked from an independent C host against the official tagged headers, with silent synthetic buffers, no DAW install, and no device activity. Platform builds and actual host interoperability remain separate.

## Adapter verification

Build the optional library with `cargo build --locked --release -p signalweft-plugin --features clap`. Default builds do not enable the CLAP exports. The [upstream spec](https://github.com/free-audio/clap/tree/1.2.11) checkout is required for `scripts/check-clap-abi.sh`; its commit and header integrity are checked. The independent C host loads only the exact self-built Linux library, then verifies entry, factory, independent instances, stereo ports, gain metadata, sample-timed gain, silence, reset, in-place processing, malformed blocks, and reactivation. This does not establish actual DAW compatibility.

License notices for the optional bindings and CLAP spec are retained in `licenses/clap-sys/`.

## Host transport and automation

The callback consumes validated block-start and sample-timed CLAP transport events, and timed global gain changes in the same ordered list. A fixed 1,024-event scratch buffer is allocated with the instance, not during rendering. Malformed or unsorted recognized events and invalid initial transport reject the block before mutating parameters. Tempo 20–300 BPM, signed Q31 host beat seeks, play/stop, and bounded per-sample tempo ramps are supported. Negative host preroll pauses the nonnegative internal rack clock until a nonnegative host snapshot arrives. Time signatures, bar labels, loop metadata, and note-specific automation aren't yet used by the fixed stereo routing graph. Tests use independent constant signals only.

## Inert discovery

`cargo run --locked -p signalweft-plugin --bin inspect-clap -- DIRECTORY` accepts an explicit directory only. It examines at most 512 entries, reads at most 4 KiB from each eligible regular .clap file, rejects symlinks, skips nested bundles and files larger than 256 MiB, and reports recognizable 64-bit ELF, PE, and Mach-O headers. Universal Mach-O is explicitly unverified. A header match does not establish CLAP exports, integrity, license, compatibility, or authorization. This is a local convenience inspector, not a sandbox for a hostile mutable filesystem. It never searches standard plugin directories by default, launches processes, or opens a dynamic library.

## Opt-in first-party routing

The native host routing API defaults to no route and zero output. An explicit `OwnedStereo` request prepares the independently compiled effect on the control thread; gain still defaults to zero. A rejected replacement leaves the prior route unchanged, and disabling it retires the plan and silences the next callback. A discovery result cannot turn into a plugin load: external candidates are rejected by this initial host implementation. Independent routes, rate and block validation, gain, reset, revocation, and reactivation are tested with synthetic stereo inputs only. Third-party CLAP hosting and DAW integration remain future work.

## Parameter and session compatibility (v0.241–v0.244)

- The shared parameter descriptor is the source of truth for stable ID 1, name, bounds, zero default, automatable/requires-process flags, and finite values. Bounded locale-independent decimal/scientific text round trips preserve the underlying value rather than rounding to four decimal places.
- Optional host timeline snapshots retain signed seconds and beat/bar metadata, time signature, loop boundaries, and recording/preroll flags only when available. Invalid signatures or loop bounds reject the entire event list before mutation. The host remains authoritative: these are metadata, not an independently inferred song clock or loop sequencer. Recording flags do not cause the plugin to record anything.
- State is a fixed 20-byte little-endian `SWST` v1 envelope containing the authored gain and CRC-32 for accidental-corruption detection. No audio, timeline, or device state is saved. Short reads and writes are supported, while truncated, extended, malformed, and nonfinite state is rejected before changing values. CLAP load publishes a single atomic pending value with a host value rescan; the exclusive processor consumes it at the next valid lifecycle/flush/block boundary, preserving the current plan and its smoothing.
- The first-party route exposes explicit begin/preview/commit/cancel for manual gain gestures. Other gain writes and state loads cannot compete during a gesture. Cancellation restores its starting target, not an abrupt output sample; reset cancels, and replacement or disable retires the gesture. The 5 ms smoothing remains sample-clock based and partition independent. No plugin editor exists yet, so CLAP outgoing GUI gestures are not advertised or fabricated.

## Latency and fault containment (v0.245–v0.246)

The fixed first-party route reports zero sample latency through both its host contract and the CLAP latency extension. An independent prepared parallel-alignment utility delays the faster stereo path by the known difference (up to 16,384 frames), with preallocated rings, no callback allocation, and exact reset/block partition behavior. It does not claim arbitrary plugin latency discovery.

An invalid first-party host block latches a per-route fault and silences output until explicit reset/replacement, without affecting independent routes. An owned synthetic child test verifies process-exit isolation and bounded waiting. External plugin candidates are still rejected; this is not an OS sandbox, external plugin loader, or claim of security against hostile third-party code.

## Independent compatibility (v0.381)

The optional self-built Linux effect is tested using [CLAP validator 0.4.1](https://github.com/free-audio/clap-validator/releases/tag/0.4.1), MIT, pinned source commit `152b9823e992d782c5c1fd33bca0295478b919aa`. Run `CLAP_VALIDATOR_SOURCE=/path/to/clean/pinned/checkout scripts/check-clap-validator.sh`. It uses a locked source build, isolated local directories, one job, all tests enabled, separate validator processes, and an explicit path to our own plug-in only. No installed plug-in discovery, device access, or DAW integration is involved.

Initial validation exposed three failures: wide/fractional host sample rates and two transport tests. The fixed two-node stereo route now accepts finite rates from 1,000 to 768,000 Hz, including fractional values; its 5 ms gain smoothing uses the supplied rate, and its diagnostic clock derives its integer phase denominator directly from that rate. Arbitrary graph compilation retains its original 8–384 kHz integer range. Valid finite positive host tempos beyond the internal 20–300 BPM clock range no longer drop audio; the CLAP adapter clamps the diagnostic clock and its ramp without changing the fixed effect's sound. Malformed metadata still rejects the block before applying automation.

After correction, all 33 applicable independent validator tests passed. Eleven optional tests were skipped by the validator because preset discovery, f64 processing, note ports, or configurable/activatable audio ports are not advertised. No test was excluded and no real DAW or physical device was tested.

### Exact Linux CLAP package validation

The Linux archive builder includes the locked normal-edge dependency inventory and upstream notices alongside the existing CLAP specification and binding notices. It requires the clean pinned validator source in `CLAP_VALIDATOR_SOURCE`, independently extracts the archive, checks the binary architecture and all member checksums, then runs both the C host and validator against copies of the exact extracted first-party bytes. The validator rejects any candidate differing from the current self-built library. No other plug-ins, DAWs, audio devices, or MIDI devices are involved.
