<div align="center">
  <img src="gallery/Icon.png" width="92" alt="Onbit Gallery">
  <h1>Onbit UI</h1>
  <p><strong>English</strong> · <a href="README.ko.md" lang="ko">한국어</a></p>
  <p>Created by a Korean developer at FULLSTACKHUB.</p>
  <p><strong>One Rust view. Native controls on macOS, Windows and Linux.</strong></p>
  <p>
    <a href="#download-011">Download</a> ·
    <a href="docs/installation.md#create-a-desktop-app">Build your first app</a> ·
    <a href="docs/screenshots.md">Gallery screenshots</a> ·
    <a href="COMPONENTS.md">API index</a> ·
    <a href="#how-onbit-compares">Comparison</a> ·
    <a href="docs/performance.md">Benchmarks</a>
  </p>
</div>

[![A 30-second tour of the Gallery, from native controls to custom drawing and theme design](docs/images/gallery-tour.gif)](docs/gallery.md)

<p align="center"><strong>84 interactive examples</strong> · <strong>29 MB idle memory</strong> · <strong>0.445 ms CPU per counter update on macOS</strong><br>
  <sub>Memory and CPU figures are for the <a href="#counter-performance">800 × 600 counter</a>. <a href="docs/screenshots.md">Gallery screenshots</a></sub>
</p>

## Download 0.1.1

Try the Gallery without installing Rust. This is a development preview and the API may change.

