# Installation

[Home](../README.md) · [Gallery tour](gallery.md) · [Component index](../COMPONENTS.md)

## Run the Gallery

Choose a [0.1.1 download](https://github.com/fullstack-hub/onbit-ui/releases/tag/v0.1.1). The Gallery is a standalone application. You can explore examples without installing Rust.

| Desktop | Download | Launch after extracting |
| --- | --- | --- |
| macOS on Apple silicon | [Signed app](https://github.com/fullstack-hub/onbit-ui/releases/download/v0.1.1/onbit-gallery-macos-arm64.zip) | Unzip, drag **Onbit Gallery.app** to Applications and double-click it. |
| macOS on Apple silicon, Terminal | [tar.gz](https://github.com/fullstack-hub/onbit-ui/releases/download/v0.1.1/onbit-gallery-macos-arm64.tar.gz) | Run `./onbit-gallery-macos-arm64/onbit-gallery` in Terminal. |
| Windows x64 | [zip](https://github.com/fullstack-hub/onbit-ui/releases/download/v0.1.1/onbit-gallery-windows-x64.zip) | Open the folder and double-click `onbit-gallery.exe`. |
| Linux x64 (built on Ubuntu 24.04) | [tar.gz](https://github.com/fullstack-hub/onbit-ui/releases/download/v0.1.1/onbit-gallery-linux-x64.tar.gz) | Install the runtime listed below and run `./onbit-gallery-linux-x64/onbit-gallery` in a graphical session. |

For a tar archive, run `tar -xzf` followed by the downloaded filename.
On Ubuntu 24.04, install the runtime with `sudo apt install libgtk-3-0t64`.
The Mac app ZIP is signed with Developer ID and notarized by Apple. The portable executables are distributed without a publisher signature. If your desktop blocks a download, build from source using the steps below.

## Build from source

Use Rust 1.100 with Cargo and Git. Install Xcode Command Line Tools on macOS, Visual Studio Build Tools with Desktop development with C++ and a Windows SDK on Windows, or `build-essential libgtk-3-dev` on Ubuntu.

```sh
git clone --branch v0.1.1 --depth 1 https://github.com/fullstack-hub/onbit-ui.git
cd onbit-ui
cargo run --release --locked -p onbit-gallery
```

### Linux on develop

On `develop`, Onbit UI and the Gallery use [GTK 4.6 or later](https://github.com/gtk-rs/gtk4-rs) by default. Ubuntu 22.04 includes a compatible version. The v0.1.1 download above has separate requirements.

| Distribution | Runtime package | Build dependencies |
| --- | --- | --- |
| Ubuntu 22.04 or 24.04 | `libgtk-4-1` | `sudo apt install build-essential pkg-config libgtk-4-dev` |
| Fedora | `gtk4` | `sudo dnf install gcc pkgconf-pkg-config gtk4-devel` |
| Omarchy (Arch Linux) | `gtk4` | `sudo pacman -Syu --needed base-devel gtk4` |

With Rust and Git installed, check `pkg-config --modversion gtk4`, then build from the repository root.

```sh
git clone --branch develop https://github.com/fullstack-hub/onbit-ui.git
cd onbit-ui
cargo run --locked --release -p onbit-gallery
```

For portable binaries, build on the oldest distribution you support. Newer build hosts can introduce newer glibc requirements. The [Linux packaging workflow](../.github/workflows/gallery.yml) uses Ubuntu 22.04 and checks dynamic linking there.

Code that draws directly into a Linux native surface must use the GTK 4 API. The [Gallery example](../gallery/src/native.rs) installs a GTK 4 drawing function.

## Create a desktop app

Run `cargo new hello-onbit` and open the new directory. Add this line under the existing `[dependencies]` in `Cargo.toml`.

```toml
onbit-ui = { git = "https://github.com/fullstack-hub/onbit-ui.git", tag = "v0.1.1" }
```

On Windows with MSVC, merge the [Common Controls v6 settings](../.cargo/config.toml) into your project's `.cargo/config.toml`. Cargo reads the consuming workspace's configuration.

Replace `src/main.rs` with this example and run `cargo run --release`. Click the button twice to see the heading change and return to its initial value.

```rust
use onbit_ui::{Action, Application, State, Theme, Ui};

#[derive(Default)]
struct Hello(State);

impl Application for Hello {
    fn title(&self) -> &str { "Hello Onbit" }
    fn size(&self) -> (i32, i32) { (360, 180) }
    fn value(&self, key: &str) -> &str { self.0.get(key) }
    fn edit(&mut self, key: &str, value: String) { self.0.set(key, value) }
    fn dispatch(&mut self, action: &Action) { action.run(&mut self.0) }

    fn render(&self) -> Ui {
        let mut ui = Ui::default();
        ui.viewport = Some([0, 0, 360, 180]);
        ui.flow().p(24).gap(12).children(|col| {
            col.heading(if self.0.on("hello") { "Hello, world!" } else { "Welcome" });
            col.button("Toggle greeting").primary().on_click(|s| s.toggle("hello"));
        });
        ui.apply_theme(Theme::from_seed(0x245DD4, false));
        ui
    }
}

fn main() {
    onbit_ui::run(Hello::default());
}
```

## SVG and PNG images

Enable either format or both in the dependency above with `features = ["svg", "png"]`. Keep the parsed images in your application state. The Gallery’s **SVG and PNG** example uses [this PNG](../gallery/src/sunset.png) next to the source file.

```rust
use onbit_ui::{Ui, media::{Image, ImageFit, MediaError}};

fn load() -> Result<(Image, Image), MediaError> {
    let svg = Image::from_svg(r#"<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48">
        <circle cx="24" cy="24" r="20" fill="teal"/>
    </svg>"#)?;
    let png = Image::from_png(include_bytes!("sunset.png"))?;
    Ok((svg, png))
}

fn draw(ui: &mut Ui, svg: &Image, png: &Image) {
    ui.image([20, 20, 64, 64], svg, ImageFit::Contain, "");
    ui.image([100, 20, 240, 120], png, ImageFit::Stretch, "Sunset over two hills");
}
```

An empty name marks decoration. The constructors report invalid SVG or PNG headers. Check `image.error()` for conversion errors such as damaged PNG pixel data. SVG rendering and PNG decoding run on a worker. SVG text and external resources are unsupported.

## Use Core independently

[Download Core source](https://github.com/fullstack-hub/onbit-ui/releases/download/v0.1.1/onbit-core-0.1.1.tar.gz) and extract it alongside your application's `Cargo.toml`. Add the following dependency for layout, actions, state and theme calculations without a desktop backend.

```toml
onbit-core = { path = "onbit-core-0.1.1" }
```

Cargo resolves the dependencies in the included manifest. Import types through `onbit_core`. For a native window, use `onbit-ui` instead. It re-exports Core and adds the platform event loop and higher-level controls. Both packages are distributed through GitHub for this preview.
