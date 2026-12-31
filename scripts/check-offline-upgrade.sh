#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
root="$PWD"
old="${1:-5675fde}"
old_version="$(git show "$old:Cargo.toml" | sed -n 's/^version = "\(0\.[0-9]*\.0\)"$/\1/p' | head -1)"
new_version="$(sed -n 's/^version = "\(0\.[0-9]*\.0\)"$/\1/p' Cargo.toml | head -1)"
scratch="$(mktemp -d -t signalweft-upgrade-XXXXXXXX)"
trap 'rm -rf -- "$scratch"' EXIT
mkdir "$scratch/old"
git archive "$old" | tar -x -C "$scratch/old"
ln -s "$root/target" "$scratch/old/target"
ln -s "$root/web/node_modules" "$scratch/old/web/node_modules"
python3 - "$scratch/old/web/package-lock.json" "$root/web/package-lock.json" <<'PY'
import json,sys
def lock(path):
    data=json.load(open(path))
    data.pop("version",None)
    data["packages"][""].pop("version",None)
    return data
assert lock(sys.argv[1])==lock(sys.argv[2])
PY
for base in / /clean-room-AudioThing-Patchyard-rust-OpenAI-ChatGPT-dot/; do
  (cd "$scratch/old/web"; SIGNALWEFT_BASE="$base" npm run build)
  (cd "$root/web"; SIGNALWEFT_BASE="$base" npm run build)
  (cd "$root/web"; node check-offline-upgrade.mjs "$scratch/old/web/dist" "$root/web/dist" "$base" "$old_version" "$new_version")
done
