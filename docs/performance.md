# Onbit UI performance

[Home](../README.md) · [Counter](#counter-workload) · [10,000-row list](#10000-row-list) · [84 Gallery examples](#gallery-on-three-platforms) · [Downloads](#release-downloads-and-idle-memory) · [한국어](performance.ko.md)

## Counter workload

**CPU time per update and memory** · Shorter bars mean less CPU time. Each operating system has its own scale. Memory figures use decimal MB.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/counter-dark.svg">
  <img src="images/counter.svg" width="100%" alt="Counter CPU time per update and memory, sorted by CPU time for each desktop.">
</picture>

[All 66 counter runs](benchmarks/counter.csv) · [Original desktop measurements](desktop-runs.csv)

Each 800 × 600 window contained a greeting in Korean, a counter button and an editable field. We divided process CPU time between seconds 2 and 10 by the number of completed updates. The chart shows the median of three runs. GPU execution and display latency fall outside this measurement.

<details>
<summary>CPU time, update counts and memory by library</summary>

#### macOS

| Library | Median (ms) | Runs 1 / 2 / 3 (ms) | Updates | Memory (MB) |
| --- | ---: | ---: | ---: | ---: |
| **[Onbit UI](https://github.com/fullstack-hub/onbit-ui)** | 0.444796 | 0.446713 / 0.444796 / 0.315725 | 480 / 480 / 480 | 29.0 |
| [CPUI](https://github.com/DEEIX-AI/cpui) | 0.521533 | 0.565483 / 0.496417 / 0.521533 | 480 / 480 / 480 | 28.0 |
| [iced](https://github.com/iced-rs/iced) | 0.645887 | 0.645887 / 1.672851 / 0.553268 | 478 / 476 / 478 | 57.0 |
| [Slint](https://github.com/slint-ui/slint) | 1.260698 | 0.705265 / 1.260698 / 1.315794 | 479 / 480 / 480 | 95.0 |
| [GPUI](https://github.com/zed-industries/gpui) | 1.371505 | 1.378812 / 1.371505 / 1.189501 | 478 / 479 / 479 | 64.0 |
| [egui](https://github.com/emilk/egui) | 1.779097 | 0.890017 / 1.967082 / 1.779097 | 477 / 477 / 474 | 57.0 |
| [Rune](https://github.com/anomalyco/rune) | 1.873314 | 1.873314 / 1.895053 / 0.787945 | 474 / 472 / 476 | 55.0 |

#### Windows

| Library | Median (ms) | Runs 1 / 2 / 3 (ms) | Updates | Memory (MB) |
| --- | ---: | ---: | ---: | ---: |
| **[Onbit UI](https://github.com/fullstack-hub/onbit-ui)** | 0.227865 | 0.211589 / 0.227865 / 0.301264 | 1920 / 1920 / 1919 | 16.6 |
| [Rune](https://github.com/anomalyco/rune) | 0.553385 | 0.553385 / 0.520833 / 0.764974 | 960 / 960 / 960 | 78.4 |
| [CPUI](https://github.com/DEEIX-AI/cpui) | 0.585938 | 0.292969 / 0.585938 / 0.683594 | 480 / 480 / 480 | 20.2 |
| [GPUI](https://github.com/zed-industries/gpui) | 0.911458 | 0.878906 / 0.911458 / 0.911458 | 480 / 480 / 480 | 57.1 |
| [egui](https://github.com/emilk/egui) | 1.139323 | 1.171875 / 0.944010 / 1.139323 | 480 / 480 / 480 | 171.2 |
| [iced](https://github.com/iced-rs/iced) | 1.334635 | 1.334635 / 1.497396 / 1.269531 | 480 / 480 / 480 | 151.7 |
| [Slint](https://github.com/slint-ui/slint) | 16.699219 | 16.731771 / 16.699219 / 16.503906 | 480 / 480 / 480 | 117.3 |

#### Ubuntu

| Library | Median (ms) | Runs 1 / 2 / 3 (ms) | Updates | Memory (MB) |
| --- | ---: | ---: | ---: | ---: |
| **[Onbit UI](https://github.com/fullstack-hub/onbit-ui)** | 0.263352 | 0.263352 / 0.303631 / 0.244676 | 1885 / 1887 / 1901 | 72.3 |
| [CPUI](https://github.com/DEEIX-AI/cpui) | 0.340655 | 0.359315 / 0.340655 / 0.282396 | 1761 / 1774 / 1788 | 47.2 |
| [Rune](https://github.com/anomalyco/rune) | 0.813092 | 0.811422 / 0.813092 / 0.823900 | 3618 / 3567 / 3579 | 188.6 |
| [gtk4-rs](https://github.com/gtk-rs/gtk4-rs) | 0.813667 | 0.762185 / 0.813667 / 0.848058 | 1863 / 1866 / 1855 | 236.3 |
| [egui](https://github.com/emilk/egui) | 0.821003 | 0.821003 / 0.786601 / 0.911956 | 1834 / 1819 / 1808 | 250.9 |
| [GPUI](https://github.com/zed-industries/gpui) | 0.826079 | 0.826079 / 0.811465 / 0.895103 | 1842 / 1861 / 1846 | 393.7 |
| [iced](https://github.com/iced-rs/iced) | 0.846272 | 0.924557 / 0.846272 / 0.840385 | 1862 / 1867 / 1851 | 274.1 |
| [Slint](https://github.com/slint-ui/slint) | 1.455804 | 1.478961 / 1.455804 / 1.453857 | 1778 / 1854 / 1822 | 203.9 |

</details>

<details>
<summary>Devices, library versions and how to run the counter</summary>

We used the latest available run set for each library and OS. The [Onbit counter](../gallery/src/counter.rs) runs with the Gallery browser disabled. The other implementations followed [CPUI’s published method](https://cpui.io/guides/performance/#compared-with-other-frameworks). We built and measured them ourselves, one at a time. Each used its own release profile.

- **macOS** used an M5 Max running macOS 27.2 at 2× and 60 Hz on December 28, 2026. The seven libraries ran in three rounds. Idle memory is the median of ten physical footprint samples, one second apart, after two seconds of warm-up.
- **Windows 11** used a Lenovo with a Core i9-13900HX on AC power. The [Onbit run](https://github.com/fullstack-hub/onbit-ui/commit/ae2290219822eb2f573cb52130dfd5feaa5ce79a) on December 30 used the 240 Hz panel. The December 28 session also had a 60 Hz virtual display. Both used idle working set. We excluded a session that overlapped another build.
- **Ubuntu 24.04** used the same laptop on GNOME Wayland at 2560 × 1600 and about 240 Hz. The December 30 [Onbit and CPUI runs](https://github.com/fullstack-hub/onbit-ui/commit/0486d12f37037370f428f7db23bb94ed17bfd89c) sampled RSS during animation at about 8.8 seconds. The December 28 runs for the other libraries sampled idle RSS. Account for the difference in activity when comparing memory.

[CPUI](https://github.com/DEEIX-AI/cpui/commit/fb462866f490e5253b2f502cec19ff2bcefcd983) · [Rune](https://github.com/anomalyco/rune/commit/037b02768f45a04c81775a2c343dbeda7373f67f) · [GPUI 0.2.2](https://github.com/zed-industries/gpui) · [Slint 1.19.1](https://github.com/slint-ui/slint) · [egui 0.38.1](https://github.com/emilk/egui) · [iced 0.14](https://github.com/iced-rs/iced) · [gtk4-rs 0.10.3](https://github.com/gtk-rs/gtk4-rs)

Close the idle window before starting the animated run. A build with `list-cpui` also accepts `--counter --animate --cpui`.

```sh
cargo build --release --locked -p onbit-gallery
target/release/onbit-gallery --counter
target/release/onbit-gallery --counter --animate
```

System CPU load during the December 28 Windows measurements had a median of 3.8% across 659 samples. No build or installer processes were detected in that interval. Linux used Rust 1.100.1. The Rune build for Windows enabled Win32 Variant bindings. The GPUI build for Linux used `ENODATA` for the missing `ENOATTR` in xattr 0.2.3.

A separate Windows trace sampled 480 steady counter updates. Win32 kept the same controls and painted the button 669 times. The [caption update](../crates/platform/src/windows.rs) averaged 0.187 ms per update. [Button drawing](../crates/platform/src/windows/button.rs) averaged 0.344 ms per update, including 0.030 ms to allocate the drawing context and bitmap. For 600 list updates the parent paint handler averaged 4.075 ms and rebuilding and synchronizing the view averaged 0.161 ms. The trace measures elapsed time in nested calls. These intervals can overlap and cannot be added to estimate CPU time. The trace is excluded from the comparisons.

</details>

## 10,000-row list

Each library scrolled a selectable file list for ten seconds. **CPU ms** is process CPU time per change of the first visible row. **RAM MB** is memory at the end of the run. The tables below include the number of changes, which can differ even on the same route.

**One row per tick (1×)**

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/scroll-dark.svg">
  <img src="images/scroll.svg" width="100%" alt="CPU time per change of the first visible row and memory for a 10,000-row list, one row per tick. Seven libraries on macOS and Windows, eight on Ubuntu.">
</picture>

**Six rows per tick (6×)**

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/scroll-fast-dark.svg">
  <img src="images/scroll-fast.svg" width="100%" alt="CPU time per change of the first visible row and memory for a 10,000-row list, six rows per tick. Seven libraries on macOS and Windows, eight on Ubuntu.">
</picture>

[All 124 scrolling runs](benchmarks/scroll.csv) · [Windows frame times](#windows-frame-times) · [Run the Gallery benchmark](#native-list-trials)

<details>
<summary>CPU time, position changes, memory and sample counts</summary>

#### macOS

| Step | Library | CPU (ms/change) | Changes | Memory (MB) | Runs |
| --- | --- | ---: | ---: | ---: | ---: |
| 1× | **[Onbit UI](https://github.com/fullstack-hub/onbit-ui)** | 1.948812 | 1,180 | 115.9 | 1 |
| 1× | [egui](https://github.com/emilk/egui) | 2.524543 | 1,180 | 119.2 | 3 |
| 1× | [GPUI](https://github.com/zed-industries/gpui) | 2.946707 | 1,189 | 103.8 | 3 |
| 1× | [Slint](https://github.com/slint-ui/slint) | 3.150435 | 1,134 | 112.0 | 3 |
| 1× | [CPUI](https://github.com/DEEIX-AI/cpui) | 3.640912 | 1,128 | 117.9 | 1 |
| 1× | [Rune](https://github.com/anomalyco/rune) | 4.109476 | 1,096 | 119.6 | 3 |
| 1× | [iced](https://github.com/iced-rs/iced) | 5.198223 | 1,186 | 102.5 | 3 |
| 6× | [egui](https://github.com/emilk/egui) | 2.823987 | 1,179 | 120.4 | 3 |
| 6× | **[Onbit UI](https://github.com/fullstack-hub/onbit-ui)** | 2.923940 | 1,189 | 121.8 | 1 |
| 6× | [Slint](https://github.com/slint-ui/slint) | 3.578533 | 1,121 | 111.4 | 3 |
| 6× | [CPUI](https://github.com/DEEIX-AI/cpui) | 3.938702 | 1,099 | 120.6 | 1 |
| 6× | [GPUI](https://github.com/zed-industries/gpui) | 4.712463 | 1,183 | 103.5 | 3 |
| 6× | [Rune](https://github.com/anomalyco/rune) | 4.915572 | 1,079 | 121.7 | 3 |
| 6× | [iced](https://github.com/iced-rs/iced) | 5.347071 | 1,184 | 102.5 | 3 |

#### Windows

| Step | Library | CPU (ms/change) | Changes | Memory (MB) | Runs |
| --- | --- | ---: | ---: | ---: | ---: |
| 1× | **[Onbit UI](https://github.com/fullstack-hub/onbit-ui)** | 0.841246 | 2,397 | 63.4 | 3 |
| 1× | [Slint](https://github.com/slint-ui/slint) | 1.198707 | 2,259 | 152.9 | 3 |
| 1× | [egui](https://github.com/emilk/egui) | 1.258063 | 2,250 | 220.7 | 3 |
| 1× | [CPUI](https://github.com/DEEIX-AI/cpui) | 1.509979 | 2,380 | 73.2 | 3 |
| 1× | [Rune](https://github.com/anomalyco/rune) | 1.562500 | 2,399 | 129.6 | 3 |
| 1× | [GPUI](https://github.com/zed-industries/gpui) | 1.714575 | 2,120 | 101.1 | 3 |
| 1× | [iced](https://github.com/iced-rs/iced) | 1.826114 | 2,199 | 213.5 | 3 |
| 6× | **[Onbit UI](https://github.com/fullstack-hub/onbit-ui)** | 1.062970 | 2,396 | 63.4 | 3 |
| 6× | [egui](https://github.com/emilk/egui) | 1.434313 | 2,253 | 221.1 | 3 |
| 6× | [Slint](https://github.com/slint-ui/slint) | 1.547370 | 2,273 | 153.3 | 3 |
| 6× | [CPUI](https://github.com/DEEIX-AI/cpui) | 1.599514 | 2,370 | 77.0 | 3 |
| 6× | [GPUI](https://github.com/zed-industries/gpui) | 1.644033 | 2,338 | 101.3 | 3 |
| 6× | [iced](https://github.com/iced-rs/iced) | 1.749600 | 2,190 | 213.0 | 3 |
| 6× | [Rune](https://github.com/anomalyco/rune) | 2.072039 | 2,397 | 140.5 | 3 |

#### Ubuntu

| Step | Library | CPU (ms/change) | Changes | Memory (MB) | Runs |
| --- | --- | ---: | ---: | ---: | ---: |
| 1× | **[Onbit UI](https://github.com/fullstack-hub/onbit-ui)** | 1.868979 | 600 | 49.9 | 3 |
| 1× | [egui](https://github.com/emilk/egui) | 1.941497 | 600 | 215.0 | 3 |
| 1× | [CPUI](https://github.com/DEEIX-AI/cpui) | 2.054638 | 600 | 28.2 | 3 |
| 1× | [Slint](https://github.com/slint-ui/slint) | 2.601062 | 600 | 94.1 | 3 |
| 1× | [GPUI](https://github.com/zed-industries/gpui) | 3.059703 | 599 | 370.1 | 3 |
| 1× | [iced](https://github.com/iced-rs/iced) | 3.623835 | 600 | 241.2 | 3 |
| 1× | [gtk4-rs](https://github.com/gtk-rs/gtk4-rs) | 3.680958 | 600 | 171.0 | 3 |
| 1× | [Rune](https://github.com/anomalyco/rune) | 4.374246 | 597 | 163.5 | 3 |
| 6× | **[Onbit UI](https://github.com/fullstack-hub/onbit-ui)** | 2.040252 | 600 | 49.9 | 3 |
| 6× | [egui](https://github.com/emilk/egui) | 2.221759 | 600 | 215.5 | 3 |
| 6× | [CPUI](https://github.com/DEEIX-AI/cpui) | 2.370953 | 600 | 30.0 | 3 |
| 6× | [gtk4-rs](https://github.com/gtk-rs/gtk4-rs) | 3.402618 | 600 | 170.7 | 3 |
| 6× | [Slint](https://github.com/slint-ui/slint) | 3.509801 | 600 | 94.3 | 3 |
| 6× | [iced](https://github.com/iced-rs/iced) | 3.691752 | 600 | 241.1 | 3 |
| 6× | [GPUI](https://github.com/zed-industries/gpui) | 4.536502 | 599 | 370.5 | 3 |
| 6× | [Rune](https://github.com/anomalyco/rune) | 5.725199 | 600 | 164.6 | 3 |

</details>

### Trial record

Each run starts at row 0 in an 800 × 600 window. Twelve 48-unit rows show a folder icon, title, description and size. The second row starts selected. After a one-second warm-up, the requested distance follows elapsed time and the display rate. Delayed updates can cross multiple rows. At the end of the list the route reverses. We checked the final position against the requested route.

| Platform | Computer and display | Final first row at 1× / 6× |
| --- | --- | ---: |
| macOS | M1 Max, 120 Hz | 1,200 / 7,200 |
| Windows 11 | Lenovo i9-13900HX, 240 Hz, DXGI | 2,400 / 5,576 |
| Ubuntu 24.04 | Lenovo i9-13900HX, isolated Xwayland, 60 Hz | 600 / 3,600 |

The charts keep the December 30 Onbit and CPUI runs on [macOS](https://github.com/fullstack-hub/onbit-ui/commit/62ef1a193e69da20774679a971db037986814a18), [Windows](https://github.com/fullstack-hub/onbit-ui/commit/ae2290219822eb2f573cb52130dfd5feaa5ce79a) and [Ubuntu](https://github.com/fullstack-hub/onbit-ui/commit/0486d12f37037370f428f7db23bb94ed17bfd89c). The other libraries ran separately on the same hardware and routes. Each value is the median of three runs, except for one run per speed for Onbit and CPUI on macOS. Memory is working set on Windows and resident size elsewhere. Compare within one operating system and speed.

<details>
<summary>How each library scrolls</summary>

Onbit and CPUI use the Gallery drivers below. The other libraries used temporary Rust programs. Each program advanced its scrollable content and read back its position. Scheduling, input paths, text rendering and accessibility differ by toolkit.

| Library | List and input |
| --- | --- |
| [egui](https://github.com/emilk/egui) | `ScrollArea::show_rows` with a smooth scroll delta |
| [GPUI](https://github.com/zed-industries/gpui) | `uniform_list` with pixel-based wheel events |
| [iced](https://github.com/iced-rs/iced) | `scrollable` with `scroll_by`, a visible range, twelve extra rows on each side and spacers for the rest |
| [Rune](https://github.com/anomalyco/rune) | `virtual_rows` with `scroll_to_y` and observed offsets |
| [Slint](https://github.com/slint-ui/slint) | `ListView` with `PointerScrolled` and the viewport offset |
| [gtk4-rs](https://github.com/gtk-rs/gtk4-rs) | GTK `ListView` in a `ScrolledWindow` with scroll controller events |

The `-external` session suffix identifies the additional trials. Windows `unix_s` values in these sessions reflect a system clock about nine hours behind. Elapsed and CPU times use separate monotonic and process clocks.

The [older desktop measurements](desktop-runs.csv) include a loop that replaced labels on a page. The scroll charts use only runs that moved the viewport. The [original list log](benchmarks/list-runs.csv) also covers 1,000 and 100,000 rows, jumps, blank windows and diagnostic runs.

</details>

### Windows frame times

DXGI recorded changes to a pair of colored markers in the first visible row. These numbers describe observed desktop updates. The observer can skip intermediate images. Times are in milliseconds. The macOS and Ubuntu comparisons measure position changes only.

<details>
<summary>Observed frames, intervals, missed refresh slots and first visibility</summary>

| Step | Library | Frames | p50 | p95 | p99 | Max | Missed (%) | First visible | CPU/frame |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1× | **[Onbit UI](https://github.com/fullstack-hub/onbit-ui)** | 2366 | 4.165 | 4.333 | 8.224 | 8.909 | 1.34 | 122.217 | 0.846 |
| 1× | [Slint](https://github.com/slint-ui/slint) | 2223 | 4.179 | 8.256 | 8.421 | 15.851 | 7.30 | 271.544 | 1.216 |
| 1× | [egui](https://github.com/emilk/egui) | 2197 | 4.167 | 4.347 | 22.238 | 49.428 | 8.35 | 578.518 | 1.289 |
| 1× | [CPUI](https://github.com/DEEIX-AI/cpui) | 1923 | 4.213 | 8.368 | 8.498 | 12.510 | 19.85 | 136.838 | 1.869 |
| 1× | [Rune](https://github.com/anomalyco/rune) | 2379 | 4.166 | 4.356 | 4.998 | 11.358 | 0.92 | 66.179 | 1.574 |
| 1× | [GPUI](https://github.com/zed-industries/gpui) | 1569 | 4.337 | 9.080 | 12.749 | 106.078 | 34.64 | 210.219 | 2.290 |
| 1× | [iced](https://github.com/iced-rs/iced) | 2123 | 4.170 | 4.466 | 26.462 | 47.061 | 11.44 | 541.016 | 1.891 |
| 6× | **[Onbit UI](https://github.com/fullstack-hub/onbit-ui)** | 2367 | 4.166 | 4.388 | 8.314 | 12.661 | 1.29 | 123.321 | 1.076 |
| 6× | [egui](https://github.com/emilk/egui) | 2198 | 4.167 | 4.361 | 20.729 | 49.968 | 8.31 | 568.512 | 1.476 |
| 6× | [Slint](https://github.com/slint-ui/slint) | 2229 | 4.181 | 8.227 | 8.417 | 16.698 | 7.05 | 290.755 | 1.580 |
| 6× | [CPUI](https://github.com/DEEIX-AI/cpui) | 1833 | 4.216 | 8.387 | 8.561 | 12.624 | 23.57 | 124.129 | 1.997 |
| 6× | [GPUI](https://github.com/zed-industries/gpui) | 1622 | 4.294 | 8.589 | 12.673 | 62.458 | 32.40 | 207.321 | 2.304 |
| 6× | [iced](https://github.com/iced-rs/iced) | 2120 | 4.169 | 4.416 | 27.789 | 55.445 | 11.62 | 589.111 | 1.806 |
| 6× | [Rune](https://github.com/anomalyco/rune) | 2375 | 4.165 | 4.346 | 7.635 | 12.118 | 1.17 | 59.883 | 2.095 |

</details>

### Native list trials

The Gallery's `--list-perf` command runs a selectable list in an 800 × 600 window. Twelve 48-point rows show a folder, a 14-point title, a 12-point description and a right-hand value. The second row starts selected. Onbit uses `RowList::set_uniform_rows` for equal heights, so only the rows in and near the viewport need keys and controls. Each trial opens the same Gallery executable in a fresh process, warms up for one second and records ten seconds. It waits another 250 ms for pending presentation reports. The default sweep runs three repetitions per size (1,000, 10,000 and 100,000) and motion (one row per tick, six rows per tick, or a single jump to the end). Continuous motion reverses at the boundary. Both engines use elapsed time and the declared refresh rate to follow the same route. On Windows, all drivers skip whole overdue periods while preserving the original timer phase. Each tick combines delayed input up to the next boundary. After a turn, the next tick catches up. Incomplete routes and mismatched final rows are marked `input_not_verified`. Check `requested_rows`, `final_target` and `final_row` before comparing trials. At 240 Hz with 10,000 rows the fast route travels 14,400 rows, turns at 9,988 and ends at 5,576. The slow route travels 2,400 rows and ends at 2,400.

Use a release build of the Gallery with `--features list-cpui` to include CPUI 0.1.2. The normal build includes only Onbit. Keep the window unobscured and the pointer over the list. Use a fixed refresh rate on the same idle device. Set `ONBIT_LIST_MACHINE`, `ONBIT_LIST_REV` and `ONBIT_LIST_HZ` to the machine name, commit and display rate. Use a new output directory for each session.

On macOS, both engines pick the first display with enough usable space for the full window and its title bar, starting with the primary display. The Gallery logs the selected display, content size and backing scale. Check that both runs report the same display and scale. A small virtual display can otherwise shrink the window and change how far a wheel event moves the list. The catalog measurement uses the same check for its 1120 × 790 window.

```sh
onbit-gallery --list-perf results onbit
onbit-gallery --list-perf results cpui
# A single trial
onbit-gallery --list-perf diagnostics onbit 10000 fast 1
```

Each summary CSV has an accompanying `.samples.csv`. Rows marked `window` contain completed presentation timestamps from the GTK frame clock or row changes observed in the Windows desktop image. The nearest-rank percentiles use consecutive timestamps. Missed refresh slots are the excess over one interval, rounded to the nearest whole refresh, divided by all elapsed refresh slots. First visibility starts just before model creation. CPU time uses the process clock. Memory is the resident set at the end of the interval (working set on Windows). The jump is a single operation, so it has no steady-state percentiles.

<details>
<summary>Display observations and diagnostic options</summary>

On Windows, run both engines on the unrotated primary display in SDR with the entire window visible. For each trial, the observer centers its own comparison window above other windows without taking focus. The Gallery uses [DXGI Desktop Duplication](https://learn.microsoft.com/en-us/windows/win32/api/dxgi1_2/ns-dxgi1_2-dxgi_outdupl_frame_info) in the current desktop session. After initializing the observer, the Gallery starts the launch clock before building the model. Two colored blocks encode each row number. The observer reads a 128 × 32 pixel strip through the first row. It records `LastPresentTime` only when it decodes a new row. The first valid tag supplies first visibility. This measures an observed desktop image change, without measuring physical panel latency. No images are saved.

For a Windows control run, replace `onbit` with `blank`. For example, `onbit-gallery --list-perf diagnostics blank 10000 fast 1` moves only the two marker colors along the same index sequence. It uses the same window size, timer, monitor and observer, without allocating or drawing list rows. Its input count refers to marker requests. This baseline includes window creation, drawing the marker, desktop composition and observation.

Set `ONBIT_LIST_TRACE=1` for separate diagnostic runs. In `.samples.csv`, compare `model_ready`, `platform_ready`, `hwnd_ready`, `show_start` and `window_ready` with the first `scanline`. For motion, join `input_start` (previous row), `draw_start`, `blit_start` (list only), `paint_return`, `wheel_return` (wheel only) and `pump_done` in time order. `paint_return` records the return from drawing on the CPU. The optional `thumb_move` records a native position notification for the scroll thumb. Only changed tags count as observed presentations. The separate `.reads.csv` records desktop timestamps, acquisition and read completion, including repeated or undecodable tags and the number of accumulated desktop frames. All these timestamps use the same performance counter in microseconds. Optional `ONBIT_LIST_DESKTOP_TRACE=1` also samples the desktop vertical blank clock. Exclude traces and blank runs from the ranking.

For Windows diagnostics, use the same input and readback settings for both engines and the blank control. Each summary records `vblank_phase_us` and `readback`. Keep the default timer and immediate readback for comparisons with earlier runs.

- Set `ONBIT_LIST_VBLANK_US=0` to send input after the primary output's [vertical blank](https://learn.microsoft.com/en-us/windows/win32/api/dxgi/nf-dxgi-idxgioutput-waitforvblank). A positive value adds a delay in microseconds, shorter than a refresh. The original elapsed-time route still determines the distance. A clock wakeup never counts as a presentation.
- Set `ONBIT_LIST_PIPELINED=1` to let the GPU copy the marker strip while the observer waits for the next update. The observer reads the previous strip before reusing it, including when the wait times out. Each tag keeps the original desktop timestamp and accumulation count. Leave `ONBIT_LIST_EARLY_RELEASE` unset for this mode.

Two additional controls require `ONBIT_LIST_TRACE=1`. Set just one at a time. `ONBIT_LIST_EARLY_RELEASE=1` returns the desktop frame to DXGI after copying the strip, before waiting for CPU access to the copy. Compare `released_us` and `read_done_us` in the read log. `ONBIT_LIST_NO_TRANSITION=1` requests that Windows skip the opening transition for the Onbit or blank trial window only. Verify `transition_disabled` in the sample log. Keep both variables unset for official runs.

- `scanline` gives the decoded index and timestamp. An `accumulated_N` entry flags a combined capture. Intermediate desktop updates cannot be recovered. Observer gaps can inflate frame intervals, so keep these flags with the results. The observer contributes to process CPU and working set. Set `ONBIT_LIST_NO_CAPTURE=1` only for separate CPU diagnostics.
- `N/A` means the OS or toolkit did not supply the required observation. Desktop-wide DWM (optional `ONBIT_LIST_DESKTOP_TRACE=1`) and AppKit display-link timestamps are marked `desktop`. They cannot confirm a particular window was presented. CPUI does not expose completed window presentation times directly. Neither callbacks nor position changes substitute for presented frames.
- `position` records the first visible row. Discard `input_not_verified` runs. A motion trial requires at least two position changes and at least half as many changes as inputs. A jump must reach the last page and stay there. Compare movement traces before comparing CPU costs. On Windows, macOS and Linux, `ONBIT_LIST_TRACE=1` writes nested wall-time spans to `.trace.csv`. On macOS, `create` counts newly constructed native views, `arrange` covers scroll hierarchy updates and `focus_loop` covers keyboard navigation order. These costs can overlap with `render` and `wheel`. Keep diagnostic runs out of official results.
- Onbit uses platform wheel handlers and the native Windows end-scroll command. CPUI uses native wheel events paced at the declared rate. On Windows the comparison window keeps the injected pointer over its content by ignoring mouse-leave notifications during the trial. The system cursor stays in place. Onbit exposes each row as a single named control with position and selection. CPUI uses a focusable title button and separate labels. Icons, font metrics and keyboard semantics differ.
- On Linux, `blank` updates just two color blocks in a GTK window. Run it at the same rate to check the display path. In GTK traces, `wheel` measures synchronous input handling. The `gdk_*` rows are counts only. Compare ticks with completed timings that have a presentation timestamp (`gdk_presented`), completed timings without one (`gdk_no_time`) and expired or unavailable history. Only completed timestamps contribute to window frame intervals. Gaps in feedback can inflate those intervals.
- CPUI on Linux requires an isolated X11 session, an unobstructed focused window, the pointer over its content and explicit opt-in with `ONBIT_LIST_X11=1`. With winit 0.30.13, X11 reports a wheel step on both press and release. The driver pairs consecutive XTEST transitions, each worth 40 logical pixels, and releases any held button at a turn or after recording the trial. To reach the requested first row, the driver can scroll up to 32 pixels into a 48-pixel row. It credits those pixels toward the next step and resets the credit when the list reverses at an endpoint. Run Onbit on the same X11 display. Wayland cannot use this injector. CPUI's X11 jump is unavailable.

</details>

## Release downloads and idle memory

The [Onbit UI 1.0.0 downloads](https://github.com/fullstack-hub/onbit-ui/releases/tag/v1.0.0) include the following archives. The executable column measures the binary inside each archive. The Mac app ZIP also contains the icon, Developer ID signature and notarization ticket.

| Download | Archive (bytes) | Executable (bytes) |
| --- | ---: | ---: |
| macOS arm64 app ZIP | 3,206,524 | 2,580,688 |
| macOS arm64 portable | 1,450,420 | 2,577,328 |
| Windows x64 portable | 1,454,782 | 3,068,416 |
| Linux x64 portable | 2,086,479 | 4,622,008 |
| Core source | 161,009 | N/A |

<details>
<summary>Earlier download sizes and idle memory</summary>

These sizes are from the [0.1.0 portable builds](https://github.com/fullstack-hub/onbit-ui/actions/runs/52251596945).

| Platform | Portable archive, bytes | Executable, bytes |
| --- | ---: | ---: |
| macOS arm64 | 1,001,385 | 1,891,600 |
| Windows x64 | 934,328 | 2,038,272 |
| Linux x64 | 1,057,338 | 2,386,752 |

On macOS 27.2 with an M5 Max, the [development Gallery](https://github.com/fullstack-hub/onbit-ui/commit/7bf8d7af0e08332605ebb4fd89c990fea42b7ede) was left on Overview after opening Button and returning to the list. The macOS command `footprint -p <pid>` reported 39 MB in all ten samples taken one second apart. This measures physical footprint for the running Gallery, including its examples.

</details>

## Gallery on three platforms

On 2026-12-30 we ran the same 633 actions across 84 examples on the [same revision](https://github.com/fullstack-hub/onbit-ui/commit/62ef1a193e69da20774679a971db037986814a18) in each mode on each OS. The preview isolates the example. The Gallery includes the example browser, properties and code. These times cover dispatch through the native view update. Each mode has one recorded pass.

| OS | Mode | p50 (ms) | p95 (ms) | p99 (ms) | Max (ms) |
| --- | --- | ---: | ---: | ---: | ---: |
| macOS | Preview | 0.803 | 7.001 | 14.239 | 29.511 |
| macOS | Gallery | 2.283 | 6.482 | 10.285 | 20.663 |
| Windows | Preview | 0.255 | 9.772 | 16.065 | 23.725 |
| Windows | Gallery | 0.841 | 7.311 | 16.249 | 38.236 |
| Ubuntu | Preview | 0.373 | 5.318 | 11.445 | 20.577 |
| Ubuntu | Gallery | 0.972 | 7.250 | 13.436 | 22.069 |

[504 example summaries](benchmarks/catalog-components.csv) · [3,798 actions](benchmarks/catalog-actions.csv) · [Run the Gallery measurements](#repeating-the-same-actions-on-each-desktop)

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

### Repeating the same actions on each desktop

The installed development Gallery can measure all 84 current examples, including SVG and PNG. Use a new CSV path for each run. The last argument is the number of recorded rounds. A full warm-up round precedes them.

```sh
onbit-gallery --catalog-perf preview.csv preview 5
onbit-gallery --catalog-perf gallery.csv gallery 5
```

Both modes use the same window, preview position and [typed actions](../gallery/src/catalog_perf.rs). `preview` mounts just the example. `gallery` includes navigation, settings and source code. Each round enters each example, activates the first supported button or toggle where available, resets it, visits the other variants, changes each setting and switches to dark and back to light. Compare matching example, action, index and step across runs. Keyboard input, drag gestures and file dialogs have separate checks.

- `dispatch_to_views_ns` ends when the native view update returns. It excludes physical input, deferred drawing and presentation. The older AppKit table above also measures display and submission.
- `model_and_layout_ns` is the portion spent building and laying out the view tree. `passes` and `items` include extra passes requested by scrolling.
- `process_cpu_with_pump_ns` includes deferred work while processing events for another 20 ms. Sum it over an entire round. The Windows process clock can be too coarse for individual events.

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

Compare the same workload across platforms using only `dispatch_to_views_ns`. Win32 redraw and GTK pending work have different completion boundaries. See [AppKit appearance transitions](composition.md#macos-appearance-transitions) for memory probes and alternative rendering paths.
