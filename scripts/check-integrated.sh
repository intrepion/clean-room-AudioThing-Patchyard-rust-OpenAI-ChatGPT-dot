#!/usr/bin/env bash
# Private host integration. No physical audio/MIDI, third-party plugin loading,
# system installs, publication, or cloud services.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${CLAP_SPEC_DIR:?Pinned official CLAP source checkout required}"
: "${SIGNALWEFT_CHROMIUM:?Set to an existing local Chromium executable}"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}" CARGO_PROFILE_DEV_DEBUG=0
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo clippy --locked -p signalweft-plugin --features clap --all-targets -- -D warnings
cargo test --locked --workspace
cargo run --locked --release -p signalweft-dsp --example wide_alloc
cargo test --locked -p signalweft-plugin --features clap
scripts/check-clap-abi.sh
cargo build --locked -p signalweft-patch-service
python3 scripts/check-patch-service.py
scripts/check-swift-bridge.sh
scripts/check-kotlin-bridge.sh
CARGO_BUILD_JOBS=2 scripts/build-ios-archives.sh
CARGO_BUILD_JOBS=2 scripts/build-android-archives.sh
python3 scripts/verify-mobile-archives.py
for triple in x86_64-pc-windows-msvc aarch64-pc-windows-msvc aarch64-apple-darwin; do
    CARGO_BUILD_JOBS=2 cargo check --locked --target "$triple" -p signalweft-desktop
done
python3 scripts/package-desktop.py --self-test
python3 scripts/dsp-coverage.py --toolchain nightly-2026-12-16 --branch --min-line 96.5 --min-branch 80
python3 scripts/dsp-mutations.py
cargo audit
(
    cd web
    npm run build
    npm test
    npm run test:editor-coverage
    npm run test:editor-mutations
    npx playwright test
    export SIGNALWEFT_BASE=/clean-room-AudioThing-Patchyard-rust-OpenAI-ChatGPT-dot/
    npm run build
    npx playwright test
    npm audit --audit-level=moderate
)
echo "Private integrated host checks complete; native SDK, real device, and release delivery gates remain separate."
