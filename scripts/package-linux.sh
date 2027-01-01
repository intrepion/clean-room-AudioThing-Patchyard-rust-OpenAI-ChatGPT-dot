#!/usr/bin/env bash
# Build and verify an isolated host Linux archive; never upload or publish.
set -euo pipefail
cd "$(dirname "$0")/.."
[[ "$(uname -s)" == Linux ]] || { echo 'Linux host required' >&2; exit 1; }
arch="$(uname -m)"
case "$arch" in aarch64|x86_64) ;; *) echo "Unsupported host architecture: $arch" >&2; exit 1;; esac
version="$(cargo metadata --locked --no-deps --format-version 1 | python3 -c 'import json,sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"]=="signalweft-desktop"))')"
target="$(cargo metadata --locked --no-deps --format-version 1 | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')"
name="signalweft-$version-linux-$arch"
out="$target/private-packages"
mkdir -p "$out"
work="$(mktemp -d "$out/.package.XXXXXXXX")"
trap 'rm -rf -- "$work"' EXIT
mkdir -p "$work/$name" "$work/extract"
CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}" cargo build --locked --release -p signalweft-desktop
install -m 755 "$target/release/signalweft-desktop" "$work/$name/signalweft-desktop"
install -m 644 LICENSE "$work/$name/LICENSE"
install -m 644 docs/desktop.md "$work/$name/README.md"
python3 scripts/dependency-notices.py --package signalweft-desktop --target "$arch-unknown-linux-gnu" --output "$work/$name/notices"
readelf -d "$work/$name/signalweft-desktop" | awk '/NEEDED/{print $NF}' > "$work/$name/RUNTIME.txt"
python3 scripts/artifact-manifest.py "$work/$name" desktop "$arch-unknown-linux-gnu" "$version"
(
 cd "$work/$name"
 find . -type f ! -name SHA256SUMS -print0 | sort -z | xargs -0 sha256sum > SHA256SUMS
)
tar --sort=name --mtime=@0 --owner=0 --group=0 --numeric-owner -C "$work" -cf - "$name" | gzip -n > "$work/$name.tar.gz"
tar -xzf "$work/$name.tar.gz" -C "$work/extract"
(
 cd "$work/extract/$name"
 sha256sum -c SHA256SUMS
 file signalweft-desktop
 if [[ "$arch" == aarch64 ]]; then readelf -h signalweft-desktop | grep -q 'AArch64'; else readelf -h signalweft-desktop | grep -q 'X86-64'; fi
 if ldd ./signalweft-desktop | grep -q 'not found'; then echo 'Missing runtime library' >&2; exit 1; fi
 WGPU_BACKEND="${WGPU_BACKEND:-gl}" timeout 25 ./signalweft-desktop --verify-render
)
mv "$work/$name.tar.gz" "$out/$name.tar.gz"
(cd "$out"; sha256sum "$name.tar.gz" > "$name.tar.gz.sha256"; sha256sum -c "$name.tar.gz.sha256")
python3 scripts/verify-linux-archive.py "$out/$name.tar.gz"
printf 'Private package: %s bytes, %s\n' "$(stat -c%s "$out/$name.tar.gz")" "$arch"
