//! Product menus and transient states. All operations stay inside the gallery.
use super::*;

fn menu(u: &mut Ui, title: &str, rows: &[(&str, &str)]) {
    let x = 394;
    u.panel([x, 84, 332, 96 + rows.len() as i32 * 47], Fill::Card, 16);
    u.text([x + 22, 103, 290, 32], title, Style::Heading);
    u.panel([x + 20, 146, 292, 1], Fill::Line, 0);
    for (i, (text, action)) in rows.iter().enumerate() {
        u.button(
            [x + 14, 156 + i as i32 * 47, 304, 42],
            *text,
            *action,
            Button::Row,
        );
    }
}
fn sheet(u: &mut Ui, icon: &str, title: &str, message: &str) {
    u.panel([264, 166, 592, 340], Fill::Card, 16);
    u.icon([294, 194, 38, 38], icon, Style::Accent);
    u.text([294, 246, 536, 40], title, Style::Title);
    u.text([294, 297, 536, 45], message, Style::Body);
    u.panel([294, 417, 532, 1], Fill::Line, 0);
}
fn footer(u: &mut Ui, cancel: &str, label: &str, action: &str) {
    u.button([502, 442, 124, 34], cancel, "back", Button::Normal);
    u.button([638, 442, 188, 34], label, action, Button::Primary);
}
pub fn draw(s: &State, u: &mut Ui) {
    u.panel([0, 0, 1120, 700], Fill::Canvas, 0);
    match s.page.as_str() {
        "bingo.menu" => menu(
            u,
            "Bingo",
            &[
                ("Bingo 정보", "go:bingo.about"),
                ("새 창", "go:bingo.explorer"),
                ("새 폴더", "go:bingo.new-folder"),
                ("빠른 보기", "go:bingo.preview"),
                ("서버 연결", "go:bingo.server"),
                ("설정", "go:bingo.settings"),
                ("업데이트 확인", "go:bingo.update"),
                ("도움말", "go:bingo.help"),
            ],
        ),
        "bingo.access" => {
            sheet(
                u,
                "lock.shield",
                "전체 디스크 접근 권한",
                "보호된 폴더까지 검색하려면 전체 디스크 접근을 허용하십시오.",
            );
            u.check(
                [294, 358, 388, 32],
                "다시 묻지 않기",
                "toggle:b.suppress",
                s.on("b.suppress"),
            );
            footer(
                u,
                "나중에",
                "시스템 설정 열기",
                "status:예제에서는 시스템 설정을 변경하지 않습니다.",
            );
        }
        "bingo.denied" => {
            sheet(
                u,
                "folder.badge.minus",
                "폴더를 읽을 수 없음",
                "이 폴더에 접근할 권한이 없습니다. 접근 권한을 확인하십시오.",
            );
            u.text(
                [294, 358, 520, 30],
                "홈  /  라이브러리  /  Mail",
                Style::Mono,
            );
            footer(u, "닫기", "접근 권한 확인", "go:bingo.access");
        }
        "bingo.prompt" => {
            sheet(
                u,
                "sparkles",
                "의미 검색 모델 설치",
                "파일 내용을 바탕으로 관련 문서를 찾으려면 검색 모델이 필요합니다.",
            );
            u.check(
                [294, 358, 388, 32],
                "다시 표시하지 않기",
                "toggle:b.skip",
                s.on("b.skip"),
            );
            footer(u, "나중에", "모델 설치 화면 열기", "go:bingo.semantic");
        }
        "flit.tray" => menu(
            u,
            "Flit Desktop    ·    연결 중",
            &[
                ("내 기기", "go:flit.home"),
                ("화면 보내기", "go:flit.host"),
                ("원격 화면", "go:flit.viewer"),
                ("현재 접속 상태", "go:flit.guest"),
                ("파일 전송", "go:flit.files"),
                ("시스템 권한", "go:flit.permissions"),
                ("Linux 권한", "go:flit.linux"),
                ("설정", "go:flit.settings"),
            ],
        ),
        "flit.linux" => {
            u.text([164, 78, 780, 46], "Linux 권한 및 구성 요소", Style::Title);
            u.text(
                [164, 133, 780, 30],
                "이 컴퓨터에 접속할 때 필요한 항목입니다. 변경은 예제에만 적용됩니다.",
                Style::Muted,
            );
            for (i, (name, detail, key)) in [
                ("화면 공유", "화면을 선택하고 공유를 허용합니다.", "screen"),
                (
                    "입력 장치",
                    "원격 키보드와 마우스 제어를 허용합니다.",
                    "input",
                ),
                (
                    "같은 네트워크",
                    "로컬 네트워크에서 직접 연결을 허용합니다.",
                    "network",
                ),
            ]
            .iter()
            .enumerate()
            {
                let y = 192 + i as i32 * 116;
                let key = format!("linux.{key}");
                u.panel([164, y, 792, 102], Fill::Card, 12);
                u.text([186, y + 16, 450, 30], *name, Style::Heading);
                u.text([186, y + 51, 540, 30], *detail, Style::Muted);
                u.check(
                    [764, y + 32, 164, 34],
                    "허용",
                    format!("toggle:{key}"),
                    s.on(&key),
                );
            }
            u.button(
                [796, 572, 160, 34],
                "설정으로 이동",
                "go:flit.settings",
                Button::Primary,
            );
        }
        "flit.copy" => {
            flit::remote(s, u);
            let state = s.get("copy");
            let (title, detail, p) = match state {
                "done" => ("복사 완료", "파일 3개를 복사했습니다.", 1.),
                "stop" => ("복사 취소됨", "전송이 중단되었습니다.", 0.),
                _ => (
                    "파일 3개 복사 중",
                    "Desktop preview.png     12초 남음",
                    0.62,
                ),
            };
            u.panel([314, 259, 492, 155], Fill::Card, 14);
            u.icon([339, 281, 25, 25], "doc.on.doc", Style::Accent);
            u.text([380, 277, 270, 32], title, Style::Heading);
            u.progress([339, 319, 440, 16], p);
            u.text([339, 351, 300, 28], detail, Style::Muted);
            if state.is_empty() {
                u.button([690, 277, 91, 32], "취소", "copy:stop", Button::Normal);
                u.button([663, 349, 118, 32], "완료 보기", "copy:done", Button::Plain);
            } else {
                u.button([663, 349, 118, 32], "다시 시작", "copy:", Button::Plain);
                u.button([690, 277, 91, 32], "닫기", "back", Button::Normal);
            }
        }
        "flit.guest" => {
            flit::remote(s, u);
            u.panel([321, 122, 478, 54], Fill::Card, 12);
            u.text(
                [338, 132, 310, 32],
                "Minji Kim 님이 화면을 보고 있습니다.",
                Style::Body,
            );
            u.button(
                [658, 132, 124, 32],
                "연결 종료",
                "go:flit.home",
                Button::Danger,
            );
            u.panel([378, 382, 234, 10], Fill::Amber, 5);
            u.icon([609, 382, 24, 24], "cursorarrow", Style::White);
            u.panel([629, 404, 107, 28], Fill::Blue, 7);
            u.text([641, 406, 92, 24], "Minji Kim", Style::White);
        }
        _ => unreachable!(),
    }
}
