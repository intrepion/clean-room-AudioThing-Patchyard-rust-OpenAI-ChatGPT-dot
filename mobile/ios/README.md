# Signalweft native iOS candidate

`RackEngine.swift` calls a narrow C ABI backed by the same Rust graph used on
desktop and web. It supports a silent-default engine, independent handles,
catalog discovery, transactional graph edits, and planar/interleaved stereo
rendering into caller-owned buffers. Graph edits and destruction require
stopped playback; only the monitor mailbox can overlap one render callback.
No framework opens an audio device in the bridge.

Run `scripts/check-swift-bridge.sh` for a Linux/macOS Swift-to-Rust smoke test.
Run `scripts/build-ios-archives.sh` with the two Rust iOS targets installed to
build the ARM64 device and simulator static libraries. The archives do not
establish Apple SDK or actual app link success. Only an Xcode build and
simulator/device smoke can establish those separately.
