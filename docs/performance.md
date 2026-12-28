# Onbit UI performance

[Home](../README.md) · [Gallery tour](gallery.md) · [Measurement code](../crates/platform/src/mac/measure.rs)

## Counter workload

We ran seven Rust implementations on the same Mac on 2026-12-28 (Apple M5 Max, macOS 27.2, 2× display scaling, 60 Hz). Each release build opened an 800 × 600 window with the same Korean greeting, a counter button and an editable field. The six temporary comparison programs followed [CPUI’s published method](https://cpui.io/guides/performance/#compared-with-other-frameworks). The implementations and measurements are ours. The original study used different hardware, refresh rates and text.

We ran the programs one at a time in three rounds. Each round followed the order below. Each program updated the counter on its frame callback. We divided process CPU time from second 2 to second 10 by the number of updates in that interval. The table shows **milliseconds per update** and the corresponding counts in run order. We measured idle memory in a separate launch, taking the median of ten physical footprint samples about one second apart after a two-second warm-up.

| Framework | CPU ms, runs 1 / 2 / 3 | Updates, runs 1 / 2 / 3 | Median idle |
| --- | ---: | ---: | ---: |
| CPUI | 0.565483 / 0.496417 / 0.521533 | 480 / 480 / 480 | 28 MB |
| Rune | 1.873314 / 1.895053 / 0.787945 | 474 / 472 / 476 | 55 MB |
| Onbit UI | 0.446713 / 0.444796 / 0.315725 | 480 / 480 / 480 | 29 MB |
| GPUI | 1.378812 / 1.371505 / 1.189501 | 478 / 479 / 479 | 64 MB |
| Slint | 0.705265 / 1.260698 / 1.315794 | 479 / 480 / 480 | 95 MB |
| egui | 0.890017 / 1.967082 / 1.779097 | 477 / 477 / 474 | 57 MB |
| iced | 0.645887 / 1.672851 / 0.553268 | 478 / 476 / 478 | 57 MB |

The [Onbit counter](../gallery/src/counter.rs) ran in the [installed development build](https://github.com/fullstack-hub/onbit-ui/commit/63dfaf36cfc2f0d18248ee0330bdf0522e33bfef) with the component browser disabled. We used [CPUI](https://github.com/DEEIX-AI/cpui/commit/fb462866f490e5253b2f502cec19ff2bcefcd983), [Rune](https://github.com/anomalyco/rune/commit/037b02768f45a04c81775a2c343dbeda7373f67f), GPUI 0.2.2 with runtime shaders, Slint 1.19.1 with FemtoVG, egui 0.38.1 and iced 0.14. Each used its own release profile. Onbit used the process CPU clock and the other programs used process resource usage. The external programs were temporary and are not distributed.

An update counts framework work, not a confirmed presentation on the display. GPU execution and the window server run outside the measured CPU budget. Frameworks differ in scheduling, fonts and widget implementations. The figures describe this counter on this Mac. They do not predict the cost of a full application.

To run the Onbit counter in a graphical macOS session, close the idle window before starting the animated run.


```sh
cargo build --release --locked -p onbit-gallery
target/release/onbit-gallery --counter
target/release/onbit-gallery --counter --animate
```


## Release downloads and idle memory

The [release archives](https://github.com/fullstack-hub/onbit-ui/releases/tag/v0.1.0) came from [the three platform builds](https://github.com/fullstack-hub/onbit-ui/actions/runs/52251596945). Read executable sizes from the archive entries before extraction. The Mac app ZIP wraps the same release executable with a Developer ID signature, icon and notarization ticket.

| Platform | Portable archive, bytes | Executable, bytes |
| --- | ---: | ---: |
| macOS arm64 | 1,001,385 | 1,891,600 |
| Windows x64 | 934,328 | 2,038,272 |
| Linux x64 | 1,057,338 | 2,386,752 |

On macOS 27.2 with an M5 Max, the [development Gallery](https://github.com/fullstack-hub/onbit-ui/commit/7bf8d7af0e08332605ebb4fd89c990fea42b7ede) was left on Overview after opening Button and returning to the list. The macOS command `footprint -p <pid>` reported 39 MB in all ten samples taken one second apart. This measures physical footprint for the running Gallery, including its examples.

## Gallery actions

We ran `target/release/onbit-gallery --verify-catalog` three times with the same development build. Each pass covered 83 starting examples and 54 additional interaction states. The harness matched all 4,835 actions to [the baseline](https://github.com/fullstack-hub/onbit-ui/commit/733fccce3885d7881633c37198895aa7c72c44bf) by starting state, control index and action. The baseline has one pass.

| Workload | Actions per pass | Baseline p50 (ms) | Run 1 | Run 2 | Run 3 |
| --- | ---: | ---: | ---: | ---: | ---: |
| All actions | 4835 | 9.08 | 4.93 | 6.11 | 4.89 |
| Preview actions | 386 | 2.05 | 1.48 | 1.98 | 1.49 |
| Example navigation | 1895 | 11.18 | 5.97 | 7.64 | 5.99 |
| Settings | 253 | 8.29 | 2.91 | 3.77 | 2.84 |
| Full source | 137 | 8.07 | 3.56 | 4.55 | 3.53 |
| Expand Disclosure | 1 | 2.56 | 1.76 | 2.77 | 2.03 |
| Collapse Disclosure | 1 | 1.93 | 1.09 | 1.20 | 1.04 |

These are elapsed milliseconds from synthetic action delivery through AppKit display and transaction submission. Rows overlap. Preview actions exclude navigation and Gallery commands. Across all actions, p95 went from 25.67 ms to 21.20 / 26.68 / 21.23 ms.

[Per-example results in milliseconds](gallery-timings.csv) group the 2,909 actions that start on the 83 basic screens. Each group includes shared settings and navigation. All 83 screen medians fell below the baseline in each of the three runs. Individual actions and high percentiles can still vary. The CSV also includes three passes from the preceding revision, 64634be. Comparing the median of the three screen medians against that revision, 82 improved and Marker rose from 5.01 to 5.18 ms.

## Gallery theme and source changes

| Workload | Samples | Dispatch to views, median | Dispatch to views, p95 | Event to submit, median | Event to submit, p95 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Light ↔ Dark | 200 | 0.98 ms | 1.18 ms | 8.33 ms | 9.27 ms |
| Theme ↔ Properties | 200 | 0.95 ms | 1.43 ms | 2.89 ms | 4.99 ms |
| Light ↔ Dark, spaced | 40 | 1.43 ms | 1.62 ms | 11.00 ms | 12.60 ms |

The native backend created 0 additional views during the 200 theme changes and 2,600 during the 200 source changes. [Selected benchmark output](benchmark.txt) includes warmup, idle and input measurements.

## What the numbers cover

We measured the 1120 × 790 Gallery on the same M5 Max with Rust 1.100 for arm64. The [release profile](../Cargo.toml) optimizes for size, enables LTO and strips symbols. The Gallery includes the examples, diagnostics and image decoders. Its executable size excludes system frameworks, signing overhead outside the executable and compressed downloads. An application that uses Core alone has a different dependency graph.

## Reproduce the run

From the [source checkout](installation.md#build-from-source), run the following in a graphical macOS session.

```sh
cargo build --release --locked -p onbit-gallery
wc -c < target/release/onbit-gallery
target/release/onbit-gallery --benchmark
```

Use the `full_rebuild=false` block. The harness switches between Light and Dark, then between the Theme and Properties tabs. Each series runs ten warmups and 200 synthetic actions. The first two warmups are logged separately. The `spaced_mode` series waits 200 ms between 40 actions.

- **Dispatch to views** starts at application dispatch and ends when the native view update returns.
- **Event to submit** also covers synthetic event delivery, AppKit display work and the Core Animation transaction flush. It excludes physical input latency and presentation by the display.
- **p95** is the 95th percentile within one series. Results depend on the host, theme, workload and system load.

Compare the same workload across platforms using only `dispatch_to_views`. Win32 redraw and GTK pending work have different completion boundaries. See [AppKit appearance transitions](composition.md#macos-appearance-transitions) for memory probes and alternative rendering paths.
