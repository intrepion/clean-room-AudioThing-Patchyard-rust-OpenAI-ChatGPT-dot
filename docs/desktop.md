# Native desktop preview

This private development candidate is not a public release.

The desktop executable uses Rust, winit, raw wgpu, CPAL, and midir. All
drawn rack controls and labels use the original GPU editor. The first
viewport is limited to 16 modules. Native editing is not yet at feature parity
with the browser (for example, native patch file persistence is not implemented).

## Controls

- Space explicitly enables/stops the output audio stream. Focus loss stops
  audio; device/route changes, invalidated configurations, queue failures, and other reported host errors stop the stream, display a specific reason, and require a conscious retry. A new start re-queries the default device, rebuilds at the newly negotiated sample rate, and never resumes input monitoring without a separate V action. The first reported fault wins; late notifications from retired sessions are ignored. Hosts that do not report changes cannot be guaranteed to detect every hotplug.
- B cycles the preferred audio buffer while stopped (host default, 64, 128, 256, 512, and 1,024 frames). Alternatively, pass `--audio-buffer FRAMES` (32–8,192). Known ranges clamp the preference; an unknown/incompatible reported range uses the host default. Input and output negotiate independently, and the live title reports actual callback frame ranges separately from the request. No device is reopened by changing the preference.
- M enables/stops MIDI only with a polyphonic voice bank in the current rack.
  P explicitly enumerates and cycles available MIDI inputs while stopped. M connects to the selected port. Use `--list-midi` to enumerate intentionally, and `--midi-port INDEX` to select the initial port from the CLI. After selection the in-session identity is pinned by backend ID and name, not list position. Disconnect/queue failure stops sound; M explicitly reconnects the same available identity, and missing/ambiguous inputs require P to select again. Transient backend IDs and hardware disconnect notification support vary. No device is opened by default.
- N explicitly opens the default audio input only with a Stereo audio input module, and only at the chosen output rate. Input monitoring begins muted. V explicitly toggles audibility; lower speaker volume and use headphones to avoid feedback. N, Space, focus loss, structural edits, or a device failure closes the input session; retry is never automatic. Graph recorder nodes are rejected for native input. Only bounded transient stereo frames are exchanged, with mono duplicated if needed, and no recording, file, or network access. An unavailable matching format or permission error is shown in the title.
- Brackets select a module in the catalog; A adds it. Click catalog rows to
  select them, click or Tab/Shift-Tab to select modules in either direction, Home/End to select first/last, drag or use arrows to move. F1 gives keyboard help in the title. Native keyboard navigation exposes selected module, input/output counts, and pending cable through textual window titles as well as visible feedback. The raw GPU editor does not yet expose a complete OS accessibility tree.
- Click an output then an input, or use C between selected modules to connect
  any ports: I cycles inputs, O cycles outputs, and X cancels the pending cable. L explicitly toggles matching stereo-pair connections for both pointer and keyboard (off by default). Matching pair links complete missing edges atomically; cross-channel links remain single cables. Focus loss cancels pointer and pending cable gestures.
  The highlighted socket and window title expose keyboard selection. Backspace disconnects one cable on the selected input;
  Delete removes the module. Structural edits stop audio.
- Escape closes. The GPU meter depicts pre-monitor peak, RMS, and clipping.

## Private Linux package

Build with `cargo build --locked --release -p signalweft-desktop`.
Run `scripts/package-linux.sh` from the repository to build and verify a
host-architecture private archive under `target/private-packages/`.
The script requires GNU tar, gzip, sha256sum, readelf, and ldd.

The archive includes the stripped binary, MIT license, this guide, a runtime
library list, and file hashes. The exact extracted executable is checked
with `--verify-render`, which renders the edited rack and clipping indicator
to an offscreen GPU texture and reads back its pixels; it opens no audio or
MIDI devices. Use `WGPU_BACKEND=gl` on a system whose Vulkan adapter is
unavailable.

Linux requires the system's graphics/display libraries, ALSA runtime, and
a working GPU driver. It is not a statically linked universal package.
Other architectures/OSes, actual audio/MIDI hardware, window interaction,
and third-party redistribution notices require separate verification before
a public release.

## Windows and macOS candidates

