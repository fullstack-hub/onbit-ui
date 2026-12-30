<div align="center">
  <img src="gallery/Icon.png" width="92" alt="Onbit Gallery">
  <h1>Onbit UI</h1>
  <p><strong>English</strong> · <a href="README.ko.md" lang="ko">한국어</a></p>
  <p>Created by a Korean developer at FULLSTACKHUB.</p>
  <p><strong>One Rust view. Native controls on macOS, Windows and Linux.</strong></p>
  <p>
    <a href="#download-100">Download</a> ·
    <a href="docs/installation.md#create-a-desktop-app">Build your first app</a> ·
    <a href="docs/screenshots.md">Gallery screenshots</a> ·
    <a href="COMPONENTS.md">API index</a> ·
    <a href="#how-onbit-compares">Comparison</a> ·
    <a href="#benchmarks">Benchmarks</a> ·
    <a href="#license">GPL-3.0-only</a> ·
    <a href="#contributions">Contributions</a> ·
    <a href="#support">Support</a>
  </p>
</div>

[![A 30-second tour of the Gallery, from native controls to custom drawing and theme design](docs/images/gallery-tour.gif)](docs/gallery.md)

<p align="center"><strong>84 interactive examples</strong></p>

## Download 1.0.0

Try the Gallery without installing Rust. Onbit UI 1.0.0 is licensed under [GPL-3.0-only](#license).

**Gallery** · [macOS arm64](https://github.com/fullstack-hub/onbit-ui/releases/download/v1.0.0/onbit-gallery-macos-arm64.zip) · [Windows x64](https://github.com/fullstack-hub/onbit-ui/releases/download/v1.0.0/onbit-gallery-windows-x64.zip) · [Linux x64](https://github.com/fullstack-hub/onbit-ui/releases/download/v1.0.0/onbit-gallery-linux-x64.tar.gz)

**Rust libraries** · [Core source](https://github.com/fullstack-hub/onbit-ui/releases/download/v1.0.0/onbit-core-1.0.0.tar.gz) · [Full workspace](https://github.com/fullstack-hub/onbit-ui/archive/refs/tags/v1.0.0.tar.gz) · [Installation and system requirements](docs/installation.md)

The [Linux Gallery](docs/installation.md#linux-requirements) requires GTK 4.6 or later. Ubuntu 22.04 includes a compatible version.

## Benchmarks

### Counter

CPU time per update and memory use

<a href="docs/performance.md#counter-workload">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/counter-dark.svg">
    <img src="docs/images/counter.svg" width="100%" alt="CPU time per counter update for Onbit UI was 0.445 ms on macOS, 0.228 ms on Windows and 0.263 ms on Ubuntu. Libraries are sorted by CPU time within each OS.">
  </picture>
</a>

### Scrolling 10,000 rows

CPU time per change of the first visible row and memory during scrolling. Each platform is sorted by CPU time, lowest first.

**One row per tick (1×)**

<a href="docs/performance.md#10000-row-list">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/scroll-dark.svg">
    <img src="docs/images/scroll.svg" width="100%" alt="CPU time per change of the first visible row and memory for a 10,000-row list, one row per tick. Seven libraries on macOS and Windows, eight on Ubuntu.">
  </picture>
</a>

**Six rows per tick (6×)**

<a href="docs/performance.md#10000-row-list">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/scroll-fast-dark.svg">
    <img src="docs/images/scroll-fast.svg" width="100%" alt="CPU time per change of the first visible row and memory for a 10,000-row list, six rows per tick. Seven libraries on macOS and Windows, eight on Ubuntu.">
  </picture>
</a>

[Counter results](docs/performance.md#counter-workload) · [Scrolling results](docs/performance.md#10000-row-list) · [All 84 examples](docs/performance.md#gallery-on-three-platforms)

## Inside the Gallery

Explore [the Gallery](docs/gallery.md) · [Rust syntax highlighting](docs/gallery.md#explore-svg-png-and-rust-syntax) · [SVG and PNG images](docs/installation.md#svg-and-png-images)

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

### Download sizes

Portable [Gallery 1.0.0 downloads](https://github.com/fullstack-hub/onbit-ui/releases/tag/v1.0.0) are **1.38 MiB** on macOS arm64, **1.39 MiB** on Windows x64 and **1.99 MiB** on Linux x64. The signed Mac app ZIP is **3.06 MiB** with its icon and notarization ticket. The Core source archive is **157 KiB**. [Archive and executable sizes](docs/performance.md#release-downloads-and-idle-memory)

## Start building

Add the following dependency to your Rust project.

```toml
[dependencies]
onbit-ui = { git = "https://github.com/fullstack-hub/onbit-ui.git", tag = "v1.0.0" }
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

## Contributions

FULLSTACKHUB maintains Onbit UI in-house. We do not accept external contributions, including pull requests and code patches. You can fork, modify and share Onbit UI under the license below.

## Support

If Onbit UI helped you build an app, consider supporting FULLSTACKHUB. Your support helps us maintain Onbit UI and build other apps and developer tools.

[![Support FULLSTACKHUB on Buy Me a Coffee](https://img.shields.io/badge/Buy%20Me%20a%20Coffee-Support%20FULLSTACKHUB-FFDD00?style=for-the-badge&logo=buymeacoffee&logoColor=000000)](https://buymeacoffee.com/fullstackhub)

## License

Copyright © 2026 FULLSTACKHUB. Onbit UI, Core and the Gallery are licensed under the [GNU General Public License, version 3 only (GPL-3.0-only)](LICENSE).

Commercial use is allowed. If you distribute a program that combines your application and Onbit UI into a single work, you must license the combined work under GPLv3 and make its corresponding source available to recipients under the terms of the license. Private use does not require publishing your source.

[Download the complete source for 1.0.0](https://github.com/fullstack-hub/onbit-ui/archive/refs/tags/v1.0.0.tar.gz) · [Build instructions](docs/installation.md#build-from-source)
