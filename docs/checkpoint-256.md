# Internal v0.256 acceptance

This was an internal checkpoint, not a published release. The original target was v0.1024; the owner subsequently moved the first PR to v0.512, making this the halfway checkpoint. All 256 sequential milestone records and exact Rust/web version metadata passed the checkpoint verifier.

| Measure | v0.128 | v0.256 |
|---|---:|---:|
| Original graph module types | 57 | 109 |
| Stable Rust workspace tests | 165 | 334 |
| Node tests | 33 | 127 |
| Muted Chromium tests per root and Pages path | 38 | 74 |
| DSP source-file line coverage | 97.11% | 98.15% |
| DSP source-file branch coverage | 80.34% | 86.46% |
| Focused DSP semantic mutants killed | 10/10 | 38/38 |
| Private Linux ARM64 desktop archive | 2,533,894 B | 2,595,346 B |
| Private Linux ARM64 CLAP archive | 227,824 B | 271,733 B |

Coverage includes embedded test bodies. The v0.256 DSP tally is 13,343/13,594 lines and 2,357/2,726 branches. The 38/38 mutation result is from v0.255 with identical DSP implementation, tests, and mutation specification. Twelve editor coverage gates and 5/5 focused editor mutants passed. Both dependency audits, workspace and optional CLAP Clippy, formatting, 18 optional CLAP tests, and the exact-version independent CLAP C host passed.

The actual old v0.250 web app created a draft and preset, installed the new worker, and reopened offline at v0.256, preserving both raw draft slots, three nodes, three cables, preset replay, and exact new WASM hash on both URL scopes. The loopback patch-service checks verified authorization, CAS conflicts, SQLite restart, retained revisions, read-only permissions, and a 512 KiB exact portable transfer.

## Performance and private packages

Three serial 256-node/1,024-edge release runs at 128 frames and 500 blocks each:

- 44.1 kHz p99 421.083–428.250 µs; 96 kHz p99 404.416–412.625 µs. Both rates retain checksum `4b370ac211822e00`. This is a different workload from the v0.128 1,012-edge graph; these measurements are not directly comparable.
- Process CPU 0.386–0.397 s, wall 0.397–0.406 s, peak RSS 14,432 KiB, and zero render allocations/frees in the separate instrumented 16,384-frame allocator check at both sample rates (489 compile allocations, 209,328 tracked peak bytes, all tracked storage released).
- Exact v0.256 Linux ARM64 desktop archive: checksum, architecture, dependencies, and six-color offscreen GL readback passed. SHA-256 `9b7fa16a088255f25c9b11c942522b8e5f0f11955267daa3e8b7f7b54b63e7b7`.
- Exact v0.256 Linux ARM64 optional CLAP: 543,464-byte library; extracted independent C host and archive checksum passed. SHA-256 `3ce074a1d54aca02e81e383e1bc489e4ff08fe90e8fae96f48100e76658bbf7f`.

The functional source under crates, web/public, and scripts is unchanged from v0.254; see [rehearsal](rehearsal-255.md) for cross-target and mobile archive/bridge evidence. Native Apple/Android SDK links, real audio/MIDI devices, third-party DAWs or external plugin sandboxing, assistive technology, signed artifacts, and final public downloads remain unverified. No PR, deployment, release, or recording.

Next: independently designed stereo dynamics and modulation modules, starting with the linked downward expander.
