use crate::{Button, Fill, State, Style, Ui};

mod desktop;
mod home;
mod terminal;
mod variants;

pub const PAGES: &[(&str, &str)] = &[
    ("flit.home", "내 기기"),
    ("flit.favorites", "즐겨찾기"),
    ("flit.recent", "최근 접속"),
    ("flit.groups", "내 기기 그룹"),
    ("flit.shared_in", "내가 공유받은 컴퓨터"),
    ("flit.shared_out", "내가 공유한 컴퓨터"),
    ("flit.invite", "다른 사람 초대"),
    ("flit.relay_help", "중계 서버 도움말"),
    ("flit.relay_flit", "Flit 중계 서버"),
    ("flit.relay", "직접 중계"),
    ("flit.account", "계정"),
    ("flit.settings", "설정"),
    ("flit.access_rules", "접속 규칙"),
    ("flit.login", "로그인"),
    ("flit.email", "이메일로 로그인"),
    ("flit.register", "이메일 회원가입"),
    ("flit.reset", "비밀번호 재설정"),
    ("flit.plan", "요금제"),
    ("flit.license", "라이선스 키"),
    ("flit.update", "업데이트"),
    ("flit.permissions", "시스템 권한"),
    ("flit.host", "화면 보내기"),
    ("flit.connect", "원격 컴퓨터에 접속"),
    ("flit.approval", "원격 제어 요청"),
    ("flit.access", "접속 정보"),
    ("flit.connection", "연결 정보"),
    ("flit.keys", "키 설정"),
    ("flit.viewer", "원격 화면"),
    ("flit.files", "파일"),
    ("flit.pen", "펜 입력"),
    ("flit.gamepad", "가상 게임패드"),
    ("flit.terminal", "터미널"),
    ("flit.term_computers", "터미널 컴퓨터"),
    ("flit.term_palette", "빠른 이동"),
    ("flit.term_agents", "에이전트"),
    ("flit.term_notices", "알림 센터"),
    ("flit.term_history", "세션 기록"),
    ("flit.term_scm", "소스 제어"),
    ("flit.term_diff", "변경 내용"),
    ("flit.term_worktree", "워크트리"),
    ("flit.term_usage", "사용량"),
    ("flit.term_profiles", "터미널 프로필"),
    ("flit.term_settings", "터미널 설정"),
    ("flit.term_themes", "터미널 테마"),
    ("flit.tray", "트레이 메뉴"),
    ("flit.linux", "Linux 권한"),
    ("flit.copy", "클립보드 파일 복사"),
    ("flit.guest", "접속 중인 손님"),
    ("flit.viewer_displays", "모니터 및 배율"),
    ("flit.viewer_quality", "화질 및 프레임률"),
    ("flit.viewer_mode", "소리 및 제어"),
    ("flit.viewer_tabs", "접속 탭과 창"),
    ("flit.device_rules", "기기별 접속 설정"),
    ("flit.group_devices", "기기 그룹 이동"),
    ("flit.share_expiry", "공유 만료 및 종료"),
    ("flit.term_attach", "터미널 파일 첨부"),
    ("flit.term_layout", "터미널 작업공간"),
    ("flit.term_blocks", "터미널 명령 블록"),
    ("flit.term_cleanup", "세션 기록 정리"),
];

