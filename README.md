<div align="center">
  <img src="gallery/Icon.png" width="92" alt="Onbit Gallery">
  <h1>Onbit UI</h1>
  <p><strong>English</strong> · <a href="README.ko.md" lang="ko">한국어</a></p>
  <p>Created by a Korean developer at FULLSTACKHUB.</p>
  <p><strong>One Rust view. Native controls on macOS, Windows and Linux.</strong></p>
  <p>
    <a href="#download-010">Download</a> ·
    <a href="docs/installation.md#create-a-desktop-app">Build your first app</a> ·
    <a href="docs/screenshots.md">83 examples</a> ·
    <a href="COMPONENTS.md">API index</a> ·
    <a href="#how-onbit-compares">Comparison</a> ·
    <a href="docs/performance.md">Benchmarks</a>
  </p>
</div>

[![A 30-second tour of the Gallery, from native controls to custom drawing and theme design](docs/images/gallery-tour.gif)](docs/gallery.md)

<p align="center"><strong>83 interactive examples</strong> · <strong>1.80 MiB Mac executable</strong> · <strong>0.255 ms CPU per counter frame</strong><br>
  <sub>Gallery 0.1.0 executable size · Development build median on Apple M5 Max · <a href="#counter-performance">Performance comparison</a> · <a href="docs/screenshots.md">Still screenshots</a></sub>
</p>

## Download 0.1.0

Try the Gallery without installing Rust. This is a development preview and the API may change.

**Gallery** · [macOS arm64](https://github.com/fullstack-hub/onbit-ui/releases/download/v0.1.0/onbit-gallery-macos-arm64.zip) · [Windows x64](https://github.com/fullstack-hub/onbit-ui/releases/download/v0.1.0/onbit-gallery-windows-x64.zip) · [Linux x64](https://github.com/fullstack-hub/onbit-ui/releases/download/v0.1.0/onbit-gallery-linux-x64.tar.gz)

**Rust libraries** · [Core source](https://github.com/fullstack-hub/onbit-ui/releases/download/v0.1.0/onbit-core-0.1.0.tar.gz) · [Full workspace](https://github.com/fullstack-hub/onbit-ui/archive/refs/tags/v0.1.0.tar.gz) · [Installation and system requirements](docs/installation.md)

## Inside the Gallery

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

Write one Rust application model. Onbit connects it to AppKit, Win32 or GTK 3 without an embedded browser.

- **Keep desktop conventions.** Use native controls for editing, selection and focus. Compose higher-level views such as charts, cards and navigation from controls and drawing primitives.
- **Keep state in Rust.** Describe the view from your model. Stable field IDs let Onbit reuse controls as the view changes, so an editor can keep its selection and composition.
- **Pay for the pieces you use.** [Core](crates/core) owns state, actions, layout and themes. The [platform layer](crates/platform) hosts windows and controls. The Gallery carries its own examples, diagnostics and image decoders.

## How Onbit compares

Onbit puts real desktop controls inside a Rust view. On macOS, for example, **Calendar** uses an AppKit date picker, while **Month grid** draws an Onbit calendar. You can use both in the same window.

| Library | What draws the UI | Design focus |
| --- | --- | --- |
| **Onbit UI** | AppKit, Win32 and GTK 3 controls plus composed views | Share a Rust application model and keep desktop editing, focus and dialogs |
| [gtk4-rs](https://gtk-rs.org/gtk4-rs/stable/latest/book/) | GTK 4 widgets on each target | Access the GTK ecosystem from Rust |
| [native-windows-gui](https://docs.rs/native-windows-gui/latest/native_windows_gui/) | Win32 controls | Build Windows-specific interfaces |
| [CPUI](https://github.com/DEEIX-AI/cpui) | CPU rasterization | Immediate-mode desktop UI without a GPU requirement |
| [egui](https://github.com/emilk/egui) | Immediate-mode widgets drawn by a renderer | Integrate tools and interactive views into native or web apps |
| [Iced](https://github.com/iced-rs/iced) | GPU or software rendering | Organize state, messages and updates around the Elm architecture |
| [Slint](https://github.com/slint-ui/slint) | GPU or software rendering | Describe interfaces declaratively for desktop and embedded systems |
| [GPUI](https://gpui.rs/examples/patterns/) | GPU-rendered elements with CSS-like layout methods | Build custom, interactive desktop interfaces in Rust |
| [Tauri](https://v2.tauri.app/start/) | HTML and CSS in a system WebView | Pair a web frontend with a Rust backend |
| [Dioxus Desktop](https://docs.rs/dioxus-desktop/latest/dioxus_desktop/) | Rust components rendered through a system WebView | Share declarative UI across desktop and web |

**Where CSS fits.** Tauri and the Dioxus Desktop WebView renderer use browser layout. GPUI exposes familiar styling concepts through Rust. Onbit uses Rust layout and themes, including [GTK CSS for native widget colors](crates/platform/src/linux/native.css) on Linux. It ships no HTML frontend and requires no WebView.

### Counter performance

**0.255 ms of CPU time per frame** was the median of five Onbit runs. At 120 Hz, the button title changes on every frame in an 800 × 600 window with a greeting and a text input.

| Framework | Renderer | Apple chip | CPU per frame | Idle memory |
| --- | --- | --- | ---: | ---: |
| **Onbit UI [63dfaf3](docs/performance.md#counter-workload)** | **AppKit** | **M5 Max** | **0.238–0.277 ms** | **23 MB** |
| CPUI (dev) | CPU | M4 Pro | 0.37–0.48 ms | 28 MB |
| Slint 1.19.1 | FemtoVG | M4 Pro | 0.61–0.63 ms | 75–76 MB |
| egui 0.38 | wgpu | M4 Pro | 1.28–1.39 ms | 70 MB |
| Rune (dev) | Metal | M4 Pro | 1.38–1.43 ms | 42 MB |
| iced 0.14 | wgpu | M4 Pro | 1.51–1.59 ms | 44 MB |
| GPUI 0.2.2 | Metal | M4 Pro | 2.01–2.10 ms | 52–53 MB |

[Onbit measurements](docs/performance.md#counter-workload) use Korean text. [CPUI’s published results](https://cpui.io/guides/performance/#compared-with-other-frameworks) use Chinese text and three runs per configuration. Different machines and text prevent a direct ranking. CPU time excludes GPU work.

### Gallery 0.1.0 download sizes

| Onbit Gallery 0.1.0 | macOS arm64 | Windows x64 | Linux x64 |
| --- | ---: | ---: | ---: |
| Executable in the portable archive | 1.80 MiB | 1.94 MiB | 2.28 MiB |
| Compressed portable download | 0.95 MiB | 0.89 MiB | 1.01 MiB |

The [signed Mac app](https://github.com/fullstack-hub/onbit-ui/releases/download/v0.1.0/onbit-gallery-macos-arm64.zip) includes the icon and notarization ticket. Its ZIP is 2.63 MiB. The standalone Core source archive is 131 KiB.

### Gallery performance

We exercised all 83 examples and their interactive states three times on the development build. Across 4,835 actions per run, the median time from action delivery to display submission ranged from **4.89 to 6.11 ms**. All 83 example screens had a lower median in every run than in the 733fccc baseline. [Per-example results and methodology](docs/performance.md#gallery-actions)

## Start building

Add the following dependency to your Rust project.

```toml
[dependencies]
onbit-ui = { git = "https://github.com/fullstack-hub/onbit-ui.git", tag = "v0.1.0" }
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
