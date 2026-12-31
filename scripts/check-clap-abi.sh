#!/usr/bin/env bash
# Linux local smoke test only. Requires a pre-fetched, official CLAP 1.2.11 checkout.
# Never discovers or loads user-installed plugins.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${CLAP_SPEC_DIR:?Set CLAP_SPEC_DIR to the official CLAP source checkout}"
[[ "$(git -C "$CLAP_SPEC_DIR" rev-parse HEAD)" == e0657772aac32bb40ab383d9bc2e342ee77aab6a ]]
git -C "$CLAP_SPEC_DIR" diff --quiet HEAD -- include/clap
cargo build --locked --release -p signalweft-plugin --features clap
target="$(cargo metadata --locked --no-deps --format-version 1 | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')"
scratch="$(mktemp -d)"; trap 'rm -rf -- "$scratch"' EXIT
cc -std=c11 -Wall -Wextra -Werror -I "$CLAP_SPEC_DIR/include" crates/plugin/tests/abi_smoke.c -ldl -lm -o "$scratch/abi-smoke"
"$scratch/abi-smoke" "$target/release/libsignalweft_plugin.so"
