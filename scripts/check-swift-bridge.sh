#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --locked -p signalweft-mobile
target="$(cargo metadata --locked --no-deps --format-version 1 | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')"
scratch="$(mktemp -d)"; trap 'rm -rf -- "$scratch"' EXIT
swiftc -I mobile/ios/CSignalweft -L "$target/debug" -lsignalweft_mobile mobile/ios/Sources/RackEngine.swift mobile/ios/Tests/BridgeSmoke.swift -o "$scratch/smoke"
LD_LIBRARY_PATH="$target/debug:${LD_LIBRARY_PATH:-}" DYLD_LIBRARY_PATH="$target/debug:${DYLD_LIBRARY_PATH:-}" "$scratch/smoke"

swiftc -I mobile/ios/CSignalweft -L "$target/debug" -lsignalweft_mobile mobile/ios/Sources/RackEngine.swift mobile/ios/Sources/PlaybackController.swift mobile/ios/Sources/IOSAudioDriver.swift mobile/ios/Tests/PlaybackSmoke.swift -o "$scratch/playback"
LD_LIBRARY_PATH="$target/debug:${LD_LIBRARY_PATH:-}" DYLD_LIBRARY_PATH="$target/debug:${DYLD_LIBRARY_PATH:-}" "$scratch/playback"
swiftc -I mobile/ios/CSignalweft -L "$target/debug" -lsignalweft_mobile mobile/ios/Sources/RackEngine.swift mobile/ios/Sources/RackScene.swift mobile/ios/Sources/MetalRackView.swift mobile/ios/Tests/SceneSmoke.swift -o "$scratch/scene"
LD_LIBRARY_PATH="$target/debug:${LD_LIBRARY_PATH:-}" DYLD_LIBRARY_PATH="$target/debug:${DYLD_LIBRARY_PATH:-}" "$scratch/scene"
