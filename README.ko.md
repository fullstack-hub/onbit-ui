<div align="center">
  <img src="gallery/Icon.png" width="92" alt="온빛 갤러리">
  <h1>온빛 UI</h1>
  <p><a href="README.md">English</a> · <strong>한국어</strong></p>
  <p>FULLSTACKHUB의 한국 개발자가 만들었습니다.</p>
  <p><strong>Rust로 한 번 작성한 화면을 macOS, Windows, Linux의 기본 컨트롤로 구현합니다.</strong></p>
  <p><a href="#다운로드-100">다운로드</a> · <a href="docs/installation.ko.md#첫-데스크톱-앱-만들기">첫 앱 만들기</a> · <a href="docs/screenshots.ko.md">갤러리 스크린샷</a> · <a href="COMPONENTS.ko.md">API 목록</a> · <a href="#다른-ui-라이브러리와의-차이">다른 UI와 비교</a> · <a href="#벤치마크">벤치마크</a> · <a href="#라이선스">GPL-3.0-only</a> · <a href="#기여-정책">기여 정책</a> · <a href="#후원">후원</a></p>
</div>

[![기본 컨트롤부터 직접 그리는 화면과 테마 편집까지 30초로 보는 온빛 갤러리](docs/images/gallery-tour.gif)](docs/gallery.ko.md)

<p align="center"><strong>예제 84개</strong></p>

## 다운로드 1.0.1

