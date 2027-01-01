# Local sample playback

The **WAV sample player** module has one trigger input and two stereo outputs. Add it, connect its outputs, then open Local WAV sample and explicitly select a supported integer PCM or normalized IEEE float32 RIFF/WAVE file you have the right to use. Multiple bounded session-only attachments are supported across compatible modules; the media library allows up to 64 unique supported WAV files or 16 MiB total, independently of the engine’s decoded graph budget. The decoder accepts mono or stereo at 8–192 kHz, reads at most 2 MiB, validates RIFF chunk bounds and PCM format, and caps total decoded storage at 262,144 stereo frames per graph. Mono duplicates to both channels. The 24-bit decoder preserves source precision in f32 samples; 32-bit integer samples convert to the nearest representable f32 normalized value, including positive full scale rounding to 1; applying an edit explicitly encodes a PCM16 copy. No fetching, recording, decompression of compressed codecs, or audio generation occurs.

Unconnected gate: one shot when the user explicitly enables audio. Connected gate: a low-to-high transition at 0.5 retriggers the sample. Linear interpolation between adjacent samples uses integer phase accumulation for deterministic source/device-rate conversion. After the last frame, the module is silent. The existing output gain ceiling applies. Decoding/allocation happens before processing, not during the render loop.

The selected bytes exist in session memory only by default. Ordinary patch JSON, presets, autosaves, snapshots, share URLs, and local server requests preserve metadata and optional pinned fingerprints, not WAV bytes. To deliberately preserve the audio you have rights to use, open **Patch file → Export patch and attached WAVs**, then later use **Restore bundle** with that local bundle. A bundle may contain private audio; do not share it unintentionally. Region marker files are separate: use **Download marker file** and restore markers against the same original source fingerprint. Replacing the patch, removing the node, clearing the attachment, or reloading the page discards the attachment. The user can optionally render the current attached sample through the patch into a local WAV; this never enables live monitoring or records device input. Native editors currently expose the player's empty/silent module, but file attachment is implemented in the web client.

Tests use small independent mathematical PCM fixtures and verify format rejection, interpolation, trigger/release, deterministic WASM playback, exact offline output, and attachment clearing on reload. No commercial audio or external files are used.

Unsigned PCM8 uses code 128 as exact zero and maps the endpoints to −1 and 127/128. Mono duplication and odd-byte data padding are validated.

IEEE float32 input accepts only finite samples within [-1, 1]; classic float fmt chunks of 16 bytes or 18 bytes with zero extension are accepted. A supplied fact chunk must identify the exact frame count, and duplicate fact chunks are rejected for float. Nonfinite or out-of-range sources are rejected rather than silently clipped or normalized.

The supported WAVE_FORMAT_EXTENSIBLE subset accepts the standard PCM and IEEE float32 GUIDs, exactly 22 bytes of extension, and precision equal to the container bit depth. Mono accepts an unspecified, front-left, or front-center mask; stereo accepts unspecified or front-left/front-right. Other channel arrangements, compressed subformats, and precision/container mismatches are rejected instead of being reinterpreted. See Microsoft's [format structure documentation](https://learn.microsoft.com/en-us/windows/win32/api/mmreg/ns-mmreg-waveformatextensible).

The Local AIFF conversion panel converts a supported user-selected AIFF into an equivalent PCM WAV in an isolated engine. It displays both byte-based SHA-256 fingerprints before doing anything to the rack. Download or attach the converted copy explicitly; the original file is not edited, and a private patch bundle contains only the selected converted WAV bytes, not the source file or its fingerprint.

Frame-aligned linear fade-in and fade-out can be previewed and applied to the selected range. Fades must fit without overlap; one-frame fades set that endpoint to zero. Shared normalization measures the faded peak before encoding the explicit PCM16 copy. Preview does not alter the original file or attachment.

The Reverse selected range option reverses the frame order before applying any fades or shared normalization, so preview and export use the same playback order. The original source is never modified.

Channel processing can preserve stereo, swap left/right, duplicate either selected channel, or average the two to a mono signal duplicated in the canonical stereo copy. The channel operation occurs before playback-order fades and shared normalization.

Selected-range DC measurement reports the mean of each transformed channel before fades. Explicit correction subtracts these means and attenuates both channels equally only if a corrected peak would exceed full scale. It uses a bounded float-precision copy, keeping original data intact; fades, reverse, normalization, and PCM16 export then use that copy.

Loop seam overlap (1 to half the selected frame count) creates a shortened copy: the output begins after the overlap at the head, and its tail crossfades into the overlapped head with linear weights. Reverse and channel processing precede the overlap; fades and normalization follow it. A one-frame overlap uses the first sample directly. The original stays unchanged, and loop points may need to be updated to match the new length.

Output rate conversion accepts 8–192 kHz, rounds duration to the nearest target frame (at least one), and rejects results exceeding 262,144 frames. Upsampling uses linear interpolation with endpoint extension; downsampling averages the exact rational overlap of source frames (a box low-pass). This is deterministic and inexpensive, not a high-order mastering resampler. Edits process channel selection, DC correction, reverse, and seam overlap before rate conversion, then measure fades in output frames and apply shared normalization.

Both samplers now offer an opt-in, shape-preserving four-point cubic interpolation mode: harmonic-mean slopes and a local range clamp prevent overshoot. Default linear playback is unchanged. Regular loops wrap neighbor lookups; overlapped loops clamp their boundary neighbors; one-shot and polyphonic slices never read adjacent slices, and decay toward zero after their final point.

