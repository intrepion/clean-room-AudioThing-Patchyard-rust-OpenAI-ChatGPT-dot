# Release-build measurements

## v0.32.0 graph baseline (Omarchy ARM64, December 30, 2026)
Run `cargo build --release --locked --example graph_bench -p signalweft-dsp`, followed by `target/release/examples/graph_bench` three times serially.

Synthetic workload: four oscillators, four LFO-modulated filters, a stereo mixer, and stereo monitor. 14 nodes at 48 kHz, 128 frames/block, 256 warm-up blocks, and 10,000 timed blocks. No audio device, input recording, or file output.

| Run | p50 | p95 | p99 | max |
| --- | ---: | ---: | ---: | ---: |
| 1 | 27.542 µs | 29.541 µs | 52.000 µs | 62.917 µs |
| 2 | 27.625 µs | 29.416 µs | 51.875 µs | 66.250 µs |
| 3 | 27.625 µs | 29.625 µs | 51.958 µs | 65.375 µs |

The worst measured p99 occupied 1.95% of the nominal 2.667 ms block interval. The stripped benchmark executable is 398,232 bytes, not a product package size. These wall-clock measurements do not include actual audio driver, UI, scheduling, or plug-in overhead, and do not prove real-time performance or underrun rates.
