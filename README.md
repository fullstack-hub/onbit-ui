# Naru UI

Rust의 화면 모델을 macOS AppKit, Windows Win32, Linux GTK 3 컨트롤에 연결합니다. GPUI, 브라우저 엔진, 별도 폰트 파일을 포함하지 않습니다. Linux에는 GTK 3 공유 라이브러리가 필요합니다.

## 구성

- `naru-core`에 화면 요소, 좌표, 상태, 이벤트 및 `Application` 인터페이스가 있습니다.
- `naru-platform`이 네이티브 창과 컨트롤 수명, 입력 이벤트를 관리합니다.
- `naru-ui`가 공통 API와 `run` 진입점을 제공합니다.
- `gallery`가 예제 앱입니다. Bingo 55개와 Flit Desktop 59개 화면을 상단의 제품 버튼과 화면 목록에서 선택합니다. 상태 초기화는 두 제품의 예제 데이터를 지웁니다.

## 화면 작성

`Application::render`에서 왼쪽 위 기준으로 위치와 크기를 지정합니다. 입력 필드의 키는 `value`와 `edit`에서 사용합니다. 버튼을 누르면 입력값을 반영한 뒤 `dispatch`로 동작 이름을 보냅니다. 입력 확정 이벤트는 `submit:키`입니다.

```rust
use naru_ui::{Ui, Button, Style};

fn search() -> Ui {
    let mut ui = Ui::default();
    ui.text([16, 16, 220, 30], "파일 검색", Style::Heading);
    ui.field([16, 56, 240, 30], "검색어", "query", false);
    ui.button([268, 56, 80, 30], "검색", "submit:query", Button::Primary);
    ui
}
```

## 검증 범위

`cargo test --workspace --locked`로 배치 경계와 화면 이동, 상태 변경을 확인합니다. Mac 개발 앱의 실행 파일에 `--verify`를 전달하면 등록 화면마다 AppKit 뷰를 생성하고 개수, 컨트롤 태그, 대상, 접근성 식별자를 대조합니다. 화면 ID를 전달하면 해당 화면으로 시작합니다.

예제는 고정 크기 화면과 메모리 데이터로 구성됩니다. 실제 계정이나 비밀번호를 입력하지 마십시오. 파일 변경, 원격 연결, 영상 디코딩, 셸 실행, 라이선스 및 업데이트는 구현하지 않습니다. 화면 목록은 예제에서 지원하는 범위이며 실제 제품과 모든 상태의 일치 여부, 한글 조합, 접근성, 렌더링 품질은 별도 실기 확인이 필요합니다.

## Mac 성능 측정

개발 앱의 실행 파일에 `--benchmark`를 전달하면 검색창의 AppKit 편집기에 한글 조합 문자열을 200번 갱신하고 확정한 후 검색 이벤트를 보냅니다. 실제 두벌식 키 입력은 별도로 확인해야 합니다. 편집기를 사용할 수 없으면 해당 측정에 SKIP이 표시됩니다.

제품 전환, 파일 선택, 화면 목록, 전역 검색은 각 10회 예열 후 200회씩 측정합니다. 대상 컨트롤의 동작 전달부터 AppKit 화면 갱신과 Core Animation 제출까지 걸린 시간입니다. 입력 장치 지연, WindowServer 합성, 모니터 출력은 포함하지 않습니다. CPU 시간은 프로세스 누계 차이입니다. GPU 값은 Mach의 task_gpu_utilisation 원시 카운터 차이로, 0이더라도 시스템 전체의 GPU 작업이 없다는 의미는 아닙니다.

## 갱신 방식

화면 작성자는 세 운영체제에서 동일한 `Ui`와 `Application`을 사용합니다. 이벤트가 들어오면 가벼운 Rust 화면 설명을 계산하고, `Ui::reuse_from`이 이전 설명과 비교해 기존 컨트롤을 연결합니다. 동일한 입력란은 값이 바뀐 경우에만 동기화합니다. 행 버튼 위에 놓인 라벨에서 얻은 접근성 이름도 비교합니다.

