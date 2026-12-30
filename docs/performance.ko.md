# 온빛 UI 성능

[처음으로](../README.ko.md) · [카운터](#카운터) · [1만 행 스크롤](#1만-행-스크롤) · [갤러리 예제 84개](#세-운영체제의-갤러리) · [다운로드](#다운로드-크기와-대기-메모리) · [English](performance.md)

## 카운터

**갱신당 CPU 시간과 메모리** · 막대가 짧을수록 CPU 시간이 적게 듭니다. 막대의 눈금은 운영체제마다 다릅니다. 메모리 1MB는 100만 바이트입니다.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/counter-dark.svg">
  <img src="images/counter.svg" width="100%" alt="카운터 갱신당 CPU 시간과 메모리. macOS, Windows, Ubuntu에서 각각 CPU 시간이 짧은 순으로 정렬했습니다.">
</picture>

[카운터 측정 66회](benchmarks/counter.csv) · [데스크톱 측정 원본](desktop-runs.csv)

800 × 600 창에 한국어 인사말, 카운터 버튼, 편집 가능한 입력란을 배치했습니다. 시작 후 2초부터 10초까지 프로세스가 사용한 CPU 시간을 해당 구간에서 완료한 갱신 횟수로 나눴습니다. 그래프는 3회 중앙값입니다. GPU 실행과 화면 표시 지연은 제외합니다.

<details>
<summary>라이브러리별 CPU 시간, 갱신 횟수와 메모리</summary>

#### macOS

| 라이브러리 | 중앙값 (ms) | 1 / 2 / 3회 (ms) | 갱신 횟수 | 메모리 (MB) |
| --- | ---: | ---: | ---: | ---: |
| **[Onbit UI](https://github.com/fullstack-hub/onbit-ui)** | 0.444796 | 0.446713 / 0.444796 / 0.315725 | 480 / 480 / 480 | 29.0 |
| [CPUI](https://github.com/DEEIX-AI/cpui) | 0.521533 | 0.565483 / 0.496417 / 0.521533 | 480 / 480 / 480 | 28.0 |
| [iced](https://github.com/iced-rs/iced) | 0.645887 | 0.645887 / 1.672851 / 0.553268 | 478 / 476 / 478 | 57.0 |
| [Slint](https://github.com/slint-ui/slint) | 1.260698 | 0.705265 / 1.260698 / 1.315794 | 479 / 480 / 480 | 95.0 |
| [GPUI](https://github.com/zed-industries/gpui) | 1.371505 | 1.378812 / 1.371505 / 1.189501 | 478 / 479 / 479 | 64.0 |
| [egui](https://github.com/emilk/egui) | 1.779097 | 0.890017 / 1.967082 / 1.779097 | 477 / 477 / 474 | 57.0 |
| [Rune](https://github.com/anomalyco/rune) | 1.873314 | 1.873314 / 1.895053 / 0.787945 | 474 / 472 / 476 | 55.0 |

#### Windows

| 라이브러리 | 중앙값 (ms) | 1 / 2 / 3회 (ms) | 갱신 횟수 | 메모리 (MB) |
| --- | ---: | ---: | ---: | ---: |
| **[Onbit UI](https://github.com/fullstack-hub/onbit-ui)** | 0.227865 | 0.211589 / 0.227865 / 0.301264 | 1920 / 1920 / 1919 | 16.6 |
| [Rune](https://github.com/anomalyco/rune) | 0.553385 | 0.553385 / 0.520833 / 0.764974 | 960 / 960 / 960 | 78.4 |
| [CPUI](https://github.com/DEEIX-AI/cpui) | 0.585938 | 0.292969 / 0.585938 / 0.683594 | 480 / 480 / 480 | 20.2 |
| [GPUI](https://github.com/zed-industries/gpui) | 0.911458 | 0.878906 / 0.911458 / 0.911458 | 480 / 480 / 480 | 57.1 |
| [egui](https://github.com/emilk/egui) | 1.139323 | 1.171875 / 0.944010 / 1.139323 | 480 / 480 / 480 | 171.2 |
| [iced](https://github.com/iced-rs/iced) | 1.334635 | 1.334635 / 1.497396 / 1.269531 | 480 / 480 / 480 | 151.7 |
| [Slint](https://github.com/slint-ui/slint) | 16.699219 | 16.731771 / 16.699219 / 16.503906 | 480 / 480 / 480 | 117.3 |

#### Ubuntu

| 라이브러리 | 중앙값 (ms) | 1 / 2 / 3회 (ms) | 갱신 횟수 | 메모리 (MB) |
| --- | ---: | ---: | ---: | ---: |
| **[Onbit UI](https://github.com/fullstack-hub/onbit-ui)** | 0.263352 | 0.263352 / 0.303631 / 0.244676 | 1885 / 1887 / 1901 | 72.3 |
| [CPUI](https://github.com/DEEIX-AI/cpui) | 0.340655 | 0.359315 / 0.340655 / 0.282396 | 1761 / 1774 / 1788 | 47.2 |
| [Rune](https://github.com/anomalyco/rune) | 0.813092 | 0.811422 / 0.813092 / 0.823900 | 3618 / 3567 / 3579 | 188.6 |
| [gtk4-rs](https://github.com/gtk-rs/gtk4-rs) | 0.813667 | 0.762185 / 0.813667 / 0.848058 | 1863 / 1866 / 1855 | 236.3 |
| [egui](https://github.com/emilk/egui) | 0.821003 | 0.821003 / 0.786601 / 0.911956 | 1834 / 1819 / 1808 | 250.9 |
| [GPUI](https://github.com/zed-industries/gpui) | 0.826079 | 0.826079 / 0.811465 / 0.895103 | 1842 / 1861 / 1846 | 393.7 |
| [iced](https://github.com/iced-rs/iced) | 0.846272 | 0.924557 / 0.846272 / 0.840385 | 1862 / 1867 / 1851 | 274.1 |
| [Slint](https://github.com/slint-ui/slint) | 1.455804 | 1.478961 / 1.455804 / 1.453857 | 1778 / 1854 / 1822 | 203.9 |

</details>

<details>
<summary>측정 기기, 라이브러리 버전과 카운터 실행 방법</summary>

운영체제와 라이브러리별로 가장 최근에 기록한 세 번의 측정값을 사용했습니다. [온빛 카운터](../gallery/src/counter.rs)는 갤러리의 예제 탐색기를 끄고 실행했습니다. 나머지는 [CPUI가 공개한 측정 방법](https://cpui.io/guides/performance/#compared-with-other-frameworks)을 참고해 직접 구현하고 각 라이브러리의 릴리스 설정으로 빌드해 하나씩 실행했습니다.

- **macOS**는 2026년 12월 28일 M5 Max, macOS 27.2, 배율 2배, 60Hz에서 7개 라이브러리를 각각 3회 측정했습니다. 대기 메모리는 실행 2초 뒤부터 1초 간격으로 10회 확인한 물리 메모리 점유량의 중앙값입니다.
- **Windows 11**은 전원을 연결한 Core i9-13900HX 레노버에서 측정했습니다. 12월 30일 [온빛 측정](https://github.com/fullstack-hub/onbit-ui/commit/ae2290219822eb2f573cb52130dfd5feaa5ce79a)에는 내장 240Hz 화면을 사용했고 12월 28일에는 60Hz 가상 화면도 연결돼 있었습니다. 모두 대기 중의 작업 집합을 기록했습니다. 다른 빌드와 겹친 측정은 제외했습니다.
- **Ubuntu 24.04**는 같은 레노버의 GNOME Wayland에서 2560 × 1600, 약 240Hz로 실행했습니다. 12월 30일 [온빛과 CPUI](https://github.com/fullstack-hub/onbit-ui/commit/0486d12f37037370f428f7db23bb94ed17bfd89c)는 갱신을 시작하고 약 8.8초가 지났을 때 상주 메모리(RSS)를 측정했습니다. 12월 28일 나머지 라이브러리는 대기 중에 측정했으므로 메모리를 비교할 때 실행 상태의 차이를 고려해야 합니다.

[CPUI](https://github.com/DEEIX-AI/cpui/commit/fb462866f490e5253b2f502cec19ff2bcefcd983) · [Rune](https://github.com/anomalyco/rune/commit/037b02768f45a04c81775a2c343dbeda7373f67f) · [GPUI 0.2.2](https://github.com/zed-industries/gpui) · [Slint 1.19.1](https://github.com/slint-ui/slint) · [egui 0.38.1](https://github.com/emilk/egui) · [iced 0.14](https://github.com/iced-rs/iced) · [gtk4-rs 0.10.3](https://github.com/gtk-rs/gtk4-rs)

대기 상태를 확인한 창을 닫은 뒤 갱신 측정을 시작합니다. `list-cpui` 기능을 켜고 빌드하면 `--counter --animate --cpui`로 CPUI도 실행할 수 있습니다.

```sh
cargo build --release --locked -p onbit-gallery
target/release/onbit-gallery --counter
target/release/onbit-gallery --counter --animate
```

12월 28일 Windows 측정 중 수집한 부하 표본 659개의 시스템 CPU 사용률 중앙값은 3.8%였습니다. 해당 구간에는 빌드나 설치 프로세스가 감지되지 않았습니다. Linux에서는 Rust 1.100.1을 사용했습니다. Windows용 Rune은 Win32 Variant 바인딩을 켰고 Linux용 GPUI는 xattr 0.2.3의 `ENOATTR`를 `ENODATA`로 바꿔 컴파일했습니다.

별도 Windows 진단에서 카운터를 480회 갱신하는 동안 Win32는 같은 컨트롤을 유지하고 버튼을 669회 그렸습니다. 갱신당 [버튼 문구 변경](../crates/platform/src/windows.rs)은 평균 0.187ms, [버튼 그리기](../crates/platform/src/windows/button.rs)는 평균 0.344ms였습니다. 그리기 컨텍스트와 비트맵 할당 0.030ms가 포함됩니다. 목록 갱신 600회에서 부모 창 그리기 평균은 4.075ms, 뷰 재구성과 동기화 평균은 0.161ms였습니다. 서로 겹칠 수 있는 경과 시간이므로 합산하거나 그래프의 CPU 시간에 포함하지 않았습니다.

</details>

## 1만 행 스크롤

선택할 수 있는 파일 목록을 10초 동안 스크롤했습니다. **CPU ms**는 화면 맨 위에 보이는 행이 한 번 바뀔 때 사용한 프로세스 CPU 시간입니다. **RAM MB**는 측정 종료 시점의 메모리입니다. 같은 거리도 처리 속도에 따라 변경 횟수가 달라집니다. 아래 표에서 변경 횟수를 함께 확인할 수 있습니다.

**한 번에 한 행 (1×)**

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/scroll-dark.svg">
  <img src="images/scroll.svg" width="100%" alt="1만 행 목록에서 한 행씩 이동할 때 첫 행이 바뀔 때마다 사용한 CPU 시간과 메모리. macOS와 Windows 각 7개, Ubuntu 8개 라이브러리 비교.">
</picture>

**한 번에 여섯 행 (6×)**

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/scroll-fast-dark.svg">
  <img src="images/scroll-fast.svg" width="100%" alt="1만 행 목록에서 여섯 행씩 이동할 때 첫 행이 바뀔 때마다 사용한 CPU 시간과 메모리. macOS와 Windows 각 7개, Ubuntu 8개 라이브러리 비교.">
</picture>

[스크롤 측정 124회](benchmarks/scroll.csv) · [Windows 프레임 시간](#windows-프레임-시간) · [갤러리 측정 방법](#갤러리-목록-측정-방법)

<details>
<summary>CPU 시간, 위치 변경 횟수, 메모리와 측정 횟수</summary>

#### macOS

| 이동 | 라이브러리 | CPU (ms/변경) | 변경 횟수 | 메모리 (MB) | 측정 횟수 |
| --- | --- | ---: | ---: | ---: | ---: |
| 1× | **[Onbit UI](https://github.com/fullstack-hub/onbit-ui)** | 1.948812 | 1,180 | 115.9 | 1 |
| 1× | [egui](https://github.com/emilk/egui) | 2.524543 | 1,180 | 119.2 | 3 |
| 1× | [GPUI](https://github.com/zed-industries/gpui) | 2.946707 | 1,189 | 103.8 | 3 |
| 1× | [Slint](https://github.com/slint-ui/slint) | 3.150435 | 1,134 | 112.0 | 3 |
| 1× | [CPUI](https://github.com/DEEIX-AI/cpui) | 3.640912 | 1,128 | 117.9 | 1 |
| 1× | [Rune](https://github.com/anomalyco/rune) | 4.109476 | 1,096 | 119.6 | 3 |
| 1× | [iced](https://github.com/iced-rs/iced) | 5.198223 | 1,186 | 102.5 | 3 |
| 6× | [egui](https://github.com/emilk/egui) | 2.823987 | 1,179 | 120.4 | 3 |
| 6× | **[Onbit UI](https://github.com/fullstack-hub/onbit-ui)** | 2.923940 | 1,189 | 121.8 | 1 |
| 6× | [Slint](https://github.com/slint-ui/slint) | 3.578533 | 1,121 | 111.4 | 3 |
| 6× | [CPUI](https://github.com/DEEIX-AI/cpui) | 3.938702 | 1,099 | 120.6 | 1 |
| 6× | [GPUI](https://github.com/zed-industries/gpui) | 4.712463 | 1,183 | 103.5 | 3 |
| 6× | [Rune](https://github.com/anomalyco/rune) | 4.915572 | 1,079 | 121.7 | 3 |
| 6× | [iced](https://github.com/iced-rs/iced) | 5.347071 | 1,184 | 102.5 | 3 |

#### Windows

| 이동 | 라이브러리 | CPU (ms/변경) | 변경 횟수 | 메모리 (MB) | 측정 횟수 |
| --- | --- | ---: | ---: | ---: | ---: |
| 1× | **[Onbit UI](https://github.com/fullstack-hub/onbit-ui)** | 0.841246 | 2,397 | 63.4 | 3 |
| 1× | [Slint](https://github.com/slint-ui/slint) | 1.198707 | 2,259 | 152.9 | 3 |
| 1× | [egui](https://github.com/emilk/egui) | 1.258063 | 2,250 | 220.7 | 3 |
| 1× | [CPUI](https://github.com/DEEIX-AI/cpui) | 1.509979 | 2,380 | 73.2 | 3 |
| 1× | [Rune](https://github.com/anomalyco/rune) | 1.562500 | 2,399 | 129.6 | 3 |
| 1× | [GPUI](https://github.com/zed-industries/gpui) | 1.714575 | 2,120 | 101.1 | 3 |
| 1× | [iced](https://github.com/iced-rs/iced) | 1.826114 | 2,199 | 213.5 | 3 |
| 6× | **[Onbit UI](https://github.com/fullstack-hub/onbit-ui)** | 1.062970 | 2,396 | 63.4 | 3 |
| 6× | [egui](https://github.com/emilk/egui) | 1.434313 | 2,253 | 221.1 | 3 |
| 6× | [Slint](https://github.com/slint-ui/slint) | 1.547370 | 2,273 | 153.3 | 3 |
| 6× | [CPUI](https://github.com/DEEIX-AI/cpui) | 1.599514 | 2,370 | 77.0 | 3 |
| 6× | [GPUI](https://github.com/zed-industries/gpui) | 1.644033 | 2,338 | 101.3 | 3 |
| 6× | [iced](https://github.com/iced-rs/iced) | 1.749600 | 2,190 | 213.0 | 3 |
| 6× | [Rune](https://github.com/anomalyco/rune) | 2.072039 | 2,397 | 140.5 | 3 |

#### Ubuntu

| 이동 | 라이브러리 | CPU (ms/변경) | 변경 횟수 | 메모리 (MB) | 측정 횟수 |
| --- | --- | ---: | ---: | ---: | ---: |
| 1× | **[Onbit UI](https://github.com/fullstack-hub/onbit-ui)** | 1.868979 | 600 | 49.9 | 3 |
| 1× | [egui](https://github.com/emilk/egui) | 1.941497 | 600 | 215.0 | 3 |
| 1× | [CPUI](https://github.com/DEEIX-AI/cpui) | 2.054638 | 600 | 28.2 | 3 |
| 1× | [Slint](https://github.com/slint-ui/slint) | 2.601062 | 600 | 94.1 | 3 |
| 1× | [GPUI](https://github.com/zed-industries/gpui) | 3.059703 | 599 | 370.1 | 3 |
| 1× | [iced](https://github.com/iced-rs/iced) | 3.623835 | 600 | 241.2 | 3 |
| 1× | [gtk4-rs](https://github.com/gtk-rs/gtk4-rs) | 3.680958 | 600 | 171.0 | 3 |
| 1× | [Rune](https://github.com/anomalyco/rune) | 4.374246 | 597 | 163.5 | 3 |
| 6× | **[Onbit UI](https://github.com/fullstack-hub/onbit-ui)** | 2.040252 | 600 | 49.9 | 3 |
| 6× | [egui](https://github.com/emilk/egui) | 2.221759 | 600 | 215.5 | 3 |
| 6× | [CPUI](https://github.com/DEEIX-AI/cpui) | 2.370953 | 600 | 30.0 | 3 |
| 6× | [gtk4-rs](https://github.com/gtk-rs/gtk4-rs) | 3.402618 | 600 | 170.7 | 3 |
| 6× | [Slint](https://github.com/slint-ui/slint) | 3.509801 | 600 | 94.3 | 3 |
| 6× | [iced](https://github.com/iced-rs/iced) | 3.691752 | 600 | 241.1 | 3 |
| 6× | [GPUI](https://github.com/zed-industries/gpui) | 4.536502 | 599 | 370.5 | 3 |
| 6× | [Rune](https://github.com/anomalyco/rune) | 5.725199 | 600 | 164.6 | 3 |

</details>

### 측정 조건

800 × 600 창의 0번 행에서 시작합니다. 높이가 48인 행을 12개 표시했습니다. 각 행에는 폴더 아이콘, 제목, 설명과 파일 크기가 있으며 처음에는 두 번째 행을 선택했습니다. 1초간 준비한 뒤 경과 시간과 화면 주사율에 맞춰 이동 거리를 계산했습니다. 입력 처리가 늦으면 한 번에 여러 행을 이동합니다. 끝에 도달하면 반대로 돌아옵니다. 각 실행이 끝났을 때 화면 맨 위의 행 번호를 목표와 대조했습니다.

| 운영체제 | 기기와 화면 | 최종 첫 행 (1× / 6×) |
| --- | --- | ---: |
| macOS | M1 Max, 120Hz | 1,200 / 7,200 |
| Windows 11 | 레노버 i9-13900HX, 240Hz, DXGI | 2,400 / 5,576 |
| Ubuntu 24.04 | 레노버 i9-13900HX, 독립 Xwayland, 60Hz | 600 / 3,600 |

온빛과 CPUI는 12월 30일 [macOS](https://github.com/fullstack-hub/onbit-ui/commit/62ef1a193e69da20774679a971db037986814a18), [Windows](https://github.com/fullstack-hub/onbit-ui/commit/ae2290219822eb2f573cb52130dfd5feaa5ce79a), [Ubuntu](https://github.com/fullstack-hub/onbit-ui/commit/0486d12f37037370f428f7db23bb94ed17bfd89c) 기록을 유지했습니다. 다른 라이브러리는 같은 기기에서 같은 이동 경로로 따로 측정했습니다. macOS의 온빛과 CPUI는 속도별 1회 값이고 나머지는 3회 중앙값입니다. 메모리는 Windows에서 작업 집합, 다른 운영체제에서 상주 메모리입니다. 같은 운영체제와 속도 안에서 비교합니다.

<details>
<summary>라이브러리별 스크롤 처리 방식</summary>

온빛과 CPUI는 아래의 갤러리 측정 기능을 사용했습니다. 나머지는 임시 Rust 프로그램에서 각 목록의 콘텐츠를 이동하고 실제 위치를 읽었습니다. 갱신 시점, 입력 전달 방식, 글자 그리기와 접근성 구현에는 차이가 있습니다.

| 라이브러리 | 목록과 이동 방식 |
| --- | --- |
| [egui](https://github.com/emilk/egui) | `ScrollArea::show_rows`에 부드러운 스크롤 이동량 전달 |
| [GPUI](https://github.com/zed-industries/gpui) | `uniform_list`에 픽셀 단위 휠 이벤트 전달 |
| [iced](https://github.com/iced-rs/iced) | `scrollable`과 `scroll_by`로 표시 영역과 위아래 12행씩 배치하고 나머지는 여백으로 유지 |
| [Rune](https://github.com/anomalyco/rune) | `virtual_rows`와 `scroll_to_y`로 이동하고 바뀐 위치 확인 |
| [Slint](https://github.com/slint-ui/slint) | `ListView`에 `PointerScrolled`를 보내고 표시 영역의 위치 확인 |
| [gtk4-rs](https://github.com/gtk-rs/gtk4-rs) | GTK `ScrolledWindow` 안의 `ListView`에 스크롤 컨트롤러 이벤트 전달 |

파일의 `session`에서 `-external`로 끝나는 행은 추가 측정입니다. Windows의 `unix_s`는 기기 시계를 그대로 기록해 실제 시각보다 약 9시간 이릅니다. 경과 시간과 CPU 시간은 각각 단조 시계와 프로세스 시계로 측정했습니다.

[이전 데스크톱 측정](desktop-runs.csv)에는 한 화면에 있는 글자만 바꾸던 시험도 있습니다. 위 그래프에는 화면에 보이는 목록 범위가 실제로 이동한 측정만 넣었습니다. [기존 목록 측정 원본](benchmarks/list-runs.csv)에는 1천 행과 10만 행, 마지막 페이지로 이동, 빈 창과 진단용 실행도 들어 있습니다.

</details>

### Windows 프레임 시간

DXGI로 화면의 첫 행에 있는 두 색상 표식이 바뀌는 시점을 읽었습니다. 관측 사이에 일부 화면이 빠질 수 있습니다. 시간 단위는 밀리초입니다. macOS와 Ubuntu 비교에서는 스크롤 위치의 변화만 확인했습니다.

<details>
<summary>표시 횟수, 프레임 간격, 누락된 갱신 주기와 첫 표시 시간</summary>

| 이동 | 라이브러리 | 표시 횟수 | p50 | p95 | p99 | 최대 | 누락 (%) | 첫 표시 | CPU/표시 |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1× | **[Onbit UI](https://github.com/fullstack-hub/onbit-ui)** | 2366 | 4.165 | 4.333 | 8.224 | 8.909 | 1.34 | 122.217 | 0.846 |
| 1× | [Slint](https://github.com/slint-ui/slint) | 2223 | 4.179 | 8.256 | 8.421 | 15.851 | 7.30 | 271.544 | 1.216 |
| 1× | [egui](https://github.com/emilk/egui) | 2197 | 4.167 | 4.347 | 22.238 | 49.428 | 8.35 | 578.518 | 1.289 |
| 1× | [CPUI](https://github.com/DEEIX-AI/cpui) | 1923 | 4.213 | 8.368 | 8.498 | 12.510 | 19.85 | 136.838 | 1.869 |
| 1× | [Rune](https://github.com/anomalyco/rune) | 2379 | 4.166 | 4.356 | 4.998 | 11.358 | 0.92 | 66.179 | 1.574 |
| 1× | [GPUI](https://github.com/zed-industries/gpui) | 1569 | 4.337 | 9.080 | 12.749 | 106.078 | 34.64 | 210.219 | 2.290 |
| 1× | [iced](https://github.com/iced-rs/iced) | 2123 | 4.170 | 4.466 | 26.462 | 47.061 | 11.44 | 541.016 | 1.891 |
| 6× | **[Onbit UI](https://github.com/fullstack-hub/onbit-ui)** | 2367 | 4.166 | 4.388 | 8.314 | 12.661 | 1.29 | 123.321 | 1.076 |
| 6× | [egui](https://github.com/emilk/egui) | 2198 | 4.167 | 4.361 | 20.729 | 49.968 | 8.31 | 568.512 | 1.476 |
| 6× | [Slint](https://github.com/slint-ui/slint) | 2229 | 4.181 | 8.227 | 8.417 | 16.698 | 7.05 | 290.755 | 1.580 |
| 6× | [CPUI](https://github.com/DEEIX-AI/cpui) | 1833 | 4.216 | 8.387 | 8.561 | 12.624 | 23.57 | 124.129 | 1.997 |
| 6× | [GPUI](https://github.com/zed-industries/gpui) | 1622 | 4.294 | 8.589 | 12.673 | 62.458 | 32.40 | 207.321 | 2.304 |
| 6× | [iced](https://github.com/iced-rs/iced) | 2120 | 4.169 | 4.416 | 27.789 | 55.445 | 11.62 | 589.111 | 1.806 |
| 6× | [Rune](https://github.com/anomalyco/rune) | 2375 | 4.165 | 4.346 | 7.635 | 12.118 | 1.17 | 59.883 | 2.095 |

</details>

### 갤러리 목록 측정 방법

갤러리의 `--list-perf`는 800 × 600 창에 선택할 수 있는 목록을 엽니다. 높이 48인 행 12개에 폴더, 크기 14의 제목, 크기 12의 설명과 오른쪽 값을 표시합니다. 두 번째 행이 선택된 상태로 시작합니다. 온빛은 `RowList::set_uniform_rows`를 사용해 보이는 행과 그 주변에 필요한 키와 컨트롤만 준비합니다.

같은 갤러리 실행 파일을 매번 새 프로세스로 엽니다. 1초간 준비하고 10초간 기록한 뒤 대기 중인 표시 정보를 250ms 더 받습니다. 기본 실행은 1천, 1만, 10만 행에서 한 행씩 이동, 여섯 행씩 이동, 마지막 페이지로 한 번에 이동을 각각 3회 수행합니다. 연속 이동은 끝에서 방향을 바꿉니다. 늦어진 입력은 다음 경계까지 한 번에 반영하고 방향을 바꾼 뒤 남은 거리를 따라잡습니다. Windows에서는 원래 타이머의 주기를 유지합니다.

1만 행을 240Hz로 측정할 때 빠른 경로는 14,400행을 이동합니다. 9,988번 행에서 돌아서 5,576번 행에 도착합니다. 느린 경로는 2,400번 행까지 갑니다. CSV의 `requested_rows`, `final_target`, `final_row`를 비교합니다. 거리가 모자라거나 최종 위치가 다르면 `input_not_verified`로 기록합니다.

CPUI 0.1.2를 함께 사용하려면 `--features list-cpui`로 갤러리를 릴리스 빌드합니다. 기본 빌드에는 온빛만 포함됩니다. 같은 유휴 장치에서 주사율을 고정하고 창 전체가 보이도록 둡니다. 포인터를 목록 위에 놓습니다. `ONBIT_LIST_MACHINE`, `ONBIT_LIST_REV`, `ONBIT_LIST_HZ`에 기기 이름, 커밋과 주사율을 지정합니다. 실행 묶음마다 새 출력 폴더를 사용합니다.

macOS에서는 주 화면부터 찾아 창과 제목 표시줄이 모두 들어가는 첫 화면을 선택합니다. 갤러리 로그에서 두 실행의 화면, 콘텐츠 크기와 배율이 일치하는지 확인합니다. 가상 화면이 작으면 창이 줄어들면서 휠 이동 거리가 달라질 수 있습니다. 갤러리 전체 예제를 측정할 때도 1120 × 790 창에 같은 검사를 적용합니다.

```sh
onbit-gallery --list-perf results onbit
onbit-gallery --list-perf results cpui
# 한 번만 실행
onbit-gallery --list-perf diagnostics onbit 10000 fast 1
```

요약 CSV마다 `.samples.csv`가 생성됩니다. `window` 행은 GTK 프레임 시계가 보고한 표시 시각 또는 Windows 바탕 화면에서 행이 바뀐 시각입니다. 연속 시각의 차이를 정렬해 백분위에 해당하는 첫 순번의 값을 사용합니다. 한 주기를 넘긴 시간은 가장 가까운 갱신 주기 수로 반올림하고, 놓친 주기를 전체 주기로 나눠 누락률을 계산합니다. 첫 표시 시간의 시작점은 모델 생성 직전입니다. CPU 시간은 프로세스 시계를 사용합니다. 종료 시점에 상주 메모리를 읽으며 Windows에서는 작업 집합을 사용합니다. 마지막 페이지 이동은 한 번만 실행하므로 연속 구간 백분위가 없습니다.

<details>
<summary>화면 관측과 진단 옵션</summary>

Windows에서는 회전하지 않은 SDR 주 화면에서 창을 가리지 않도록 합니다. 관측기는 측정 창만 맨 위 가운데에 놓고 초점을 가져오지 않습니다. 갤러리는 현재 세션의 [DXGI Desktop Duplication](https://learn.microsoft.com/en-us/windows/win32/api/dxgi1_2/ns-dxgi1_2-dxgi_outdupl_frame_info)을 사용합니다. 관측기를 초기화한 뒤 모델을 만들기 전부터 시간을 잽니다. 첫 행 안의 128 × 32픽셀 띠에서 두 색상 표식을 읽고 행 번호가 바뀔 때만 `LastPresentTime`을 기록합니다. 처음 읽은 유효한 행 번호로 첫 표시 시간을 잽니다. 물리 패널의 지연은 측정하지 않으며 이미지는 저장하지 않습니다.

빈 창 비교에는 `onbit-gallery --list-perf diagnostics blank 10000 fast 1`을 사용합니다. Windows에서는 목록을 만들지 않고 같은 경로에서 두 색상만 바꿉니다. 창 크기, 타이머, 모니터와 관측기는 그대로입니다. 입력 수는 표식 갱신 요청 수입니다. 창 생성, 표식 그리기, 데스크톱 합성과 관측 비용이 포함됩니다.

진단할 때만 `ONBIT_LIST_TRACE=1`을 지정합니다. `.samples.csv`에서 `model_ready`, `platform_ready`, `hwnd_ready`, `show_start`, `window_ready`와 첫 `scanline` 시각을 비교합니다. 이동 중에는 `input_start`(이전 행), `draw_start`, `blit_start`(목록), `paint_return`, `wheel_return`(휠), `pump_done`을 시간순으로 확인합니다. `paint_return`은 CPU 그리기에서 반환한 시점입니다. `thumb_move`는 스크롤 막대 위치 알림입니다. `.reads.csv`는 중복과 판독 실패까지 포함해 표시, 획득, 읽기 완료 시각과 누적 프레임 수를 같은 성능 카운터의 마이크로초로 기록합니다.

- 두 라이브러리와 빈 창에 같은 입력 및 읽기 설정을 사용합니다. 요약에는 `vblank_phase_us`와 `readback`이 들어갑니다. 기존 결과와 비교하려면 기본 타이머와 즉시 읽기를 사용합니다.
- `ONBIT_LIST_VBLANK_US=0`은 주 화면의 [수직 귀선](https://learn.microsoft.com/en-us/windows/win32/api/dxgi/nf-dxgi-idxgioutput-waitforvblank) 직후 입력합니다. 양수는 한 주기 미만의 마이크로초 지연입니다. 이동 거리는 계속 경과 시간을 기준으로 정합니다.
- `ONBIT_LIST_PIPELINED=1`은 다음 갱신을 기다리는 동안 GPU가 띠를 복사합니다. 시간이 초과돼도 이전 띠를 읽은 뒤 재사용합니다. 원래 표시 시각과 누적 프레임 수는 유지합니다. 이때 `ONBIT_LIST_EARLY_RELEASE`는 끕니다.
- `ONBIT_LIST_TRACE=1`과 함께 아래 두 옵션 중 하나를 쓸 수 있습니다. `ONBIT_LIST_EARLY_RELEASE=1`은 복사 직후 CPU 읽기를 기다리기 전에 DXGI 프레임을 반환합니다. `released_us`와 `read_done_us`를 비교합니다. `ONBIT_LIST_NO_TRANSITION=1`은 온빛과 빈 창만 열기 전환을 생략하도록 요청합니다. `transition_disabled`를 확인합니다. 일반 측정에서는 둘 다 끕니다.
- `scanline`은 판독한 행과 시각입니다. `accumulated_N`은 여러 갱신을 한꺼번에 읽은 경우입니다. 사이의 화면은 복구할 수 없어 간격이 커질 수 있습니다. 관측 비용은 CPU와 메모리에 포함됩니다. 관측을 끄는 `ONBIT_LIST_NO_CAPTURE=1`은 별도 CPU 진단용입니다.
- 관측 정보가 없으면 `N/A`로 표시합니다. `ONBIT_LIST_DESKTOP_TRACE=1`로 읽은 DWM 시각과 AppKit 디스플레이 링크 시각은 `desktop`으로 기록합니다. 특정 창의 표시를 확인할 수 없으므로 콜백이나 위치 변경 횟수로 표시 횟수를 대신하지 않습니다.
- `position`은 화면 맨 위의 행입니다. 연속 이동은 최소 두 번, 입력 수의 절반 이상 위치가 변해야 합니다. 마지막 페이지 이동은 도착한 위치를 유지해야 합니다. `input_not_verified`를 제외하고 이동 경로를 먼저 비교합니다. 세 플랫폼 모두 `.trace.csv`에 중첩된 구간의 경과 시간을 기록합니다. macOS에서는 `create`가 새 네이티브 뷰 수, `arrange`가 스크롤 계층 갱신, `focus_loop`가 키보드 탐색 순서입니다. `render`, `wheel`과 겹칠 수 있습니다. 진단용 실행과 빈 창은 비교에서 제외합니다.
- 온빛은 플랫폼 휠 처리와 Windows의 마지막 위치 이동 명령을 사용합니다. CPUI는 지정한 속도로 네이티브 휠 이벤트를 받습니다. Windows에서는 마우스 이탈 알림을 무시해 주입한 포인터가 콘텐츠 위에 머뭅니다. 시스템 커서는 움직이지 않습니다. 온빛은 위치와 선택 정보를 가진 한 컨트롤로 행을 노출하고 CPUI는 초점 가능한 제목 버튼과 개별 레이블을 씁니다.
- Linux의 `blank`는 GTK 창에서 두 색상만 바꿉니다. GTK 진단의 `wheel`은 동기 입력 처리 시간이고 `gdk_*`는 횟수입니다. `gdk_presented`는 표시 시각이 있는 완료 표본, `gdk_no_time`은 표시 시각이 없는 완료 표본입니다. 만료되거나 누락된 이력도 확인합니다. 완료된 표시 시각만 프레임 간격으로 계산합니다.
- Linux의 CPUI는 독립된 X11 세션에서 가리지 않은 창에 초점을 맞추고 포인터를 콘텐츠 위에 둔 뒤 `ONBIT_LIST_X11=1`로 켭니다. winit 0.30.13은 X11에서 휠을 누르고 뗄 때 모두 이벤트를 보냅니다. XTEST의 연속 입력을 한 쌍으로 처리하며 각각 40 논리 픽셀입니다. 방향을 바꾸거나 기록을 마치면 누른 버튼을 놓습니다. 높이 48인 행 안에서 최대 32픽셀 더 이동할 수 있어 다음 입력에서 그만큼 빼고 양 끝에서 초기화합니다. 온빛도 같은 X11 화면에서 실행합니다. Wayland는 이 입력 방식을 지원하지 않고 CPUI의 X11 측정은 마지막 페이지 이동을 지원하지 않습니다.

</details>

## 다운로드 크기와 대기 메모리

[온빛 UI 1.0.0 배포 파일](https://github.com/fullstack-hub/onbit-ui/releases/tag/v1.0.0)의 압축 크기와 그 안에 든 실행 파일 크기를 바이트로 표시했습니다. macOS 앱 ZIP에는 아이콘, Developer ID 서명과 공증 티켓이 포함됩니다.

| 다운로드 | 압축 파일 (바이트) | 실행 파일 (바이트) |
| --- | ---: | ---: |
| macOS arm64 앱 ZIP | 3,206,524 | 2,580,688 |
| macOS arm64 포터블 | 1,450,420 | 2,577,328 |
| Windows x64 포터블 | 1,454,782 | 3,068,416 |
| Linux x64 포터블 | 2,086,479 | 4,622,008 |
| Core 소스 코드 | 161,009 | 해당 없음 |

<details>
<summary>이전 버전의 파일 크기와 갤러리 대기 메모리</summary>

[0.1.0 포터블 빌드](https://github.com/fullstack-hub/onbit-ui/actions/runs/52251596945)의 크기입니다.

| 운영체제 | 휴대용 압축 파일 (바이트) | 실행 파일 (바이트) |
| --- | ---: | ---: |
| macOS arm64 | 1,001,385 | 1,891,600 |
| Windows x64 | 934,328 | 2,038,272 |
| Linux x64 | 1,057,338 | 2,386,752 |

macOS 27.2, M5 Max에서 [개발용 갤러리](https://github.com/fullstack-hub/onbit-ui/commit/7bf8d7af0e08332605ebb4fd89c990fea42b7ede)의 Button을 연 다음 Overview로 돌아와 대기했습니다. `footprint -p <pid>`로 1초마다 측정한 물리 메모리 점유량은 10회 모두 39MB였습니다. 실행 중인 갤러리와 예제를 포함한 수치입니다.

</details>

## 세 운영체제의 갤러리

2026년 12월 30일 [같은 버전](https://github.com/fullstack-hub/onbit-ui/commit/62ef1a193e69da20774679a971db037986814a18)에서 예제 84개의 동작 633개를 운영체제별로 실행했습니다. 미리보기 모드는 예제만 표시합니다. 갤러리 모드에는 예제 탐색기, 속성과 코드도 포함됩니다. 각 모드를 한 차례씩 실행하고 동작 전달부터 네이티브 뷰 갱신이 끝날 때까지 측정했습니다.

| 운영체제 | 모드 | p50 (ms) | p95 (ms) | p99 (ms) | 최대 (ms) |
| --- | --- | ---: | ---: | ---: | ---: |
| macOS | 미리보기 | 0.803 | 7.001 | 14.239 | 29.511 |
| macOS | 갤러리 | 2.283 | 6.482 | 10.285 | 20.663 |
| Windows | 미리보기 | 0.255 | 9.772 | 16.065 | 23.725 |
| Windows | 갤러리 | 0.841 | 7.311 | 16.249 | 38.236 |
| Ubuntu | 미리보기 | 0.373 | 5.318 | 11.445 | 20.577 |
| Ubuntu | 갤러리 | 0.972 | 7.250 | 13.436 | 22.069 |

[예제별 요약 504건](benchmarks/catalog-components.csv) · [동작별 기록 3,798건](benchmarks/catalog-actions.csv) · [갤러리 측정 방법](#운영체제별로-같은-동작-실행)

## 갤러리 동작

이전 개발용 빌드에서 `target/release/onbit-gallery --verify-catalog`를 3회 실행했습니다. 각 회차에 당시의 기본 예제 83개와 추가 상호작용 상태 54개가 포함됐습니다. 시작 상태, 컨트롤 순번과 동작으로 4,835개를 [기준 측정](https://github.com/fullstack-hub/onbit-ui/commit/733fccce3885d7881633c37198895aa7c72c44bf) 1회와 대조했습니다.

| 동작 | 회차별 동작 수 | 기준 중앙값 (ms) | 1회 | 2회 | 3회 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 전체 동작 | 4835 | 9.08 | 4.93 | 6.11 | 4.89 |
| 미리보기 동작 | 386 | 2.05 | 1.48 | 1.98 | 1.49 |
| 예제 이동 | 1895 | 11.18 | 5.97 | 7.64 | 5.99 |
| 설정 | 253 | 8.29 | 2.91 | 3.77 | 2.84 |
| 전체 소스 | 137 | 8.07 | 3.56 | 4.55 | 3.53 |
| Disclosure 펼치기 | 1 | 2.56 | 1.76 | 2.77 | 2.03 |
| Disclosure 접기 | 1 | 1.93 | 1.09 | 1.20 | 1.04 |

합성 이벤트를 전달한 뒤 AppKit이 화면을 갱신하고 트랜잭션을 제출하기까지의 경과 시간을 밀리초로 표시합니다. 같은 동작이 여러 분류에 걸칠 수 있습니다. 미리보기 동작에서는 탐색과 갤러리 명령을 제외합니다. 전체 동작의 p95는 기준 25.67ms, 각 회차 21.20 / 26.68 / 21.23ms였습니다.

[예제별 측정값](gallery-timings.csv)은 기본 화면 83개에서 시작하는 동작 2,909개를 묶은 자료입니다. 공통 설정과 탐색도 포함됩니다. 세 회차 모두 83개 화면에서 중앙값이 기준보다 낮았습니다. 개별 동작이나 상위 백분위는 다를 수 있습니다. CSV에는 직전 버전 `64634be`의 세 회차도 있습니다. 두 버전의 화면별 중앙값 세 개를 다시 중앙값으로 비교하면 82개는 감소했고 Marker는 5.01ms에서 5.18ms로 늘었습니다.

### 운영체제별로 같은 동작 실행

개발용 갤러리는 SVG와 PNG를 포함한 현재 예제 84개를 측정할 수 있습니다. 실행마다 새로운 CSV 경로를 지정합니다. 마지막 인수는 기록할 회차 수입니다. 전체를 한 번 미리 실행한 뒤 기록을 시작합니다.

```sh
onbit-gallery --catalog-perf preview.csv preview 5
onbit-gallery --catalog-perf gallery.csv gallery 5
```

두 모드는 같은 창, 미리보기 위치와 [동작 코드](../gallery/src/catalog_perf.rs)를 사용합니다. `preview`는 예제만, `gallery`는 탐색, 설정과 소스까지 표시합니다. 각 예제에서 지원되는 첫 버튼이나 토글을 누르고 초기화합니다. 다른 변형을 살펴보고 설정을 바꾼 뒤 어두운 테마에서 밝은 테마로 돌아옵니다. 같은 예제, 동작, 순번과 단계끼리 비교합니다. 키보드 입력, 끌기와 파일 대화상자는 별도로 확인합니다.

- `dispatch_to_views_ns`는 네이티브 뷰 갱신이 반환될 때까지입니다. 물리 입력, 지연된 그리기와 실제 표시는 제외합니다. 위의 이전 AppKit 표에는 화면 갱신과 제출 시간도 포함됩니다.
- `model_and_layout_ns`는 뷰 트리 구성과 배치에 쓴 시간입니다. `passes`와 `items`에는 스크롤이 요청한 추가 작업도 포함됩니다.
- `process_cpu_with_pump_ns`에는 이벤트를 20ms 더 처리하는 동안의 지연 작업도 포함됩니다. Windows 프로세스 시계의 해상도가 개별 동작을 재기에 낮을 수 있으므로 한 회차 전체를 합산합니다.

## 갤러리 테마와 소스 전환

| 동작 | 표본 수 | 뷰 갱신 중앙값 | 뷰 갱신 p95 | 제출까지 중앙값 | 제출까지 p95 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 밝은 테마 ↔ 어두운 테마 | 200 | 0.98 ms | 1.18 ms | 8.33 ms | 9.27 ms |
| 테마 ↔ 속성 | 200 | 0.95 ms | 1.43 ms | 2.89 ms | 4.99 ms |
| 간격을 둔 테마 전환 | 40 | 1.43 ms | 1.62 ms | 11.00 ms | 12.60 ms |

네이티브 백엔드가 새로 만든 뷰는 테마 전환 200회에서 0개, 소스 탭 전환 200회에서 2,600개였습니다. [측정 출력](benchmark.txt)에 준비 단계, 대기와 입력 측정값이 있습니다.

## 측정 범위

1120 × 790 갤러리를 같은 M5 Max에서 arm64용 Rust 1.100으로 측정했습니다. [릴리스 설정](../Cargo.toml)은 크기를 최적화하고 LTO를 켜며 심볼을 제거합니다. 갤러리에는 예제, 진단 기능과 이미지 디코더가 포함됩니다. 실행 파일 크기에는 시스템 프레임워크, 실행 파일 외부의 서명 데이터와 다운로드 압축 파일이 포함되지 않습니다. Core만 쓰는 앱은 의존성이 다릅니다.

## 측정 재현

[소스를 내려받은 폴더](installation.ko.md#소스에서-빌드)에서 macOS 그래픽 세션으로 실행합니다.

```sh
cargo build --release --locked -p onbit-gallery
wc -c < target/release/onbit-gallery
target/release/onbit-gallery --benchmark
```

`full_rebuild=false` 구간을 읽습니다. 밝은 테마와 어두운 테마, Theme과 Properties 탭을 번갈아 선택합니다. 각 묶음에서 준비 10회와 합성 동작 200회를 실행합니다. 처음 준비 2회는 별도로 기록합니다. `spaced_mode`는 40회 동작을 200ms 간격으로 실행합니다.

- **뷰 갱신**은 앱에 동작을 전달할 때부터 네이티브 뷰 갱신이 반환될 때까지입니다.
- **제출까지**는 합성 이벤트 전달, AppKit 화면 갱신과 Core Animation 트랜잭션 제출을 포함합니다. 물리 입력 지연과 디스플레이 표시는 제외합니다.
- **p95**는 한 묶음 안의 95번째 백분위입니다. 결과는 장치, 테마, 작업과 시스템 부하에 따라 달라집니다.

Win32의 다시 그리기와 GTK의 대기 작업은 끝나는 시점이 달라 같은 작업을 운영체제끼리 비교할 때는 `dispatch_to_views_ns`를 사용합니다. 메모리 측정과 다른 렌더링 경로는 [macOS 테마 전환](composition.ko.md#macos-테마-전환)에서 확인할 수 있습니다.
