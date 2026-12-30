# 설치 방법

[처음으로](../README.ko.md) · [갤러리 사용법](gallery.ko.md) · [구성 요소 API](../COMPONENTS.ko.md) · [English](installation.md)

## 갤러리 실행

[1.0.1 다운로드](https://github.com/fullstack-hub/onbit-ui/releases/tag/v1.0.1)에서 운영체제에 맞는 파일을 선택합니다. 갤러리는 Rust를 설치하지 않아도 실행할 수 있습니다.

| 운영체제 | 다운로드 | 압축을 푼 뒤 실행하는 방법 |
| --- | --- | --- |
| macOS, Apple Silicon | [서명된 앱](https://github.com/fullstack-hub/onbit-ui/releases/download/v1.0.1/onbit-gallery-macos-arm64.zip) | **Onbit Gallery.app**을 응용 프로그램 폴더로 옮긴 뒤 더블 클릭합니다. |
| macOS, Apple Silicon 터미널 | [tar.gz](https://github.com/fullstack-hub/onbit-ui/releases/download/v1.0.1/onbit-gallery-macos-arm64.tar.gz) | 터미널에서 `./onbit-gallery-macos-arm64/onbit-gallery`를 실행합니다. |
| Windows x64 | [zip](https://github.com/fullstack-hub/onbit-ui/releases/download/v1.0.1/onbit-gallery-windows-x64.zip) | 폴더에서 `onbit-gallery.exe`를 더블 클릭합니다. |
| Linux x64, Ubuntu 22.04 빌드 | [tar.gz](https://github.com/fullstack-hub/onbit-ui/releases/download/v1.0.1/onbit-gallery-linux-x64.tar.gz) | 아래 실행 패키지를 설치하고 그래픽 환경에서 `./onbit-gallery-linux-x64/onbit-gallery`를 실행합니다. |

`.tar.gz` 파일은 터미널에서 `tar -xzf` 뒤에 파일 이름을 붙여 압축을 풉니다. Ubuntu 22.04와 24.04에서는 `sudo apt install libgtk-4-1`로 실행 패키지를 설치합니다. 다른 배포판은 [Linux 요구 사항](#linux-요구-사항)을 참고합니다.

Mac 앱 ZIP에는 Developer ID로 서명하고 Apple 공증을 받은 앱이 들어 있습니다. 포터블 실행 파일에는 배포자 서명이 없습니다. 운영체제에서 실행을 차단하면 아래 방법으로 직접 빌드할 수 있습니다.

## 소스에서 빌드

Rust 1.100과 Cargo, Git이 필요합니다. macOS에서는 Xcode Command Line Tools를, Windows에서는 Visual Studio Build Tools의 **C++를 사용한 데스크톱 개발**과 Windows SDK를 설치합니다. Linux에서는 아래 표의 빌드 패키지를 설치합니다.

```sh
git clone --branch v1.0.1 --depth 1 https://github.com/fullstack-hub/onbit-ui.git
cd onbit-ui
cargo run --release --locked -p onbit-gallery
```

### Linux 요구 사항

온빛 UI와 갤러리에는 [GTK 4.6 이상](https://github.com/gtk-rs/gtk4-rs)이 필요합니다. Ubuntu 22.04의 기본 패키지로 실행할 수 있습니다.

| 배포판 | 실행 패키지 | 빌드 패키지 설치 |
| --- | --- | --- |
| Ubuntu 22.04 or 24.04 | `libgtk-4-1` | `sudo apt install build-essential pkg-config libgtk-4-dev` |
| Fedora | `gtk4` | `sudo dnf install gcc pkgconf-pkg-config gtk4-devel` |
| Omarchy (Arch Linux) | `gtk4` | `sudo pacman -Syu --needed base-devel gtk4` |

`pkg-config --modversion gtk4`로 설치된 버전을 확인한 뒤 [소스에서 빌드](#소스에서-빌드)합니다.

여러 배포판에 실행 파일을 배포할 때는 지원할 배포판 중 가장 오래된 버전에서 빌드합니다. 최근 배포판에서 빌드하면 더 높은 glibc 버전이 필요할 수 있습니다. [Linux 패키징 워크플로](../.github/workflows/gallery.yml)는 Ubuntu 22.04에서 빌드하고 동적 라이브러리 연결을 확인합니다.

Linux 네이티브 영역에 직접 그릴 때는 GTK 4 API를 사용합니다. [갤러리 예제](../gallery/src/native.rs)에서 그리기 함수를 등록하는 방법을 확인할 수 있습니다.

## 첫 데스크톱 앱 만들기

`cargo new hello-onbit`을 실행하고 `cd hello-onbit`으로 이동합니다. `Cargo.toml`의 기존 `[dependencies]` 아래에 다음 줄을 추가합니다.

```toml
onbit-ui = { git = "https://github.com/fullstack-hub/onbit-ui.git", tag = "v1.0.1" }
```

Windows에서 MSVC를 사용한다면 [Common Controls v6 설정](../.cargo/config.toml)을 앱의 `.cargo/config.toml`에 합칩니다. Cargo는 앱이 속한 작업 공간의 설정을 읽습니다.

`src/main.rs`를 다음 코드로 교체하고 `cargo run --release`를 실행합니다. 버튼을 두 번 누르면 제목이 바뀌었다가 처음 문구로 돌아옵니다.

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

## SVG와 PNG 이미지

위의 의존성에 `features = ["svg", "png"]`를 추가합니다. 한 형식만 선택해도 됩니다. 한 번 읽은 이미지는 앱 상태에 보관합니다. 아래 코드를 실행하려면 [갤러리의 sunset.png](../gallery/src/sunset.png)를 Rust 소스 파일과 같은 폴더에 둡니다.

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

접근성 이름을 비우면 장식으로 처리합니다. 생성자는 SVG나 PNG 헤더가 잘못된 경우 오류를 반환합니다. PNG 픽셀 손상 같은 변환 오류는 `image.error()`로 확인합니다. SVG 렌더링과 PNG 디코딩은 백그라운드에서 실행됩니다. SVG 내부의 텍스트와 외부 리소스는 지원하지 않습니다.

## Core만 사용하기

[Core 소스](https://github.com/fullstack-hub/onbit-ui/releases/download/v1.0.1/onbit-core-1.0.1.tar.gz)를 앱의 `Cargo.toml`이 있는 폴더에 풉니다. 다음 의존성을 추가하면 데스크톱 백엔드를 설치하지 않고도 레이아웃, 액션, 상태, 테마 계산을 사용할 수 있습니다.

```toml
onbit-core = { path = "onbit-core-1.0.1" }
```

Cargo가 포함된 설정 파일에서 의존성을 읽습니다. 타입은 `onbit_core`에서 가져옵니다. 네이티브 창이 필요하면 Core를 다시 내보내고 이벤트 루프와 상위 컨트롤을 제공하는 `onbit-ui`를 사용합니다. 두 패키지 모두 GitHub에서 [GPL-3.0-only](../LICENSE)로 배포합니다.