On a native Windows or macOS host, `python3 scripts/package-desktop.py`
builds an unsigned private ZIP and verifies its exact archive contents and
PE64/Mach-O architecture. `--verify-render` additionally runs the extracted
binary's headless GPU test; it never opens audio or MIDI hardware.
`--self-test` tests the format and archive logic without requiring either OS.
The workflow prepares candidates but does not publish them.

On Omarchy, the v0.104 candidate was type-checked using the installed
`x86_64-pc-windows-msvc`, `aarch64-pc-windows-msvc`, and
`aarch64-apple-darwin` Rust targets. Cross-target type-check success is not a
linked Windows/macOS executable, native GPU run, or hardware playback result.
The Intel Mac check remains in hosted CI; no hosted job or release was triggered
for this development checkpoint.

### Explicit offline patch inspection
Run `signalweft-desktop --inspect-patch PATH` with a local portable JSON patch. This exclusive CLI mode reads at most 512 KiB from the specified regular file, applies the shared strict validator, and reports topology, authored feature inventory, and bounded default-control resources at 48 kHz. It does not open a window, audio/MIDI device, external attachment, or network connection. An inventory is not a claim of full native authoring support.

`signalweft-desktop --verify-patch PATH RATE` additionally compiles a supported topology-only patch at an explicit sample rate (8,000–384,000 Hz), compares 4,096 deterministic in-memory frames in block and individual-frame modes, and reports a numerical checksum and bounded resource count. Unsupported authored fields or excess native node count reject before execution. It opens no devices and does not save a recording.

`--open-patch PATH` explicitly loads a supported topology-only patch into the native editor before window initialization. The 16-module editor cap remains. Large authored coordinates fit into the visible workspace without rewriting the original coordinates or authored identities; edits update the portable model, and removed IDs are not reused. Unsupported fields, malformed files, and invalid graphs reject before opening; audio and MIDI remain off.

`--save-patch INPUT NEW_OUTPUT` performs an explicit headless topology roundtrip without starting devices. With `--open-patch INPUT --output-patch NEW_OUTPUT`, S saves the current stopped native topology to the selected new path. Complete data is staged in the same directory and linked atomically; an existing output is never overwritten, and a filesystem without this capability rejects the save. No hidden autosave or network action occurs. Direct no-overwrite saving requires a local filesystem that supports same-directory hard links; if unsupported, save to a supported volume, then copy the complete portable JSON file yourself to the intended volume. A failed publish does not overwrite a file created after staging.

Native patch preparation now also preserves validated authored frequency and scalar controls. The shared Rust dispatcher applies them in the same numeric order as WASM at the actual negotiated sample rate, including local verification and buffering inspection. Controls are re-exported with their original authored node IDs; unsupported fields still reject explicitly.

Native patch preparation also preserves the local authored scale and sparse keyboard map where available, after applying numeric reference controls, using the same stopped shared Rust tuning engine as WASM. Unmapped keys never trigger a fallback pitch. The canonical export retains the caller's scale/map text, with no external files or playback triggered by loading.

Native offline patch open, save, verification, and explicit playback preparation now preserve the authored transport timeline and MIDI events. Shared integer-rational timing schedules exact imported events at the actual device sample rate and retains original authored IDs and event ordering. Removing a target removes its scheduled events; no unrelated routes are changed. Loading never opens devices or starts playback.

Native supported authored patches retain bypass state, signed cable gain, and optional cable color/label metadata through import, graph preparation, and export. Presentation is keyed by the exact cable identity; disconnecting a cable or removing a node drops only that cable's metadata. The DSP bypass matches browser preparation, and cable presentation does not affect audio.

Native macro/automation playback currently supports the verified browser-compatible subset (basic oscillator frequency/pulse width, gain, constant, VCA, and stereo width), with exact curve/inversion/slider quantization and ordered frame scheduling. Prepared events are bounded, checked on a detached plan, and consume no allocation during rendering. Other macro targets reject explicitly rather than silently losing behavior. Macro values/mappings and automation points roundtrip; deleting a target prunes its mappings. No player or device is started by patch import.

The native portable acceptance fixture verifies canonical save/reopen byte equality, exact event and automation state, original tuning and signed cable presentation, and deterministic numerical replay across 44.1, 48, and 96 kHz. Unsupported attachment references and subrack groups are reported and rejected before a native edit or save can silently discard them. File inspection now tests actual supported preparation at 48 kHz rather than assuming support from feature names alone.

