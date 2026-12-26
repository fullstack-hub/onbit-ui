# Onbit UI

A Rust UI library for desktop applications. One application model targets AppKit,
Win32 and GTK. Onbit uses native controls for text editing, calendars and trees.
Other components, including cards, charts and navigation, compose controls and
drawing primitives. There is no embedded browser.

**Development preview.** The public API is evolving. The examples in
[the gallery](gallery/src/main.rs) are part of the workspace, not a runtime dependency.

## Component options

[Browse the 82 component APIs](COMPONENTS.md) for the public builders and their options.
Each of the 82 details has controls beside the source tabs. Change them independently
of the appearance presets. Properties shows the selected values, Full source includes
the surrounding layout, and Reset restores the example. Some options compose existing
primitives, such as omitting a field heading or changing the row padding.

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

Slide duration defaults to 280 ms. Set it to zero for instant changes. System reduced motion also disables sliding.
Automatic playback uses the same next action as the arrow. It defaults to off
(`0`), restarts its interval after a slide change, and stops when the carousel
leaves the rendered view. Desktop hosts sample elapsed time every 100 ms.
The gallery exposes 1–60 seconds in one-second increments. Applications can
supply milliseconds directly and should provide a way to stop playback.

Use `number_input_by`, `stepper_by` and `time_picker_by` for custom increments,
`count_badge` for a numeric cap, `avatar_rounded` for a corner radius, and
`.h(...)` on a button for its layout height.

## Compose a view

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

Set `Ui::viewport` to the available rectangle before layout (the default is
800 × 600). Dimensions and spacing are logical units. Rows wrap. Reserve enough
height for children, as flow omits controls that cannot fit. For custom drawing,
use a layout slot or pass a rectangle directly to the lower-level methods.

For overlapping elements, use `ui.flow().w(400).h(120).center().layers(|ui, area| { ... })`.
`area.rect()` spans the padded content and `area.at(x, y, w, h)` places a part
relative to it. Use `row` and `col` for controls that should flow.

Implement `Application` and pass the model to `onbit_ui::run`. The model
provides input contents through `value`, stores edits in `edit` and handles
actions in `dispatch` by calling `action.run(&mut self.state)` or matching a typed message. Render the current state in `render`. Keep field IDs
stable between renders so the backend can reuse controls. Apply a theme once
at the end of each render. Use `Theme::from_seed(rgb, dark)` to generate a Material 3 Tonal Spot scheme.
The light and dark appearances share HCT palettes. Call `seed()` for the input,
`tones(TonalFamily::Primary)` for the ramp and `pair(Fill::Blue)` for the
primary background and foreground. `primary()` and `secondary()` return
resolved role colors. Use `Theme::Dark.with_colors(first, second)` to
override the secondary seed. Add `.neutral(rgb)` when a vivid accent tints
windows, bars and menus: their neutral colors then take the hue of `rgb`. Explicit RGB colors stay fixed. Native controls
may retain system colors for focus and selection.

## Gallery

Open Theme builder to compare both appearances, select a palette, choose a sample, open a PNG or JPEG, or edit the seed. Copy Rust exports both schemes. Use `Theme::from_seed(0x6750A4, false).contrast(Contrast::High)` to derive a scheme from one color.

Open Overview to browse examples. Search by name, then select a title to see its
interactive preview and the Rust function used to render it. Use the Theme tab
for the current palette. Copy code copies a rendering function with imports,
not the entire application or its event handlers. The gallery shows the current
host backend. It does not emulate another desktop.

- [Flow layouts](gallery/src/layout.rs)
- [Buttons, text, icons and media](gallery/src/showcase.rs)
- [Fields and selection](gallery/src/forms.rs)
- [Data and navigation](gallery/src/data.rs)
- [Surfaces and feedback](gallery/src/surfaces.rs)
- [Application drawing in a native view](gallery/src/native.rs)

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

When embedding Onbit in another Windows MSVC workspace, enable version 6 of
Microsoft.Windows.Common-Controls in the executable manifest. The gallery uses
[workspace linker settings](.cargo/config.toml) for this dependency. Cargo
does not propagate a dependency's workspace configuration to consumer apps.

In gallery `--benchmark`, compare `full_rebuild=false` and the same workload.
Only `dispatch_to_views` shares boundaries across platforms (application dispatch
through the return of native view updates). The other intervals cover synthetic
event delivery up to flush, backend-specific flush work and their combined time.
AppKit display and Core Animation submission, Windows redraw and GTK pending
work have different semantics. None measures screen presentation. Mode alternates
200 times after ten warmups. Spaced mode waits 200 ms outside each of 40 samples.

## Component appearance

The preview header identifies the OS control or Onbit composition. For example,
Calendar uses NSDatePicker, SysMonthCal32 or GtkCalendar. Dialog opens the OS
confirmation prompt via `services::confirm` (Windows uses OK and Cancel).
Inline surfaces such as Sheet and Popover stay inside the preview. The gallery
entry count includes layouts, graphics and service examples.

Use `.outline()`, `.soft()`, `.primary()` or `.plain()` on a layout button.
Scope token, selected navigation and surface styles with
`ui.variant(Variant::Outline, |ui| { /* render controls */ })`.
Rating defaults to filled selected stars. Use `rating_with_style` with
`forms::RatingStyle::Outline` for outlines. Appearance does not change action IDs.

Calendar offers a system picker (`ui.calendar`) and a separate Onbit month
grid (`ui.month_grid`). Both consume the same Gregorian date. Keep the displayed
month separate from the selected date so navigating does not commit a value.
Neither control accesses events or requires calendar permissions.

### macOS appearance transitions

Implement `Application::appearance_cache_key` for non-sensitive screens that
frequently switch themes. Return a stable screen ID. AppKit keeps at most one
alternate hierarchy, pins its appearance and reconciles it on reuse. Changing
screen IDs releases it. Focused controls, secure fields and multiline editors
use in-place updates. The first switch constructs the alternate hierarchy.

The gallery opts into `Application::system_window_appearance` so the native
title bar follows macOS while the content previews the selected theme.
`--benchmark` uses four balanced orders of four paths on the same screen.
`legacy` and `window_cache` toggle window chrome, `before` and `after` keep
system chrome. Each pair disables then enables retention respectively.
Each block warms ten times before 200 rapid
and ten spaced actions. Raw sample columns are block, arm, cadence, index,
action, displayIfNeeded, CATransaction.flush and total milliseconds. These
measure submission, excluding WindowServer presentation and physical input.

The gallery normally reconciles the current hierarchy in place. Only the
diagnostic comparison enables a second appearance tree. On macOS, launch
the development gallery with `--benchmark` and `ONBIT_THEME_PROBE=single`
or `ONBIT_THEME_PROBE=dual` in separate processes. Use balanced launch order.
This skips all warm-up transitions. Each memory row reports TASK_VM_INFO
physical footprint, resident size and lifetime peak footprint in bytes.
The stages are initial light, first dark submission, settled dark, return
to light and another 20 toggles. Times report action, display, transaction
and total in milliseconds. The first two toggles are separate from the
rapid repeat series. Compare each process to its own initial reading.

For galleries that frequently preview themes, `prepare_theme_buttons` permits
AppKit to prepare at most 40 alternate native buttons 80 ms after a second
change within two seconds. A single change schedules no work. They are released after two
seconds without a change when the main run loop is available.
This is disabled by default for other applications. The normal gallery keeps
one root and one set of editors. Only stable, labeled buttons are eligible.
A focused button, changed layout or incompatible style invalidates the pool.
Use `ONBIT_THEME_PROBE=buttons` to measure this path. The prepare row includes
the button count, preparation time and footprint/RSS before settling.
Set `ONBIT_THEME_LONG=1` for 1,000 transitions, 100 native performClick actions
and five seconds of idle time (marker 1105, then two clicks and another idle sample at 1107).

For non-sensitive previews, `share_theme_decorations` lets AppKit keep
unchanged trailing labels and panels attached across appearance switches.
The gallery enables this only on static details. An exact model match and
unfocused controls are required for a swap. When the model supplies an `alternate_preview`, a newly opened detail with
empty fields may prepare the changing controls on the main run loop after
80 ms. This trades temporary startup memory and preparation work for a
faster first switch. An early click or a switch after eviction updates
the live controls in place. Window-wide appearance changes skip this path.
The counterpart expires after
two seconds without a switch. `ONBIT_THEME_PROBE=shared` reports the number
of shared decorations and the deferred preparation time in the prepare row.
The buttons and dual modes are comparison paths, not the gallery default.

## 앱 벡터 아이콘

`controls::Symbol`과 `Ui::icon`은 내장 `Icon` 대신 앱이 상수로 넣은 `VectorIcon`도 받습니다. 버튼, 메뉴 항목, 행처럼 `Icon` 항목을 겹쳐 놓는 자리에서 그대로 씁니다. OS의 팝업 메뉴와 창 메뉴 항목에는 기존과 같이 아이콘이 없습니다.

```rust
const COMPUTER: VectorIcon = VectorIcon {
    view_box: [0.0, 0.0, 24.0, 24.0],
    paths: &[
        VectorPath::stroke(
            "M5 4h14a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z",
            1.9,
            LineCap::Butt,
            LineJoin::Miter,
        ),
        VectorPath::stroke("M8 21h8M12 17v4", 1.9, LineCap::Round, LineJoin::Miter),
    ],
};
ui.icon([0, 0, 24, 24], COMPUTER, Style::Accent);
```

- 데이터는 `view_box`, 경로 `d` 문자열(M L H V C S Q T A Z, 절대·상대), 칠 방식(`fill`, `even_odd`, `stroke`와 선 굵기, 끝 모양, 꺾임 모양)입니다. SVG 문서, `rect`·`circle` 요소, `transform`, 그라데이션, 점선은 읽지 않으므로 경로로 바꿔 넣습니다.
- 한 아이콘은 `style`의 색 하나로 칠합니다. 여러 색은 아이콘 항목을 겹쳐 놓습니다.
- 라이브러리가 화면 배율에 맞는 픽셀로 그리며 테마 색을 따릅니다. 비율을 유지해 가운데에 놓습니다.
- 잘못된 데이터(크기가 없는 `view_box`, 빈 경로, 0 이하 선 굵기, 읽을 수 없는 `d`, 절댓값 1,000,000 초과 숫자)가 있으면 아이콘 전체를 그리지 않고 항목 자리만 남습니다. `VectorIcon::validate`가 위치와 함께 `VectorError`를 돌려주므로 앱의 시험에서 확인합니다.

## 불확정 진행 막대

진행률을 모를 때는 `controls::Progress::indeterminate(true)` 또는 `Ui::indeterminate_progress`를 씁니다. NSProgressIndicator, `PBS_MARQUEE`, `gtk_progress_bar_pulse`를 사용합니다. 창이 보이고 동작 줄이기가 꺼져 있을 때만 움직이며, 그 밖에는 멈춘 막대로 남고 타이머가 없습니다. Linux는 창마다 100ms 타이머 하나를 해당 항목이 있을 때만 둡니다. Windows의 marquee에는 아래 Common Controls 6 manifest가 필요합니다.

