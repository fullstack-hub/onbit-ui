# Onbit UI performance

[Home](../README.md) · [Gallery tour](gallery.md) · [Measurement code](../crates/platform/src/mac/measure.rs)

## Counter workload

### macOS

We ran seven Rust implementations on the same Mac on 2026-12-28 (Apple M5 Max, macOS 27.2, 2× display scaling, 60 Hz). Each release build opened an 800 × 600 window with the same Korean greeting, a counter button and an editable field. The six temporary comparison programs followed [CPUI’s published method](https://cpui.io/guides/performance/#compared-with-other-frameworks). The implementations and measurements are ours. The original study used different hardware, refresh rates and text.

We ran the programs one at a time in three rounds. Each round ran CPUI, Rune, Onbit UI, GPUI, Slint, egui and iced in that order. The table ranks frameworks by median CPU time per update, lowest first. Each program updated the counter on its frame callback. We divided process CPU time from second 2 to second 10 by the number of updates in that interval. The table shows **milliseconds per update** and the corresponding counts in run order. We measured idle memory in a separate launch, taking the median of ten physical footprint samples about one second apart after a two-second warm-up.

| Rank | Framework | Median CPU (ms) | CPU ms, runs 1 / 2 / 3 | Updates, runs 1 / 2 / 3 | Median idle |
| ---: | --- | ---: | ---: | ---: | ---: |
| 1 | **[Onbit UI](https://github.com/fullstack-hub/onbit-ui)** | 0.444796 | 0.446713 / 0.444796 / 0.315725 | 480 / 480 / 480 | 29 MB |
| 2 | [CPUI](https://github.com/DEEIX-AI/cpui) | 0.521533 | 0.565483 / 0.496417 / 0.521533 | 480 / 480 / 480 | 28 MB |
| 3 | [iced](https://github.com/iced-rs/iced) | 0.645887 | 0.645887 / 1.672851 / 0.553268 | 478 / 476 / 478 | 57 MB |
| 4 | [Slint](https://github.com/slint-ui/slint) | 1.260698 | 0.705265 / 1.260698 / 1.315794 | 479 / 480 / 480 | 95 MB |
| 5 | [GPUI](https://github.com/zed-industries/gpui) | 1.371505 | 1.378812 / 1.371505 / 1.189501 | 478 / 479 / 479 | 64 MB |
| 6 | [egui](https://github.com/emilk/egui) | 1.779097 | 0.890017 / 1.967082 / 1.779097 | 477 / 477 / 474 | 57 MB |
| 7 | [Rune](https://github.com/anomalyco/rune) | 1.873314 | 1.873314 / 1.895053 / 0.787945 | 474 / 472 / 476 | 55 MB |

The [Onbit counter](../gallery/src/counter.rs) ran in the [installed development build](https://github.com/fullstack-hub/onbit-ui/commit/63dfaf36cfc2f0d18248ee0330bdf0522e33bfef) with the component browser disabled. We used [CPUI](https://github.com/DEEIX-AI/cpui/commit/fb462866f490e5253b2f502cec19ff2bcefcd983), [Rune](https://github.com/anomalyco/rune/commit/037b02768f45a04c81775a2c343dbeda7373f67f), [GPUI 0.2.2](https://github.com/zed-industries/gpui) with runtime shaders, [Slint 1.19.1](https://github.com/slint-ui/slint) with FemtoVG, [egui 0.38.1](https://github.com/emilk/egui) and [iced 0.14](https://github.com/iced-rs/iced). Each used its own release profile. Onbit used the process CPU clock and the other programs used process resource usage. The external programs were temporary and are not distributed.

An update counts framework work, not a confirmed presentation on the display. GPU execution and the window server run outside the measured CPU budget. Frameworks differ in scheduling, fonts and widget implementations. The figures describe this counter on this Mac. They do not predict the cost of a full application.

To run the Onbit counter in a graphical desktop session, close the idle window before starting the animated run.


```sh
cargo build --release --locked -p onbit-gallery
target/release/onbit-gallery --counter
target/release/onbit-gallery --counter --animate
```


### Lenovo test conditions

The Windows and Ubuntu runs used the same Lenovo laptop with an Intel Core i9-13900HX. Each program requested an 800 × 600 window. We ran one program at a time in the order CPUI, Rune, Onbit UI, GPUI, Slint, egui and iced. On Ubuntu we included [gtk4-rs](https://github.com/gtk-rs/gtk4-rs) as a standalone GTK control. We measured Onbit with GTK 3 first, then switched the backend and repeated both tests with GTK 4. The cross-platform libraries used the same versions as the Mac group. On Windows the Rune build enabled the Win32 Variant bindings. On Linux the GPUI build used a local compatibility change to xattr 0.2.3 (ENODATA for the missing ENOATTR). Neither change touches rendering. The Onbit programs used the same counter layout and Onbit’s release profile. The temporary measurement programs were removed after testing.

Windows measurements come from a dedicated repeat after another build reservation ended. We sampled system CPU load and checked for build and installer processes roughly once a second. The 659 samples showed a median total load of 3.8% and no matching builds or installers. The first set of timings is excluded.

For each active run we divided process CPU time by completed update callbacks from second 2 to second 10. Each rank uses the median of three runs within one OS and workload. Equal measured values share a rank. The clock resolution on Windows sometimes produces ties. A callback can run faster or slower than display refresh. Updates are counted independently of GPU presentation.

Idle memory is the median of ten samples taken one second apart after two seconds of warm-up. Windows reports working set, Linux reports resident set and macOS reports physical footprint. All memory values use decimal MB. Compare rows within the same table, since the operating systems count shared and cached pages differently.

A separate Windows trace sampled 480 steady counter updates. Win32 kept the same controls and painted the button 669 times. The [caption update](../crates/platform/src/windows.rs) averaged 0.187 ms per update. [Button drawing](../crates/platform/src/windows/button.rs) averaged 0.344 ms per update, including 0.030 ms to allocate the drawing context and bitmap. For 600 list updates the parent paint handler averaged 4.075 ms and rebuilding and synchronizing the view averaged 0.161 ms. The trace measures elapsed time in nested calls. These intervals can overlap and cannot be added to estimate CPU time. The trace is excluded from the rankings.

The laptop ran Windows 11 and Ubuntu 24.04 on AC power. The Ubuntu session used Wayland at 2560 × 1600 and 239.94 Hz. The Windows desktop included a 240 Hz internal display and a 60 Hz virtual display. Each toolkit scheduled its own callbacks. Both Lenovo workloads used the same process clock within each OS. Linux runs used Rust 1.100.1 and [gtk4-rs 0.10.3](https://github.com/gtk-rs/gtk4-rs). The OS clocks and memory definitions differ from the Mac run.

### GTK 3 and GTK 4 on Linux

The same Onbit program used GTK 3.24.41 and then GTK 4.14.5. Counter CPU time fell **41.2%** (1.827 to 1.074 ms per update). The median callback count rose from 982 to 1,832 in eight seconds, so total CPU time over the same interval increased. The list used **16.1%** less CPU per page (3.785 to 3.176 ms) and traversed 10,000 rows in 2.930 seconds instead of 4.280 seconds. Idle RSS increased from 62.4 to 243.4 MB for the counter and from 57.7 to 169.5 MB for the list. The comparison includes the different Onbit backends and GTK renderers. It cannot isolate the contribution of GTK alone.


### Windows counter

| Rank | Framework | Median CPU (ms) | CPU ms, runs 1 / 2 / 3 | Updates, runs 1 / 2 / 3 | Idle (MB) |
| ---: | --- | ---: | ---: | ---: | ---: |
| 1 | [Rune](https://github.com/anomalyco/rune) | 0.553385 | 0.553385 / 0.520833 / 0.764974 | 960 / 960 / 960 | 78.4 |
| 2 | [CPUI](https://github.com/DEEIX-AI/cpui) | 0.585938 | 0.292969 / 0.585938 / 0.683594 | 480 / 480 / 480 | 20.2 |
| 3 | **[Onbit UI](https://github.com/fullstack-hub/onbit-ui)** | 0.781250 | 0.976562 / 0.651042 / 0.781250 | 480 / 480 / 480 | 17.4 |
| 4 | [GPUI](https://github.com/zed-industries/gpui) | 0.911458 | 0.878906 / 0.911458 / 0.911458 | 480 / 480 / 480 | 57.1 |
| 5 | [egui](https://github.com/emilk/egui) | 1.139323 | 1.171875 / 0.944010 / 1.139323 | 480 / 480 / 480 | 171.2 |
| 6 | [iced](https://github.com/iced-rs/iced) | 1.334635 | 1.334635 / 1.497396 / 1.269531 | 480 / 480 / 480 | 151.7 |
| 7 | [Slint](https://github.com/slint-ui/slint) | 16.699219 | 16.731771 / 16.699219 / 16.503906 | 480 / 480 / 480 | 117.3 |

### Linux counter

| Rank | Framework | Median CPU (ms) | CPU ms, runs 1 / 2 / 3 | Updates, runs 1 / 2 / 3 | Idle (MB) |
| ---: | --- | ---: | ---: | ---: | ---: |
| 1 | [CPUI](https://github.com/DEEIX-AI/cpui) | 0.251550 | 0.261626 / 0.239249 / 0.251550 | 1883 / 1889 / 1879 | 40.5 |
| 2 | [Rune](https://github.com/anomalyco/rune) | 0.813092 | 0.811422 / 0.813092 / 0.823900 | 3618 / 3567 / 3579 | 188.6 |
| 3 | [gtk4-rs](https://github.com/gtk-rs/gtk4-rs) | 0.813667 | 0.762185 / 0.813667 / 0.848058 | 1863 / 1866 / 1855 | 236.3 |
| 4 | [egui](https://github.com/emilk/egui) | 0.821003 | 0.821003 / 0.786601 / 0.911956 | 1834 / 1819 / 1808 | 250.9 |
| 5 | [GPUI](https://github.com/zed-industries/gpui) | 0.826079 | 0.826079 / 0.811465 / 0.895103 | 1842 / 1861 / 1846 | 393.7 |
| 6 | [iced](https://github.com/iced-rs/iced) | 0.846272 | 0.924557 / 0.846272 / 0.840385 | 1862 / 1867 / 1851 | 274.1 |
| 7 | **[Onbit UI (GTK 4)](https://github.com/fullstack-hub/onbit-ui)** | 1.074423 | 1.074423 / 1.071622 / 1.076823 | 1808 / 1867 / 1832 | 243.4 |
| 8 | [Slint](https://github.com/slint-ui/slint) | 1.455804 | 1.478961 / 1.455804 / 1.453857 | 1778 / 1854 / 1822 | 203.9 |
| 9 | **[Onbit UI (GTK 3)](https://github.com/fullstack-hub/onbit-ui)** | 1.826973 | 1.843099 / 1.826973 / 1.821399 | 982 / 980 / 990 | 62.4 |

## 10,000-row list

The [per-run CSV](desktop-runs.csv) includes the Lenovo counter results and every list run.

Each release program prepared the same 10,000 strings in memory, from `Item 00001   •   Record 00001` to `Item 10000   •   Record 10000`. An 800 × 600 viewport showed 25 rows of 24 logical pixels. On each callback the application supplied the next 25 strings. We discarded a full traversal, timed the following 400 updates and repeated the process three times. Only visible rows had UI elements. This tests page replacement with application-managed virtualization. Continuous wheel input, built-in list virtualization and creating 10,000 native widgets fall outside the test.

Rank uses median process CPU milliseconds per page, lowest first. **Pass** is elapsed time for 400 updates. **p50 / p95** summarize callback intervals within each pass. **Start** runs from entry into the program to its second update callback, including data preparation. It is a startup proxy, since the compositor may present a frame later. Each summary column takes the median of three runs. An idle launch keeps the full data set and the first page in memory. The OS-specific memory definitions above apply.


### macOS list

| Rank | Framework | Median CPU (ms) | CPU ms, runs 1 / 2 / 3 | Pass (s) | p50 / p95 (ms) | Start (ms) | Idle (MB) |
| ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | [Slint](https://github.com/slint-ui/slint) | 1.085035 | 1.085035 / 1.038610 / 1.466675 | 6.667 | 16.66 / 16.86 | 323.6 | 99.4 |
| 2 | [Rune](https://github.com/anomalyco/rune) | 1.215935 | 1.280185 / 1.203812 / 1.215935 | 3.369 | 3.39 / 15.73 | 181.5 | 67.9 |
| 3 | [GPUI](https://github.com/zed-industries/gpui) | 1.361670 | 1.480915 / 1.323745 / 1.361670 | 6.678 | 16.67 / 17.64 | 305.2 | 67.0 |
| 4 | [CPUI](https://github.com/DEEIX-AI/cpui) | 1.371577 | 1.371577 / 1.324488 / 1.414462 | 6.667 | 16.67 / 16.70 | 144.4 | 29.7 |
| 5 | [egui](https://github.com/emilk/egui) | 1.790900 | 1.790900 / 1.781858 / 1.838530 | 6.684 | 16.66 / 17.23 | 209.4 | 65.3 |
| 6 | [iced](https://github.com/iced-rs/iced) | 2.530745 | 2.530745 / 2.424057 / 2.695797 | 6.667 | 16.67 / 17.11 | 259.4 | 61.0 |
| 7 | **[Onbit UI](https://github.com/fullstack-hub/onbit-ui)** | 3.062802 | 3.492342 / 3.062802 / 2.430108 | 6.667 | 16.67 / 16.70 | 243.2 | 24.1 |

### Windows list

| Rank | Framework | Median CPU (ms) | CPU ms, runs 1 / 2 / 3 | Pass (s) | p50 / p95 (ms) | Start (ms) | Idle (MB) |
| ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | [GPUI](https://github.com/zed-industries/gpui) | 1.132812 | 1.484375 / 1.093750 / 1.132812 | 6.667 | 16.67 / 17.16 | 154.9 | 59.1 |
| 1 | [Rune](https://github.com/anomalyco/rune) | 1.132812 | 1.210938 / 1.054688 / 1.132812 | 3.333 | 2.59 / 14.78 | 66.2 | 82.2 |
| 3 | [egui](https://github.com/emilk/egui) | 1.289062 | 1.171875 / 1.289062 / 1.406250 | 6.667 | 16.68 / 17.17 | 537.7 | 172.4 |
| 4 | [iced](https://github.com/iced-rs/iced) | 1.406250 | 1.328125 / 1.562500 / 1.406250 | 6.666 | 16.68 / 17.16 | 590.9 | 144.1 |
| 5 | [CPUI](https://github.com/DEEIX-AI/cpui) | 2.070312 | 2.070312 / 2.109375 / 1.757812 | 6.667 | 16.66 / 17.14 | 34.1 | 21.6 |
| 6 | **[Onbit UI](https://github.com/fullstack-hub/onbit-ui)** | 4.375000 | 4.218750 / 4.375000 / 4.570312 | 6.666 | 16.67 / 17.16 | 62.2 | 15.7 |
| 7 | [Slint](https://github.com/slint-ui/slint) | 16.640625 | 17.070312 / 16.640625 / 16.640625 | 6.667 | 16.65 / 17.15 | 228.6 | 118.1 |

### Linux list

| Rank | Framework | Median CPU (ms) | CPU ms, runs 1 / 2 / 3 | Pass (s) | p50 / p95 (ms) | Start (ms) | Idle (MB) |
| ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | [Rune](https://github.com/anomalyco/rune) | 0.964858 | 1.875018 / 0.964858 / 0.808767 | 0.862 | 2.08 / 2.84 | 83.0 | 141.4 |
| 2 | [egui](https://github.com/emilk/egui) | 1.487116 | 1.487116 / 1.556762 / 1.195236 | 1.688 | 4.18 / 4.39 | 305.0 | 217.5 |
| 3 | [iced](https://github.com/iced-rs/iced) | 2.200064 | 2.117858 / 2.200064 / 2.267909 | 1.679 | 4.17 / 4.49 | 296.5 | 237.5 |
| 4 | [gtk4-rs](https://github.com/gtk-rs/gtk4-rs) | 2.237220 | 2.517513 / 2.237220 / 1.678479 | 2.254 | 4.90 / 8.41 | 171.8 | 164.0 |
| 5 | [Slint](https://github.com/slint-ui/slint) | 2.692466 | 2.788108 / 2.692466 / 2.028524 | 2.464 | 5.41 / 8.64 | 255.4 | 137.4 |
| 6 | [CPUI](https://github.com/DEEIX-AI/cpui) | 2.846019 | 2.846019 / 2.870393 / 2.384149 | 3.767 | 9.33 / 11.02 | 54.6 | 39.4 |
| 7 | **[Onbit UI (GTK 4)](https://github.com/fullstack-hub/onbit-ui)** | 3.176424 | 3.176424 / 2.604857 / 3.367671 | 2.930 | 8.20 / 8.62 | 192.8 | 169.5 |
| 8 | **[Onbit UI (GTK 3)](https://github.com/fullstack-hub/onbit-ui)** | 3.785468 | 3.705918 / 4.842478 / 3.785468 | 4.280 | 10.82 / 14.43 | 117.2 | 57.7 |
| 9 | [GPUI](https://github.com/zed-industries/gpui) | 4.112110 | 4.112110 / 4.269007 / 3.045026 | 3.269 | 8.17 / 12.71 | 395.1 | 357.5 |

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
