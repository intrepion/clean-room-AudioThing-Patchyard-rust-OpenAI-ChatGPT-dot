# Signalweft patch format, version 1

A UTF-8 JSON document of at most 512 KiB. The root object contains exactly
`schema: "signalweft.patch"`, `version: 1`, `metadata`, and `patch`.

Metadata contains a nonempty name (up to 80 characters) and up to twelve
lowercase, trimmed tags (up to 32 characters each). No external asset paths,
code, permissions, recordings, or device configuration are represented.

The patch contains `next` (a monotonic module-ID counter), `nodes`, `cables`,
`macros`, and `automation`. Node IDs are positive integers below `next`.
There may be at most 256 nodes and 1,024 cables. A node has `id`, `code`
(stable append-only Rust module catalog index), integer `x` and `y` between
0 and 8192, optional legacy oscillator `hz`, and optional `controls` keyed by
stable numeric control ID. Cable fields are `from`, `out`, `to`, `in`, and
optional signed `gain` in [-2,2] (default 1); ports are zero-indexed.

The four macros contain `value` in [0,1] and up to 64 unique target mappings
each (`id`, `parameter`, `from`, `to`). Each continuous parameter has at most
one macro owner. The optional audio behavior is represented by at most 128
automation points (`slot`, `seconds` 0–600, `value` 0–1).  A point's macro and
time pair is unique. Playback timing is derived from the actual sample rate.

The importer rejects unknown fields, unsupported versions, malformed values,
invalid parameter and port references, duplicate IDs, cables, and mappings,
and graphs rejected by the Rust compiler. The candidate is fully validated
before replacing the editor state. Successful import stops playback; failed
import does not change the current patch or audio state.

- Optional per-node `tuning` carries up to 4,096 UTF-8 bytes of locally authored Scala interval text on MIDI note/gate and polyphonic voice nodes only. The shared Rust parser validates intervals and order; malformed or unsupported tuning is rejected before the authored graph changes. A missing field retains the old equal-division behavior. Preview text is not saved until explicitly applied.

- Optional `keyMap` (1,024 UTF-8 bytes maximum) holds the first-party numeric keyboard map, not a Scala KBM file. It validates against the authored scale, or the configured equal divisions. The local reference note/frequency and map preview explicitly show unavailable keys before a stopped-only application. Older patches without the field retain sequential mapping.

- `signalweft.scale` v1 is a separate local JSON document containing only interval text, keyboard mapping, reference note, and frequency. Review validates the bounded document in Rust before replacing preview fields, never the graph, device settings, or other patch data. A subsequent explicit stopped-only Apply remains required.

- MIDI timeline events may optionally carry `time: {numerator, ppq}`, an exact microsecond numerator divided by ticks per quarter note. The legacy `ms` field remains the integer floor and is validated against the exact time. Ordered comparison and sample-frame conversion use integer rational arithmetic. Local MIDI imports require a reviewed explicit track/channel, one target, and bounded end time; clipped synth lanes add an explicit All Sound Off at the cutoff. No channel remapping, device output, or playback occurs automatically.

- Shared native topology export creates canonical v1 JSON for topology-only data, with explicit authored-ID map, integer coordinates, signed cable gains, metadata, and empty macro/automation banks. It rejects incomplete mappings, duplicate IDs, and invalid output through the same validator. A caller must preserve or reject optional authored features before using this topology-only export.
