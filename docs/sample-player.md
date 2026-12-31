# Local sample playback

The **WAV sample player** module has one trigger input and two stereo outputs. Add it, connect its outputs, then open Local WAV sample and explicitly select a supported integer PCM or normalized IEEE float32 RIFF/WAVE file you have the right to use. One attachment per browser session is supported. The decoder accepts mono or stereo at 8–192 kHz, reads at most 2 MiB, validates RIFF chunk bounds and PCM format, and caps total decoded storage at 262,144 stereo frames per graph. Mono duplicates to both channels. The 24-bit decoder preserves source precision in f32 samples; 32-bit integer samples convert to the nearest representable f32 normalized value, including positive full scale rounding to 1; applying an edit explicitly encodes a PCM16 copy. No fetching, recording, decompression of compressed codecs, or audio generation occurs.

Unconnected gate: one shot when the user explicitly enables audio. Connected gate: a low-to-high transition at 0.5 retriggers the sample. Linear interpolation between adjacent samples uses integer phase accumulation for deterministic source/device-rate conversion. After the last frame, the module is silent. The existing output gain ceiling applies. Decoding/allocation happens before processing, not during the render loop.

The selected bytes exist in session memory only. The app never embeds them in saved patches, presets, autosaves, snapshots, share URLs, or local server requests. Replacing the patch, removing the node, clearing the attachment, or reloading the page discards the attachment. The user can optionally render the current attached sample through the patch into a local WAV; this never enables live monitoring or records device input. Native editors currently expose the player's empty/silent module, but file attachment is implemented in the web client.

Tests use small independent mathematical PCM fixtures and verify format rejection, interpolation, trigger/release, deterministic WASM playback, exact offline output, and attachment clearing on reload. No commercial audio or external files are used.

Unsigned PCM8 uses code 128 as exact zero and maps the endpoints to −1 and 127/128. Mono duplication and odd-byte data padding are validated.

IEEE float32 input accepts only finite samples within [-1, 1]; classic float fmt chunks of 16 bytes or 18 bytes with zero extension are accepted. A supplied fact chunk must identify the exact frame count, and duplicate fact chunks are rejected for float. Nonfinite or out-of-range sources are rejected rather than silently clipped or normalized.