## 항목 불투명도

`ui.opacity(0.4, |ui| ...)`는 그 안에서 추가한 항목에 0~1의 불투명도를 적용합니다. 중첩하면 곱합니다. 빌더에서는 `Control::opacity`, 버튼 빌더에서는 `.opacity`를 씁니다. 묶음 전체가 아니라 항목마다 따로 합성하므로 겹친 항목은 서로 비칩니다. 입력 처리와 접근성 정보는 바뀌지 않습니다.

| 항목 | macOS | Windows | Linux |
|---|---|---|---|
| 글자, 상자, 아이콘, 그림, 버튼, 체크, 라디오, 스위치, 슬라이더 | 적용 | 그릴 때 합성 | 적용 |
| 입력란, 여러 줄 입력, 트리, 달력, 진행 막대 | 적용 | manifest에 Windows 8 이상 `supportedOS`가 있어야 적용, 없으면 불투명 | 적용 |
| 앱이 직접 그리는 영역(`native_surface`) | 영역에 그리는 방식에 따라 다름 | 지원하지 않음 | 지원하지 않음 |

## 입력하는 동안 알리기

입력란은 확정할 때 `Application::edit`를 부릅니다. 검색칸이나 찾기처럼 글이 바뀔 때마다 필요한 입력란은 렌더마다 지정합니다. 지정하지 않은 입력란의 동작은 그대로입니다.

```rust
use onbit_ui::{Ui, forms::TextArea};

fn search(ui: &mut Ui) {
    ui.column([0, 0, 320, 240]).children(|col| {
        col.field("Search", "query").edit_while_typing();
        col.field("Code", "code").secret().edit_while_typing();
        TextArea::new("Notes", "notes").size(320, 120).edit_while_typing(true).show(col);
    });
}
```

`ui.field`, `ui.text_area`처럼 직접 배치한 입력란은 `ui.edit_while_typing("notes")`로 지정합니다.

- 입력기가 조합 중인 글자는 알리지 않고, 확정된 글만 알립니다. 조합이 이어지면 확정된 음절까지 알립니다.
- `edit`에 받은 값을 그대로 그리면 커서, 선택, 실행 취소 기록이 유지됩니다.
- 다른 값(대문자 변환, 길이 제한 등)을 그리면 그 값이 보입니다. 커서는 뒤의 글이 같으면 뒤에서, 아니면 앞에서 같은 위치에 둡니다. 값을 바꾸면 그 앞의 실행 취소 기록은 쓸 수 없습니다.
- `edit`에서 `take_focus_request`로 다음 칸에 초점을 옮길 수 있습니다.
- macOS는 `edit`를 입력 처리 안에서 바로 부르고, Windows와 Linux는 메시지 루프의 다음 차례에 부릅니다. Linux는 그 사이의 변경을 한 번으로 모읍니다.

## 입력란의 키와 초점

찾기 칸, 이름 바꾸기 칸, 명령 팔레트처럼 입력란의 키와 초점을 앱이 다루려면 렌더마다 지정합니다. 지정하지 않은 입력란의 동작은 그대로입니다.

```rust
use onbit_ui::{Application, FieldKey, FieldKeyPress, Ui};

fn render(ui: &mut Ui) {
    ui.column([0, 0, 320, 40]).children(|col| {
        col.field("Find", "find").edit_while_typing().field_events();
    });
    ui.native_surface([0, 40, 320, 200], "terminal");
    ui.focusable_surface("terminal");
}

// Application 구현
fn field_key(&mut self, field: &str, press: FieldKeyPress) -> bool {
    match (field, press.key) {
        ("find", FieldKey::Escape) => self.close_find(),
        ("find", FieldKey::Enter) => self.find(press.modifiers.shift),
        _ => return false,
    }
    true
}

fn field_focus_changed(&mut self, field: &str, focused: bool) {
    if field == "rename" && !focused {
        self.commit_rename();
    }
}
```

여러 줄 입력란은 `ui.field_events("notes")` 또는 `TextArea::field_events(true)`, 영역은 `controls::NativeSurface`의 `.focusable(true)`로도 지정합니다. 갤러리의 Form 항목에서 Keys and focus를 켜면 볼 수 있습니다.

- 받는 키는 Esc, Enter(숫자 패드 포함), 위아래 화살표, 빈 칸에서 누른 Backspace(Mac의 Delete)이며 눌린 보조 키를 함께 알립니다. 글이 있는 칸의 Backspace는 알리지 않습니다. 키를 누르고 있으면 칸이 빈 뒤의 반복 입력부터 `FieldKey::Backspace`를 알립니다. `true`를 반환하면 키를 쓰고 다시 그립니다. `false`면 입력란의 원래 동작을 합니다.
- `field_key`와 `field_focus_changed`를 부르기 전에 입력란의 글이 `edit`로 전달됩니다.
- 입력기가 조합 중이면 입력기가 먼저 처리하고, 입력기가 가져간 키는 알리지 않습니다. 한글처럼 확정한 뒤 키를 넘기는 입력기에서는 확정된 글과 함께 키를 알립니다.
- 초점은 창 안에서 옮겨질 때만 알립니다. 창이 비활성화되는 것은 알리지 않습니다. 화면에서 빠진 입력란은 초점을 잃었다고 알리지 않으므로, Esc로 이름 바꾸기를 취소하며 칸을 없애면 확정 처리가 불리지 않습니다.
- 초점을 받는 영역을 누르면 입력란의 초점이 영역으로 옮겨집니다. `FocusRequest::new("terminal")`도 같습니다. 그 뒤의 키와 조합 글자는 창 이벤트로 받으므로 `observes_window_events`를 켭니다. 영역 위에 그린 컨트롤과 패널을 누르면 옮기지 않습니다.

| 항목 | macOS | Windows | Linux |
|---|---|---|---|
| 키 | 텍스트 시스템이 입력기 처리 뒤 넘기는 명령 | `WM_KEYDOWN`. 입력기가 처리하는 키는 `VK_PROCESSKEY` | 입력란의 `key-press-event`에서 IM 필터 다음 |
| 영역의 초점 | 창이 first responder | 최상위 `HWND`에 초점 | 창에 초점 위젯 없음 |
| 한계 | Command나 Control을 함께 눌러 텍스트 시스템이 명령으로 넘기지 않는 조합은 알리지 않음 | Alt 조합(`WM_SYSKEYDOWN`)은 알리지 않음 | 비동기 입력기는 키를 다시 보낸 뒤에 알림 |

## 눌린 키 그대로 받기

게임, 캔버스, 원격 화면처럼 눌린 키가 필요한 화면은 렌더마다 `ui.raw_keyboard()`를 지정합니다. 창 이벤트를 받아야 하므로 `observes_window_events`를 켭니다. 지정하지 않으면 동작은 그대로입니다.

```rust
use onbit_ui::Ui;

fn render(ui: &mut Ui) {
    ui.native_surface([0, 0, 640, 360], "game");
    ui.focusable_surface("game");
    ui.raw_keyboard();
    ui.field([0, 360, 640, 32], "Chat", "chat", false);
}
```

- 네이티브 입력란과 여러 줄 입력란에 초점이 없으면 시스템 입력기를 거치지 않습니다. 누른 키는 `WindowEvent::Key`로 오고 `ImePreedit`, `ImeCommit`은 보내지 않습니다. 켜지는 순간 조합 중이던 글은 버리고 빈 `ImePreedit`를 한 번 보냅니다.
- 입력란에 초점을 옮기면 입력란의 입력기로 조합하고, 돌아오면 다시 꺼집니다. 창이 뒤로 갔다 와도 유지됩니다.
- Linux는 창의 GTK 입력기 연결을 끊고 키를 입력기에 넘기지 않습니다. Windows는 창과 버튼 같은 컨트롤의 입력기 연결을 끊으며 한/영, 한자 키는 `Lang1`, `Lang2`로 옵니다. macOS는 입력기에 키를 넘기지 않습니다.
- `code`는 물리 키입니다. 한글 입력 소스에서 `key_value`는 영문 배열의 글자를 줍니다.
- macOS는 단축키를 창보다 메뉴 막대에 먼저 줍니다. Cmd+Q, Cmd+C도 창에서 받으려면 `takes_keys_before_menus()`에서 `true`를 반환합니다. 키마다 묻고, `window_event`가 `false`를 반환한 키는 메뉴로 갑니다. Cmd를 누른 채 뗀 키는 macOS가 알려 주지 않으므로 Cmd를 놓을 때 뗀 것으로 알립니다. 입력란에 초점이 있을 때와 메뉴를 마우스로 고를 때는 그대로입니다. Windows와 Linux에서는 호출하지 않습니다.
- 갤러리의 Custom Text Input 항목에서 Raw keyboard를 켜고 편집 창을 열면 볼 수 있습니다.

## 네이티브 창 이벤트

`window_ready`는 각 창에 다시 그리기 핸들을 전달합니다. `Application::observes_window_events()`를 켜면 `window_event`에서 창·입력 이벤트를 처리할 수 있습니다.

- `Resized`의 크기와 포인터 좌표는 좌측 상단 기준 논리 단위입니다. 물리 픽셀 수는 `scale`을 곱해 계산합니다.
- Windows에서 버튼을 누른 채 버튼 밖으로 나가면 누른 위치의 `Down`부터 `Move`, `Up`이 오고 그 버튼은 눌리지 않습니다. 버튼 안에서 누르고 떼면 버튼만 눌립니다.
- `Key`의 `code`는 자판 배열과 관계없는 브라우저 물리 키 이름입니다. 키나 포인터 이벤트를 소비하려면 `true`를 반환합니다. 입력이 소비되면 운영체제의 기본 처리를 건너뜁니다.
- `ImePreedit`은 입력 중인 조합 문자열이고 `ImeCommit`은 확정 문자열입니다. 네이티브 편집 컨트롤에 포커스가 있으면 해당 컨트롤의 입력 처리를 사용합니다.
- `Focused(false)`, `CancelInput`, `Closed`에서 앱이 보유한 원격 입력 상태를 정리할 수 있습니다.
- 디코더 스레드가 최신 프레임을 공유 슬롯에 넣고 `RedrawHandle::request()`를 호출하면 창 스레드가 `Redraw`를 전달한 뒤 다시 그립니다. 이미 대기 중인 요청은 하나로 합치고, 닫힌 창의 요청은 무시합니다.
- 기존 창을 복원하고 포커스를 요청하려면 활성화 상태를 기록한 뒤 `RedrawHandle::request()`를 호출합니다. 창 스레드의 `take_activation_request()`는 대기 중인 요청을 한 번 비우고 `true`를 반환합니다. 최종 포커스는 운영체제가 결정합니다.
- Linux에서 다시 실행한 앱의 창을 앞으로 올리려면 새 프로세스가 받은 `XDG_ACTIVATION_TOKEN`(X11은 `DESKTOP_STARTUP_ID`)을 실행 중인 앱에 전달하고 `take_activation_token()`에서 반환합니다. 토큰이 없으면 데스크톱이 창을 올리지 않고 알림만 표시할 수 있습니다.
- macOS의 종료 메뉴, 로그아웃, 시스템 종료는 `defer_quit()`에서 미룰 수 있습니다. 반환한 시간 안에 `take_window_close_request()`로 루트 창을 닫으면 바로 종료하고, 닫지 않으면 그 시간이 지난 뒤 종료합니다. 기본값 `None`은 바로 종료합니다. Windows와 Linux에서는 호출하지 않습니다.
- macOS에서 앱 번들에 등록한 URL을 열면 창 스레드의 `open_url(&str)`에 전달됩니다. 같은 다시 그리기 과정에서 대기 중인 활성화 요청도 처리합니다.
- `Raster::from_rgba`는 최대 8192 × 4320의 픽셀 수를 허용합니다. 디코더가 만든 버퍼를 복사 없이 소유하며, 파일 디코더의 입력 한도는 그대로 적용합니다.

