# Gallery performance

[Home](../README.md) · [Gallery tour](gallery.md) · [Measurement code](../crates/platform/src/mac/measure.rs)

## Results

The [measured revision](https://github.com/fullstack-hub/onbit-ui/commit/255e71b6078d7d0d54e22c303a9b01c4126a420f) predates the 0.1.0 Gallery diagnostics fix. The local Cargo executable was **1,908,144 bytes (1.82 MiB)**. The standalone [Core source archive](installation.md#use-core-independently) is about **131 KiB** compressed. Source download size does not predict the size of a linked app.

| Workload | Samples | Dispatch to views, median | Dispatch to views, p95 | Event to submit, median | Event to submit, p95 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Light ↔ Dark | 200 | 1.87 ms | 2.30 ms | 8.41 ms | 9.43 ms |
| Theme ↔ Rust | 200 | 2.55 ms | 3.32 ms | 5.35 ms | 7.71 ms |
| Light ↔ Dark, spaced | 40 | 2.66 ms | 3.02 ms | 10.00 ms | 11.22 ms |

During the 200 rapid theme changes, the backend created zero additional views. For comparison, forcing a full rebuild created 18,400 views and took 12.48 ms at the median from dispatch to view update. The first pair of theme changes in reuse mode took 26.12 ms and 10.17 ms through submission. [Selected benchmark output](benchmark.txt) includes warmup, idle and input measurements.

## What the numbers cover

One local run on Apple M5 Max, macOS 27.2, arm64, Rust 1.100, 1120 × 790 logical units. The [release profile](../Cargo.toml) optimizes for size, enables LTO and strips symbols. The Gallery includes the examples, diagnostics and image decoders. Its executable size excludes system frameworks, signing overhead outside the executable and compressed downloads. An application that uses Core alone has a different dependency graph.

## Reproduce the run

From the [source checkout](installation.md#build-from-source), run the following in a graphical macOS session.

```sh
cargo build --release --locked -p onbit-gallery
wc -c < target/release/onbit-gallery
target/release/onbit-gallery --benchmark
```

Use the `full_rebuild=false` block. The harness switches between Light and Dark, then between the Theme and Rust views. Each series runs ten warmups and 200 synthetic actions. The first two warmups are logged separately. The `spaced_mode` series waits 200 ms between 40 actions.

- **Dispatch to views** starts at application dispatch and ends when the native view update returns.
- **Event to submit** also covers synthetic event delivery, AppKit display work and the Core Animation transaction flush. It excludes physical input latency and presentation by the display.
- **p95** is the 95th percentile within one series. Results depend on the host, theme, workload and system load.

Compare the same workload across platforms using only `dispatch_to_views`. Win32 redraw and GTK pending work have different completion boundaries. See [AppKit appearance transitions](composition.md#macos-appearance-transitions) for memory probes and alternative rendering paths.
