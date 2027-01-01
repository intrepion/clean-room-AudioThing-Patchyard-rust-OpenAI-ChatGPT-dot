#!/usr/bin/env bash
# Package only our own optional CLAP library, and verify the exact extracted binary.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${CLAP_SPEC_DIR:?Set CLAP_SPEC_DIR to pinned official CLAP source}"
[[ "$(git -C "$CLAP_SPEC_DIR" rev-parse HEAD)" == e0657772aac32bb40ab383d9bc2e342ee77aab6a ]]
git -C "$CLAP_SPEC_DIR" diff --quiet HEAD -- include/clap
[[ "$(uname -s)" == Linux ]]
arch="$(uname -m)"
case "$arch" in aarch64|x86_64) ;; *) exit 1;; esac
cargo build --locked --release -p signalweft-plugin --features clap
target="$(cargo metadata --locked --no-deps --format-version 1 | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')"
version="$(cargo metadata --locked --no-deps --format-version 1 | python3 -c 'import json,sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"]=="signalweft-plugin"))')"
name="signalweft-clap-$version-linux-$arch"
out="$target/private-packages"; mkdir -p "$out"
work="$(mktemp -d "$out/.clap-package.XXXXXXXX")"; trap 'rm -rf -- "$work"' EXIT
mkdir -p "$work/$name/licenses" "$work/extract"
install -m 755 "$target/release/libsignalweft_plugin.so" "$work/$name/Signalweft.clap"
install -m 644 LICENSE "$work/$name/LICENSE"
install -m 644 docs/plugin-contract.md "$work/$name/README.md"
install -m 644 licenses/clap-sys/* "$work/$name/licenses/"
python3 scripts/dependency-notices.py --package signalweft-plugin --target "$arch-unknown-linux-gnu" --features clap --output "$work/$name/notices"
readelf -d "$work/$name/Signalweft.clap" | awk '/NEEDED/{print $NF}' > "$work/$name/RUNTIME.txt"
python3 scripts/artifact-manifest.py "$work/$name" clap "$arch-unknown-linux-gnu" "$version"
(cd "$work/$name"; find . -type f ! -name SHA256SUMS -print0 | sort -z | xargs -0 sha256sum > SHA256SUMS)
tar --sort=name --mtime=@0 --owner=0 --group=0 --numeric-owner -C "$work" -cf - "$name" | gzip -n > "$work/$name.tar.gz"
tar -xzf "$work/$name.tar.gz" -C "$work/extract"
(cd "$work/extract/$name"; sha256sum -c SHA256SUMS)
binary="$work/extract/$name/Signalweft.clap"
if [[ "$arch" == aarch64 ]]; then readelf -h "$binary" | grep -q 'AArch64'; else readelf -h "$binary" | grep -q 'X86-64'; fi
readelf -h "$binary" | grep -q 'DYN'
cc -std=c11 -Wall -Wextra -Werror -I "$CLAP_SPEC_DIR/include" crates/plugin/tests/abi_smoke.c -ldl -lm -o "$work/abi-smoke"
"$work/abi-smoke" "$binary"
: "${CLAP_VALIDATOR_SOURCE:?Pinned independent validator source required for exact package}"
scripts/check-clap-validator.sh --exact-self-built "$binary"
(cd "$work/extract/$name"; sha256sum -c SHA256SUMS)
mv "$work/$name.tar.gz" "$out/$name.tar.gz"
(cd "$out"; sha256sum "$name.tar.gz" > "$name.tar.gz.sha256";sha256sum -c "$name.tar.gz.sha256")
python3 scripts/verify-linux-archive.py "$out/$name.tar.gz"
printf 'Private CLAP candidate: %s binary bytes, %s archive bytes\n' "$(stat -c%s "$binary")" "$(stat -c%s "$out/$name.tar.gz")"