Rust가 없어도 갤러리를 내려받아 바로 실행할 수 있습니다. 온빛 UI 1.0.1에는 [GPL-3.0-only](#라이선스)가 적용됩니다.

**갤러리** · [macOS arm64](https://github.com/fullstack-hub/onbit-ui/releases/download/v1.0.1/onbit-gallery-macos-arm64.zip) · [Windows x64](https://github.com/fullstack-hub/onbit-ui/releases/download/v1.0.1/onbit-gallery-windows-x64.zip) · [Linux x64](https://github.com/fullstack-hub/onbit-ui/releases/download/v1.0.1/onbit-gallery-linux-x64.tar.gz)

**Rust 라이브러리** · [Core 소스](https://github.com/fullstack-hub/onbit-ui/releases/download/v1.0.1/onbit-core-1.0.1.tar.gz) · [전체 소스](https://github.com/fullstack-hub/onbit-ui/archive/refs/tags/v1.0.1.tar.gz) · [설치 방법과 시스템 요구 사항](docs/installation.ko.md)

[Linux 갤러리](docs/installation.ko.md#linux-요구-사항)는 GTK 4.6 이상이 필요합니다. Ubuntu 22.04의 기본 패키지로 실행할 수 있습니다.

## 벤치마크

### 카운터

갱신당 CPU 시간과 메모리 사용량

<a href="docs/performance.ko.md#카운터">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/counter-dark.svg">
    <img src="docs/images/counter.svg" width="100%" alt="온빛 UI의 카운터 갱신당 CPU 시간은 macOS 0.445ms, Windows 0.228ms, Ubuntu 0.263ms입니다. 각 운영체제에서 측정한 라이브러리를 CPU 시간순으로 표시합니다.">
  </picture>
</a>

### 1만 행 스크롤

첫 번째로 보이는 행이 바뀔 때마다 사용한 CPU 시간과 스크롤 중 메모리입니다. 운영체제별로 CPU 시간이 짧은 순서입니다.

**한 번에 한 행 (1×)**

<a href="docs/performance.ko.md#1만-행-스크롤">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/scroll-dark.svg">
    <img src="docs/images/scroll.svg" width="100%" alt="1만 행 목록에서 한 행씩 이동할 때 첫 행이 바뀔 때마다 사용한 CPU 시간과 메모리. macOS와 Windows 각 7개, Ubuntu 8개 라이브러리 비교.">
  </picture>
</a>

**한 번에 여섯 행 (6×)**

<a href="docs/performance.ko.md#1만-행-스크롤">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/scroll-fast-dark.svg">
    <img src="docs/images/scroll-fast.svg" width="100%" alt="1만 행 목록에서 여섯 행씩 이동할 때 첫 행이 바뀔 때마다 사용한 CPU 시간과 메모리. macOS와 Windows 각 7개, Ubuntu 8개 라이브러리 비교.">
  </picture>
</a>

[카운터 전체 결과](docs/performance.ko.md#카운터) · [스크롤 전체 결과](docs/performance.ko.md#1만-행-스크롤) · [84개 예제 측정값](docs/performance.ko.md#세-운영체제의-갤러리)

## 갤러리 둘러보기

[갤러리 사용법](docs/gallery.ko.md) · [Rust 구문 강조](docs/gallery.ko.md#svg와-png-및-rust-구문-강조) · [SVG와 PNG 그림](docs/installation.ko.md#svg와-png-이미지)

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

[갤러리 전체 화면 보기](docs/screenshots.ko.md) · [갤러리 사용법](docs/gallery.ko.md) · [API로 구성 요소 찾기](COMPONENTS.ko.md)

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

### 다운로드 크기

[갤러리 1.0.0](https://github.com/fullstack-hub/onbit-ui/releases/tag/v1.0.0)의 포터블 다운로드는 macOS arm64 **1.38MiB**, Windows x64 **1.39MiB**, Linux x64 **1.99MiB**입니다. 아이콘과 서명, 공증 티켓을 포함한 Mac 앱 ZIP은 **3.06MiB**, Core 소스는 **157KiB**입니다. [압축 파일과 실행 파일 크기](docs/performance.ko.md#다운로드-크기와-대기-메모리)

## 첫 앱 만들기

Rust 프로젝트의 `Cargo.toml`에 의존성을 추가합니다.

```toml
[dependencies]
onbit-ui = { git = "https://github.com/fullstack-hub/onbit-ui.git", tag = "v1.0.1" }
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

[전체 앱 실행하기](docs/installation.ko.md#첫-데스크톱-앱-만들기) · [화면과 테마 구성](docs/composition.ko.md) · [입력과 창 처리](docs/native.ko.md)

## 기여 정책

온빛 UI는 FULLSTACKHUB가 직접 개발하고 관리합니다. 외부 풀 리퀘스트와 코드 패치를 포함한 외부 기여는 받지 않습니다. 아래 라이선스에 따라 자유롭게 포크하고 수정하거나 재배포할 수 있습니다.

## 후원

온빛 UI가 앱 개발에 도움이 되었다면 풀스택허브를 후원할 수 있습니다. 후원금은 온빛 UI를 비롯한 앱과 개발 도구를 만들고 유지하는 데 사용합니다.

[![Buy Me a Coffee에서 풀스택허브 후원하기](https://img.shields.io/badge/Buy%20Me%20a%20Coffee-Support%20FULLSTACKHUB-FFDD00?style=for-the-badge&logo=buymeacoffee&logoColor=000000)](https://buymeacoffee.com/fullstackhub)

## 라이선스

Copyright © 2026 FULLSTACKHUB. 온빛 UI와 Core, 갤러리에는 [GNU 일반 공중 라이선스 제3판만 적용됩니다(GPL-3.0-only)](LICENSE).

상업적 이용이 가능합니다. 앱과 온빛 UI를 하나의 프로그램으로 결합해 배포한다면 결합된 프로그램 전체에 GPLv3를 적용하고, 라이선스에 따라 수령자가 해당 소스 코드를 받을 수 있도록 해야 합니다. 외부에 배포하지 않고 내부에서만 사용한다면 소스를 공개할 의무가 없습니다.

[1.0.1 전체 소스 다운로드](https://github.com/fullstack-hub/onbit-ui/archive/refs/tags/v1.0.1.tar.gz) · [빌드 방법](docs/installation.ko.md#소스에서-빌드)