운영체제 컨트롤은 각 플랫폼의 UI 스레드에서만 변경합니다. `render`, `dispatch`, `edit`도 그 스레드에서 실행되므로 파일 열기, 네트워크 대기, 디코딩 같은 작업을 이 콜백에서 동기로 수행하지 마십시오. 시스템 서비스는 사용자 조작으로 실행합니다.

세 플랫폼의 `--benchmark`는 동일한 실행 파일에서 비교용 전체 재생성 모드와 기본 부분 갱신 모드를 차례대로 측정합니다. created는 측정 구간에서 새로 만든 화면 요소 수입니다. 루트와 AppKit 내부 하위 뷰는 제외됩니다.

`Application::scene_key`는 자주 재방문하는 화면의 식별자를 선택적으로 제공합니다. 세 플랫폼은 비활성 화면을 최대 두 개까지 유지하고 다시 표시하기 전에 현재 모델과 대조합니다. 암호 필드가 있는 화면은 보관하지 않습니다. 다른 플랫폼에서도 화면 코드를 그대로 사용하며 캐시 여부에 따라 동작이 달라지지 않아야 합니다. 벤치마크의 first_pair_ms는 각 시나리오 시작 시 첫 왕복으로, 미리 열었던 화면이 포함될 수 있습니다.

## Windows와 Linux의 갤러리 검증

`--verify`는 기본 화면과 메뉴, 보기 방식, 목록 등 추가 상태에서 컨트롤을 하나씩 작동시키고 공통 모델이 예상한 화면과 대조합니다. Windows는 `NARU_REPORT`에 출력 파일 경로를 지정하고 Linux는 표준 출력을 저장합니다. 화면에 변화가 없는 동작은 같은 화면 선택 등도 포함하므로 별도로 확인합니다. 원본 앱과의 대조 범위는 [Bingo](BINGO-COVERAGE.md)와 [Flit](FLIT-COVERAGE.md)에 있습니다.

`--benchmark`는 Win32 다시 그리기와 GDI 제출, GTK3 크기 재계산과 그리기 요청 처리까지 측정합니다. 한글 문자열 편집은 확정된 텍스트 기준입니다. 실제 입력기 조합과 화면 합성, GPU 사용률은 별도로 측정해야 합니다.

## 구성 요소 갤러리

상단 구성 요소 버튼을 누르고 화면 목록을 엽니다. 실행 파일에 `ui.choices`처럼 화면 ID를 전달해도 됩니다. 세 운영체제에서 같은 코드를 사용합니다.

```rust
use naru_ui::{Icon, State, Style, Ui, forms::SliderRange};
fn controls(ui: &mut Ui, state: &State) {
    ui.icon([16, 16, 24, 24], Icon::Settings, Style::Accent);
    ui.switch([52, 14, 200, 32], "알림", "toggle:notify", state.on("notify"));
    ui.range_slider([16, 74, 360, 54], "음량", "volume", SliderRange::new(0, 100, 50).unwrap());
}
```

`Application::dispatch`에서 해당 동작을 처리합니다. 예를 들어 `toggle:notify`에 `state.toggle("notify")`를 연결하고 슬라이더는 `Application::edit`에서 값을 저장한 다음 `change:volume`에서 후속 작업을 실행합니다. 포인터 입력은 `Ui::gestures`의 Gesture 바인딩으로 등록합니다. `Application::animating`이 참이면 100ms마다 `tick`을 요청합니다. 일반 화면에서는 타이머를 사용하지 않습니다.

