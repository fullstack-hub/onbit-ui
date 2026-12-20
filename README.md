# Naru UI

Rust의 화면 모델을 macOS AppKit, Windows Win32, Linux GTK 3 컨트롤에 연결합니다. GPUI, 브라우저 엔진, 별도 폰트 파일을 포함하지 않습니다. Linux에는 GTK 3 공유 라이브러리가 필요합니다.

## 구성

- `naru-core`에 화면 요소, 좌표, 상태, 이벤트 및 `Application` 인터페이스가 있습니다.
- `naru-platform`이 네이티브 창과 컨트롤 수명, 입력 이벤트를 관리합니다.
- `naru-ui`가 공통 API와 `run` 진입점을 제공합니다.
- `gallery`가 예제 앱입니다. Bingo 46개와 Flit Desktop 48개 화면을 상단의 제품 버튼과 화면 목록에서 선택합니다. 상태 초기화는 두 제품의 예제 데이터를 지웁니다.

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
