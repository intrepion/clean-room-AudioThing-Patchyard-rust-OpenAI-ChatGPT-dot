#!/usr/bin/env bash
# Rust archives only; Android NDK and SDK links are separate acceptance gates.
set -euo pipefail
cd "$(dirname "$0")/.."
target="$(cargo metadata --locked --no-deps --format-version 1 | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')"
nm="${NM:-$(command -v llvm-nm || command -v nm)}"
for triple in aarch64-linux-android x86_64-linux-android; do
    cargo check --locked --target "$triple" -p signalweft-mobile
    cargo rustc --locked --release --target "$triple" -p signalweft-mobile --lib --crate-type staticlib
    archive="$target/$triple/release/libsignalweft_mobile.a"
    "$nm" -g "$archive" > "$target/$triple/release/signalweft-symbols.txt" 2>/dev/null || true
    grep -Eq ' T sw_create$' "$target/$triple/release/signalweft-symbols.txt"
    grep -Eq ' T sw_render_interleaved$' "$target/$triple/release/signalweft-symbols.txt"
    file "$archive"
done