pub fn render(s: &State, u: &mut Ui) {
    u.panel([0, 0, 1120, 700], Fill::Canvas, 0);
    match s.page.as_str() {
        "flit.tray" | "flit.linux" | "flit.copy" | "flit.guest" => crate::states::draw(s, u),
        "flit.viewer" => desktop::viewer(s, u),
        "flit.files" => desktop::files(s, u),
        "flit.terminal" => terminal::shell(s, u),
        "flit.viewer_displays"
        | "flit.viewer_quality"
        | "flit.viewer_mode"
        | "flit.viewer_tabs"
        | "flit.device_rules"
        | "flit.group_devices"
        | "flit.share_expiry"
        | "flit.term_attach"
        | "flit.term_layout"
        | "flit.term_blocks"
        | "flit.term_cleanup" => variants::draw(s, u),
        page if page.starts_with("flit.term_") => terminal::page(s, u),
        "flit.home" | "flit.favorites" | "flit.recent" | "flit.groups" | "flit.shared_in"
        | "flit.shared_out" | "flit.invite" | "flit.relay_help" | "flit.relay_flit"
        | "flit.relay" | "flit.account" | "flit.settings" | "flit.access_rules" => {
            home::render(s, u)
        }
        _ => desktop::page(s, u),
    }
    let dropdown = s.get("flit.dropdown");
    if !dropdown.is_empty() {
        let prefix = format!("option:{dropdown}|");
        if let Some(first) = u
            .items
            .iter()
            .position(|item| item.action.starts_with(&prefix))
            && first > 0
        {
            let count = u.items[first..]
                .iter()
                .take_while(|item| item.action.starts_with(&prefix))
                .count();
            let menu: Vec<_> = u.items.drain(first - 1..first + count).collect();
            u.items.extend(menu);
        }
    }
}

pub fn action(s: &mut State, a: &str) {
    if let Some(setting) = a.strip_prefix("option:") {
        if let Some((key, value)) = setting.split_once('|') {
            s.set(key, value);
            s.set("flit.dropdown", "");
            s.status = "변경 사항을 적용했습니다.".into();
        }
    } else if let Some(key) = a.strip_prefix("dropdown:") {
        let next = if s.get("flit.dropdown") == key {
            ""
        } else {
            key
        };
        s.set("flit.dropdown", next);
    } else if let Some(device) = a.strip_prefix("device:") {
        if let Some((page, name)) = device.split_once('|') {
            s.set("flit.device", name);
            s.go(page);
        }
    } else if let Some(key) = a.strip_prefix("remember:") {
        s.toggle(key);
        s.status = "변경 사항을 저장했습니다.".into();
    } else if !home::action(s, a) && !desktop::action(s, a) && !variants::action(s, a) {
        terminal::action(s, a);
    }
}

fn title(u: &mut Ui, x: i32, name: &str, description: &str) {
    u.text([x, 26, 1092 - x, 36], name, Style::Title);
    if !description.is_empty() {
        u.text([x, 68, 1092 - x, 25], description, Style::Muted);
    }
}

fn panel(u: &mut Ui, x: i32, y: i32, w: i32, h: i32, label: &str) {
    u.panel([x, y, w, h], Fill::Card, 12);
    if !label.is_empty() {
        u.text([x + 18, y + 13, w - 36, 24], label, Style::Heading);
    }
}

fn link(u: &mut Ui, r: [i32; 4], name: &str, page: &str, style: Button) {
    u.button(r, name, format!("go:{page}"), style);
}

fn default<'a>(s: &'a State, key: &str, fallback: &'a str) -> &'a str {
    let value = s.get(key);
    if value.is_empty() { fallback } else { value }
}

fn device_id(s: &State) -> &str {
    default(s, "flit.device", "Studio Mac mini")
}

fn device_name<'a>(s: &'a State, id: &'a str) -> &'a str {
    default(s, &format!("flit.name.{id}"), id)
}

fn device(s: &State) -> &str {
    device_name(s, device_id(s))
}

fn favorite(s: &State, id: &str) -> bool {
    match s.get(&format!("flit.favorite.{id}")) {
        "1" => true,
        "0" => false,
        _ => id == "Studio Mac mini",
    }
}

fn caption(u: &mut Ui, r: [i32; 4], label: &str, placeholder: &str, key: &str, secret: bool) {
    let [x, y, w, h] = r;
    u.text([x, y, w, 22], label, Style::Body);
    u.field([x, y + 26, w, h], placeholder, key, secret);
}

