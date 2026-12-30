# 화면 구성

[처음으로](../README.ko.md) · [구성 요소 API](../COMPONENTS.ko.md) · [네이티브 API](native.ko.md) · [English](composition.md)

## 화면 배치

```rust
use onbit_ui::{Ui, Theme};

fn profile(ui: &mut Ui) {
    ui.flow().w(360).h(170).center().p(16).gap(12).children(|col| {
        col.heading("Profile");
        col.field("Display name", "name");
        col.button("Save").primary().on_click(|s| s.status = "Saved".into());
    });
    ui.apply_theme(Theme::from_seed(0x245DD4, false));
}
```

배치 전에 `Ui::viewport`에 사용할 영역을 지정합니다. 기본값은 800 × 600입니다. 크기와 간격에는 논리 단위를 사용합니다. 가로로 배치한 항목은 공간이 모자라면 다음 줄로 넘어갑니다. 높이 안에 들어가지 않는 컨트롤은 표시되지 않으므로 자식 항목이 들어갈 높이를 확보합니다. 직접 그리는 내용은 레이아웃의 빈자리에 놓거나 그리기 메서드에 사각형을 전달합니다.

여러 요소를 겹쳐서 표시할 때는 `ui.flow().w(400).h(120).center().layers(|ui, area| { ... })`를 사용합니다. `area.rect()`는 안쪽 여백을 뺀 영역입니다. `area.at(x, y, w, h)`는 이 영역의 왼쪽 위를 기준으로 위치와 크기를 정합니다. 순서대로 놓을 때는 `row`와 `col`을 사용합니다.

`Application`을 구현하고 모델을 `onbit_ui::run`에 전달합니다. 모델은 `value`로 입력란의 내용을 제공하고 `edit`에서 변경 사항을 저장합니다. `dispatch`에서 `action.run(&mut self.state)`를 호출하거나 메시지 타입에 따라 동작을 처리합니다. `render`에서 현재 상태를 그립니다. 같은 입력란에는 매번 같은 ID를 부여해야 운영체제 컨트롤을 재사용할 수 있습니다.

각 `render`의 마지막에 테마를 한 번 적용합니다. `Theme::from_seed(rgb, dark)`는 Material 3 Tonal Spot 색상 조합을 만듭니다. 밝은 테마와 어두운 테마는 HCT 색상표를 공유합니다.

- `seed()`는 처음 지정한 색을, `tones(TonalFamily::Primary)`는 기본색의 명도별 색을 반환합니다.
- `pair(Fill::Blue)`는 기본 배경색과 전경색을 반환합니다. `primary()`와 `secondary()`는 각 역할에 실제 적용된 색을 반환합니다.
- `Theme::Dark.with_colors(first, second)`로 보조색의 기준을 바꿉니다. 강한 강조색이 창, 막대, 메뉴에 스며들면 `.neutral(rgb)`로 중립색의 색조를 정합니다. 직접 지정한 RGB 값은 그대로 유지됩니다. 네이티브 컨트롤의 초점과 선택 영역에는 시스템 색을 쓸 수 있습니다.

## 구성 요소 설정

[갤러리 예제 84개의 API](../COMPONENTS.ko.md)에서 공개 빌더와 옵션을 찾을 수 있습니다. 각 예제의 코드 탭 옆에서 모양 프리셋과 별개로 속성을 바꿀 수 있습니다. **Properties**는 선택한 값을, **Full source**는 주변 레이아웃을 포함한 코드를 보여 줍니다. **Reset**으로 처음 상태를 복원합니다. 입력란 제목을 생략하거나 행 여백을 바꾸는 옵션은 기존 구성 요소를 조합해 구현합니다.

```rust
use onbit_ui::{Action, Carousel, Ui, widgets::CarouselSlide};

fn photos(ui: &mut Ui, slides: &[CarouselSlide<'_>], index: usize,
          previous: Action, next: Action) {
    Carousel::new()
        .arrows_inside(true)
        .show_page(false)
        .show_caption(true)
        .slide_ms(280)
        .autoplay_ms(3500)
        .show(ui, [0, 0, 404, 240], slides, index, previous, next);
}
```

슬라이드 이동 시간은 기본 280ms입니다. 0으로 설정하거나 운영체제에서 동작 줄이기를 켜면 즉시 바뀝니다. 자동 재생은 다음 화살표와 같은 동작을 사용합니다. 기본값은 꺼짐(`0`)입니다. 슬라이드가 바뀌면 대기 시간을 다시 세고 캐러셀이 화면 구성에서 사라지면 멈춥니다. 데스크톱에서는 100ms마다 경과 시간을 확인합니다. 갤러리에서는 1~60초를 초 단위로 지정합니다. 앱은 밀리초 단위로 지정할 수 있으며 재생을 멈추는 방법을 제공해야 합니다.

`number_input_by`, `stepper_by`, `time_picker_by`로 증감 단위를 정합니다. `count_badge`는 표시할 숫자의 상한을, `avatar_rounded`는 모서리 반경을, 버튼의 `.h(...)`는 배치 높이를 정합니다.

## 구성 요소 모양

미리보기 머리글에 운영체제 컨트롤이나 온빛 UI의 구현 방식이 표시됩니다. **Calendar**는 플랫폼에 따라 NSDatePicker, SysMonthCal32, GtkCalendar를 사용합니다. **Dialog**는 `services::confirm`으로 시스템 확인 창을 엽니다. Windows에서는 확인과 취소 버튼이 표시됩니다. **Sheet**와 **Popover**는 미리보기 안에서 열립니다. 갤러리에는 레이아웃, 그래픽, 운영체제 서비스 예제도 포함됩니다.

