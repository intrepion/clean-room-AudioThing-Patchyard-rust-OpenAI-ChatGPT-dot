#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
: "${JAVA_HOME:?Set JAVA_HOME to an installed JDK}"
cargo build --locked -p signalweft-mobile
target="$(cargo metadata --locked --no-deps --format-version 1 | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')"
scratch="$(mktemp -d)"; trap 'rm -rf -- "$scratch"' EXIT
cc -std=c11 -Wall -Wextra -Werror -fPIC -shared \
  -I "$JAVA_HOME/include" -I "$JAVA_HOME/include/linux" -I mobile/ios/CSignalweft \
  mobile/android/native/bridge.c -L "$target/debug" -lsignalweft_mobile -o "$scratch/libsignalweft_jni.so"
kotlinc mobile/android/src/main/kotlin/com/intrepion/signalweft/RackEngine.kt mobile/android/test/BridgeSmoke.kt -include-runtime -d "$scratch/smoke.jar"
LD_LIBRARY_PATH="$target/debug:${LD_LIBRARY_PATH:-}" java --enable-native-access=ALL-UNNAMED -Djava.library.path="$scratch" -jar "$scratch/smoke.jar"
kotlinc mobile/android/src/main/kotlin/com/intrepion/signalweft/RackEngine.kt mobile/android/src/main/kotlin/com/intrepion/signalweft/PlaybackController.kt mobile/android/test/PlaybackSmoke.kt -include-runtime -d "$scratch/playback.jar"
LD_LIBRARY_PATH="$target/debug:${LD_LIBRARY_PATH:-}" java --enable-native-access=ALL-UNNAMED -Djava.library.path="$scratch" -jar "$scratch/playback.jar"
kotlinc mobile/android/src/main/kotlin/com/intrepion/signalweft/RackEngine.kt mobile/android/src/main/kotlin/com/intrepion/signalweft/RackScene.kt mobile/android/test/SceneSmoke.kt -include-runtime -d "$scratch/scene.jar"
LD_LIBRARY_PATH="$target/debug:${LD_LIBRARY_PATH:-}" java --enable-native-access=ALL-UNNAMED -Djava.library.path="$scratch" -jar "$scratch/scene.jar"