**Gallery** · [macOS arm64](https://github.com/fullstack-hub/onbit-ui/releases/download/v0.1.1/onbit-gallery-macos-arm64.zip) · [Windows x64](https://github.com/fullstack-hub/onbit-ui/releases/download/v0.1.1/onbit-gallery-windows-x64.zip) · [Linux x64](https://github.com/fullstack-hub/onbit-ui/releases/download/v0.1.1/onbit-gallery-linux-x64.tar.gz)

**Rust libraries** · [Core source](https://github.com/fullstack-hub/onbit-ui/releases/download/v0.1.1/onbit-core-0.1.1.tar.gz) · [Full workspace](https://github.com/fullstack-hub/onbit-ui/archive/refs/tags/v0.1.1.tar.gz) · [Installation and system requirements](docs/installation.md)

## Inside the Gallery

**New in 0.1.1** · [Rust syntax highlighting](docs/gallery.md#explore-svg-png-and-rust-syntax) · [SVG and PNG images](docs/installation.md#svg-and-png-images)

Choose a preview, change a property and see the Rust that produced it. Each example identifies the native control or Onbit composition behind it. The screenshots below come from the AppKit build. Select any image to see it at full size.

<p>
  <a href="docs/images/overview-light.png"><img src="docs/images/overview-light.png" width="49%" alt="Text fields, switches, buttons, sliders and icons"></a>
  <a href="docs/images/overview-media.png"><img src="docs/images/overview-media.png" width="49%" alt="Canvas, carousel, color picker and command controls"></a>
</p>

### Native input and selection

Pick a date in the system calendar. Open **Select** and move through the choices with the keyboard. In **Text Input**, try your usual input method and watch the field keep its focus as the view changes.

<p>
  <a href="docs/images/calendar.png"><img src="docs/images/calendar.png" width="49%" alt="AppKit date picker and selected date"></a>
  <a href="docs/images/select.png"><img src="docs/images/select.png" width="49%" alt="An open delivery frequency list with the current choice checked"></a>
</p>

### Data and navigation

Sort files by name or size in **Table**. Switch to **Row List** to select and drag rows in a 10,000-item collection. Try [**Bar Chart**](docs/images/bar-chart.png) and **Scatter Plot** to see how the axes and values are drawn.

<p>
  <a href="docs/images/table.png"><img src="docs/images/table.png" width="49%" alt="File table with filter and sortable columns"></a>
  <a href="docs/images/rows.png"><img src="docs/images/rows.png" width="49%" alt="Virtualized file rows with selection and drag options"></a>
</p>

<p>
  <a href="docs/images/overview-data.png"><img src="docs/images/overview-data.png" width="49%" alt="Progress, rating, scrolling, a scatter plot and row layouts"></a>
  <a href="docs/images/overview-trees.png"><img src="docs/images/overview-trees.png" width="49%" alt="Tree, tabs, toolbar, time picker and title bar"></a>
</p>

### Graphics and motion

Move the arrows inside **Carousel** or turn on autoplay. Open **Native Surface** to see standard controls over an app-drawn view. Use **Properties** for the current settings and **Full source** for the surrounding layout.

<p>
  <a href="docs/images/carousel.png"><img src="docs/images/carousel.png" width="49%" alt="Landscape slides with captions and autoplay controls"></a>
  <a href="docs/images/native-surface.png"><img src="docs/images/native-surface.png" width="49%" alt="A native surface with a landscape and an overlaid Like button"></a>
</p>

<p>
  <a href="docs/images/image.png"><img src="docs/images/image.png" width="49%" alt="A generated landscape displayed with the image control"></a>
  <a href="docs/images/gradient.png"><img src="docs/images/gradient.png" width="49%" alt="A three-stop gradient and four fades to transparency"></a>
</p>

### Build a theme

Open **Theme builder** and choose a seed color or an image. Compare contrast across both appearances, adjust the neutral tint and use **Copy Rust** to export the palettes.

[![Theme builder with light and dark role colors, contrast ratios and tonal scales](docs/images/theme-builder.png)](docs/images/theme-builder.png)

[See all ten Gallery pages](docs/screenshots.md) · [Follow the hands-on tour](docs/gallery.md) · [Find a component by API](COMPONENTS.md)

## Why Onbit?

Write one Rust application model. Onbit connects it to AppKit, Win32 or GTK 4 without an embedded browser.

- **Keep desktop conventions.** Use native controls for editing, selection and focus. Compose higher-level views such as charts, cards and navigation from controls and drawing primitives.
- **Keep state in Rust.** Describe the view from your model. Stable field IDs let Onbit reuse controls as the view changes, so an editor can keep its selection and composition.
- **Pay for the pieces you use.** [Core](crates/core) owns state, actions, layout and themes. The [platform layer](crates/platform) hosts windows and controls. The Gallery carries its own examples, diagnostics and image decoders.

## How Onbit compares

Onbit puts real desktop controls inside a Rust view. On macOS, for example, **Calendar** uses an AppKit date picker, while **Month grid** draws an Onbit calendar. You can use both in the same window.

| Library | What draws the UI | Design focus |
| --- | --- | --- |
| **[Onbit UI](https://github.com/fullstack-hub/onbit-ui)** | AppKit, Win32 and GTK 4 controls plus composed views | Share a Rust application model and keep desktop editing, focus and dialogs |
| [gtk4-rs](https://github.com/gtk-rs/gtk4-rs) | GTK 4 widgets on each target | Access the GTK ecosystem from Rust |
| [native-windows-gui](https://github.com/gabdube/native-windows-gui) | Win32 controls | Build Windows-specific interfaces |
| [CPUI](https://github.com/DEEIX-AI/cpui) | CPU rasterization | Immediate-mode desktop UI without a GPU requirement |
| [Rune](https://github.com/anomalyco/rune) | GPU rendering with Rust layouts | Compose custom views in Rust |
| [egui](https://github.com/emilk/egui) | Immediate-mode widgets drawn by a renderer | Integrate tools and interactive views into native or web apps |
| [Iced](https://github.com/iced-rs/iced) | GPU or software rendering | Organize state, messages and updates around the Elm architecture |
| [Slint](https://github.com/slint-ui/slint) | GPU or software rendering | Describe interfaces declaratively for desktop and embedded systems |
| [GPUI](https://github.com/zed-industries/gpui) | GPU-rendered elements with CSS-like layout methods | Build custom, interactive desktop interfaces in Rust |
| [Tauri](https://github.com/tauri-apps/tauri) | HTML and CSS in a system WebView | Pair a web frontend with a Rust backend |
| [Dioxus Desktop](https://github.com/DioxusLabs/dioxus) | Rust components rendered through a system WebView | Share declarative UI across desktop and web |

**Where CSS fits.** Tauri and the Dioxus Desktop WebView renderer use browser layout. GPUI exposes familiar styling concepts through Rust. Onbit uses Rust layout and themes, including [GTK CSS for native widget colors](crates/platform/src/linux4/controls.rs) on Linux. It ships no HTML frontend and requires no WebView.

Linux builds on develop use GTK 4. The 0.1.1 release uses GTK 3. [Linux setup and compatibility](docs/installation.md#linux-on-develop)

### Counter performance

We updated a counter and paged through 10,000 rows, 25 at a time, in separate 800 × 600 windows. Each ranking uses the median **process CPU time per update** over three runs, lowest first. Here is where Onbit placed in each test.

| OS | Onbit backend | Counter rank and CPU time | List rank and CPU time |
| --- | --- | ---: | ---: |
| macOS | AppKit | 1 / 7 · 0.445 ms | 7 / 7 · 3.063 ms |
| Windows | Win32 | 3 / 7 · 0.781 ms | 6 / 7 · 4.375 ms |
| Linux | GTK 4 | 7 / 9 · 1.074 ms | 7 / 9 · 3.176 ms |
| Linux | GTK 3 | 9 / 9 · 1.827 ms | 8 / 9 · 3.785 ms |

On Linux, moving to GTK 4 cut the time to page through 10,000 rows from **4.28 s to 2.93 s**. Idle list RSS rose from **57.7 MB to 169.5 MB**.

Update rates vary by framework. CPU time excludes GPU and compositor work. List intervals measure time between callbacks. [Runs, versions and methods](docs/performance.md#counter-workload)

<details>
<summary><strong>macOS counter</strong></summary>

| Rank | Framework | Renderer | Median CPU per update | Range | Idle memory |
| ---: | --- | --- | ---: | ---: | ---: |
| 1 | **[Onbit UI](https://github.com/fullstack-hub/onbit-ui)** | **AppKit** | **0.445 ms** | **0.316–0.447 ms** | **29 MB** |
| 2 | [CPUI](https://github.com/DEEIX-AI/cpui) | CPU | 0.522 ms | 0.496–0.565 ms | 28 MB |
| 3 | [iced](https://github.com/iced-rs/iced) | wgpu | 0.646 ms | 0.553–1.673 ms | 57 MB |
| 4 | [Slint](https://github.com/slint-ui/slint) | FemtoVG | 1.261 ms | 0.705–1.316 ms | 95 MB |
| 5 | [GPUI](https://github.com/zed-industries/gpui) | Metal | 1.372 ms | 1.190–1.379 ms | 64 MB |
| 6 | [egui](https://github.com/emilk/egui) | wgpu | 1.779 ms | 0.890–1.967 ms | 57 MB |
| 7 | [Rune](https://github.com/anomalyco/rune) | Metal | 1.873 ms | 0.788–1.895 ms | 55 MB |

</details>

<details>
<summary><strong>macOS 10,000-row list</strong></summary>

| Rank | Framework | Median CPU (ms) | 10k rows (s) | p95 interval (ms) | Idle (MB) |
| ---: | --- | ---: | ---: | ---: | ---: |
| 1 | [Slint](https://github.com/slint-ui/slint) | 1.085 | 6.667 | 16.86 | 99.4 |
| 2 | [Rune](https://github.com/anomalyco/rune) | 1.216 | 3.369 | 15.73 | 67.9 |
| 3 | [GPUI](https://github.com/zed-industries/gpui) | 1.362 | 6.678 | 17.64 | 67.0 |
| 4 | [CPUI](https://github.com/DEEIX-AI/cpui) | 1.372 | 6.667 | 16.70 | 29.7 |
| 5 | [egui](https://github.com/emilk/egui) | 1.791 | 6.684 | 17.23 | 65.3 |
| 6 | [iced](https://github.com/iced-rs/iced) | 2.531 | 6.667 | 17.11 | 61.0 |
| 7 | **[Onbit UI](https://github.com/fullstack-hub/onbit-ui)** | **3.063** | **6.667** | **16.70** | **24.1** |

</details>

<details>
<summary><strong>Windows counter</strong></summary>

| Rank | Framework | Median CPU (ms) | Range (ms) | Idle (MB) |
| ---: | --- | ---: | ---: | ---: |
| 1 | [Rune](https://github.com/anomalyco/rune) | 0.553 | 0.521–0.765 | 78.4 |
| 2 | [CPUI](https://github.com/DEEIX-AI/cpui) | 0.586 | 0.293–0.684 | 20.2 |
| 3 | **[Onbit UI](https://github.com/fullstack-hub/onbit-ui)** | **0.781** | **0.651–0.977** | **17.4** |
| 4 | [GPUI](https://github.com/zed-industries/gpui) | 0.911 | 0.879–0.911 | 57.1 |
| 5 | [egui](https://github.com/emilk/egui) | 1.139 | 0.944–1.172 | 171.2 |
| 6 | [iced](https://github.com/iced-rs/iced) | 1.335 | 1.270–1.497 | 151.7 |
| 7 | [Slint](https://github.com/slint-ui/slint) | 16.699 | 16.504–16.732 | 117.3 |

</details>

<details>
<summary><strong>Windows 10,000-row list</strong></summary>

| Rank | Framework | Median CPU (ms) | 10k rows (s) | p95 interval (ms) | Idle (MB) |
| ---: | --- | ---: | ---: | ---: | ---: |
| 1 | [GPUI](https://github.com/zed-industries/gpui) | 1.133 | 6.667 | 17.16 | 59.1 |
| 1 | [Rune](https://github.com/anomalyco/rune) | 1.133 | 3.333 | 14.78 | 82.2 |
| 3 | [egui](https://github.com/emilk/egui) | 1.289 | 6.667 | 17.17 | 172.4 |
| 4 | [iced](https://github.com/iced-rs/iced) | 1.406 | 6.666 | 17.16 | 144.1 |
| 5 | [CPUI](https://github.com/DEEIX-AI/cpui) | 2.070 | 6.667 | 17.14 | 21.6 |
| 6 | **[Onbit UI](https://github.com/fullstack-hub/onbit-ui)** | **4.375** | **6.666** | **17.16** | **15.7** |
| 7 | [Slint](https://github.com/slint-ui/slint) | 16.641 | 6.667 | 17.15 | 118.1 |

</details>

<details>
<summary><strong>Linux counter</strong></summary>

| Rank | Framework | Median CPU (ms) | Range (ms) | Idle (MB) |
| ---: | --- | ---: | ---: | ---: |
| 1 | [CPUI](https://github.com/DEEIX-AI/cpui) | 0.252 | 0.239–0.262 | 40.5 |
| 2 | [Rune](https://github.com/anomalyco/rune) | 0.813 | 0.811–0.824 | 188.6 |
| 3 | [gtk4-rs](https://github.com/gtk-rs/gtk4-rs) | 0.814 | 0.762–0.848 | 236.3 |
| 4 | [egui](https://github.com/emilk/egui) | 0.821 | 0.787–0.912 | 250.9 |
| 5 | [GPUI](https://github.com/zed-industries/gpui) | 0.826 | 0.811–0.895 | 393.7 |
| 6 | [iced](https://github.com/iced-rs/iced) | 0.846 | 0.840–0.925 | 274.1 |
| 7 | **[Onbit UI (GTK 4)](https://github.com/fullstack-hub/onbit-ui)** | **1.074** | **1.072–1.077** | **243.4** |
| 8 | [Slint](https://github.com/slint-ui/slint) | 1.456 | 1.454–1.479 | 203.9 |
| 9 | **[Onbit UI (GTK 3)](https://github.com/fullstack-hub/onbit-ui)** | **1.827** | **1.821–1.843** | **62.4** |

</details>

<details>
<summary><strong>Linux 10,000-row list</strong></summary>

| Rank | Framework | Median CPU (ms) | 10k rows (s) | p95 interval (ms) | Idle (MB) |
| ---: | --- | ---: | ---: | ---: | ---: |
| 1 | [Rune](https://github.com/anomalyco/rune) | 0.965 | 0.862 | 2.84 | 141.4 |
| 2 | [egui](https://github.com/emilk/egui) | 1.487 | 1.688 | 4.39 | 217.5 |
| 3 | [iced](https://github.com/iced-rs/iced) | 2.200 | 1.679 | 4.49 | 237.5 |
| 4 | [gtk4-rs](https://github.com/gtk-rs/gtk4-rs) | 2.237 | 2.254 | 8.41 | 164.0 |
| 5 | [Slint](https://github.com/slint-ui/slint) | 2.692 | 2.464 | 8.64 | 137.4 |
| 6 | [CPUI](https://github.com/DEEIX-AI/cpui) | 2.846 | 3.767 | 11.02 | 39.4 |
| 7 | **[Onbit UI (GTK 4)](https://github.com/fullstack-hub/onbit-ui)** | **3.176** | **2.930** | **8.62** | **169.5** |
| 8 | **[Onbit UI (GTK 3)](https://github.com/fullstack-hub/onbit-ui)** | **3.785** | **4.280** | **14.43** | **57.7** |
| 9 | [GPUI](https://github.com/zed-industries/gpui) | 4.112 | 3.269 | 12.71 | 357.5 |

</details>

### Download sizes

[Gallery and Core downloads](https://github.com/fullstack-hub/onbit-ui/releases/tag/v0.1.1) list compressed sizes for each platform. The Mac ZIP includes an icon, Developer ID signature and notarization ticket. [Earlier size measurements](docs/performance.md#release-downloads-and-idle-memory)

### Gallery performance

Before adding SVG and PNG, we exercised all 83 examples and their interactive states three times on the development build. Across 4,835 actions per run, the median time from action delivery to display submission ranged from **4.89 to 6.11 ms**. All 83 example screens had a lower median in every run than in the 733fccc baseline. [Per-example results and methodology](docs/performance.md#gallery-actions)

## Start building

Add the following dependency to your Rust project.

```toml
[dependencies]
onbit-ui = { git = "https://github.com/fullstack-hub/onbit-ui.git", tag = "v0.1.1" }
```

A view can combine layout, native controls and a Rust callback in one place.

```rust
use onbit_ui::Ui;

fn profile(ui: &mut Ui) {
    ui.flow().w(360).h(180).p(16).gap(12).children(|col| {
        col.heading("Profile");
        col.field("Display name", "name");
        col.button("Save").primary().on_click(|s| s.status = "Saved".into());
    });
}
```

[Run a complete app](docs/installation.md#create-a-desktop-app) · [Compose views and themes](docs/composition.md) · [Handle input and windows](docs/native.md)

## License

[MIT](LICENSE) © 2026 FULLSTACKHUB. You can use, modify and distribute Onbit UI in commercial and open source projects. Include the copyright and permission notices in copies or substantial portions of the software.