레이아웃 버튼에는 `.outline()`, `.soft()`, `.primary()`, `.plain()`을 사용합니다. `ui.variant(Variant::Outline, |ui| { /* 컨트롤 배치 */ })` 안에서 토큰, 선택한 탐색 항목과 배경의 모양을 함께 바꿀 수 있습니다. **Rating**은 선택한 별을 채워 표시합니다. 윤곽선만 보이려면 `rating_with_style`에 `forms::RatingStyle::Outline`을 전달합니다. 모양을 바꿔도 동작 ID는 유지됩니다.

날짜는 시스템 달력(`ui.calendar`)과 온빛 UI의 월별 격자(`ui.month_grid`) 중 하나로 표시할 수 있습니다. 둘 다 그레고리력 날짜를 사용합니다. 탐색 중에 날짜 선택이 바뀌지 않도록 표시할 달과 선택한 날짜를 따로 보관합니다. 두 컨트롤 모두 일정에 접근하지 않으며 달력 권한도 필요하지 않습니다.

### macOS 테마 전환

민감한 정보가 없고 테마를 자주 바꾸는 화면은 `Application::appearance_cache_key`에서 일정한 화면 ID를 반환할 수 있습니다. AppKit은 다른 테마의 뷰 계층을 하나까지 보관하고 모양을 고정한 뒤 다시 쓸 때 변경분을 반영합니다. 화면 ID가 바뀌면 해제합니다. 초점이 있는 컨트롤, 보안 입력란, 여러 줄 편집기는 그 자리에서 갱신합니다. 다른 테마의 계층은 처음 전환할 때 만듭니다.

갤러리는 `Application::system_window_appearance`를 사용합니다. 제목 표시줄은 macOS 설정을 따르고 콘텐츠는 선택한 테마로 표시합니다. `--benchmark`는 한 화면에서 네 경로를 순서를 바꿔 가며 실행합니다. `legacy`와 `window_cache`는 창 장식도 전환합니다. `before`와 `after`는 시스템 창 장식을 유지합니다. 각 쌍에서 첫 경로는 보관 기능을 끄고 두 번째는 켭니다. 각 구간에서 준비 동작 10회, 연속 동작 200회, 간격을 둔 동작 10회를 실행합니다. 원본 열은 구간, 경로, 실행 간격, 순번, 동작 시간, `displayIfNeeded`, `CATransaction.flush`, 전체 시간 순입니다. 시간 단위는 밀리초입니다. 측정은 제출 시점까지이며 WindowServer 표시 시간과 물리 입력 지연은 제외합니다.

기본 갤러리는 현재 계층을 갱신합니다. 두 번째 테마 계층은 진단용 비교에서만 켭니다. macOS에서 개발용 갤러리를 `--benchmark`로 실행하고 별도 프로세스에서 `ONBIT_THEME_PROBE=single`과 `ONBIT_THEME_PROBE=dual`을 번갈아 먼저 실행합니다. 이 비교는 준비 전환을 건너뜁니다. 각 메모리 행은 TASK_VM_INFO의 물리 메모리 점유량, 상주 메모리, 프로세스 최대 점유량을 바이트로 기록합니다. 처음 밝은 화면, 어두운 화면 첫 제출, 안정된 어두운 화면, 밝은 화면 복귀, 추가 전환 20회 순으로 측정합니다. 동작, 표시, 트랜잭션, 전체 시간은 밀리초입니다. 첫 두 전환은 연속 전환과 분리합니다. 프로세스마다 자신의 시작값과 비교합니다.

테마를 자주 미리 보는 화면은 `prepare_theme_buttons`를 쓸 수 있습니다. 2초 안에 두 번째 전환이 발생하면 80ms 뒤에 AppKit이 다른 모양의 네이티브 버튼을 최대 40개 준비합니다. 한 번만 바꾸면 준비하지 않습니다. 2초간 추가 변경이 없고 메인 실행 루프가 비면 해제합니다. 다른 앱에서는 기본으로 꺼져 있습니다. 갤러리는 루트 하나와 편집기 한 묶음을 유지합니다. 이름이 있고 구성이 일정한 버튼만 재사용합니다. 버튼에 초점이 생기거나 배치가 바뀌거나 스타일이 맞지 않으면 보관한 버튼을 버립니다.

`ONBIT_THEME_PROBE=buttons`의 준비 행에서 버튼 수, 준비 시간, 안정화 전 점유량과 RSS를 확인합니다. `ONBIT_THEME_LONG=1`은 전환 1,000회, 네이티브 `performClick` 100회, 5초 대기를 실행합니다. 표식 1105 다음에 두 번 클릭하고 1107에서 대기 표본을 다시 수집합니다.

민감한 정보가 없는 미리보기의 `share_theme_decorations`는 바뀌지 않는 뒤쪽 레이블과 패널을 그대로 둡니다. 갤러리는 정적인 상세 화면에만 이 기능을 켭니다. 모델이 정확히 일치하고 컨트롤에 초점이 없을 때 교체할 수 있습니다. 모델이 `alternate_preview`를 제공하고 새로 연 상세 화면의 입력란이 비어 있으면 80ms 뒤에 메인 실행 루프에서 바뀔 컨트롤을 준비할 수 있습니다. 첫 전환을 앞당기는 대신 시작 직후의 메모리 사용과 준비 작업이 늘어납니다. 일찍 클릭하거나 준비한 항목이 사라진 뒤 전환하면 현재 컨트롤을 갱신합니다. 창 전체의 모양을 바꾸면 이 경로를 건너뜁니다. 2초간 전환이 없으면 준비한 항목을 해제합니다. `ONBIT_THEME_PROBE=shared`는 공유한 장식 수와 지연된 준비 시간을 기록합니다. `buttons`와 `dual`은 비교용 설정입니다.
