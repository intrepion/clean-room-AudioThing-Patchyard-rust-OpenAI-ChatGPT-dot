#!/usr/bin/env bash
# Requires an existing official NDK for this build host. Never installs tools.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${ANDROID_NDK_HOME:?Set ANDROID_NDK_HOME to an installed Android NDK}"
: "${ANDROID_NDK_HOST_TAG:?Set ANDROID_NDK_HOST_TAG to its installed toolchain host directory}"
bin="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/$ANDROID_NDK_HOST_TAG/bin"
for cc in aarch64-linux-android26-clang x86_64-linux-android26-clang; do
    test -x "$bin/$cc"
    "$bin/$cc" --version >/dev/null
done
scripts/build-android-archives.sh
target="$(cargo metadata --locked --no-deps --format-version 1 | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')"
for entry in 'aarch64-linux-android arm64-v8a' 'x86_64-linux-android x86_64'; do
    read -r triple abi <<< "$entry"
    output="$target/android-jni/$abi"
    mkdir -p "$output"
    "$bin/${triple}26-clang" -std=c11 -Wall -Wextra -Werror -fPIC -shared \
        -I mobile/ios/CSignalweft mobile/android/native/bridge.c \
        "$target/$triple/release/libsignalweft_mobile.a" -ldl -llog -lm \
        -Wl,--no-undefined -Wl,-z,max-page-size=16384 -o "$output/libsignalweft_jni.so"
    "$bin/llvm-nm" -D --defined-only "$output/libsignalweft_jni.so" > "$output/exports.txt"
    grep -q 'Java_com_intrepion_signalweft_RackEngine_nativeRender' "$output/exports.txt"
    grep -q 'Java_com_intrepion_signalweft_RackEngine_00024Companion_nativeCount' "$output/exports.txt"
    file "$output/libsignalweft_jni.so"
done