### 여러 창

- `take_new_window()`에서 `Box<dyn Application>`을 반환하면 같은 이벤트 루프에 별도의 네이티브 창을 엽니다. 모델은 창 스레드에서 생성하며 다시 그리기 한 번에 `None`을 반환할 때까지 창 생성 요청을 꺼냅니다.
- 다른 스레드에서 열기나 닫기를 요청하려면 해당 창의 모델이 읽을 공유 상태에 기록한 뒤 그 창의 `RedrawHandle::request()`를 호출합니다. 시작할 때 숨긴 기본 창도 이 방식으로 보조 창을 열 수 있습니다.
- `take_window_close_request()`가 `true`를 반환하면 그 창이 닫히고 모델이 해제됩니다. `hide_on_close()`는 사용자가 닫기 버튼을 누를 때 적용합니다. 기본 창을 닫으면 앱이 종료되고, 보조 창을 닫으면 나머지 창은 계속 열려 있습니다.
- 트레이 패널이 없는 Linux에서도 닫기 버튼으로 숨기려면 `hide_on_close()`나 `defer_window_close()`를 사용합니다. 두 설정은 `tray_config()`의 닫기 처리보다 우선합니다. 이때 창을 다시 여는 방법은 앱이 제공해야 합니다.
- 저장을 마칠 때까지 창을 유지하려면 `observes_window_events()`와 `defer_window_close()`에서 `true`를 반환합니다. 다음 화면 갱신 전까지 모인 닫기 요청은 `window_close_requested()`에 한 번 전달됩니다. 처리가 끝나면 `take_window_close_request()`로 닫거나 `take_window_visibility_request()`로 숨깁니다. 요청을 취소하면 창이 그대로 남습니다. 이 설정은 시작할 때 한 번 읽고 `hide_on_close()`보다 우선합니다. 팝업에는 적용하지 않습니다.
- 트레이와 macOS의 URL 열기 및 앱 다시 열기 요청은 기본 창 모델이 처리합니다.
- 실행 중 언어를 바꾸는 앱은 `tray_menu_labels()`에서 열기와 종료 문구를 이 순서로 반환합니다. 메뉴를 열 때마다 현재 문구를 읽습니다. `None`이면 처음에 `tray_config()`에서 지정한 문구를 씁니다.

### 앱이 직접 그리는 영역

영상이나 게임 화면처럼 앱이 직접 그리는 내용은 `Ui::native_surface(rect, "이름")` 또는 `controls::NativeSurface`로 자리를 지정합니다. 그 자리에 macOS `NSView`, Windows 자식 `HWND`, Linux `GtkDrawingArea`가 생기고 `Application::native_surface(name, handle, event)`에 핸들이 전달됩니다. 창 이벤트를 켜지 않은 앱에서도 동작합니다.

```rust
fn render(&self) -> Ui {
    let mut ui = Ui::default();
    ui.native_surface([0, 0, 960, 540], "screen");
    ui.button([16, 16, 88, 32], "Close", Action::status("Closed"), Button::Normal);
    ui
}

fn native_surface(&mut self, _name: &str, handle: NativeHandle, event: SurfaceEvent) {
    match event {
        SurfaceEvent::Created => self.renderer.attach(handle),
        SurfaceEvent::Resized { width, height, scale } => self.renderer.resize(width, height, scale),
        SurfaceEvent::Visible(visible) => self.renderer.set_paused(!visible),
        SurfaceEvent::Removed => self.renderer.detach(),
    }
}
```

- 이벤트는 창 스레드에서 `Created`, `Resized`, `Visible(true)` 순서로 시작합니다. 크기는 논리 단위이며 `scale`을 곱하고 반올림하면 물리 픽셀 수입니다. 다른 창에 가려진 것은 `Visible(false)`가 아닙니다.
- 이름이 같으면 위치, 크기, 그리는 순서가 바뀌어도 뷰를 유지합니다. 이름은 한 화면에서 하나만 쓰며 반복한 이름은 무시합니다. 너비나 높이가 0이면 뷰를 유지한 채 숨깁니다.
- 프레임을 표시할 때 `RedrawHandle::request()`나 `render`가 필요하지 않습니다. macOS는 `CALayer`나 `CAMetalLayer`, Windows는 자식 `HWND`의 스왑체인에 바로 표시합니다. Linux는 위젯의 `draw` 신호에서 그리고 창 스레드에서 `gtk_widget_queue_draw`를 호출합니다.
- 최상위 창의 핸들은 `Application::native_window`로 받습니다. `window_ready` 전에 `Some(handle)`, 창이 없어지기 전에 `None`이 전달됩니다.

핸들은 소유권이 없는 포인터이며 사용하는 코드는 `unsafe`입니다. 다음 조건을 앱이 지켜야 합니다.

- 영역의 핸들은 `Created`부터 `Removed` 처리를 마칠 때까지, 창의 핸들은 `Some`부터 `None` 처리를 마칠 때까지 유효합니다. 돌아온 직후 뷰가 없어지므로 그 안에서 렌더링 스레드를 멈추고 스왑체인, 레이어, 컨텍스트를 해제합니다. 객체를 retain해도 이 기간은 늘어나지 않습니다.
- 창을 닫으면 모든 영역의 `Removed`, 창의 `None`, `WindowEvent::Closed` 순서로 전달합니다. 창을 숨기면 뷰를 유지하고 `Visible(false)`만 전달합니다.
- 뷰의 크기, 위치, 표시 여부와 부모는 Onbit이 관리합니다. Windows에서는 `GWLP_USERDATA`와 창 영역(`SetWindowRgn`)도 Onbit이 사용합니다.
- 콜백에서 중첩 이벤트 루프를 실행하거나 창을 없애지 않습니다. 뷰와 위젯 함수는 창 스레드에서만 호출합니다.
- Linux에서 위젯의 `GdkWindow`는 창이 처음 표시될 때 생깁니다. `GdkWindow`에 묶인 자원은 위젯의 `realize`와 `unrealize` 신호에서 만들고 해제합니다.

영역 위의 포인터, 휠, 키, IME 입력은 `window_event`로 전달되며 영역은 포커스를 받지 않습니다. 나중에 추가한 버튼과 카드는 영역 위에 표시되고 눌립니다. 겹침에는 다음 한계가 있습니다.

- Windows의 카드, 글자, 아이콘, 이미지는 부모 창에 그리므로 영역에서 그 모양을 잘라 내 표시합니다. 영역의 내용과 반투명하게 섞이지 않습니다. 글자와 아이콘은 카드 위에 놓아야 뒤에 부모 창의 배경이 보이지 않습니다. 카드 없이 놓은 버튼의 모서리에는 화면의 카드 색이 보입니다.
- Windows에서 영역보다 먼저 추가되어 영역에 가려진 컨트롤은 클릭을 받을 수 있습니다. 가려질 컨트롤은 화면에서 제외합니다.
- Linux에서 `gdk_window_ensure_native`로 만든 X11 자식 창은 영역 위의 컨트롤을 가릴 수 있어 지원하지 않습니다.
- 앱이 그리기 전의 영역 내용은 정해져 있지 않습니다. 표시되면 첫 프레임을 바로 그립니다.

### 영역의 접근성 이름과 읽어 주는 영역

앱이 직접 그리는 영역은 화면 낭독기가 내용을 알 수 없으므로 `Ui::surface_accessibility(이름, 역할, 레이블, 값)` 또는 `controls::NativeSurface`의 `.role`, `.label`, `.value`로 알려 줍니다. 역할은 `SurfaceRole::Image`, `Group`, `TextArea`이며 값에는 지금 줄의 글처럼 바뀌는 내용을 넣습니다. 글자 단위 이동이나 편집 패턴은 제공하지 않습니다.

`Ui::live_region(키, 글, Politeness)`은 같은 키의 글이 새로 나타나거나 바뀌면 화면 낭독기가 읽게 합니다. 화면에는 아무것도 그리지 않으므로 글은 따로 표시합니다. 같은 글을 다시 그리면 읽지 않고 빈 글도 읽지 않습니다. 같은 글을 다시 읽히려면 영역을 빼거나 빈 글로 한 번 그립니다. `Polite`는 하던 말 뒤에, `Assertive`는 바로 읽습니다. `panels::Alert::live`는 보이는 제목과 본문을 읽습니다.

```rust
ui.native_surface([0, 0, 800, 480], "grid");
ui.surface_accessibility("grid", SurfaceRole::TextArea, "Terminal", self.current_line());
ui.live_region("sharing", &self.sharing_status, Politeness::Polite);
```

| 항목 | macOS | Windows | Linux |
|---|---|---|---|
| 영역 | NSAccessibility 역할, 레이블, 값 | 영역 `HWND`의 UI Automation 요소. 값은 읽기 전용 Value 패턴 | ATK 역할과 이름. 값은 설명(description) |
| 읽어 주는 영역 | 알림 요청. 한 번의 render에서 바뀐 글은 합쳐 한 번 보냄 | 크기가 0인 자식 창의 `LiveRegionChanged` | ATK 2.50 이상 `notification`, 2.46~2.49 `announcement`(공손함 구분 없음), 2.46 미만은 읽지 않음 |

Windows에서 앱이 영역 `HWND`를 서브클래스하면 `WM_GETOBJECT`와 `WM_DESTROY`를 원래 창 프로시저에 넘깁니다.

### 앱이 직접 받는 글자

편집기처럼 글자를 직접 그리는 앱은 창 이벤트를 켜고 다음 메서드를 함께 씁니다. 모두 창 스레드에서 호출합니다. 네이티브 입력란의 동작은 바뀌지 않습니다. 갤러리의 Custom Text Input 항목에 전체 예제가 있습니다.

