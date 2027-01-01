# Native mobile candidates

The shared Rust engine owns synthesis, rack validation, and sample-clock rendering. Native shells use Swift/Metal/AVAudioEngine (iOS) and Kotlin/Canvas/AudioTrack (Android). Both start silent, require explicit output activation, stop for structural changes or backgrounding, and have no microphone permission. No WebView, copied presets, recordings, or third-party UI framework.

## Verified without a phone

On an existing Linux development machine with Rust targets, Swift, Kotlin, a C compiler, a JDK, and LLVM tools:

```sh
scripts/check-swift-bridge.sh
scripts/check-kotlin-bridge.sh
scripts/build-ios-archives.sh
scripts/build-android-archives.sh
python3 scripts/verify-mobile-archives.py
```

These check the shared engine, native bridge, fake output lifecycle, geometry, transactional edits, and actual Rust static libraries for iOS device/simulator ARM64 and Android ARM64/x64. They do **not** establish Android or iOS SDK linking, real-time device latency, touch rendering, audio output, or distribution readiness.

## Android candidate

Use an existing Android SDK (API 37 and Build Tools 36.0.0), official NDK compatible with the host, Gradle 9.6 or newer compatible stable release, and JDK 17 or newer supported by that Gradle. The project pins AGP 9.5.3 (built-in Kotlin); see the [official compatibility table](https://developer.android.com/build/releases/agp-9-5-0-release-notes). Set `ANDROID_NDK_HOME` and `ANDROID_NDK_HOST_TAG` to the existing NDK and host toolchain directory. No tools are downloaded by the JNI script.

```sh
scripts/build-android-jni.sh
gradle -p mobile/android assembleRelease
```

The release APK is unsigned; do not publish or install it automatically. Verify the APK includes exactly the expected two native architectures, confirm the native library is linked for the correct ABI, and test in an explicitly approved emulator/device session. The platform output adapter requests low-latency mode (a hint, not a hardware guarantee), uses preallocated stereo float PCM blocks, handles short nonblocking writes, and stops on focus loss, route loss/change, or a changed track sample rate. A gain notification never resumes a stopped session. Each new explicit start gets an independent interruption latch and a newly configured output graph. See the [AudioTrack API](https://developer.android.com/reference/android/media/AudioTrack).

## iOS candidate

On a Mac with an existing Xcode iOS simulator SDK and ARM64 Rust targets:

```sh
scripts/build-ios-app.sh
```

The iOS controller stops and invalidates the active lease on interruption begin, route change, media-services reset, or audio-engine configuration change. Interruption end does not resume; explicit activation creates a fresh AVAudioEngine and uses the new sample rate. Session-generation checks ignore delayed notifications from retired sessions. This prepares a local ad-hoc signed simulator bundle only, without launching a simulator or using distribution credentials. Apple device signing, App Store distribution, actual native UI, and real device performance are separate gates.

## Acceptance before a release

- Explicit start, monitor gain, safe silence, route/focus interruption, and background stop.
- Touch and accessible non-gesture selection, connection, drag, removal, and rejected-cycle feedback; actual edited stereo output.
- Inspect architecture, manifest, signing status, checksums, and archive sizes. Verify exact final downloaded packages separately.
- No physical output, input, MIDI, external recordings, simulator launch, or signing service without appropriate authorization.

The shared mobile C ABI supports a separate immutable local portable patch review handle. It accepts only explicitly caller-supplied UTF-8 bytes up to 512 KiB, validates the same shared format, and exposes authored IDs, coordinates, exact controls, signed cable gain, and feature counts. The review object never starts playback, changes an engine, reads an attachment, or opens a network connection. Invalid inputs and indices have explicit null/sentinel outcomes.

A stopped mobile engine can explicitly import a supported reviewed portable patch (six-module mobile scene cap), preparing the shared graph, controls, tuning, bypass, and exact events before atomic replacement. Failed review/import leaves the prior engine unchanged; monitor is muted on success. The imported playback state is read-only until an explicit clear, so legacy structural methods cannot silently discard imported fields. A stopped local export returns canonical UTF-8 bytes; legacy graph/frequency state migrates into a deterministic portable topology without opening devices or files.

Swift wraps the independent portable review and stopped import/export APIs as typed local data. The file-review path accepts only an explicitly selected regular local file with a bounded read, never a remote URL. The host smoke test writes its own numerical fixture in a disposable directory, reviews it without playback, imports it atomically, and checks identical canonical export and read-only imported state. It does not claim iOS SDK or physical device verification.

Kotlin and JNI now expose the same independent bounded local portable review and stopped import/export. Explicit local-file review reads only a selected regular file with a 512 KiB cap; callers can also supply bytes from a platform file picker. The generated host fixture verifies typed review, identical portable bytes, and read-only imported state, without opening an Android audio device or claiming device/SDK verification.