| 화면 ID (ui. 접두사) | 예제와 구현 범위 |
|---|---|
| navigation, details | 사이드바, 도구 모음, 탭, 경로, 명령 목록, 빈 화면, 아코디언, 접기, 그룹, 속성 목록, 전체 창의 밝은색과 어두운색 전환 |
| overlays, tokens | 화면 내부 대화상자, 시트, 경고, 알림, 팝오버, 호버 카드, 도움말, 아바타, 태그, 배지, 표식, 바로 가기 표시, 링크, 캐러셀 |
| messages, activity, code | 시스템 파일 선택과 로컬 첨부, 말풍선, 메시지 기록 이동, 진행 표시, 스피너, 스켈레톤, 반짝임, 상태 표시줄, Rust 토큰 강조와 이전 문서의 여러 줄 변경 비교 |
| options, numbers, choices | 스위치, 라디오 그룹, 평점, 연속 범위 슬라이더, 숫자 입력, 스테퍼, 선택 목록, 검색용 콤보박스 |
| calendar, colors, lines, form | 날짜와 시간, RGB, 여러 줄 네이티브 편집기와 실행 취소 및 다시 실행, 폼 검증, 설문, 설정 |
| datatable, virtual, tree, dock, charts | 표, 정렬, 필터, 다중 선택, 페이지, 10만 행 중 14행 생성, 트리, 도킹, 드래그, 분할, 격자, 막대와 산점도 |
| media, images, frames, video | 픽셀 캔버스, PPM P3/P6, PNG, JPEG, SVG 경로와 변환, RGB 프레임 시퀀스, 로컬 영상과 소리 재생, 일시 정지, 탐색과 음소거 |
| icons, system | 74개 아이콘, 클립보드, 기본 메뉴, 음성 읽기, 접근성 알림 |

`Icon::ALL`은 SF Symbols, Segoe Fluent Icons 또는 MDL2, 현재 GTK 테마를 사용합니다. 플랫폼이 지원하는 유사 아이콘을 공유하기도 합니다. 시스템 화면에서 직접 복사하면 실제 클립보드가 바뀝니다. 자동 진단은 클립보드·음성·메뉴 등 시스템 작업을 실행하지 않고 모델과 버튼 전달만 검사합니다. 접근성 알림의 실제 낭독은 보조 기술과 설정에 따라 다릅니다.

`--components`는 구성 요소만 검사하고 `--component-bench`는 같은 상태를 5회 반복합니다. TIME 레코드는 상태, 요소 순번, 동작부터 네이티브 그리기 제출까지의 밀리초, 동작 이름 순입니다. 입력란의 측정 시작점은 값 설정 후 제출입니다. `--verify`에는 Bingo와 Flit도 포함됩니다. Mac도 대상 컨트롤을 호출한 결과를 모델과 대조합니다.

`Ui::apply_theme`는 화면 조립 후 한 번 호출합니다. 시스템 색과 사용자 이미지의 색은 별개입니다. `Ui::text_area`는 AppKit NSTextView, Windows RichEdit, GTK TextView로 연결됩니다. `Ui::radio_group`은 화살표로 이동합니다. Windows는 스위치를 누름 상태를 유지하는 토글 버튼으로 표시합니다.

파일 첨부는 로컬 파일 경로와 메타데이터를 사용하며 외부 전송을 하지 않습니다. 이미지 파일 읽기와 디코딩은 작업 스레드에서 실행합니다. SVG는 운영체제 글꼴과 내장 PNG, JPEG를 사용하며 외부 파일과 네트워크 주소는 열지 않습니다. 동영상은 AVKit, Media Foundation, GStreamer의 설치된 코덱을 사용합니다. Linux는 GStreamer playbin과 gtksink 플러그인이 필요합니다.

`--system-check <새 로그 경로> <로컬 영상 절대 경로>`는 활성 창에서 한글 클립보드 왕복, 접근성 알림, 음성 합성 요청, 실제 영상 진행과 일시 정지, 탐색, 재생 재개를 검사합니다. Mac은 임시 시스템 클립보드를 쓰고 Windows와 GTK는 비어 있는 QA 클립보드를 사용합니다. 이 명령은 소리를 재생합니다. 접근성 알림과 음성 요청 결과만으로 실제 낭독을 판정할 수 없습니다.

Windows에서 `NARU_TRACE_ACTIONS=1`과 `--verify`를 사용하면 각 이벤트를 처리한 뒤 네이티브 상태와 모델의 대조 결과가 CHECK 행에 남습니다. `gallery/src/windows-16fa9a7.tsv`에는 기존 190건의 상태와 번호, 이벤트, 원인이 있습니다. `--icons-bench`는 아이콘 화면만 같은 횟수로 검사합니다. GTK는 `--component-bench`에서 GTK_PHASE 행으로 갱신 시간과 생성, 제거, 재사용 수를 출력합니다. 같은 실행 파일에서 `NARU_DIAGNOSTIC_GTK_RECREATE=1`로 내용이 달라진 위젯을 다시 생성하는 비교 측정을 할 수 있습니다.