- `ime_cursor_area`는 캐럿이나 변환 중인 글자의 `[x, y, 너비, 높이]`를 논리 좌표로 반환합니다. 입력기는 후보창을 이 사각형 옆에 띄웁니다. 창 이벤트와 다시 그리기 요청을 처리한 뒤에 읽으며 `render`가 필요하지 않습니다. macOS는 후보창 위치를 정할 때마다 다시 읽으므로 배율과 창 이동이 바로 반영됩니다. `None`이면 운영체제 기본 위치를 씁니다. 창 이벤트 없이 앱 상태만 바뀌었다면 `RedrawHandle::request()`를 호출합니다.
- `ime_selection`은 바로 뒤에 오는 `ImePreedit` 문자열 안의 선택 범위를 글자 경계의 UTF-8 바이트 위치로 전달합니다. 빈 범위는 커서입니다. 조합이 비어 있으면 호출하지 않습니다.
- `key_value`는 바로 뒤에 오는 `Key` 이벤트의 자판 배열 적용 값을 전달합니다. 누를 때와 뗄 때 모두 호출하며 글자가 없는 키는 `None`입니다. `Key::code`는 그대로 물리 키 이름입니다.
- `click_count`는 바로 뒤에 오는 `PointerKind::Down`의 연속 클릭 횟수를 1부터 전달합니다. 시간과 거리는 운영체제 설정을 따릅니다.

`key_value`의 규칙은 다음과 같습니다.

- Shift, Caps Lock, AltGr는 반영하고 Ctrl, Alt, Cmd, Windows 키는 반영하지 않습니다. 영문 배열에서 `Ctrl+C`의 값은 `c`입니다. 러시아어처럼 라틴 문자가 아닌 배열은 그 배열의 글자를 전달합니다.
- 한글 자판에서는 라틴 문자를 전달합니다. 조합한 한글은 `ImePreedit`과 `ImeCommit`으로 받습니다.
- 죽은 키는 띄어 쓰는 악센트 글자(`´`, `^` 등)를 전달하고, 합쳐진 글자는 `ImeCommit`으로 받습니다. macOS는 `charactersByApplyingModifiers:`가 반환하는 값을 그대로 씁니다. Linux는 `dead_grave`부터 `dead_ogonek`까지 지원합니다.
- macOS의 Option은 Alt이므로 반영하지 않습니다.
- Windows는 키보드 상태를 바꾸지 않는 방식으로 `ToUnicodeEx`를 호출하므로 입력 중인 죽은 키가 유지됩니다. 죽은 키를 누른 직후의 키는 Windows에서 합쳐진 글자(`é`)를 전달하고, macOS와 Linux에서는 원래 글자(`e`)를 전달합니다.

OS별 조합 위치와 선택의 한계는 다음과 같습니다.

- Windows는 IMM의 조합 창과 후보창 위치를 지정합니다. 같은 입력 컨텍스트를 쓰는 네이티브 컨트롤로 포커스가 옮겨 가면 이전 값을 되돌립니다. 선택 범위는 변환 대상 절이며, 없으면 커서입니다.
- Linux는 `gtk_im_context_set_cursor_location`을 씁니다. 후보창 위치는 입력기와 컴포지터가 정합니다. 선택 범위는 입력기가 배경색으로 표시한 절이며, 없으면 커서입니다.

### 깨우기와 애니메이션

갤러리의 Animation 항목에 전체 예제가 있습니다. 아래 메서드는 모두 창 스레드에서 호출하며 창 이벤트를 켜지 않아도 동작합니다.

- `RedrawHandle::wake()`는 어느 스레드에서든 호출합니다. 창 스레드는 `render` 없이 `Application::woken()`을 호출하고, `true`를 반환하면 `request()`와 같은 순서로 다시 그립니다. 여러 요청은 한 번으로 합치므로 `woken`에서 대기 중인 작업을 모두 꺼냅니다. `woken` 안에서 `wake()`나 `request()`를 다시 호출하면 다음 차례에 전달됩니다. 창이 닫힌 뒤에는 아무 일도 하지 않습니다.
- `wants_animation_frames()`가 `true`이고 창이 보이는 동안 화면 갱신마다 `animation_frame(frame)`을 호출합니다. 렌더, 깨우기, 창 이벤트 뒤에 이 값을 읽습니다. `true`를 반환하면 `render`를 부릅니다. 앱이 직접 그리는 영역만 갱신할 때는 `false`를 반환합니다.
- 움직임은 호출 횟수가 아니라 `frame.elapsed`나 `frame.delta`로 계산합니다. 창을 숨겼다가 다시 보이면 `delta`에 그동안의 시간이 모두 들어갑니다. `frame.progress(길이)`는 0에서 1까지의 진행률입니다.
- OS의 동작 줄이기가 켜져 있으면 `frame.reduced_motion`이 `true`인 프레임을 한 번 전달하고 틱을 멈춥니다. 이때 마지막 상태를 만들고 `wants_animation_frames()`에서 `false`를 반환합니다. 실행 중 설정이 바뀌면 `set_reduced_motion`을 다시 호출합니다.
- 창을 숨기거나 최소화하면 프레임 틱과 100ms 타이머(`animating`, 자동 넘김)를 멈추고 다시 보이면 필요한 것만 켭니다. 숨긴 동안 처리할 작업은 `wake()`로 전달합니다.

OS별 방식과 한계는 다음과 같습니다.

- macOS 14 이상은 콘텐츠 뷰의 `CADisplayLink`를, 이전 버전은 60Hz `NSTimer`를 씁니다.
- Windows는 창마다 `DwmFlush`를 기다리는 스레드를 두며 틱을 멈추거나 창을 닫으면 끝냅니다. 모니터별 갱신 속도가 다르면 데스크톱 합성 속도를 따릅니다.
- Linux는 `gtk_widget_add_tick_callback`을 씁니다. Wayland는 GTK 3에 최소화 상태를 알려 주지 않으므로 최소화해도 100ms 타이머가 남을 수 있습니다.

### 창 위치와 표시 상태

- 창 이벤트를 활성화한 앱은 `Application::window_content_bounds_changed(bounds, visible)`에서 콘텐츠 영역과 표시 상태를 받습니다. 위치 변경은 다음 `Redraw` 직전에 마지막 값으로 합칩니다. 같은 주기에 숨겼다가 복원하면 숨김도 먼저 전달합니다. 포커스만 잃을 때는 표시 상태를 유지합니다.
- `bounds`는 좌상단 기준 `[x, y, 너비, 높이]`입니다. macOS는 주 화면 기준 포인트, Windows와 X11은 물리 픽셀입니다. 논리 좌표에서 변환할 때 Windows와 X11에만 `Resized`의 배율을 적용합니다. 왼쪽 또는 위쪽 모니터는 좌표가 음수일 수 있습니다.
- 전역 위치를 제공하지 않는 Wayland에서는 표시 중에도 `(None, true)`가 전달됩니다. 창을 숨기거나 최소화하면 `(None, false)`입니다.

### 전체 화면

- `Application::initial_window_mode()`에서 `WindowMode::Fullscreen`을 반환하면 주 모니터를 채워 시작합니다. `size()`에는 전체 화면을 해제했을 때 사용할 일반 창 크기를 지정합니다.
- 실행 중 전환은 이벤트 수신을 켜고 원하는 모드로 `WindowMode::Fullscreen` 또는 `WindowMode::Windowed`를 저장한 뒤 `RedrawHandle::request()`를 호출합니다. `take_window_mode_request()`에서 저장한 요청을 한 번 꺼내 반환합니다. 전체 화면은 현재 창이 있는 모니터에서 열립니다.
- `WindowEvent::ModeChanged(mode)`는 운영체제가 전환을 완료했을 때 전달됩니다. 창 크기는 `WindowEvent::Resized`로 확인합니다. 트레이 앱이 숨김 상태로 시작하도록 설정한 경우 첫 표시에도 이 설정이 적용됩니다.

## 스크롤 영역

`controls::ScrollArea` 또는 `Ui::scroll_area`는 사각형 밖을 잘라 내고 안의 항목을 스크롤합니다. 글자, 이미지, 입력란, 버튼, 앱이 직접 그리는 영역을 모두 담습니다. macOS는 `NSScrollView`, Windows는 스크롤 정보를 가진 자식 창, Linux는 `GtkScrolledWindow`를 사용합니다.

```rust
fn render(&self) -> Ui {
    let mut ui = Ui::default();
    let content = [0, self.rows.len() as i32 * 40];
    controls::ScrollArea::new().show(&mut ui, [20, 60, 400, 300], "rows", content, |ui, [x, y, w, _]| {
        // 보이는 행과 앞뒤 몇 행만 만듭니다.
        for i in self.first..self.last {
            ui.field([x, y + i as i32 * 40, w, 32], "Name", &format!("row.{i}"), false);
        }
    });
    ui
}

fn scrolled(&mut self, _area: &str, position: ScrollPosition) -> bool {
    let [_, y, _, h] = position.visible();
    let first = (y / 40 - 4).max(0) as usize;
    let last = (((y + h) / 40 + 5) as usize).min(self.rows.len());
    let changed = (self.first, self.last) != (first, last);
    (self.first, self.last) = (first, last);
    // true를 반환할 때만 render를 호출합니다.
    changed
}
```

### 항목과 좌표

- 클로저 안에서 추가한 항목, 제스처, 커서, 창 끌기 영역이 그 스크롤 영역에 속합니다. 클로저는 내용 전체의 사각형을 받으며, 항목은 다른 곳과 같이 창 좌표로 놓습니다. 이 좌표는 스크롤하지 않은 상태의 위치이고, 스크롤된 뒤의 클릭과 커서 위치는 Onbit이 맞춥니다.
- 먼저 추가한 항목은 영역 뒤에, 나중에 추가한 항목은 영역 앞에 표시됩니다. 드롭다운 목록처럼 영역 밖으로 나가야 하는 표면을 안에 넣으면 잘립니다. 클로저가 끝난 뒤에 추가하고, 마지막으로 받은 `ScrollPosition::offset`을 빼서 창 좌표로 놓습니다.
- 키가 같은 영역은 다시 그려도 위치, 입력 중인 글자, 선택, 초점을 유지합니다. 한 화면에서 키를 반복하거나 영역 안에 영역을 넣으면 panic이 발생합니다. 여러 줄 입력란과 트리처럼 스스로 스크롤하는 컨트롤은 넣을 수 있습니다.
- 다른 화면에는 다른 키를 씁니다. 영역을 화면에서 빼면 위치가 사라지므로, 돌아올 때 필요한 위치는 앱이 저장하고 요청으로 되돌립니다.
- 네이티브 영역이 완전히 가려지면 `SurfaceEvent::Visible(false)`를 전달합니다. 일부만 보이면 크기는 그대로입니다. 네이티브 영역을 다른 스크롤 영역으로 옮기면 새로 만듭니다.
- 파일 놓기의 좌표는 창 기준입니다. 내용 좌표는 영역의 사각형을 빼고 `ScrollPosition::offset`을 더해 구합니다.

