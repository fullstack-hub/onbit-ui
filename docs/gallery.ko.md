# 갤러리 사용법

[처음으로](../README.ko.md) · [다운로드와 실행](installation.ko.md#갤러리-실행) · [전체 화면 10장](screenshots.ko.md) · [구성 요소 API](../COMPONENTS.ko.md) · [화면 구성](composition.ko.md) · [English](gallery.md)

## 캐러셀 조작하기

1. **Search library**에 `Carousel`을 입력하고 **Find**를 누릅니다. 왼쪽 검색 결과에서 **Carousel**을 선택합니다.
2. 이미지 아래 화살표로 다음 사진을 봅니다. **Inside arrows**를 켜면 화살표가 사진 안으로 이동합니다. **Hide page**를 켜면 페이지 번호가 사라집니다.
3. **Properties**에서 현재 설정을, **Full source**에서 주변 레이아웃을 확인합니다. **Copy code**를 누르면 필요한 타입을 가져오는 구문과 그리기 함수가 복사됩니다. [첫 앱](installation.ko.md#첫-데스크톱-앱-만들기)에 모델과 이벤트 처리 코드를 연결합니다.
4. **Reset**으로 예제를 초기화합니다. **Overview**로 돌아가 검색어를 지우면 다른 예제를 볼 수 있습니다.

![캐러셀의 사진과 설명, 화살표, 실시간 설정 및 Rust 코드](images/carousel.png)

## 테마 만들기

**Theme builder**에서 기본 팔레트나 예제 이미지를 선택합니다. 직접 PNG나 JPEG를 열거나 기준색을 입력할 수도 있습니다. 밝은 테마와 어두운 테마의 색상과 대비를 비교합니다. **Copy Rust**는 두 테마의 코드를 복사합니다. **Apply**로 갤러리 전체에 적용하면 각 예제의 **Theme** 탭에 현재 팔레트가 표시됩니다.

![밝은 테마와 어두운 테마의 미리보기, 대비 및 색상 단계](images/theme-builder.png)

## 차트 바꿔 보기

**Bar Chart**에서 **Double Y range**를 켭니다. 막대가 나타내는 다섯 값은 그대로 유지됩니다. Rust 코드의 최댓값과 막대 높이를 비교하면 세로축의 범위가 차트에 미치는 영향을 볼 수 있습니다.

![세로축 최댓값 설정과 평일 5일의 막대그래프](images/bar-chart.png)

## SVG와 PNG 및 Rust 구문 강조

**SVG and PNG**를 검색해 두 노을 그림을 비교합니다. **Compact**를 누르면 그림이 작아집니다. **Stretch**를 켜면 그림이 영역을 채우고 **Decorative**를 켜면 스크린 리더가 그림 이름을 읽지 않습니다. [두 형식 불러오기](installation.ko.md#svg와-png-이미지)에서 코드를 확인할 수 있습니다.

**Code Block**에서는 Rust 구문 강조, 줄 번호, 변경 표시를 확인할 수 있습니다. **Properties**, **Full source**, **Theme**에도 같은 구문 강조가 적용됩니다. **Copy code**를 누르면 색상과 줄 번호를 제외한 원문이 복사됩니다.

```rust
use onbit_ui::{Ui, controls::CodeBlock, widgets::Line};

fn example(ui: &mut Ui) {
    CodeBlock::new().rust(true).diff_marks(false).show(
        ui, [0, 0, 400, 48],
        &[(Line::Plain, "let message = \"Hello\"; // greeting")],
    );
}
```

## 예제 소스

미리보기 위에는 운영체제 컨트롤 또는 온빛에서 조합한 구성 요소의 이름이 표시됩니다. Windows의 컨트롤을 보려면 Windows에서 갤러리를 실행합니다.

- [흐름 레이아웃](../gallery/src/layout.rs)
- [버튼, 텍스트, 아이콘과 이미지](../gallery/src/showcase.rs)
- [입력과 선택](../gallery/src/forms.rs)
- [데이터와 탐색](../gallery/src/data.rs)
- [화면 위에 뜨는 영역과 알림](../gallery/src/surfaces.rs)
- [네이티브 뷰에 직접 그리기](../gallery/src/native.rs)

## 동작 검증과 화면 저장

`cargo test --workspace --locked`와 `cargo clippy --workspace --all-targets --locked -- -D warnings`로 확인합니다. Linux에서는 그래픽 환경에서 실행합니다. 네이티브 영역 위의 컨트롤을 확인하는 시험은 화면 밖 GTK 창을 사용하므로 디스플레이가 필요합니다.

갤러리의 `--verify`는 네이티브 이벤트를 보낸 뒤 모델 상태가 예상대로 바뀌는지 확인합니다. 화면 품질, 실제 입력기 조합, 스크린 리더 출력은 운영체제별로 따로 확인합니다.

`ONBIT_SNAPSHOTS`에 빈 디렉터리를 지정하고 개발용 갤러리에 `--snapshots`를 전달하면 밝은 테마와 어두운 테마의 예제 화면이 저장됩니다. macOS와 Linux는 PNG, Windows는 BMP를 사용합니다. 페이지 목록은 표준 출력이나 Windows의 `ONBIT_REPORT` 파일에 기록됩니다. 화면을 저장할 때는 컨트롤을 조작하지 않습니다.
