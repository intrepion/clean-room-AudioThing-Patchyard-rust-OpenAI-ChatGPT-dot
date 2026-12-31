# Internal v0.128 acceptance

This is an internal development boundary, not a release or a pull request. At the time of this checkpoint, the first consolidated PR was planned for v0.1024; the owner subsequently changed the target to v0.512. The foundation has a shared 57-module deterministic DSP graph, native raw-wgpu desktop candidate, Astro/WASM worklet and offline patch library, an optional local versioned patch service, a first-party CLAP candidate, and native mobile bridges and editor candidates. No protected reference implementation, music, presets, branding, or recordings were used.

## Verification matrix

The v0.127 integrated rehearsal ran `scripts/check-integrated.sh` on Omarchy ARM64: stable workspace tests and optional CLAP tests, compiler-matched LLVM DSP coverage, 10 targeted semantic mutants, independent C ABI smoke, actual loopback SQLite restart and permissions, Swift and Kotlin host checks, four mobile Rust archive checks, Windows x64/ARM64 and macOS ARM64 installed target type-checks, package self-tests, and actual muted Chromium browser checks for both URL layouts. The v0.126 private Linux packages had exact archive checksum/architecture and offscreen renderer/independent C host verification; release-build DSP timings, package sizes, and resource measurements are in [benchmarks](benchmarks.md).

At v0.128 the code remains functionally unchanged from that integration rehearsal. The checkpoint adds a sequential roadmap/version consistency check and reruns the stable, browser, and private Linux package gates for this version. Evidence is local only. Native Apple/Android SDK packaging, real audio/MIDI devices, actual DAWs, assistive technology, and signed final downloads remain unverified and must not be counted as release passes.

## Next

v0.129 begins band-limited triangle frequency sweep and alias regression, followed by independently designed oscillator, wavetable, modulation, and DSP refinements. Follow the [roadmap](roadmap.md) and keep every milestone separately testable. No PR, release, deployment, or public package is made at this checkpoint.

### Exact v0.128 local package and performance evidence

- Linux ARM64 desktop archive: 2,533,894 bytes; checksum, architecture, dependencies, and six-color offscreen GL readback passed.
- Linux ARM64 optional CLAP: 463,592-byte library, 227,824-byte archive; extracted binary passed the independent C host.
- One exact-version release timing confirmation: 14-node 128-frame p99 53.917 µs, and 256-node 1,012-edge p99 666.501 µs. The multi-run v0.126 baseline remains the comparison reference. Neither is a physical real-time device guarantee.
- 165 stable workspace tests passed. The integrated v0.127 rehearsal established 97.11% source-file line coverage, 80.34% branch coverage (including embedded unit-test bodies), and 10/10 focused semantic mutants killed.
- Archive SHA-256: desktop `e39fe3fd3781090f6edbed0116146198172f15fda63cda9e746f55bda51f537d`; CLAP `26465b2bb5a6c00508c3346e5eb592428ef7e939609e256ee0c4a815e1cbf945`. These are private host candidates, not published downloads.
- 33 Node tests and 38 muted Chromium browser tests passed on each root and Pages-style path. Rust lint/format and npm audit passed. The full v0.127 RustSec audit passed on the same dependency versions.
