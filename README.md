<div align="center">
  <h1>Onbit UI</h1>
  <p>Native desktop interfaces in Rust for macOS, Windows and Linux.</p>
  <p>
    <a href="docs/installation.md">Get started</a> ·
    <a href="docs/gallery.md">Gallery tour</a> ·
    <a href="COMPONENTS.md">83 examples</a> ·
    <a href="docs/performance.md">Performance</a> ·
    <a href="LICENSE">MIT license</a>
  </p>
</div>

Write one Rust application model. Onbit connects it to AppKit, Win32 or GTK 3. Text editors use the host input method, calendars use system controls, and file dialogs open through the desktop. Your app ships without an embedded browser.

<p align="center">
  <a href="docs/images/overview-light.png"><img src="docs/images/overview-light.png" width="49%" alt="Onbit Gallery on macOS in light mode, showing nine interactive examples"></a>
  <a href="docs/images/overview-dark.png"><img src="docs/images/overview-dark.png" width="49%" alt="The same AppKit controls in dark mode"></a>
</p>

## Download 0.1.0

Try the Gallery without installing Rust. This is a development preview and the API may change.

**Gallery** · [macOS arm64](https://github.com/fullstack-hub/onbit-ui/releases/download/v0.1.0/onbit-gallery-macos-arm64.tar.gz) · [Windows x64](https://github.com/fullstack-hub/onbit-ui/releases/download/v0.1.0/onbit-gallery-windows-x64.zip) · [Linux x64](https://github.com/fullstack-hub/onbit-ui/releases/download/v0.1.0/onbit-gallery-linux-x64.tar.gz)

**Rust libraries** · [Core source](https://github.com/fullstack-hub/onbit-ui/releases/download/v0.1.0/onbit-core-0.1.0.tar.gz) · [Full workspace](https://github.com/fullstack-hub/onbit-ui/archive/refs/tags/v0.1.0.tar.gz) · [Installation and system requirements](docs/installation.md)

## Design principles

- **Keep desktop conventions.** Use native controls for editing, selection and focus. Compose higher-level views such as charts, cards and navigation from controls and drawing primitives.
- **Keep state in Rust.** Describe the view from your model. Stable field IDs let Onbit reuse controls as the view changes, so an editor can keep its selection and composition.
- **Pay for the pieces you use.** [Core](crates/core) owns state, actions, layout and themes. The [platform layer](crates/platform) hosts windows and controls. The Gallery carries its own examples, diagnostics and image decoders.

## Size and speed

The Gallery executable measured **1.82 MiB** on Apple silicon. In a local M5 Max benchmark, switching themes took **1.87 ms** at the median from dispatch through native view updates and **8.41 ms** from synthetic event to submission. These timings exclude display presentation. [See the workload, percentiles and reproduction steps](docs/performance.md).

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

## Explore the Gallery

Search for **Carousel**, select **Inside arrows** and compare the live preview with **Properties**. Switch to **Full source** to see the layout, or open **Theme builder** to generate light and dark palettes from one color. [Take the Gallery tour](docs/gallery.md).

[![A landscape carousel in the Gallery with the Rust code for the selected options](docs/images/carousel.png)](docs/gallery.md)

## License

[MIT](LICENSE) © 2026 FULLSTACKHUB. You can use, modify and distribute Onbit UI in commercial and open source projects. Include the copyright and permission notices in copies or substantial portions of the software.
