#!/usr/bin/env bash
# Rust-only cross-build; Apple SDK/Xcode link and device smoke are separate.
set -euo pipefail
cd "$(dirname "$0")/.."
target="$(cargo metadata --locked --no-deps --format-version 1 | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')"
for triple in aarch64-apple-ios aarch64-apple-ios-sim; do
 cargo check --locked --target "$triple" -p signalweft-mobile
 cargo rustc --locked --release --target "$triple" -p signalweft-mobile --lib --crate-type staticlib
 archive="$target/$triple/release/libsignalweft_mobile.a"
 "${NM:-$(command -v llvm-nm || command -v nm)}" -g "$archive" > "$target/$triple/release/signalweft-symbols.txt" 2>/dev/null || true
 grep -Eq ' T _sw_create$' "$target/$triple/release/signalweft-symbols.txt"
 grep -Eq ' T _sw_render_planar$' "$target/$triple/release/signalweft-symbols.txt"
 file "$archive"
done