### 위치

- 스크롤은 네이티브 뷰가 처리하며 `render`를 호출하지 않습니다. 위치, 보이는 크기, 내용 크기가 바뀌면 `Application::scrolled`에 전달합니다. 보이는 행만 만들 때는 앞뒤로 몇 행을 더 만듭니다. 빠르게 움직이면 새 행이 한 프레임 늦게 보일 수 있습니다.
- `Application::take_scroll_request`에서 `ScrollRequest::to`(위치), `reveal`(사각형), `item`(동작 키)을 반환하면 이동합니다. 같은 `render`에서 새로 만든 항목으로도 이동합니다.
- 키보드로 옮긴 초점이 가려져 있으면 보이는 곳까지 스크롤합니다. 초점을 가진 컨트롤이 쓰지 않는 방향키, Page Up, Page Down, Home, End는 영역을 움직입니다.

### OS별 동작과 한계

- macOS: 관성과 고무줄 효과는 시스템 설정을 따릅니다. 고무줄 효과 중에도 전달하는 위치는 내용 범위를 벗어나지 않습니다.
- Windows: 휠은 시스템의 줄 수 설정을 따릅니다. 영역은 불투명한 자식 창이라 뒤에 있는 상자, 글자, 그림을 다시 그려 표시합니다. 영역보다 먼저 추가한 네이티브 컨트롤이나 네이티브 영역과 겹치면 그 부분은 보이지 않습니다. 영역 뒤가 단색이 아니면 움직일 때마다 전체를 다시 그립니다.
- Linux: 방향키는 GTK의 초점 이동에 쓰입니다. 초점이 없을 때만 방향키로 스크롤합니다.
- 스크롤 막대는 내용 위에 겹치며 자리를 차지하지 않습니다. `controls::ScrollArea`의 `gutter`(기본 18)만큼 막대 옆을 비웁니다.

### 스크롤 막대

- 모양: 바탕 띠 없이 둥근 가는 막대(6, 포인터를 올리면 8, 바깥 여백 2)입니다. 색은 테마의 글자색을 옅게 섞은 색이며 `Application::scroll_bar_color`가 `Some(0xRRGGBB)`를 반환하면 그 색을 씁니다. 고대비 모드에서는 OS 색을 씁니다.
- 표시: 스크롤 중이거나 포인터가 영역 위에 있을 때 보이고 잠시 뒤 사라집니다. 동작 줄이기가 켜져 있으면 서서히 사라지지 않습니다. 쉬는 동안 타이머는 돌지 않습니다.
- macOS: 스크롤 영역, 여러 줄 입력란, 트리에 적용합니다. 시스템의 "스크롤 막대 보기"가 "항상"이면 계속 보입니다.
- Windows: 스크롤 영역과 여러 줄 입력란에 적용합니다. 휠, 키, 화면 낭독기는 네이티브 막대 정보를 그대로 씁니다. 트리는 시스템 막대입니다.
- Linux: GTK의 겹침 막대를 테마 색과 크기로 꾸밉니다. 표시 시점과 시간은 GTK 설정을 따릅니다.

## 창 모양과 강조색

- Linux의 어두운 테마에서는 창 제목 줄과 메뉴 줄도 창 테마를 따릅니다. X11 창 관리자가 그리는 제목 줄에는 어두운 변형을 요청합니다. 요청을 따르지 않는 창 관리자에서는 시스템 모양이 남습니다.
- 앱이 강조색을 정하면(`Theme::with_colors`, `Theme::from_seed`) 선택된 스위치, 라디오, 체크 상자, 펼침 행이 세 OS에서 그 색을 씁니다. 정하지 않으면 macOS와 Linux의 기존 OS 색을 씁니다.
- 선명한 강조색은 창 바탕, 제목 줄, 메뉴의 무채색에도 섞입니다. `Theme::neutral`로 무채색의 기준색을 따로 정합니다.
- macOS의 창 단추는 끌기 영역과 겹쳐도 누름을 받습니다.

## 컨트롤의 모양과 상태별 색

앱이 단추, 입력란, 스위치, 선택 상자의 색과 테두리, 모서리를 정합니다. OS 컨트롤은 그대로 쓰므로 키보드, 접근성, 한글 입력이 바뀌지 않습니다. 정하지 않은 컨트롤은 OS의 기본 모양으로 남습니다.

```rust
let quiet = Look::new()
    .fill(Fill::Card)
    .border(Fill::Outline)
    .hovered(Shade::new().fill(Fill::Tint).border(Fill::Blue))
    .focused(Shade::new().border(Fill::Blue))
    .radius(10);

ui.look(quiet, |ui| {
    ui.button([20, 20, 160, 36], "기록 보기", Action::none().id("history"), Button::Normal);
    ui.field([20, 64, 240, 36], "이름", "name", false);
    ui.placeholder("바뀐 점을 적습니다", |ui| ui.text_area([20, 108, 240, 96], "메모", "notes"));
});
let picker = PickerLook {
    trigger: quiet,
    list: quiet,
    chosen: Look::new().fill(Fill::Selected),
    shadow: Some(Shadow::default()),
    max_height: Some(240),
    ..PickerLook::default()
};
ui.picker_look(picker, |ui| ui.select([20, 212, 240, 36], &self.city, self.open, "city", &cities));
ui.shadow(Shadow::default(), |ui| ui.panel([300, 20, 240, 160], Fill::Card, 14));
```

- 상태: `Look`의 기본 색(`fill`, `border`, `ink`) 위에 `hovered`, `pressed`, `focused`를 `Shade`로 정합니다. 누름, 올림, 초점 순서로 앞의 것을 쓰고, 정하지 않은 색은 기본 색을 따릅니다. 바탕이 있는 단추는 올림과 누름 색을 정하지 않아도 바탕이 조금 진해집니다. 상태가 바뀌면 그 컨트롤만 다시 그리며 `Application::render`를 부르지 않습니다.
- 색: `Fill::Card`, `Style::Body` 같은 이름은 테마와 어두운 화면을 따릅니다. `Fill::Rgb`, `Style::Color`는 고정 색입니다.
- 초점: `focused`에 테두리를 정하면 OS의 초점 고리 대신 2픽셀 테두리를 그립니다. 정하지 않으면 OS의 고리를 씁니다.
- `radius`는 모서리, `padding`은 입력란과 왼쪽 정렬 단추의 글 앞뒤 여백, `hint`는 안내 글의 색, `accent`는 켜진 스위치, 체크 상자, 라디오의 색과 표시의 색입니다. `ink`의 글꼴은 단추에 적용합니다.
- 범위: `Ui::look`과 `Layout::look`은 클로저가 추가한 컨트롤에, `.look(..)`은 그 컨트롤에 적용합니다. 안쪽에서 정한 값이 우선합니다. 글자, 그림, 상자에는 적용하지 않습니다.
- 카드 단추: 단추 위에 놓인 글, 아이콘, 작은 단추에 포인터가 있어도 카드의 올림 상태가 유지됩니다. 다른 컨트롤이 가리면 풀립니다.
- 선택 상자: `Ui::picker_look` 안의 `select`와 `combobox`는 목록을 창의 맨 앞에 놓습니다. 아래가 좁고 위가 더 넓으면 위로 열고, `max_height`나 창보다 길면 목록 안에서 스크롤합니다. 스크롤 영역 안에서 열어도 잘리지 않으며, 그 영역이 스크롤되거나 창 크기가 바뀌면 닫힙니다. 키로 옮긴 항목은 보이는 곳으로 스크롤됩니다. 목록은 `Application::render` 뒤에 추가하므로 앱의 시험에서는 `Ui::place_lists`를 부른 뒤 확인합니다.
- 선택 목록의 폭: `Ui::picker_look` 안의 목록은 가장 긴 항목이 다 보이게 넓어지며 펼침 단추보다 좁아지지 않습니다. 오른쪽이 모자라면 단추의 오른쪽 끝에 맞추고, 창보다 긴 항목만 말줄임이 됩니다. 펼침 단추의 폭은 앱이 정합니다. 고른 글의 폭에 `PickerLook::trigger_extra_width()`를 더하면 잘리지 않습니다. 모양이 없는 목록은 지금처럼 단추의 폭을 씁니다.
- 칸 모양 라디오: `Ui::segments(SegmentLook { option, chosen }, ..)` 안의 `radio`, `radio_group`은 동그란 표시 없이 칸 전체를 `Look`으로 그립니다. 라디오 버튼 그대로이므로 방향키로 옮겨 고르고, Tab은 묶음에 한 번 멈추며, 화면 낭독기는 라디오와 선택 상태로 읽습니다.
- 일부 선택: `Ui::mixed(true, ..)`, `Layout::checkbox(..).mixed(true)`, `controls::Checkbox::mixed(true)`는 OS의 일부 선택 상태를 씁니다. 누르면 `true`를 요청합니다.
- 초점 표시: 단추, 체크 상자, 라디오, 스위치의 초점 고리는 키보드로 옮겼을 때만 보입니다. 포인터로 누르면 숨고 Tab, 방향키, Space, Return, Escape를 누르면 다시 보입니다. 입력란은 항상 보입니다. macOS에서 `Look`에 `focused` 테두리를 정하지 않은 단추는 OS의 고리를 쓰므로, 앱의 강조색을 쓰려면 `focused`를 정합니다.
- 그림자: `Ui::shadow`는 상자(`panel`)에 적용합니다. `Shadow::default()`는 메뉴의 그림자입니다.
- 여러 줄 입력란의 안내 글: `Ui::placeholder` 또는 `forms::TextArea::placeholder`. 비어 있는 동안에만 보입니다.
- 선택됨 상태: `Ui::selected(true, ..)`는 화면을 바꾸지 않고 화면 낭독기에 고른 단추라고 알립니다. `Button::Selected`와 `Button::ActiveRow`는 지정하지 않아도 선택됨입니다.

## 행 목록

`collections::RowList`는 높이가 서로 다른 행을 담는 가상 목록입니다. 보이는 행과 앞뒤 4행만 네이티브 컨트롤을 만들며, 스크롤은 스크롤 영역을 사용합니다. 애플리케이션이 목록을 보관하고 `render`에서 그린 뒤 콜백을 전달합니다.

