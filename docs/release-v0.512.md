# Signalweft v0.512 preview release notes

Signalweft is an independently designed, offline-first modular rack. This first consolidated release is a preview, not a claim of full parity with a commercial product.

## What is included

- Browser: 168 Rust/WASM modules, visual routing, signed and stereo cables, patch persistence, searchable presets, macro automation, exact authored MIDI timing, local tuning and sample workflows, and numerical signal inspection.
- Native desktop: raw-wgpu editor, keyboard navigation, bounded portable patch support, explicit save/reload, undo/redo, and opt-in audio and MIDI. Native portable patch support is intentionally narrower than the web app.
- Fixed stereo CLAP effect: separate explicitly bounded first-party processing path, verified parameter state and optional local patch conversion. Not a general graph plug-in or third-party plug-in host.
- Optional local Axum/ConnectRPC service: authenticated loopback storage and revision-aware local-first workflow. Hosting is not required for offline browser use.
- Swift and Kotlin mobile source candidates with shared Rust logic, local review, and explicit playback lifecycle.

## Distribution scope

The deployable web application and exact verified Linux desktop/CLAP archives are the initial release candidates. Architecture-specific assets are listed only after independently checking the actual archive, native target, clean source commit, checksums, and required local smoke tests. Linux ARM64 uses the tested Omarchy package flow; Linux x64 requires its hosted native candidate job. Windows/macOS/mobile cross-target Rust and host-level checks are not installable release or physical device verification. No signing, App Store/Play Store distribution, or DAW hardware claims are made.

## Verification and limitations

All media is explicitly supplied locally by a user with permission to use it. The included diagnostics are original numerical fixtures, not musical works or recordings. Audio starts silent; devices and playback require explicit user action. Ordinary patch files contain no WAV bytes. A separately exported local bundle can preserve user-supplied media. See the desktop, mobile, plug-in, coverage, and benchmark guides for supported subset, exact receipts, and limitations.

The final verified PR head, merge tree, Pages deployment, and actual release artifact hashes are reported separately at release time; no preview artifact is advertised as shipped.
