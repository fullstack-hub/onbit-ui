<div align="center">
  <img src="gallery/Icon.png" width="92" alt="온빛 갤러리">
  <h1>온빛 UI</h1>
  <p><a href="README.md">English</a> · <strong>한국어</strong></p>
  <p>FULLSTACKHUB의 한국 개발자가 만들었습니다.</p>
  <p><strong>Rust로 한 번 작성한 화면을 macOS, Windows, Linux의 기본 컨트롤로 구현합니다.</strong></p>
  <p><a href="#다운로드-011">다운로드</a> · <a href="docs/installation.md#create-a-desktop-app">첫 앱 만들기</a> · <a href="docs/screenshots.md">갤러리 스크린샷</a> · <a href="COMPONENTS.md">API 목록</a> · <a href="#다른-ui-라이브러리와의-차이">다른 UI와 비교</a> · <a href="docs/performance.md">성능 측정</a></p>
</div>

[![기본 컨트롤부터 직접 그리는 화면과 테마 편집까지 30초로 보는 온빛 갤러리](docs/images/gallery-tour.gif)](docs/gallery.md)

<p align="center"><strong>예제 84개</strong> · <strong>유휴 메모리 29 MB</strong> · <strong>macOS 갱신당 CPU 시간 0.445ms</strong><br>
  <sub>메모리와 CPU 시간은 <a href="#카운터-성능-비교">800 × 600 카운터</a> 기준입니다. <a href="docs/screenshots.md">갤러리 스크린샷</a></sub>
</p>

## 다운로드 0.1.1

Rust가 없어도 갤러리를 내려받아 바로 실행할 수 있습니다. 현재 개발 프리뷰 단계로 API가 바뀔 수 있습니다.

