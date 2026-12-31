# Controls accessibility audit (development candidate)

The web rack exposes native named controls, semantic landmarks, keyboard-operable module handles, live patch status, socket labels, a non-gesture patch manager, and a native multiple-selection group manager. Browser tests use a local HTTP server and muted output. This does not establish accessibility conformance or replace actual assistive-technology testing.

| Client | Non-pointer path implemented | Current evidence / limitations |
|---|---|---|
| Web | Search/add, select/move, named socket menus, cable connection, group duplicate/undo, native file input, monitor controls | Real Chromium keyboard and named-control tests; no screen-reader or physical touch session claimed |
| Native desktop raw wgpu | Catalog keys, Tab select, arrows move, I/O cycle every input/output, C connect, X cancel, Backspace disconnect selected input, Delete remove, Space audio | Rust editor test connects second stereo sockets and cancels; selected sockets highlighted and window title updated. Raw GPU UI has no full semantic OS accessibility tree yet |
| iOS Swift/Metal | Named module and socket menus, drag alternative direction controls, named incoming-cable disconnect, monitor control | Swift host model and lifecycle checks; actual iOS SDK/VoiceOver/touch checks pending |
| Android Kotlin/Canvas | Native module/port selection dialog, direction buttons, named incoming-cable disconnect, status live region, labeled monitor | Kotlin host model and lifecycle checks; actual Android SDK/TalkBack/touch checks pending |

All platforms default to silent, do not open recording devices automatically, and stop output on structural changes. Desktop pointer and keyboard controls operate the same Rust graph. Native mobile media attachment and desktop/mobile persistence are still incomplete.
