#!/usr/bin/env bash
# Independent upstream validator; only the self-built first-party effect.
# Set CLAP_VALIDATOR_SOURCE to the pinned, clean official 0.4.1 source checkout.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${CLAP_VALIDATOR_SOURCE:?Set CLAP_VALIDATOR_SOURCE to the pinned official validator source}"
src="$(realpath "$CLAP_VALIDATOR_SOURCE")"
[[ "$(git -C "$src" rev-parse HEAD)" == 152b9823e992d782c5c1fd33bca0295478b919aa ]]
[[ -z "$(git -C "$src" status --porcelain)" ]]
grep -q 'license = "MIT"' "$src/Cargo.toml"
(cd "$src"; CARGO_TARGET_DIR="$src/target" cargo build --locked --release -p clap-validator)
validator="$src/target/release/clap-validator"
"$validator" --version
cargo build --locked --release -p signalweft-plugin --features clap
target="$(cargo metadata --locked --no-deps --format-version 1 | python3 -c 'import json,sys;print(json.load(sys.stdin)["target_directory"])')"
work="$(mktemp -d "${TMPDIR:-/tmp}/signalweft-validator.XXXXXXXX")"
mkdir -p "$work/home" "$work/cache" "$work/config" "$work/data" "$work/tmp"
printf '[test]\n' > "$work/allow-all.toml"
candidate="$target/release/libsignalweft_plugin.so"
if [[ "$#" != 0 ]];then
    [[ "$#" == 2 && "$1" == --exact-self-built && -f "$2" && ! -L "$2" ]]
    cmp -- "$candidate" "$2" # only exact independently built first-party bytes may load
    candidate="$2"
fi
install -m 755 "$candidate" "$work/Signalweft.clap"
cmp -- "$candidate" "$work/Signalweft.clap"
sha256sum "$work/Signalweft.clap" > "$work/plugin.sha256"
printf 'Private report directory: %s\n' "$work"
status=0
(cd "$work"; env HOME="$work/home" XDG_CONFIG_HOME="$work/config" XDG_CACHE_HOME="$work/cache" XDG_DATA_HOME="$work/data" TMPDIR="$work/tmp" CLAP_PATH= CLAP_VALIDATOR_CONFIG="$work/allow-all.toml" timeout 300 "$validator" validate --jobs 1 --json "$work/Signalweft.clap" > "$work/report.json" 2> "$work/validator.log") || status=$?
sha256sum -c "$work/plugin.sha256"
python3 - "$work/report.json" <<'PY'
import collections,json,sys
results=json.load(open(sys.argv[1]))["results"]
assert results
tally=collections.Counter(x["status"]["code"] for x in results)
print("Independent CLAP validator:",dict(tally))
for x in results:
    if x["status"]["code"]!="success":
        print(x["status"]["code"],next(iter(x["test"].values()))["test"],x["status"].get("details"))
assert tally["success"]>0 and not tally["failed"] and not tally["crashed"]
assert sum(tally[k] for k in ("success","skipped","warning"))==len(results)
PY
exit "$status"
