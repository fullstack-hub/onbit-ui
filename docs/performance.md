# Onbit UI performance

[Home](../README.md) · [Gallery tour](gallery.md) · [Measurement code](../crates/platform/src/mac/measure.rs)

## Counter workload

Measured on 2026-12-28 on Apple M5 Max, macOS 27.2, [development revision 63dfaf3](https://github.com/fullstack-hub/onbit-ui/commit/63dfaf36cfc2f0d18248ee0330bdf0522e33bfef). The five 120 Hz runs recorded 0.262, 0.242, 0.238, 0.277, 0.255 ms of CPU time per frame. The median was **0.255 ms**. Each run counted 960 frames. Idle physical footprint was **23 MB**. We sampled `footprint -p <pid>` once per second for ten seconds in each of three separate idle launches. All 30 readings were 23 MB.

[CPUI’s comparison](https://cpui.io/guides/performance/#compared-with-other-frameworks) supplies the other README rows. We selected its 800 × 600, 120 Hz results, using the GPU configurations for Slint and iced. Those runs used a different Mac (M4 Pro) and Chinese text. The ranges describe the observed runs on each machine. They cannot establish a hardware-controlled ranking.

The [Korean counter](../gallery/src/counter.rs) opens an 800 × 600 AppKit window with a Korean greeting, a counter button and a text field. It skips the component browser. Run the commands in a graphical macOS session with the window visible. Close the idle window before starting the animated run.

```sh
cargo build --release --locked -p onbit-gallery
target/release/onbit-gallery --counter
target/release/onbit-gallery --counter --animate
```

The animated run changes the button title on each display callback. It divides process CPU time across all threads from second 2 to second 10 by the number of updates. This excludes GPU and window server work. The [earlier measurements](https://github.com/fullstack-hub/onbit-ui/blob/648972e9a62ec1130a62348d4b69072b4f50ac77/docs/performance.md#counter-workload) used different text.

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