fn options(u: &mut Ui, s: &State, rect: [i32; 4], key: &str, items: &[&str]) {
    let [x, y, w, h] = rect;
    let current = default(s, key, items[0]);
    u.button(
        rect,
        format!("{current}   ⌄"),
        format!("dropdown:{key}"),
        Button::Normal,
    );
    if s.get("flit.dropdown") == key {
        let menu_h = items.len() as i32 * 34 + 8;
        let top = if y + h + menu_h > 695 {
            y - menu_h - 4
        } else {
            y + h + 4
        };
        u.panel([x, top, w, menu_h], Fill::Sidebar, 8);
        for (i, name) in items.iter().enumerate() {
            let style = if *name == current {
                Button::ActiveRow
            } else {
                Button::Row
            };
            u.button(
                [x + 4, top + 4 + i as i32 * 34, w - 8, 34],
                *name,
                format!("option:{key}|{name}"),
                style,
            );
        }
    }
}

fn line(u: &mut Ui, x: i32, y: i32, w: i32) {
    u.panel([x, y, w, 1], Fill::Line, 0);
}

pub(super) use desktop::viewer as remote;

#[cfg(test)]
mod tests {
    use crate::{Application, Gallery, Kind};

    fn click(app: &mut Gallery, id: &str) {
        let ui = app.render();
        assert!(
            ui.items.iter().any(|item| item.event() == id),
            "missing action {id:?} on {}",
            app.state.page
        );
        app.dispatch(id);
    }

    fn contains(app: &Gallery, text: &str) -> bool {
        app.render()
            .items
            .iter()
            .any(|item| item.text.contains(text))
    }

    #[test]
    fn viewer_controls_update_the_viewer_and_remember_tab_state() {
        let mut app = Gallery::open("flit.home");
        click(&mut app, "device:flit.connect|Studio Mac mini");
        click(&mut app, "flit.connect_start");
        assert_eq!(app.state.page, "flit.viewer");
        click(&mut app, "go:flit.viewer_displays");
        click(&mut app, "dropdown:flit.resolution");
        click(&mut app, "option:flit.resolution|2560 × 1440");
        click(&mut app, "dropdown:flit.monitor");
        click(&mut app, "option:flit.monitor|모니터 2");
        click(&mut app, "go:flit.viewer");
        assert!(contains(&app, "모니터 2  /  2560 × 1440"));
        click(&mut app, "go:flit.viewer_quality");
        click(&mut app, "dropdown:flit.fps");
        click(&mut app, "option:flit.fps|30 fps");
        click(&mut app, "go:flit.viewer");
        assert!(contains(&app, "30 fps"));
        click(&mut app, "go:flit.viewer_tabs");
        click(&mut app, "toggle:flit.detached");
        assert!(contains(&app, "분리된 창"));
        click(&mut app, "toggle:flit.detached");
        assert!(contains(&app, "기본 창의 접속 탭"));
    }

    #[test]
    fn file_selection_survives_validation_and_has_transfer_lifecycle() {
        let mut app = Gallery::open("flit.files");
        click(&mut app, "flit.file_send");
        assert_eq!(app.state.status, "전송할 항목을 선택하십시오.");
        click(&mut app, "flit.file_open:0|Documents");
        assert!(contains(&app, "현재 위치  /  Documents"));
        assert!(contains(&app, "meeting.txt"));
        click(&mut app, "toggle:flit.file_0_2");
        click(&mut app, "flit.file_send");
        assert!(contains(&app, "보내는 중  /  항목 1개"));
        let progress = |app: &Gallery, expected| {
            app.render()
                .items
                .iter()
                .any(|it| it.kind == Kind::Progress(expected))
        };
        assert!(progress(&app, 0.45));
        click(&mut app, "flit.transfer_cancel");
        assert!(progress(&app, 0.0));
        click(&mut app, "flit.transfer_clear");
        click(&mut app, "flit.file_select:1");
        click(&mut app, "flit.file_receive");
        click(&mut app, "flit.transfer_done");
        assert!(contains(&app, "전송 완료  /  항목 4개"));
        assert!(progress(&app, 1.0));
    }