Run `scripts/check-native-patch.sh` serially on Linux to verify the exact extracted private package. It generates a numerical browser-authored fixture, performs explicit native inspect/verify/save without opening devices, checks non-overwrite and byte-identical canonical reopening, compares replay receipts at three rates, reopens the native artifact with the matching WASM codec, and reports the actual binary size. Other native targets require their own build/type-check evidence.

The native selected-module control readout shows an explicit supported parameter, authored value, and browser-matched default when absent. U cycles supported controls with a visible keyboard-readable status. Unsupported controls remain preserved in the patch but are not misleadingly presented as editable. This readout alone does not modify playback or the patch.

While stopped, U selects a supported control, +/− changes it by the documented step, and 0 resets to the default. Changes validate a detached full plan before replacing authored scalar state; rejected or macro-owned controls stay untouched. The equal-divisions slider cannot misleadingly override an explicitly authored scale. Rebuilding the patch never starts audio automatically.

Ctrl/Command+Z restores a bounded native snapshot of the graph, authored IDs, coordinates, controls, and selection; playback remains stopped. The last 16 successful edits are retained. Pointer movement is coalesced into one snapshot when a drag ends, no-op/rejected edits are not recorded, and pending cable gestures are cancelled rather than restored against stale nodes.

Ctrl/Command+Y or Ctrl/Command+Shift+Z redoes a stopped edit. A successful new edit invalidates redo, while selection and socket/control cursors follow the restored snapshot and pending gestures are cancelled. Undo and redo share the same bounded 16-edit history rather than accumulating an additional unbounded stack.

The native editor compares canonical authored data with its last saved/opened state to determine unsaved changes (including undo/redo). F5 explicitly reloads the last selected input/saved file only when clean; Shift+F5 explicitly discards unsaved changes after the candidate validates. S never replaces an existing file. Shift+S explicitly saves a fresh numbered revision beside the chosen output, preserving all existing files. Invalid reloads leave the current editor unchanged.

F3 enters exclusive catalog search (Enter finishes, Escape clears); typed text cannot trigger playback hotkeys. The filtered list retains the real module IDs, and a zero-match filter cannot add a hidden module. Native rack editing now supports a bounded 64-module viewport with Alt+arrow panning and automatic reveal of keyboard-selected modules. Offscreen cards and their cable lines are culled, not deleted; authored coordinates and graph state remain unchanged by viewport navigation.

F6 previews a deterministic topological grid layout as outlines without changing authored coordinates. Shift+F6 applies only while stopped and only to the reviewed unchanged graph, as one undoable edit. The native layout refuses cyclic graphs rather than making an arbitrary routing change; all cable identities and settings survive an accepted layout.

F7 is a stopped-only numerical timeline readout. It reports MIDI event counts for the selected authored module (or all when none is selected), reference-rate frame range, initial tempo/change count, and automation point count using the same exact rational timestamp conversion as native scheduling. J changes the diagnostic rate. It does not open a MIDI port or start playback.

### Cargo dependency notices

Linux packages carry a sorted Cargo normal-edge inventory for their exact target and local locked source notices, with a review list for unavailable or ambiguous notice metadata. This conservative inventory does not infer actual linked symbols or resolve license obligations for system libraries. The private candidate build uses only local locked dependency metadata and includes the notices in its internal checksums. License review remains a separate readiness check before distribution.

### Linux x64 verification

The hosted Linux PR runner prepares and verifies the host-native Linux package with a software GL headless workload and no physical audio or MIDI devices. This is not a cross-compiled ARM64 package and does not prove a particular x64 GPU or sound device. Omarchy's local host is ARM64; the x64 package gate is configured pending exact hosted PR execution. Do not list an x64 release asset until its exact archive checks pass.

### Package manifest

Private Linux desktop and CLAP archives include a deterministic JSON manifest of member names, sizes, SHA-256 digests, executable flags, native target, enabled features, runtime dynamic-library names, and build source identity. A package built from a modified checkout explicitly records a non-clean worktree; this is not a clean-release provenance claim. The manifest excludes itself and the checksum list to avoid recursive hashes; the outer archive checksum and internal SHA256SUMS include the manifest.

The headless renderer smoke now checks both 128×80 and 512×320 diagnostic textures in addition to its normal 256×160 probe. It verifies opaque pixels, expected color diversity, and visible selection changes through the same editor keyboard navigation methods. This tests completed offscreen raster output, not a real display, OS accessibility API, or physical keyboard.
