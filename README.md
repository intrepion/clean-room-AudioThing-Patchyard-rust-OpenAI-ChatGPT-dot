# Signalweft

An independently designed modular audio instrument and effects rack in Rust, inspired by the documented workflows of AudioThing Patchyard. Not affiliated with AudioThing. No proprietary source code, presets, artwork, or audio assets are used.

The first consolidated implementation is reviewed through v0.512. See the [preview release notes](docs/release-v0.512.md) for scope and limitations.

[Open Signalweft on GitHub Pages](https://intrepion.github.io/clean-room-AudioThing-Patchyard-rust-OpenAI-ChatGPT-dot/) (available once the checked main deployment succeeds).

## Development

- Rust 1.100.1, Node 26.15.1, Astro 7.5.5.
- `cargo test --locked --workspace` runs DSP, ABI, and native editor tests.
- In `web/`, run `npm ci && npm run build && npm test`; serve with `npx astro preview --host 127.0.0.1`.
- Run `npx playwright test` after installing the Playwright Chromium browser.

The browser now uses the shared Rust graph engine and searchable module library. The starter patch is a generic sine test signal; audio starts only on explicit input. The browser includes visual cabling, module controls, automation, local presets, offline operation, and measurement probes. The native raw-wgpu editor supports bounded patch import/save, keyboard-accessible controls, undo/redo, and explicit audio/MIDI opt-in. Browser and native feature sets differ: desktop and mobile refuse unsupported authored patch features rather than silently dropping them. Physical device, native SDK, and DAW acceptance remain separate from headless, host-bridge, and cross-target type checks. See [native desktop guide](docs/desktop.md) for controls, limitations, and private packaging. The native mobile candidates use Swift/Metal and Kotlin/Canvas with the shared Rust engine. See [mobile build guide](docs/mobile-builds.md) for verified bridge and archive checks, SDK requirements, and pending device checks. The optional CLAP stereo effect and explicit first-party host route are verified with an independent C host and synthetic signals; real DAW interoperability remains pending. See [plugin contract](docs/plugin-contract.md).

All builds start silent. Ordinary patch data contains no sample payloads. Explicit local bundles can preserve user-supplied WAVs; they are private files, not server uploads. No other plug-ins, DAWs, audio devices, or MIDI devices are opened automatically.

The optional [local patch service](docs/patch-service.md) supports authenticated versioned patch storage and non-destructive sync planning without requiring a server for offline use.

[Architecture](docs/architecture.md) · [512-milestone roadmap](docs/roadmap.md) · [Internal checkpoint 128](docs/checkpoint-128.md) · [DSP coverage](docs/coverage.md) · [Benchmarks](docs/benchmarks.md) · [Local WAV sample player](docs/sample-player.md)