    #[test]
    fn device_options_sharing_group_and_confirmation_have_independent_state() {
        let mut app = Gallery::open("flit.access");
        click(&mut app, "go:flit.device_rules");
        click(&mut app, "dropdown:flit.display.Studio Mac mini");
        click(
            &mut app,
            "option:flit.display.Studio Mac mini|물리 디스플레이",
        );
        click(&mut app, "go:flit.access");
        assert!(contains(&app, "물리 디스플레이"));
        click(&mut app, "go:flit.group_devices");
        click(&mut app, "dropdown:flit.group.Studio Mac mini");
        click(&mut app, "option:flit.group.Studio Mac mini|개발");
        assert_eq!(app.value("flit.group.Studio Mac mini"), "개발");
        click(&mut app, "go:flit.groups");
        click(&mut app, "dropdown:flit.group_filter");
        click(&mut app, "option:flit.group_filter|개발");
        assert!(contains(&app, "Studio Mac mini"));
        app.dispatch("go:flit.shared_out");
        click(&mut app, "go:flit.share_expiry");
        click(&mut app, "dropdown:flit.share_expiry");
        click(&mut app, "option:flit.share_expiry|1일");
        click(&mut app, "toggle:flit.share_confirm");
        assert!(contains(&app, "공유 종료 확인"));
        click(&mut app, "flit.share_revoke");
        click(&mut app, "go:flit.shared_out");
        assert!(contains(&app, "허용한 계정 없음"));
    }

    #[test]
    fn terminal_attachment_does_not_submit_and_cleanup_can_restore() {
        let mut app = Gallery::open("flit.terminal");
        click(&mut app, "flit.term_command");
        assert_eq!(app.state.status, "실행할 명령을 입력하십시오.");
        click(&mut app, "go:flit.term_attach");
        click(&mut app, "dropdown:flit.attach_file");
        click(&mut app, "option:flit.attach_file|회의록.txt");
        click(&mut app, "flit.attach_start");
        click(&mut app, "flit.attach_cancel");
        assert_eq!(app.value("flit.attachment"), "");
        click(&mut app, "flit.attach_start");
        click(&mut app, "flit.attach_done");
        click(&mut app, "go:flit.terminal");
        assert!(contains(&app, "첨부/회의록.txt"));
        assert_eq!(app.value("flit.command"), "");
        click(&mut app, "go:flit.term_history");
        click(&mut app, "go:flit.term_cleanup");
        click(&mut app, "flit.cleanup_preview");
        click(&mut app, "flit.cleanup_move");
        click(&mut app, "go:flit.term_history");
        assert!(!contains(&app, "flit-desktop"));
        click(&mut app, "go:flit.term_cleanup");
        click(&mut app, "flit.cleanup_restore");
        click(&mut app, "go:flit.term_history");
        assert!(contains(&app, "flit-desktop"));
    }

    #[test]
    fn terminal_palette_and_view_preferences_have_feedback() {
        let mut app = Gallery::open("flit.terminal");
        click(&mut app, "go:flit.term_blocks");
        click(&mut app, "toggle:flit.block_folded");
        assert!(contains(&app, "출력 3줄 접힘"));
        assert!(!contains(&app, "modified: core/src/lib.rs"));
        click(&mut app, "go:flit.terminal");
        click(&mut app, "go:flit.term_layout");
        app.edit("flit.workspace_name", "테스트 작업공간".into());
        click(&mut app, "flit.workspace_save");
        assert!(contains(&app, "테스트 작업공간"));
        click(&mut app, "go:flit.terminal");
        click(&mut app, "go:flit.term_palette");
        click(&mut app, "submit:flit.term_query");
        assert_eq!(app.state.status, "검색어를 입력하십시오.");
        app.edit("flit.term_query", "해당 항목 없음".into());
        click(&mut app, "submit:flit.term_query");
        assert_eq!(app.state.status, "일치하는 항목이 없습니다.");
        app.edit("flit.term_query", "테마".into());
        click(&mut app, "submit:flit.term_query");
        assert_eq!(app.state.page, "flit.term_themes");
    }
}