```rust
struct Files {
    list: collections::RowList,
    names: Vec<String>,
    redraw: Option<RedrawHandle>,
}

fn render(&self) -> Ui {
    let mut ui = Ui::default();
    self.list.show(&mut ui, [0, 0, 480, 400], |ui, [x, y, w, _], row| {
        let name = &self.names[row.index];
        ui.text([x + 12, y + 6, w - 24, 20], name, Style::Body);
        name.clone()
    });
    ui
}
fn dispatch(&mut self, action: &Action) {
    let response = self.list.dispatch(action);
    // response.event: Selection, Activate, Drag, Drop, DragCancelled
}
fn observes_window_events(&self) -> bool {
    true
}
fn window_event(&mut self, event: WindowEvent) -> bool {
    let response = self.list.window_event(&event);
    if response.handled && let Some(redraw) = &self.redraw {
        redraw.request();
    }
    response.handled
}
fn key_value(&mut self, value: Option<&str>) {
    self.list.key_value(value);
}
fn scrolled(&mut self, area: &str, position: ScrollPosition) -> bool {
    self.list.scrolled(area, position)
}
fn take_scroll_request(&mut self) -> Option<ScrollRequest> {
    self.list.take_scroll_request()
}
fn wants_animation_frames(&self) -> bool {
    self.list.wants_animation_frames()
}
fn animation_frame(&mut self, frame: AnimationFrame) -> bool {
    self.list.animation_frame(frame)
}
```

- `set_rows`에 행마다 겹치지 않는 키와 높이를 전달합니다. 위쪽에 행이 추가되거나 높이가 바뀌어도 보고 있던 첫 행의 화면 위치는 유지됩니다.
- 위, 아래, Home, End, Page Up, Page Down으로 이동하고 Shift로 범위를 선택합니다. 모두 선택과 선택 추가는 macOS에서 Command, 그 밖에는 Control입니다. 두 번 누르기와 Return은 `Activate`를 보냅니다.
- `draggable(true)`이면 끄는 동안 놓일 위치를 표시하고 위아래 끝에서 스크롤합니다. 다른 곳에서 끌어온 항목은 `drag_over`와 `drag_leave`로 같은 표시를 냅니다.
- 행 안의 글자와 아이콘은 컨트롤보다 먼저 추가합니다. 행 안의 체크 상자 같은 컨트롤은 자기 입력을 그대로 받습니다.
- 접근성 이름에는 행 이름, 순서, 전체 개수, 선택 여부가 들어갑니다(`spoken`으로 바꿉니다). 목록 역할은 macOS와 Linux에서만 알리고 Windows는 버튼 이름으로만 전달합니다.
- 운영체제가 애니메이션 줄이기를 설정한 경우 끝에서의 자동 스크롤은 포인터를 움직일 때만 진행합니다.

## 창 크기 제한, 초점 지정, 도구 설명

### 창 크기 제한

```rust
fn observes_window_events(&self) -> bool {
    true
}

fn window_limits(&self) -> WindowLimits {
    WindowLimits::new()
        .min_size(720, 480)
        .resizable(!self.signing_in)
}

fn window_aspect(&self) -> Option<WindowAspect> {
    let (w, h) = self.video_size?;
    Some(WindowAspect::new(w, h).excluding(self.panel_width, 40))
}
```

- `observes_window_events()`가 켜진 창에만 적용합니다. 팝업에는 적용하지 않습니다.
- `window_aspect()`로 사용자가 테두리를 끌 때 유지할 비율을 지정합니다. `excluding`은 좌우 패널의 폭과 위아래 도구 막대의 높이 합계입니다. 시스템 장식은 제외합니다. `max_size`는 패널을 뺀 영상 영역의 논리 크기 상한입니다. 최소 크기가 우선합니다.
- 비율은 창의 초기 크기와 앱이 직접 요청한 크기를 바꾸지 않습니다. Linux는 창 관리자에 비율 힌트를 전달합니다. 힌트를 무시하는 환경에서도 영상이 찌그러지지 않도록 화면 배치에서 여백을 처리합니다.
- `min_size`는 내용 크기이며 논리 단위입니다. `title_bar`로 넓힌 창은 제목 표시줄을 포함하고, 창 안의 메뉴 막대는 포함하지 않습니다. `resizable(false)`는 크기 조절과 최대화를 막습니다.
- 창을 만들기 전과 `render` 뒤마다 읽으므로 실행 중에 바꿀 수 있습니다.
- 지금 크기가 새 최소보다 작으면 왼쪽 위를 고정하고 최소 크기까지 키웁니다. 최대화와 전체 화면인 창은 복원할 때 적용합니다. `take_window_bounds_request`가 최소보다 작은 크기를 요청하면 최소 크기로 올립니다.
- macOS: 크기 조절이 꺼진 창은 `maximized` 요청이 동작하지 않을 수 있습니다.
- Linux: GTK는 크기 조절이 꺼진 창의 크기를 내용 요청으로 정합니다. Wayland에서는 컴포지터가 최소 크기를 따르지 않을 수 있습니다.

### 초점 지정

```rust
// dispatch에서 요청을 저장합니다.
self.focus = Some(FocusRequest::new("license.0").select_all());

fn take_focus_request(&mut self) -> Option<FocusRequest> {
    self.focus.take()
}
```

- 동작 키(`Action::id` 또는 입력란 키)나 초점을 받는 네이티브 영역의 이름으로 지정합니다. 버튼, 입력란, 여러 줄 입력란, 슬라이더, 달력, 체크 상자, 라디오 버튼, 스위치, 트리가 대상입니다.
- `render` 뒤마다 `None`이 될 때까지 읽고 마지막 요청을 적용합니다. 그 화면에 없는 키와 초점을 받을 수 없는 항목의 요청은 버립니다. 다시 시도하지 않습니다.
- 스크롤 영역 밖의 컨트롤은 보이는 곳까지 스크롤합니다.
- 입력란은 커서를 글자 끝에 둡니다. `select_all()`이면 전체를 선택합니다.
- 창을 활성화하지 않습니다. Windows에서 비활성 창의 요청은 다음에 활성화할 때 적용합니다. `focusable(false)` 팝업의 요청은 버립니다.
- Windows에서 버튼을 누르고 있는 동안의 요청은 손을 뗀 뒤에 적용합니다. 그 클릭은 그대로 전달됩니다.
- 조합 중인 한글은 초점을 옮기기 전에 확정합니다. 이미 초점을 가진 컨트롤에서 조합 중이면 그대로 둡니다.

### 도구 설명

```rust
ui.tooltip("파일 추가", |ui| {
    ui.button([16, 16, 32, 32], "+", Action::status("add").id("add"), Button::Plain);
});
col.button("Save").tooltip("Write the changes to disk");
```

- `Ui::tooltip`은 클로저가 추가한 모든 항목에, `Control::tooltip`과 `ButtonBuilder::tooltip`은 그 컨트롤에 지정합니다. 안쪽에서 지정한 값이 우선하며 빈 문자열은 무시합니다.
- macOS는 `NSView.toolTip`, Windows는 `TOOLTIPS_CLASS`, Linux는 GTK 도구 설명을 사용합니다. 표시 지연과 모양은 시스템을 따릅니다.
- 컨트롤 안에 그린 글자와 아이콘의 설명은 그 컨트롤의 설명이 됩니다.
- 접근 가능한 이름과 다른 설명만 접근성 도움말로 전달합니다.
- macOS의 아이콘 버튼은 설명을 지정하지 않으면 지금처럼 이름을 표시합니다. Windows와 Linux는 지정한 설명만 표시합니다.
- macOS는 다른 항목에 가려진 항목의 설명이 보일 수 있습니다. Windows에서 그려지는 항목끼리 겹치면 어느 설명이 보일지 정해지지 않습니다.

## 비활성 컨트롤, 묶음 제목, 설명

```rust
fn render(&self) -> Ui {
    let mut ui = Ui::default();
    ui.enabled(self.signed_in, |ui| {
        ui.field([20, 20, 240, 32], "이름", "name", false);
        ui.button([20, 60, 240, 32], "저장", Action::none().id("save"), Button::Primary);
    });
    ui.choice_groups("zone", &[("kr", "아시아"), ("fr", "유럽")]);
    ui.select([20, 100, 240, 32], &self.zone, self.open, "zone",
        &[("kr", "서울"), ("jp", "도쿄"), ("fr", "파리")]);
    ui.progress_label("업로드", |ui| ui.progress([20, 150, 240, 8], self.done));
    ui.description("모바일 데이터를 사용합니다.", |ui| {
        ui.switch([20, 170, 40, 24], "동기화", Action::none().id("sync"), self.sync)
    });
    ui
}
```