**갤러리** · [macOS arm64](https://github.com/fullstack-hub/onbit-ui/releases/download/v0.1.1/onbit-gallery-macos-arm64.zip) · [Windows x64](https://github.com/fullstack-hub/onbit-ui/releases/download/v0.1.1/onbit-gallery-windows-x64.zip) · [Linux x64](https://github.com/fullstack-hub/onbit-ui/releases/download/v0.1.1/onbit-gallery-linux-x64.tar.gz)

**Rust 라이브러리** · [Core 소스](https://github.com/fullstack-hub/onbit-ui/releases/download/v0.1.1/onbit-core-0.1.1.tar.gz) · [전체 소스](https://github.com/fullstack-hub/onbit-ui/archive/refs/tags/v0.1.1.tar.gz) · [설치 방법과 시스템 요구 사항](docs/installation.md)

## 갤러리 둘러보기

**0.1.1 새 기능** · [Rust 구문 강조](docs/gallery.md#explore-svg-png-and-rust-syntax) · [SVG와 PNG 그림](docs/installation.md#svg-and-png-images)

84개 예제 중 하나를 골라 속성을 바꾸면 미리보기와 Rust 코드가 함께 바뀝니다. 아래 macOS 화면은 클릭하면 원본 크기로 볼 수 있습니다.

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
- **상태는 Rust에서 관리합니다.** 하나의 앱 모델을 AppKit, Win32, GTK 4에 연결합니다.
- **필요한 기능만 가져옵니다.** [Core](crates/core)는 상태와 동작, 레이아웃, 테마를 관리하고 [플랫폼 계층](crates/platform)은 창과 컨트롤을 담당합니다. 예제와 진단 도구, 이미지 디코더는 갤러리에 들어 있습니다.

## 다른 UI 라이브러리와의 차이

온빛은 macOS의 **Calendar**에서 AppKit 날짜 선택기를 사용하고 **Month grid**에서는 달력을 직접 그립니다. 두 방식을 한 창에서 함께 쓸 수 있습니다.

| 라이브러리 | 화면 구현 방식 | 설계 목표 |
| --- | --- | --- |
| **[온빛 UI](https://github.com/fullstack-hub/onbit-ui)** | AppKit, Win32, GTK 4와 조합형 화면 | 하나의 Rust 모델에서 운영체제의 편집과 포커스, 대화상자 활용 |
| [gtk4-rs](https://github.com/gtk-rs/gtk4-rs) | GTK 4 위젯 | Rust에서 GTK 생태계 활용 |
| [native-windows-gui](https://github.com/gabdube/native-windows-gui) | Win32 컨트롤 | Windows 전용 앱 개발 |
| [CPUI](https://github.com/DEEIX-AI/cpui) | CPU로 직접 그리기 | GPU 없이 즉시 모드 UI 구현 |
| [Rune](https://github.com/anomalyco/rune) | GPU 렌더링과 Rust 레이아웃 | Rust에서 사용자 지정 화면 구성 |
| [egui](https://github.com/emilk/egui) | 즉시 모드 위젯 | 데스크톱과 웹에 대화형 도구 통합 |
| [Iced](https://github.com/iced-rs/iced) | GPU 또는 소프트웨어 렌더링 | Elm 방식으로 상태와 메시지 관리 |
| [Slint](https://github.com/slint-ui/slint) | GPU 또는 소프트웨어 렌더링 | 데스크톱과 임베디드 화면을 선언적으로 작성 |
| [GPUI](https://github.com/zed-industries/gpui) | GPU 렌더링과 CSS 스타일의 Rust 레이아웃 | 맞춤형 데스크톱 화면 구현 |
| [Tauri](https://github.com/tauri-apps/tauri) | 시스템 WebView의 HTML과 CSS | 웹 화면과 Rust 백엔드 연결 |
| [Dioxus Desktop](https://github.com/DioxusLabs/dioxus) | 시스템 WebView로 Rust 구성 요소 표시 | 데스크톱과 웹에서 화면 코드 공유 |

Tauri와 Dioxus Desktop의 WebView는 브라우저가 레이아웃을 계산합니다. GPUI는 CSS와 비슷한 스타일을 Rust로 표현합니다. 온빛은 Rust로 레이아웃과 테마를 정하고 Linux에서는 [GTK CSS](crates/platform/src/linux4/controls.rs)로 기본 위젯 색상을 지정합니다. HTML이나 WebView는 필요하지 않습니다.

Linux 개발 브랜치는 GTK 4를 사용합니다. 공개 버전 0.1.1은 GTK 3를 사용합니다. [Linux 설치 및 호환성](docs/installation.md#linux-on-develop)

### 카운터 성능 비교

같은 800 × 600 창에서 카운터 숫자를 바꾸고, 별도로 1만 행 목록을 25행씩 넘겼습니다. 각 운영체제와 작업에서 **갱신당 프로세스 CPU 시간**을 3회 측정해 중앙값이 낮은 순으로 정렬했습니다. 표의 순위는 각 조건에서 온빛이 차지한 순위입니다.

| 운영체제 | 온빛 백엔드 | 카운터 순위와 CPU 시간 | 목록 순위와 CPU 시간 |
| --- | --- | ---: | ---: |
| macOS | AppKit | 1 / 7 · 0.445 ms | 7 / 7 · 3.063 ms |
| Windows | Win32 | 3 / 7 · 0.781 ms | 6 / 7 · 4.375 ms |
| Linux | GTK 4 | 7 / 9 · 1.074 ms | 7 / 9 · 3.176 ms |
| Linux | GTK 3 | 9 / 9 · 1.827 ms | 8 / 9 · 3.785 ms |

Linux에서 GTK 4 전환 후 1만 행을 넘기는 시간은 **4.28초에서 2.93초**로 줄었습니다. 목록의 유휴 메모리(RSS)는 **57.7MB에서 169.5MB**로 늘었습니다.

갱신 주기는 라이브러리마다 다릅니다. CPU 시간에는 GPU와 창 관리자의 작업이 빠집니다. 목록의 갱신 간격은 콜백 사이의 시간입니다. [회차별 측정값, 버전과 측정 방법](docs/performance.md#counter-workload)

<details>
<summary><strong>macOS 카운터</strong></summary>

| 순위 | 라이브러리 | 렌더러 | 갱신당 CPU 시간 중앙값 | 범위 | 유휴 메모리 |
| ---: | --- | --- | ---: | ---: | ---: |
| 1 | **[온빛 UI](https://github.com/fullstack-hub/onbit-ui)** | **AppKit** | **0.445 ms** | **0.316–0.447 ms** | **29 MB** |
| 2 | [CPUI](https://github.com/DEEIX-AI/cpui) | CPU | 0.522 ms | 0.496–0.565 ms | 28 MB |
| 3 | [iced](https://github.com/iced-rs/iced) | wgpu | 0.646 ms | 0.553–1.673 ms | 57 MB |
| 4 | [Slint](https://github.com/slint-ui/slint) | FemtoVG | 1.261 ms | 0.705–1.316 ms | 95 MB |
| 5 | [GPUI](https://github.com/zed-industries/gpui) | Metal | 1.372 ms | 1.190–1.379 ms | 64 MB |
| 6 | [egui](https://github.com/emilk/egui) | wgpu | 1.779 ms | 0.890–1.967 ms | 57 MB |
| 7 | [Rune](https://github.com/anomalyco/rune) | Metal | 1.873 ms | 0.788–1.895 ms | 55 MB |

</details>

<details>
<summary><strong>macOS 1만 행 목록</strong></summary>

| 순위 | 라이브러리 | CPU 중앙값(ms) | 1만 행(초) | 갱신 간격 p95(ms) | 유휴 메모리(MB) |
| ---: | --- | ---: | ---: | ---: | ---: |
| 1 | [Slint](https://github.com/slint-ui/slint) | 1.085 | 6.667 | 16.86 | 99.4 |
| 2 | [Rune](https://github.com/anomalyco/rune) | 1.216 | 3.369 | 15.73 | 67.9 |
| 3 | [GPUI](https://github.com/zed-industries/gpui) | 1.362 | 6.678 | 17.64 | 67.0 |
| 4 | [CPUI](https://github.com/DEEIX-AI/cpui) | 1.372 | 6.667 | 16.70 | 29.7 |
| 5 | [egui](https://github.com/emilk/egui) | 1.791 | 6.684 | 17.23 | 65.3 |
| 6 | [iced](https://github.com/iced-rs/iced) | 2.531 | 6.667 | 17.11 | 61.0 |
| 7 | **[온빛 UI](https://github.com/fullstack-hub/onbit-ui)** | **3.063** | **6.667** | **16.70** | **24.1** |

</details>

<details>
<summary><strong>Windows 카운터</strong></summary>

| 순위 | 라이브러리 | CPU 중앙값(ms) | 범위(ms) | 유휴 메모리(MB) |
| ---: | --- | ---: | ---: | ---: |
| 1 | [Rune](https://github.com/anomalyco/rune) | 0.553 | 0.521–0.765 | 78.4 |
| 2 | [CPUI](https://github.com/DEEIX-AI/cpui) | 0.586 | 0.293–0.684 | 20.2 |
| 3 | **[온빛 UI](https://github.com/fullstack-hub/onbit-ui)** | **0.781** | **0.651–0.977** | **17.4** |
| 4 | [GPUI](https://github.com/zed-industries/gpui) | 0.911 | 0.879–0.911 | 57.1 |
| 5 | [egui](https://github.com/emilk/egui) | 1.139 | 0.944–1.172 | 171.2 |
| 6 | [iced](https://github.com/iced-rs/iced) | 1.335 | 1.270–1.497 | 151.7 |
| 7 | [Slint](https://github.com/slint-ui/slint) | 16.699 | 16.504–16.732 | 117.3 |

</details>

<details>
<summary><strong>Windows 1만 행 목록</strong></summary>

| 순위 | 라이브러리 | CPU 중앙값(ms) | 1만 행(초) | 갱신 간격 p95(ms) | 유휴 메모리(MB) |
| ---: | --- | ---: | ---: | ---: | ---: |
| 1 | [GPUI](https://github.com/zed-industries/gpui) | 1.133 | 6.667 | 17.16 | 59.1 |
| 1 | [Rune](https://github.com/anomalyco/rune) | 1.133 | 3.333 | 14.78 | 82.2 |
| 3 | [egui](https://github.com/emilk/egui) | 1.289 | 6.667 | 17.17 | 172.4 |
| 4 | [iced](https://github.com/iced-rs/iced) | 1.406 | 6.666 | 17.16 | 144.1 |
| 5 | [CPUI](https://github.com/DEEIX-AI/cpui) | 2.070 | 6.667 | 17.14 | 21.6 |
| 6 | **[온빛 UI](https://github.com/fullstack-hub/onbit-ui)** | **4.375** | **6.666** | **17.16** | **15.7** |
| 7 | [Slint](https://github.com/slint-ui/slint) | 16.641 | 6.667 | 17.15 | 118.1 |

</details>

<details>
<summary><strong>Linux 카운터</strong></summary>

| 순위 | 라이브러리 | CPU 중앙값(ms) | 범위(ms) | 유휴 메모리(MB) |
| ---: | --- | ---: | ---: | ---: |
| 1 | [CPUI](https://github.com/DEEIX-AI/cpui) | 0.252 | 0.239–0.262 | 40.5 |
| 2 | [Rune](https://github.com/anomalyco/rune) | 0.813 | 0.811–0.824 | 188.6 |
| 3 | [gtk4-rs](https://github.com/gtk-rs/gtk4-rs) | 0.814 | 0.762–0.848 | 236.3 |
| 4 | [egui](https://github.com/emilk/egui) | 0.821 | 0.787–0.912 | 250.9 |
| 5 | [GPUI](https://github.com/zed-industries/gpui) | 0.826 | 0.811–0.895 | 393.7 |
| 6 | [iced](https://github.com/iced-rs/iced) | 0.846 | 0.840–0.925 | 274.1 |
| 7 | **[온빛 UI (GTK 4)](https://github.com/fullstack-hub/onbit-ui)** | **1.074** | **1.072–1.077** | **243.4** |
| 8 | [Slint](https://github.com/slint-ui/slint) | 1.456 | 1.454–1.479 | 203.9 |
| 9 | **[온빛 UI (GTK 3)](https://github.com/fullstack-hub/onbit-ui)** | **1.827** | **1.821–1.843** | **62.4** |

</details>

<details>
<summary><strong>Linux 1만 행 목록</strong></summary>

| 순위 | 라이브러리 | CPU 중앙값(ms) | 1만 행(초) | 갱신 간격 p95(ms) | 유휴 메모리(MB) |
| ---: | --- | ---: | ---: | ---: | ---: |
| 1 | [Rune](https://github.com/anomalyco/rune) | 0.965 | 0.862 | 2.84 | 141.4 |
| 2 | [egui](https://github.com/emilk/egui) | 1.487 | 1.688 | 4.39 | 217.5 |
| 3 | [iced](https://github.com/iced-rs/iced) | 2.200 | 1.679 | 4.49 | 237.5 |
| 4 | [gtk4-rs](https://github.com/gtk-rs/gtk4-rs) | 2.237 | 2.254 | 8.41 | 164.0 |
| 5 | [Slint](https://github.com/slint-ui/slint) | 2.692 | 2.464 | 8.64 | 137.4 |
| 6 | [CPUI](https://github.com/DEEIX-AI/cpui) | 2.846 | 3.767 | 11.02 | 39.4 |
| 7 | **[온빛 UI (GTK 4)](https://github.com/fullstack-hub/onbit-ui)** | **3.176** | **2.930** | **8.62** | **169.5** |
| 8 | **[온빛 UI (GTK 3)](https://github.com/fullstack-hub/onbit-ui)** | **3.785** | **4.280** | **14.43** | **57.7** |
| 9 | [GPUI](https://github.com/zed-industries/gpui) | 4.112 | 3.269 | 12.71 | 357.5 |

</details>

### 다운로드 크기

[갤러리와 Core 다운로드](https://github.com/fullstack-hub/onbit-ui/releases/tag/v0.1.1)에서 플랫폼별 압축 크기를 확인할 수 있습니다. Mac ZIP에는 아이콘과 Developer ID 서명, 공증 티켓이 포함됩니다. [이전 버전 크기 측정값](docs/performance.md#release-downloads-and-idle-memory)

### 갤러리 성능

SVG와 PNG 예제 추가 전 개발판에서 4,835개 동작을 3회 반복했습니다. 동작 전달부터 화면 갱신 제출까지 걸린 시간의 중앙값은 **4.89~6.11ms**였습니다. 세 번 모두 83개 예제 각각의 중앙값이 기준 버전(733fccc)보다 낮았습니다. [화면별 결과와 측정 방법](docs/performance.md#gallery-actions)

## 첫 앱 만들기

Rust 프로젝트의 `Cargo.toml`에 의존성을 추가합니다.

```toml
[dependencies]
onbit-ui = { git = "https://github.com/fullstack-hub/onbit-ui.git", tag = "v0.1.1" }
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
