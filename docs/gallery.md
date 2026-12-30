# Exploring the Gallery

[Home](../README.md) · [Download and launch](installation.md#run-the-gallery) · [10 overview screenshots](screenshots.md) · [Component APIs](../COMPONENTS.md) · [Build a view](composition.md) · [한국어](gallery.ko.md)

## Try a carousel

1. In **Search library**, type `Carousel` and choose **Find**. Select the result in the sidebar.
2. Use the arrows beneath the image. Turn on **Inside arrows** and watch the arrows move. Toggle **Hide page** to remove the slide counter.
3. Compare **Properties** with **Full source**. The first shows your current settings. The second shows the surrounding layout. **Copy code** copies a rendering function with its imports. Supply your own model and event handlers in the [starter app](installation.md#create-a-desktop-app).
4. Choose **Reset** to restore the example. Return to **Overview** and clear the filter to browse other components.

![Carousel with its caption, slide controls, live options and Rust code](images/carousel.png)

## Build a palette

Select **Theme builder**. Pick a preset, use a sample image, open a PNG or JPEG, or enter a seed color. Compare the light and dark previews and check the contrast figures. **Copy Rust** exports both schemes. Choose **Apply** to try the palette across examples. The **Theme** tab in a detail view shows the current palette.

![Theme builder with two previews, contrast ratios and tonal palettes](images/theme-builder.png)

## Try a chart

Open **Bar Chart** and change **Double Y range**. The bars still represent the same five values. Compare the chart with the Rust snippet to see how the maximum sets the scale.

![Five weekdays in a column chart with the maximum in the Rust code](images/bar-chart.png)

## Explore the source

The preview header identifies the host control or Onbit composition. To see a Windows control, run the Windows Gallery. Each build uses the host desktop directly.

- [Flow layouts](../gallery/src/layout.rs)
- [Buttons, text, icons and media](../gallery/src/showcase.rs)
- [Fields and selection](../gallery/src/forms.rs)
- [Data and navigation](../gallery/src/data.rs)
- [Surfaces and feedback](../gallery/src/surfaces.rs)
- [Application drawing in a native view](../gallery/src/native.rs)

## Verification

Run `cargo test --workspace --locked` and
`cargo clippy --workspace --all-targets --locked -- -D warnings`.
On Linux, run the tests inside a desktop session. The test for controls above a
native surface draws in an offscreen GTK window, which still needs a display.
The gallery's `--verify` mode exercises native events against expected model
transitions. It does not assess visual quality, actual IME composition or screen
reader output. Check those separately on each desktop.

Set `ONBIT_SNAPSHOTS` to an empty directory and pass `--snapshots`
to the development gallery to export native view captures (PNG on macOS and Linux,
BMP on Windows) and a page index on stdout or in the Windows `ONBIT_REPORT` file. This mode records the light and dark examples without activating each
control. It complements the separate `--verify` run.

## Explore SVG, PNG and Rust syntax

Search for **SVG and PNG** to compare the two sunsets. Choose **Compact** to resize the images. Toggle **Stretch** to fill the rectangles or **Decorative** to omit their accessible names. The [image example](installation.md#svg-and-png-images) shows how to load both formats.

Select **Code Block** to see Rust highlighting alongside line numbers and diff markers. The Properties, Full source and Theme tabs use the same highlighting. **Copy code** copies Rust without the display colors or line numbers.

```rust
use onbit_ui::{Ui, controls::CodeBlock, widgets::Line};

fn example(ui: &mut Ui) {
    CodeBlock::new().rust(true).diff_marks(false).show(
        ui, [0, 0, 400, 48],
        &[(Line::Plain, "let message = \"Hello\"; // greeting")],
    );
}
```
