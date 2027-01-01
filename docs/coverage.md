# DSP test coverage baseline

Measured on Omarchy ARM64 with compiler-matched LLVM tools at the v0.125 development checkpoint. The normal build remains stable Rust 1.100.1; pinned nightly 2026-12-16 is used **only** to instrument branch coverage. The scripts use isolated temporary target directories and clean their own files.

```sh
python3 scripts/dsp-coverage.py --toolchain 1.100.1
python3 scripts/dsp-coverage.py --toolchain nightly-2026-12-16 --branch --min-line 96.5 --min-branch 80
python3 scripts/dsp-mutations.py
```

LLVM's raw summaries select files in `crates/dsp/src/` and include embedded unit-test bodies. Integration test files and all non-DSP crates are excluded from those denominators. This is not production-only coverage, not a full workspace tally, and not proof of 100% condition coverage. The baseline was 5,933/6,272 lines (94.60%) and 842/1,156 branches (72.84%). New deterministic generated graphs, wrong-kind/unknown-ID control rejection, oscillator/filter ramp edges, and host clock tests increased it to **6,123/6,305 lines (97.11%) and 932/1,160 branches (80.34%)** on both unit and integration tests combined. Remaining branch gaps still need targeted cases.

An independent focused mutation harness creates a clean, temporary copy of the dependency-free DSP crate. It mutates exactly one semantic anchor at a time, tests it, and restores the copy. All 10 selected mutants were killed by test assertions; compiler errors aren't counted as kills. This is a focused regression gate, not exhaustive mutation analysis.

A dedicated hosted CI job will gate the DSP file-summary floors (96.5% line, 80% branch) and the mutation suite on future PRs. If a change legitimately alters an anchor or compiled coverage, update the test and justify any changed denominator; don't silently lower the gate. No hosted job has run yet for this checkpoint. The long-term goal remains near-full practical line and branch coverage, with separate reporting per component.

## v0.253 editor gate refinement

The editor coverage script now enforces twelve independent source components. New measured baselines: draft 100% line / 97.06% branch, transfer review 100% line / 100% branch, strict JSON 97.37% line / 94.29% branch. The strict JSON scanner's defensive invalid-string guard is not reachable after the native JSON parser has already accepted valid syntax; its measured floor is 97% instead of excluding the line. The previous nine gates are unchanged.

`npm run test:editor-mutations` copies the original first-party test fixtures into a temporary directory and requires five focused semantic mutants to fail assertions, not compilation/import. It tests duplicate keys and presets, stale draft protection, transfer attachment identity, and canonical source revision bounds. The DSP mutation suite also includes external-input block traversal.

### Component source coverage

The additional per-component script measures shared patch format, optional local service, native mobile bridge, fixed CLAP, WASM host ABI, and desktop source with compiler-matched nightly branch instrumentation. Only first-party crates are instrumented, and intermediate build/profile data is isolated and deleted after each serial group. Native event loops, hardware drivers, real device callbacks, and OS-specific UI cannot be claimed as exercised by host-only tests. DSP and web editor thresholds remain unchanged. Report actual per-component baselines and maintain regression floors instead of labeling the entire workspace with the DSP figure.

The WASM row measures **host Rust unit tests only**, not the actual browser WASM execution: the public WASM ABI is extensively exercised by the separately reported Node and Playwright suites, but those runs do not produce compatible LLVM coverage counters. Likewise, the desktop and CLAP rows measure host tests, not the independent headless renderer, native package, or external CLAP host acceptance. Patch-format coverage counts its own unit tests, not the separate service, desktop, and browser integration callers. These deliberately conservative source baselines are not app-wide coverage figures.

| Component | Lines | Branches |
| --- | ---: | ---: |
| patch-format | 1228/1821 (67.44%) | 210/382 (54.97%) |
| patch-service | 529/621 (85.19%) | 73/90 (81.11%) |
| mobile-ffi | 518/602 (86.05%) | 60/98 (61.22%) |
| plugin | 1147/1716 (66.84%) | 266/614 (43.32%) |
| wasm | 152/1504 (10.11%) | 8/222 (3.60%) |
| desktop | 2806/4197 (66.86%) | 319/480 (66.46%) |

The Linux host baseline is recorded to a tenth of a percentage point in component-coverage-minimums.json; no existing DSP/editor floor was reduced. The per-component CI matrix uses the same first-party instrumentation.