- 비활성: `Ui::enabled(false, ..)`, `Layout::enabled`, 흐름 컨트롤과 버튼의 `.enabled(false)`, `Switch`, `TextInput`, `PasswordInput`, `TextArea`, `Select`, `ComboBox`의 `.enabled(false)`. OS 컨트롤을 비활성으로 만들어 누를 수 없고 초점을 받지 않으며 화면 낭독기가 비활성으로 읽습니다. Tab 이동과 `FocusRequest`가 건너뜁니다. 비활성 선택 상자는 열리지 않습니다. 안쪽의 `enabled(true, ..)`는 바깥의 비활성을 풀지 않습니다. macOS의 여러 줄 입력란은 편집과 선택을 끕니다.
- 묶음 제목: `Ui::choice_groups`, `Layout::choice_groups`, `.groups(..)`에 `(묶음의 첫 선택지 ID, 제목)`을 넘깁니다. 선택 상자보다 먼저 호출합니다. 제목은 고를 수 없고 위아래 키가 건너뜁니다. 선택 값과 항목 ID는 바뀌지 않습니다. 선택 상자에는 글자로 찾기 기능이 없습니다. 키 동작은 [선택 상자의 키](#선택-상자의-키)를 참고합니다. Windows에서는 화면 낭독기가 묶음 제목을 읽지 않습니다.
- Tab 이동: Tab은 다음 컨트롤, Shift+Tab은 이전 컨트롤로 갑니다. macOS에서 "키보드 탐색"이 꺼져 있어도 단추까지 이동합니다. 한글을 조합하던 중이면 글자를 확정한 뒤 이동합니다. 여러 줄 입력란에서는 Tab이 글자로 들어갑니다.
- 겹침 순서: 열린 목록을 뒤에 추가한 항목이나 스크롤 영역이 가리면 목록을 맨 앞에 그립니다. 이때 목록의 선택지는 Tab 순서의 끝으로 갑니다. 스크롤 영역 안에 넣은 선택 상자의 목록은 그 영역 안에서만 앞에 그리며 영역 밖은 잘립니다.
- 진행 막대 이름: `Ui::progress_label`, `controls::Progress::accessibility_label`. 화면은 바뀌지 않습니다. 앱이 직접 그린 진행 표시는 [앱이 직접 그린 진행 표시](#앱이-직접-그린-진행-표시)를 참고합니다.
- 설명: `Ui::description`은 화면 낭독기에만 전달합니다. 흐름 스위치의 `.description(..)`과 `forms::Switch::description`은 이름 아래에도 표시합니다.

## 읽기 전용 입력란

```rust
ui.field([20, 20, 240, 32], "키", "key", false).read_only(true);
ui.read_only(|ui| ui.text_area([20, 60, 240, 120], "기록", "log"));
```

`Ui::read_only`, `Layout::read_only`, 입력란의 `.read_only(true)`로 지정합니다. 초점을 받고 선택과 복사가 되며 고칠 수 없습니다. 앱이 값을 바꾸면 화면에 반영됩니다. macOS는 편집만 끄며 화면 낭독기는 글로 읽을 수 있습니다. Windows는 `EM_SETREADONLY`를 써서 화면 낭독기에 읽기 전용으로 알리고, Linux는 편집 가능 상태를 내립니다. 비밀번호 칸의 글은 읽기 전용이어도 드러나지 않으며 운영체제가 복사를 막습니다.

## 선택 상자의 키

| 키 | macOS | Windows, Linux |
|---|---|---|
| 닫힌 상자 열기 | 위아래 화살표 | Alt+아래 화살표 |
| 열린 목록의 처음, 끝 | Home, End | Home, End |

각 OS의 표준을 따릅니다. Windows와 Linux의 표준에서는 Alt 없는 아래 화살표가 닫힌 상자의 값을 바로 바꾸지만, Onbit은 닫힌 상자의 값을 키로 바꾸지 않으며 목록도 열지 않습니다. 열린 목록의 위아래, Enter, Esc 동작은 그대로입니다.

## 점선 테두리

```rust
ui.dashed_border([20, 20, 240, 96], Fill::Outline, 12, 1);
```

색, 모서리 반지름, 두께(1~8)를 받습니다. 패널처럼 그리기만 하며 입력을 받지 않습니다. 점선과 간격은 두께의 3배(최소 4)이고 둥근 모서리의 호는 이어 그립니다. 2배 해상도 그림으로 만들므로 150% 같은 배율에서는 가장자리가 약간 부드럽게 보일 수 있습니다. 한 변이 4096을 넘으면 그리지 않습니다.

## 앱이 직접 그린 진행 표시

```rust
ui.progress_accessibility([20, 20, 240, 8], "업로드", Some(0.4));
ui.panel([20, 20, 240, 8], Fill::Line, 4);
ui.panel([20, 20, 96, 8], Fill::Blue, 4);
```

보이지 않는 시스템 진행 막대를 같은 자리에 두어 화면 낭독기가 이름과 값을 읽게 합니다. 값을 모르면 `None`입니다. 겹치는 컨트롤이 있으면 그 컨트롤보다 먼저 선언합니다.

## 창 최소화와 대화상자 역할

- 최소화: `Application::take_window_minimize_request`가 `true`를 반환하면 최소화합니다. 활성화 요청처럼 상태를 기록한 뒤 `RedrawHandle::request()`를 호출합니다. 팝업 창과 숨긴 창에서는 무시합니다. macOS 전체 화면에서는 최소화되지 않으며, Linux는 창 관리자가 요청을 따르지 않을 수 있습니다.
- 대화상자 역할: `Application::dialog_window`가 `true`면 화면 낭독기에 대화상자로 알립니다(macOS `AXDialog`, Windows MSAA 역할과 UIA `IsDialog`, Linux ATK `dialog`). 창의 모양, 모달 여부, Esc 동작은 바뀌지 않습니다. 창을 만들 때 한 번 읽으며 팝업 창은 무시합니다.

## 팝업 창과 제목 표시줄

### 팝업 창

- `Application::popup`에서 `Popup`을 반환하면 테두리 없는 창으로 엽니다. `take_new_window`로 연 팝업은 연 창에 속하며 그 창을 닫으면(닫기 동작으로 숨기는 경우 포함) 함께 닫힙니다. 크기는 `size`를 그대로 씁니다.
- `anchor(x, y)`는 연 창의 내용 왼쪽 위를 기준으로 한 위치입니다. 지정하지 않으면 연 창의 가운데에 둡니다. `initial_window_bounds`를 반환하면 그 값을 우선합니다. 화면 밖으로 나가지 않게 같은 모니터의 작업 영역 안으로 옮깁니다.
- `transparent`는 항목을 그리지 않은 부분을 투명하게 하고 클릭을 뒤 창으로 넘깁니다. `always_on_top`은 다른 창 위에 둡니다.
- `focusable(false)`이면 팝업을 눌러도 포커스를 가져오지 않아 연 창의 글자 입력이 이어집니다. 이 설정에서는 팝업 안에 글자를 입력할 수 없습니다.
- `close_on_outside_click`은 앱의 다른 창을 누르거나 다른 앱으로 전환하면 팝업을 닫습니다. 팝업에서 파일 선택 창이나 대화상자를 연 동안에는 닫지 않습니다.

### 제목 표시줄

- `Application::title_bar`에서 `TitleBar::new(높이)`를 반환하면 앱 내용이 제목 표시줄까지 차지합니다. 처음 창을 열 때 반환해야 하며 이후에는 높이와 신호등 위치를 바꿀 수 있습니다.
- `Ui::drag_region`으로 지정한 영역을 끌면 창이 이동합니다. 그 안의 버튼과 입력 컨트롤은 그대로 눌립니다. 두 번 누르기는 시스템 설정을 따릅니다.
- `title_bar_insets_changed`는 창 단추가 차지하는 왼쪽과 오른쪽 폭을 전달합니다. 전체 화면에서는 모두 0입니다.
- `traffic_lights(x, y)`는 macOS 신호등 단추의 위치를 바꿉니다. 다른 OS에서는 무시합니다.
- `Application::blended_title_bar`에서 `BlendedTitleBar::new(Fill)`을 반환하면 시스템 제목 표시줄이 구분선 없이 창 배경색을 따릅니다. 끌기, 두 번 누르기, 창 단추는 시스템이 처리합니다. 처음 창을 열 때 반환해야 하며 색은 그릴 때마다 다시 읽으므로 테마 변경을 따릅니다. `hide_title(true)`는 제목 글자만 숨기고 창 제목은 남깁니다. `title_bar`를 쓰는 창과 팝업에서는 무시합니다.
- 색을 적용하는 곳은 macOS, Windows 11, GTK가 그리는 제목 표시줄입니다. Windows 10과 X11 창 관리자가 그리는 제목 표시줄은 원래 색을 유지합니다. Windows에서 숨긴 제목은 배경색 글자로 그려집니다.

### OS별 동작과 한계

- macOS: 팝업은 `NSPanel`이며 앱을 활성화하지 않습니다. 신호등 단추는 시스템 단추를 그대로 씁니다.
- Windows: 시스템 크기 조절 테두리, 창 맞춤(Snap 레이아웃), 시스템 메뉴를 유지합니다. 창 단추는 Onbit이 시스템 아이콘 글꼴로 그립니다. 투명 팝업은 색상 키 방식이라 반투명과 부드러운 가장자리를 표시하지 못합니다.
- Linux: 창 단추의 종류와 좌우 위치는 데스크톱 설정을 따르며 GTK 클라이언트 장식을 씁니다. 합성 관리자가 없는 X11에서는 투명 팝업이 불투명하게 보입니다.
- Wayland: 앱이 창의 전역 위치와 항상 위 지정을 정할 수 없습니다. `focusable(false)` 팝업만 연 창 기준 위치에 놓습니다. 이 팝업은 컴포지터의 팝업 표면이라 끌어서 옮길 수 없고 `drag_region`이 동작하지 않습니다. 포커스를 받는 팝업은 일반 창으로 열어 글자 입력과 끌기를 지원하며, 위치는 컴포지터가 정하고 `anchor`는 적용하지 않습니다. `always_on_top`과 `initial_window_bounds`의 위치는 적용되지 않을 수 있습니다. X11 백엔드를 강제하지 않습니다.

## 메뉴

팝업 메뉴와 메뉴 막대는 `MenuItem` 하나를 함께 씁니다. `new(id, label)`, `submenu(label, items)`, `separator()`로 만들고 `.enabled`, `.checked`, `.shortcut`을 붙입니다. `Shortcut::primary('s')`는 macOS의 Command+S, Windows와 Linux의 Ctrl+S입니다.

- `services::context_menu(items, at)`와 `controls::PopupMenu::show_items`는 고른 항목의 id를 돌려줍니다. `at`은 `WindowEvent::Pointer`와 같은 창 내용 좌표이고, `None`이면 포인터 위치에 엽니다. 오른쪽 클릭 메뉴는 `window_event`의 `PointerKind::Down(2)` 좌표를 넘깁니다. 네이티브 메뉴이므로 화면 밖으로 나가지 않고 키보드와 화면 낭독기로 조작합니다. 팝업 메뉴의 단축키는 표시만 합니다.
- `popup_menu(&[&str])`는 그대로입니다.
- Windows와 Linux에서 `Application::menu_bar_visible`이 `false`를 반환하면 메뉴 줄을 그리지 않고 단축키만 동작합니다. 기본값은 `true`이며 macOS는 항상 메뉴를 표시합니다.
- `Application::menu_bar`가 `Some`이면 그 메뉴를 쓰고, 고른 항목과 단축키는 `menu_command`로 전달됩니다. 값은 첫 창(root)에서 render 뒤마다 읽고, 바뀌면 통째로 교체합니다. 다른 창과 팝업의 값은 쓰지 않습니다.

```rust
fn menu_bar(&self) -> Option<MenuBar> {
    let save = MenuItem::new("save", "저장").shortcut(Shortcut::primary('s'));
    Some(MenuBar::new().menu(Menu::new("파일", vec![save])))
}
```

표준 항목:

`MenuItem::standard(StandardItem::Close, "윈도우 닫기")`처럼 앱이 정한 이름으로 넣습니다. 언어를 바꾸면 메뉴 막대를 새 이름으로 돌려줍니다. 팝업 메뉴에는 표시하지 않습니다.

| `StandardItem` | macOS | Windows, Linux |
|---|---|---|
| `About` | 시스템 정보 창 | 표시하지 않음 |
| `Services` | 서비스 하위 메뉴 | 표시하지 않음 |
| `Close` | 창 닫기, Command+W | 창 닫기 |
| `Minimize` | 최소화, Command+M | 최소화 |
| `Zoom` | 확대/축소 | 최대화와 복원 |
| `BringAllToFront` | 모두 앞으로 가져오기 | 표시하지 않음 |
| `Fullscreen` | 전체 화면 전환, Control+Command+F | 전체 화면 전환 |

- macOS의 활성 상태는 AppKit이 정합니다. `.enabled(false)`로 지정한 항목만 항상 비활성입니다. `Minimize`, `Zoom`, `BringAllToFront`가 있는 첫 메뉴는 윈도우 메뉴가 되어 AppKit이 창 목록을 덧붙입니다.
- `.shortcut`을 지정하면 표의 단축키 대신 씁니다. Windows와 Linux에는 기본 단축키가 없으므로 필요한 키(예: Ctrl+W, F11)를 지정합니다. 첫 창에 적용합니다.
- 자체 정보 창을 쓰려면 `About` 대신 `MenuItem::new("about", ...)`을 넣고 `menu_command`에서 받습니다. Windows와 Linux는 `app_items`를 보이지 않으므로 `menus` 안에 넣습니다.
- 숨겨진 항목 때문에 남는 구분선과 빈 메뉴는 표시하지 않습니다.

단축키 규칙:

- 글자 키 단축키는 Command 또는 Ctrl이 있어야 메뉴 막대에 표시되고 동작합니다. F1~F24는 보조 키 없이도 됩니다.
- 표준 편집 단축키(A, C, V, X, Z, Shift+Z, Windows와 Linux의 Y)와 macOS의 Command+Q, Command+H, Option+Command+H는 앱 명령에 지정해도 표시와 동작을 하지 않습니다. 입력란과 시스템이 처리합니다.
- Windows의 AltGr 입력은 단축키로 보지 않습니다. 앱이 `window_event`에서 `true`를 돌려준 키는 메뉴 단축키로 전달되지 않습니다(Windows, Linux).

OS별 동작:

- macOS: 화면 위 메뉴 막대입니다. `None`이면 기본 메뉴(종료, 편집)를 씁니다. `Some`이면 앱 메뉴(`app_items`, 숨기기, 다른 앱 숨기기, 모두 보기, 종료)와 편집 메뉴가 항상 들어갑니다. 편집 메뉴의 위치와 추가 항목은 `Menu::edit`로 정하고, 정하지 않으면 앱 메뉴 다음에 둡니다. 표준 항목의 문구는 `MenuLabels`로 바꿉니다.
- Windows, Linux: 첫 창 안의 네이티브 메뉴 막대(HMENU, GtkMenuBar)입니다. `None`이면 없습니다. 막대가 생기거나 없어지면 내용 영역 크기가 유지되도록 창 높이를 조절합니다. 최대화한 창은 내용 영역이 달라집니다. 좌표와 크기는 막대를 뺀 내용 영역 기준입니다. `app_items`는 쓰지 않습니다. 편집 메뉴는 `Menu::edit`를 넣은 경우에만 보이며 초점이 있는 입력란에 적용합니다.
- Windows, Linux에서 `title_bar`로 내용을 제목 표시줄까지 넓힌 창과 전체 화면에서는 메뉴 막대를 보이지 않고 단축키만 동작합니다.

한계:

- Windows의 메뉴 막대와 팝업 메뉴(Win32)는 어두운 테마를 따르지 않고 시스템 기본 모양입니다. Linux는 GTK 테마를 따르며 앱의 `Theme` 색을 쓰지 않습니다. macOS는 시스템 모양을 따릅니다.
- Windows의 한 줄 입력란은 다시 실행이 없고, Linux의 GtkEntry는 실행 취소와 다시 실행이 없습니다.

## 커서, 파일, 그림 클립보드

### 커서 모양

- `Ui::cursor(rect, Cursor)`는 사각형 안의 커서 모양을 지정합니다. 레이아웃 항목에는 `.cursor(...)`를, 네이티브 영역에는 그 위의 같은 사각형이나 `controls::NativeSurface`의 `.cursor`를 사용합니다. 나중에 추가한 컨트롤, 상자, 네이티브 영역은 지정한 사각형을 가리며 글자, 아이콘, 그림은 가리지 않습니다. 지정하지 않은 곳은 네이티브 컨트롤의 모양을 그대로 둡니다.
- macOS는 키 창에서만 적용합니다. 대각선 크기 조절 모양은 macOS 15 이상에서 지원하며 이전 버전에서는 화살표가 표시됩니다.
- Windows에는 시스템 손 모양이 없어 `Grab`은 링크 손 모양, `Grabbing`은 네 방향 이동 모양으로 표시합니다.
- Linux의 모양은 커서 테마를 따릅니다. 테마에 없는 모양은 창의 기본 모양으로 표시됩니다.

### 파일 놓기

- `Application::accepts_file_drops`에서 `true`를 반환하면 `file_drag`로 `Enter`, `Move`, `Leave`, `Drop`을 논리 좌표와 파일 경로와 함께 받습니다. `Enter`와 `Move`에서 `true`를 반환한 위치에만 놓을 수 있습니다. 네이티브 영역 위에서도 받습니다.
- 로컬 경로가 없는 항목(글자, 원격 위치, 가상 파일)은 전달하지 않습니다.
- 글자 입력 컨트롤 위에서는 운영체제 컨트롤의 놓기 동작이 우선합니다. 네이티브 영역에 직접 만든 창이 놓기 대상을 등록한 경우에도 그 창이 우선합니다.
- Windows에서 앱을 관리자 권한으로 실행하면 일반 권한의 탐색기에서 끌어온 파일을 받을 수 없습니다.

### 파일 선택 창

- `Application::take_file_dialog_request`에서 `FileDialog`를 반환하면 파일 하나, 파일 여러 개, 폴더 하나, 폴더 여러 개, 파일과 폴더 함께, 저장 위치 선택 창을 열고 결과를 창 스레드의 `file_dialog_finished`로 전달합니다. `Ok(None)`은 취소입니다. 창마다 한 번에 하나만 열며, 창을 닫으면 선택 창도 닫고 결과를 전달하지 않습니다.
- `FileDialog::folders()`는 폴더를 여러 개 고릅니다. `FileDialog::files_and_folders()`는 macOS에서만 한 창에서 파일과 폴더를 함께 고릅니다. Windows와 Linux의 시스템 창은 함께 고를 수 없어 파일 여러 개 선택 창을 엽니다. 두 OS에서 폴더도 필요하면 `folders()`를 따로 제공합니다.
- macOS는 창에 붙는 시트로 엽니다. 제목은 시트의 안내 문구로 표시됩니다.
- Windows는 별도 스레드에서 열어 창의 이벤트 처리를 계속합니다.
- Linux는 `GtkFileChooserNative`를 사용합니다. 데스크톱 포털을 쓰는 환경(Flatpak, `GTK_USE_PORTAL=1` 등)에서는 창의 모양과 시작 폴더를 포털이 정하며, 로컬 경로가 없는 위치를 고르면 오류를 반환합니다.

### 그림 클립보드

- `services::copy_image`와 `services::paste_image`는 투명도를 곱하지 않은 RGBA `media::Raster`를 쓰고 읽습니다. 크기는 8192x4320 픽셀 이하입니다.
- macOS는 PNG로 쓰고 PNG와 TIFF를 읽습니다. Windows는 `CF_DIBV5`로 씁니다. 투명도 정보가 없는 그림은 불투명하게 읽습니다.
- Linux에서는 앱을 종료하면 클립보드 관리자가 없는 환경에서 복사한 그림이 사라집니다. Wayland에서는 창이 포커스를 가진 동안 클립보드를 읽고 씁니다.

## 글꼴과 그라데이션

### 글자 크기, 굵기, 글꼴

`Style::Custom(Font::new(12.5).weight(Weight::MEDIUM))`처럼 글자 항목의 크기, 굵기, 글꼴을 지정합니다. 기존 `Style`의 모양은 그대로입니다. `Style::Muted.with_font(font)`는 테마를 따르는 색을, `Font::color`는 고정한 색을 사용합니다. `Font::monospace()`는 운영체제의 고정폭 글꼴을, `Font::family("이름")`은 설치했거나 불러온 글꼴을 선택합니다.

```rust
let names = fonts::load("assets/MyFont.ttf")?;
let style = Style::Custom(Font::new(15.).family(&names[0]));
ui.text(rect, fonts::wrap(body, style, rect[2]), style);
```

- `fonts::load(path)`는 TTF, OTF, TTC 파일을 이 프로세스에서만 쓰도록 등록하고 글꼴 이름을 반환합니다. 그 글꼴을 처음 그리기 전에 불러오고, 실행 중에는 파일을 유지합니다. 메모리의 바이트를 직접 등록하지는 않습니다.
- `fonts::measure(text, style)`는 글자 항목에 필요한 논리 크기를, `fonts::wrap(text, style, width)`는 그 폭에 맞춰 줄을 바꾼 문자열을 반환합니다. 두 함수는 UI 스레드에서 호출합니다. 띄어쓰기에서 줄을 바꾸므로 한글 어절을 유지하고, 중국어와 일본어는 글자 사이에서 바꿉니다. 폭보다 긴 단어는 글자 단위로 나누며 이모지 조합은 유지합니다. 글자 항목은 스스로 줄을 바꾸지 않습니다.
- 지정한 글꼴은 글자 항목에 적용합니다. 버튼, 입력란, 트리, 달력은 운영체제 글꼴을 사용합니다.
- 없는 글꼴 이름은 운영체제가 정하는 대체 글꼴로 그립니다. 해당 굵기가 없으면 가까운 굵기를 사용하거나 운영체제가 굵게 합성합니다.
- Windows는 글꼴을 GDI 이름(이름표 1번)으로 고릅니다. Regular와 Bold 밖의 굵기를 별도 파일로 제공하는 글꼴은 `Inter Medium`처럼 이름이 나뉘며 `fonts::load`가 그 이름을 반환합니다. 글꼴 이름은 31자까지 사용합니다. 그림 문자는 단색으로 표시됩니다. 측정값은 마지막으로 그린 창의 배율을 기준으로 하며 배율에 따라 1~2 단위 다를 수 있습니다.
- Linux는 Fontconfig에 글꼴을 등록하고 X11과 Wayland에서 같은 Pango 글꼴로 측정합니다. 설치한 글꼴 구성에 따라 폭이 다릅니다.

### 선형 그라데이션

`Fill::Gradient`로 상자를 채웁니다. 각도와 색 위치는 CSS `linear-gradient`와 같습니다(90은 왼쪽에서 오른쪽, 180은 위에서 아래).

```rust
let shade = Gradient::new(180).stop(0.0, 0x111827).stop_alpha(1.0, 0x111827, 0.0);
ui.panel([0, 0, 320, 96], Fill::Gradient(shade), 12);
```

- 색은 최대 8개이며 색마다 위치와 투명도를 지정합니다. 그 이상은 무시합니다. 테마가 바뀌어도 지정한 색을 유지합니다.
- macOS는 `CAGradientLayer`, Windows는 GDI 비트맵, Linux는 GTK CSS로 그립니다. 투명도가 다른 색 사이의 중간색은 운영체제마다 조금 다를 수 있어, 사라지는 효과에는 같은 색의 투명도만 바꿔 사용합니다.
- 앱이 직접 그리는 영역 위의 상자에도 사용합니다. macOS와 Linux는 영역의 내용과 반투명하게 섞입니다. Windows는 다른 카드와 마찬가지로 영역을 상자 모양으로 잘라 부모 창에 그리므로, 투명한 부분에는 영역의 내용 대신 부모 창의 배경이 보입니다.
- Windows에서 그라데이션 위에 놓은 컨트롤은 뒤의 색을 이어 그립니다. 입력란, 트리, 달력, 진행 막대는 운영체제 배경색을 사용합니다.


## 라이선스

[MIT](LICENSE)
