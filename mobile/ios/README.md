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

The playback controller owns a single active render lease and is silent until
an explicit start. On iOS, the AVAudioEngine source node uses the current
AVAudioSession output sample rate and renders into two supplied float buffers.
Interruptions, route changes, media-services reset, and explicit stop end
playback; no automatic restart or microphone input. The host smoke exercises
the same lifecycle with an injected synthetic output driver, not an iOS
hardware or simulator claim.

The iOS screen uses MetalKit for rack cards, socket geometry, and cables with
accessible SwiftUI labels and transport controls. The Swift geometry test
verifies the exact vertex layout used by Metal; no Apple GPU render or app
build is claimed on Linux. The renderer redraws on updates, not continuously.

Touch editing supports a six-module initial viewport, press/drag or accessible
direction buttons, named catalog and module selection menus, all numbered
input/output sockets, deletion, and disconnection. Each structural edit
validates a detached candidate against Rust before replacing the scene. The
next explicit audio start builds the actual edited graph, and all structural
edits stop active playback. Host tests exercise the scene transactions and
shared graph, not physical iPhone touch or VoiceOver hardware.