The one-shot/loop player accepts a fractional playback pitch from −24 to +24 semitones. It computes a fixed-point advance on load or control change, so the render callback retains deterministic integer phase and no per-sample exponentiation. Neutral pitch preserves the original linear or cubic path exactly; changing pitch restarts playback. This is varispeed, not pitch-preserving time stretch.

Ping-pong is an opt-in loop traversal: playback reflects between the selected first and last frames, with no duplicated endpoint at integer rate. Reverse chooses the initial direction, and cubic neighbors reflect within the same region. A single-frame region holds that frame. The wrapping seam overlap is inactive in ping-pong mode because there is no head-to-tail jump.

Release on falling gate is optional and only applies to a connected gate. It linearly ramps output to zero in 0–2,000 ms, counted in exact device-rate frames. Zero duration stops immediately; a restarted voice cancels an active ramp. Ordinary one-shot, looping, reverse, and ping-pong playback paths keep their default behavior when gated release is off.

Voltage-controlled WAV scrub (module 154) explicitly attaches a local sample and reads a normalized position rather than advancing a playback phase. Input 1 adds bipolar position modulation, input 2 optionally gates output, and only the selected region is interpolated. The module shares media budget and attachment/bundle rules with ordinary samplers. Position, CV depth, and level are live; region and cubic mode require restart. An unconnected gate allows the authored position; the monitor remains explicitly opt-in.

Polyphonic voices have independent optional attack and end-fade times (0–2,000 ms). Attack starts at zero, end fade reaches zero on the final audible device frame, and overlapping fades take their smaller gain. Remaining time follows the actual fixed-point pitched slice traversal, not original source duration. Zero times preserve the previous sample output, and changing either setting resets the voice pool. Voice stealing retains the deterministic oldest-active policy; this is a natural-end envelope, not sustaining gate-driven ADSR.

Polyphonic sampler input 4 optionally supplies per-voice velocity (0–1) at trigger time. Its response exponent is 0.25–4, with 1 linear. Velocity is latched for each voice, so later voltage changes do not modify already playing voices; disconnected input maps to unity, preserving old patches. Nonfinite input maps to zero and the fixed voice pool remains bounded.

Voice center pan (−1 to +1) and stereo spread (0–1) use stable symmetric voice-pool slots. Stereo balance applies square-root attenuation to the far channel, without cross-mixing or boosting either channel. The gain is latched on trigger; oldest-voice stealing reuses its slot. One voice uses the center; neutral pan and zero spread preserve exact prior output.

Granular WAV cloud (module 155) explicitly attaches a local sample. It launches up to 16 overlapping pitched grains with a triangular zero-endpoint window, seeded source-position variation, and fixed nonboosting normalization. Density is 1–100 grains/s and grain length 10–250 ms; oldest active slots are reused when full. Input 1 adds position CV; an optional gate on input 2 stops new grains while existing windows finish. Unconnected gate permits grains only through the normal explicit playback path. No live capture, external media, or rendering allocations are required.

Explicit edited copies default to stereo PCM16 for compatibility, but the Edited WAV encoding selector can retain signed PCM24 precision. Both encodings use the same bounded trim/channel/DC/seam/rate/fade pipeline; normalization reserves the selected format's positive integer endpoint, and quantization clips only to its valid signed range. The source remains unchanged.

The optional float32 copy encoding avoids integer quantization of the decoded f32 samples. It writes an IEEE float WAV with an 18-byte format chunk, zero extension, and exact fact frame count; normalization targets 1.0, and samples remain finite and bounded. The 2 MiB byte limit includes the larger float header and stereo stride; an oversized candidate is rejected before attachment.

Download edited AIFF explicitly exports the current edit preview as stereo uncompressed PCM16 or PCM24, with exact big-endian samples and the source/output rate encoded in the ten-byte extended field. It does not replace the attached WAV; float32 is intentionally not supported by this AIFF subset. The downloaded copy can be imported again through Local AIFF conversion.

Source region markers label exact half-open frame ranges on the selected WAV. Up to 32 per source and 64 source sets remain in the session; saving an edited copy does not silently transfer the original's markers. Explicit marker JSON contains only the source hash/byte count, frame count, authored labels and ranges. A mismatched source is rejected, and original media never enters that file.

The marker component has its own full-line and 96% branch coverage gate, with source identity, frame range, and session capacity mutations.

Suggest onsets is an opt-in numerical analysis of the original source: nonoverlapping windows compare linked stereo RMS, then locate the first frame in a rising window above the authored threshold. Minimum frame separation and a 32-result cap keep it bounded. Suggestions are not beat detection, do not automatically persist, and become markers only when explicitly selected, named, and saved.

The source navigator displays a separate unedited waveform viewport with marker overlays, zoom, pan, and a frame cursor. Click or use the keyboard (arrows, Shift+arrow, Home, End, +/−); set trim start and exclusive end from the cursor explicitly. Marker selections move the cursor to the marked frame. The edited preview remains separate and no monitoring or file changes occur.

The source navigator has 100% line and branch coverage gates, with focused exclusive-bound and zoom semantic mutations.

Offline slice audition explicitly renders the current edit into a separate temporary PCM16 WAV scaled to a selected output level no higher than 0.2. Creating the copy does not play it; the user may press play on the audio control or download it. Editing the selection, changing the attachment or level, clearing the audition, or leaving the page invalidates/revokes the temporary copy. The edited source and main rack monitor are untouched.

The canonical audition-copy component has 100% line and branch coverage gates. It validates every RIFF field, copies even subarray-backed input without aliasing, and bounds the explicit preview level; starting rack monitoring clears the separate audition.
