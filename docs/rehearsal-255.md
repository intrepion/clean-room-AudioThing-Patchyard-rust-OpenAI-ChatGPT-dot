# Private cross-platform rehearsal (v0.255)

No public release, deployment, tag, or PR. At commit `262c522` (v0.254 source) the following actual local checks passed before advancing the milestone.

| Candidate | Evidence | Remaining gate |
|---|---|---|
| Linux ARM64 desktop | 2,594,843-byte private archive; extracted checksum, ELF ABI, runtime libraries, and GL six-color offscreen readback passed | Physical audio/MIDI/window interaction, final download |
| Linux ARM64 CLAP | 543,464-byte library; 271,738-byte private archive, extracted ELF and official independent C host passed | Real DAW, other platforms, final download |
| Windows x64/ARM64, macOS ARM64 desktop | Cross-target Rust type checks passed on Omarchy; package-format self-tests passed | Native SDK link/package/signing, native UI/audio tests |
| Android ARM64/x64 | Rust archives 9,346,414 / 9,365,882 bytes, ABI symbols and hashes; three Kotlin device-free bridge smokes passed | Android SDK/NDK-linked APK, physical device |
| iOS ARM64 device/simulator | Rust archives 6,634,392 / 6,595,064 bytes, ABI symbols and hashes; three Swift device-free bridge smokes passed | Apple SDK app link, distribution/signing, physical device |
| Browser root and Pages path | Actual old v0.250 → v0.253 service-worker migration, preserved real old UI draft/preset, exact offline WASM | Final hosted download/deployment, broader device/browser matrix |

Native Linux x64 and Intel Mac Rust/desktop packages were not produced. No physical audio input/output, external MIDI, third-party DAW, simulator, or signed artifact was used. These results are private development evidence, not release parity.

Archive SHA-256 (local only): desktop `68166b7b49c66e97d15c2af524e167ec3d4f8ef2a36bcef89b784c1efd04411c`; CLAP `0406342a5e6f2f4477b1f1828038c2c77605a30966ee89dd752798f0d07f02de`.
