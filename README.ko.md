<div align="center">
  <img src="gallery/Icon.png" width="92" alt="온빛 갤러리">
  <h1>온빛 UI</h1>
  <p><a href="README.md">English</a> · <strong>한국어</strong></p>
  <p>FULLSTACKHUB의 한국 개발자가 만들었습니다.</p>
  <p><strong>Rust로 한 번 작성한 화면을 macOS, Windows, Linux의 기본 컨트롤로 구현합니다.</strong></p>
  <p><a href="#다운로드-010">다운로드</a> · <a href="docs/installation.md#create-a-desktop-app">첫 앱 만들기</a> · <a href="docs/screenshots.md">예제 83개</a> · <a href="COMPONENTS.md">API 목록</a> · <a href="#다른-ui-라이브러리와의-차이">다른 UI와 비교</a> · <a href="docs/performance.md">성능 측정</a></p>
</div>

[![기본 컨트롤부터 직접 그리는 화면과 테마 편집까지 30초로 보는 온빛 갤러리](docs/images/gallery-tour.gif)](docs/gallery.md)

<p align="center"><strong>예제 83개</strong> · <strong>Mac 실행 파일 1.80 MiB</strong> · <strong>카운터 프레임당 CPU 0.255ms</strong><br>
  <sub>실행 파일은 갤러리 0.1.0 기준입니다. CPU 시간은 M5 Max에서 측정한 개발판의 중앙값입니다. <a href="#카운터-성능-비교">성능 비교</a></sub>
</p>

## 다운로드 0.1.0

Rust가 없어도 갤러리를 내려받아 바로 실행할 수 있습니다. 현재 개발 프리뷰 단계로 API가 바뀔 수 있습니다.

