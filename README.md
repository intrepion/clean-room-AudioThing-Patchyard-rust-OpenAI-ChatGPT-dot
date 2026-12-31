# Signalweft

An independently designed modular audio instrument and effects rack in Rust, inspired by the documented workflows of AudioThing Patchyard. Not affiliated with AudioThing. No proprietary source code, presets, artwork, or audio assets are used.

Development is on a single milestone branch through v0.1024. The initial public-facing implementation will be reviewed in one pull request at that point.

## Development

- Rust 1.100.1, Node 26.15.1, Astro 7.5.5.
- `cargo test --locked --workspace` runs DSP and ABI tests.
- In `web/`, run `npm ci && npm run build && npm test`; serve with `npx astro preview --host 127.0.0.1`.
- Run `npx playwright test` after installing the Playwright Chromium browser.

The browser now uses the shared Rust graph engine and searchable module library. The starter patch is a generic sine test signal; audio starts only on explicit input. Interactive cabling, richer parameter panels, native audio devices, and DAW integration are still under development.

[Architecture](docs/architecture.md) · [1024-milestone roadmap](docs/roadmap.md)