**갤러리** · [macOS arm64](https://github.com/fullstack-hub/onbit-ui/releases/download/v0.1.0/onbit-gallery-macos-arm64.zip) · [Windows x64](https://github.com/fullstack-hub/onbit-ui/releases/download/v0.1.0/onbit-gallery-windows-x64.zip) · [Linux x64](https://github.com/fullstack-hub/onbit-ui/releases/download/v0.1.0/onbit-gallery-linux-x64.tar.gz)

**Rust 라이브러리** · [Core 소스](https://github.com/fullstack-hub/onbit-ui/releases/download/v0.1.0/onbit-core-0.1.0.tar.gz) · [전체 소스](https://github.com/fullstack-hub/onbit-ui/archive/refs/tags/v0.1.0.tar.gz) · [설치 방법과 시스템 요구 사항](docs/installation.md)

## 갤러리 둘러보기

83개 예제 중 하나를 골라 속성을 바꾸면 미리보기와 Rust 코드가 함께 바뀝니다. 아래 macOS 화면은 클릭하면 원본 크기로 볼 수 있습니다.

<p>
  <a href="docs/images/overview-light.png"><img src="docs/images/overview-light.png" width="49%" alt="입력란과 스위치, 버튼, 슬라이더, 아이콘"></a>
  <a href="docs/images/overview-media.png"><img src="docs/images/overview-media.png" width="49%" alt="캔버스와 이미지 슬라이드, 색상 선택기"></a>
</p>

### 입력과 선택

**Text Input**에서 한글을 입력하면서 조합 중인 글자와 커서 위치를 확인할 수 있습니다. **Calendar**에서는 시스템 달력으로 날짜를 고르고 **Select**에서는 방향키로 항목을 선택할 수 있습니다.

<p>
  <a href="docs/images/calendar.png"><img src="docs/images/calendar.png" width="49%" alt="날짜를 고른 macOS 달력"></a>
  <a href="docs/images/select.png"><img src="docs/images/select.png" width="49%" alt="현재 선택한 항목을 표시하는 목록"></a>
</p>

### 데이터와 탐색

**Table**에서 파일을 이름이나 크기로 정렬하고 **Row List**에서 1만 개 항목 중 여러 행을 선택해 끌어 옮길 수 있습니다. [막대그래프](docs/images/bar-chart.png)와 **Scatter Plot**에서는 축과 값의 표시 방식을 살펴볼 수 있습니다.

<p>
  <a href="docs/images/table.png"><img src="docs/images/table.png" width="49%" alt="파일 정렬과 필터"></a>
  <a href="docs/images/rows.png"><img src="docs/images/rows.png" width="49%" alt="행 선택과 끌어서 옮기기"></a>
</p>

<p>
  <a href="docs/images/overview-data.png"><img src="docs/images/overview-data.png" width="49%" alt="진행률, 평점과 산점도"></a>
  <a href="docs/images/overview-trees.png"><img src="docs/images/overview-trees.png" width="49%" alt="트리, 탭과 도구 모음"></a>
</p>

### 그래픽과 움직임

**Carousel**에서 화살표 위치를 바꾸거나 자동 재생을 켭니다. **Native Surface**에서는 직접 그린 그림 위에 기본 버튼을 배치하는 방법을 볼 수 있습니다. **Properties**는 현재 설정을, **Full source**는 주변 레이아웃을 포함한 코드를 보여 줍니다.

<p>
  <a href="docs/images/carousel.png"><img src="docs/images/carousel.png" width="49%" alt="자막이 있는 풍경 슬라이드"></a>
  <a href="docs/images/native-surface.png"><img src="docs/images/native-surface.png" width="49%" alt="그림 위에 놓인 좋아요 버튼"></a>
</p>

<p>
  <a href="docs/images/image.png"><img src="docs/images/image.png" width="49%" alt="이미지 컨트롤의 풍경화"></a>
  <a href="docs/images/gradient.png"><img src="docs/images/gradient.png" width="49%" alt="그라데이션과 투명도"></a>
</p>

### 테마 만들기

**Theme builder**에서 색상이나 사진을 고릅니다. 밝은 화면과 어두운 화면의 대비를 비교하고 중성색을 조절한 다음 **Copy Rust**로 두 팔레트를 복사할 수 있습니다.

[![밝은 테마와 어두운 테마의 색상 및 대비를 보여 주는 테마 편집기](docs/images/theme-builder.png)](docs/images/theme-builder.png)

[갤러리 전체 화면 보기](docs/screenshots.md) · [갤러리 사용법](docs/gallery.md) · [API로 구성 요소 찾기](COMPONENTS.md)

## 온빛의 설계 철학

한글을 조합하는 중에 화면이 바뀌면 입력하던 글자는 어떻게 될까요? 온빛은 같은 입력란을 식별할 수 있도록 키를 두고, 화면이 바뀌어도 기존 편집기를 재사용해 선택 영역과 조합 상태를 유지합니다.

- **운영체제의 사용 방식을 따릅니다.** 입력과 선택, 포커스 이동은 기본 컨트롤에 맡깁니다. 차트와 카드처럼 복잡한 화면은 여러 컨트롤과 그리기 기능을 조합합니다.
- **상태는 Rust에서 관리합니다.** 하나의 앱 모델을 AppKit, Win32, GTK 3에 연결합니다.
- **필요한 기능만 가져옵니다.** [Core](crates/core)는 상태와 동작, 레이아웃, 테마를 관리하고 [플랫폼 계층](crates/platform)은 창과 컨트롤을 담당합니다. 예제와 진단 도구, 이미지 디코더는 갤러리에 들어 있습니다.

## 다른 UI 라이브러리와의 차이

온빛은 macOS의 **Calendar**에서 AppKit 날짜 선택기를 사용하고 **Month grid**에서는 달력을 직접 그립니다. 두 방식을 한 창에서 함께 쓸 수 있습니다.

| 라이브러리 | 화면 구현 방식 | 설계 목표 |
| --- | --- | --- |
| **Onbit UI** | AppKit, Win32, GTK 3와 조합형 화면 | 하나의 Rust 모델에서 운영체제의 편집과 포커스, 대화상자 활용 |
| [gtk4-rs](https://gtk-rs.org/gtk4-rs/stable/latest/book/) | GTK 4 위젯 | Rust에서 GTK 생태계 활용 |
| [native-windows-gui](https://docs.rs/native-windows-gui/latest/native_windows_gui/) | Win32 컨트롤 | Windows 전용 앱 개발 |
| [CPUI](https://github.com/DEEIX-AI/cpui) | CPU로 직접 그리기 | GPU 없이 즉시 모드 UI 구현 |
| [egui](https://github.com/emilk/egui) | 즉시 모드 위젯 | 데스크톱과 웹에 대화형 도구 통합 |
| [Iced](https://github.com/iced-rs/iced) | GPU 또는 소프트웨어 렌더링 | Elm 방식으로 상태와 메시지 관리 |
| [Slint](https://github.com/slint-ui/slint) | GPU 또는 소프트웨어 렌더링 | 데스크톱과 임베디드 화면을 선언적으로 작성 |
| [GPUI](https://gpui.rs/examples/patterns/) | GPU 렌더링과 CSS 스타일의 Rust 레이아웃 | 맞춤형 데스크톱 화면 구현 |
| [Tauri](https://v2.tauri.app/start/) | 시스템 WebView의 HTML과 CSS | 웹 화면과 Rust 백엔드 연결 |
| [Dioxus Desktop](https://docs.rs/dioxus-desktop/latest/dioxus_desktop/) | 시스템 WebView로 Rust 구성 요소 표시 | 데스크톱과 웹에서 화면 코드 공유 |

Tauri와 Dioxus Desktop의 WebView는 브라우저가 레이아웃을 계산합니다. GPUI는 CSS와 비슷한 스타일을 Rust로 표현합니다. 온빛은 Rust로 레이아웃과 테마를 정하고 Linux에서는 [GTK CSS](crates/platform/src/linux/native.css)로 기본 위젯 색상을 지정합니다. HTML이나 WebView는 필요하지 않습니다.

### 카운터 성능 비교

온빛의 5회 측정에서 **프레임당 CPU 시간의 중앙값은 0.255ms**였습니다. 120Hz 화면에서 인사말, 버튼, 입력란이 있는 800 × 600 창을 열고 매 프레임 버튼의 숫자를 바꿨습니다.

| 라이브러리 | 렌더러 | Apple 칩 | 프레임당 CPU 시간 | 유휴 메모리 |
| --- | --- | --- | ---: | ---: |
| **온빛 UI [63dfaf3](docs/performance.md#counter-workload)** | **AppKit** | **M5 Max** | **0.238–0.277 ms** | **23 MB** |
| CPUI (개발판) | CPU | M4 Pro | 0.37–0.48 ms | 28 MB |
| Slint 1.19.1 | FemtoVG | M4 Pro | 0.61–0.63 ms | 75–76 MB |
| egui 0.38 | wgpu | M4 Pro | 1.28–1.39 ms | 70 MB |
| Rune (개발판) | Metal | M4 Pro | 1.38–1.43 ms | 42 MB |
| iced 0.14 | wgpu | M4 Pro | 1.51–1.59 ms | 44 MB |
| GPUI 0.2.2 | Metal | M4 Pro | 2.01–2.10 ms | 52–53 MB |

[온빛 측정](docs/performance.md#counter-workload)에는 한국어를 사용했습니다. [CPUI 개발팀](https://cpui.io/guides/performance/#compared-with-other-frameworks)은 중국어로 각 구성을 3회 측정했습니다. 장비와 표시 언어가 달라 순위를 단정할 수 없습니다. CPU 시간에는 GPU 작업이 포함되지 않습니다.

### 갤러리 0.1.0 다운로드 크기

| Onbit Gallery 0.1.0 | macOS arm64 | Windows x64 | Linux x64 |
| --- | ---: | ---: | ---: |
| 압축 해제 후 실행 파일 | 1.80 MiB | 1.94 MiB | 2.28 MiB |
| 휴대용 압축 파일 | 0.95 MiB | 0.89 MiB | 1.01 MiB |

[서명된 Mac 앱](https://github.com/fullstack-hub/onbit-ui/releases/download/v0.1.0/onbit-gallery-macos-arm64.zip)은 아이콘과 공증 티켓을 포함해 압축 크기가 2.63 MiB입니다. Core 소스 압축 파일은 131 KiB입니다.

### 갤러리 성능

개발판에서 4,835개 동작을 3회 반복했습니다. 동작 전달부터 화면 갱신 제출까지 걸린 시간의 중앙값은 **4.89~6.11ms**였습니다. 세 번 모두 83개 예제 각각의 중앙값이 기준 버전(733fccc)보다 낮았습니다. [화면별 결과와 측정 방법](docs/performance.md#gallery-actions)

## 첫 앱 만들기

Rust 프로젝트의 `Cargo.toml`에 의존성을 추가합니다.

```toml
[dependencies]
onbit-ui = { git = "https://github.com/fullstack-hub/onbit-ui.git", tag = "v0.1.0" }
```

레이아웃과 기본 컨트롤, 버튼을 눌렀을 때 실행할 코드를 함께 작성할 수 있습니다.

```rust
use onbit_ui::Ui;

fn profile(ui: &mut Ui) {
    ui.flow().w(360).h(180).p(16).gap(12).children(|col| {
        col.heading("프로필");
        col.field("표시 이름", "name");
        col.button("저장").primary().on_click(|s| s.status = "저장됨".into());
    });
}
```

[전체 앱 실행하기](docs/installation.md#create-a-desktop-app) · [화면과 테마 구성](docs/composition.md) · [입력과 창 처리](docs/native.md)

## 라이선스

[MIT 라이선스](LICENSE) © 2026 FULLSTACKHUB. 상용 및 오픈 소스 프로젝트에서 사용, 수정, 배포할 수 있습니다. 소프트웨어의 복사본이나 주요 부분을 배포할 때는 저작권과 이용 허락 고지를 포함해야 합니다.
