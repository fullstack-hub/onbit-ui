use super::*;

pub fn page(s: &State, u: &mut Ui) {
    match s.page.as_str() {
        "flit.login" | "flit.email" | "flit.register" | "flit.reset" => auth(s, u),
        "flit.connect" => connect(s, u),
        "flit.access" | "flit.connection" => connection(s, u),
        "flit.keys" | "flit.pen" | "flit.gamepad" => controls(s, u),
        _ => dialogs(s, u),
    }
}

fn dialog(u: &mut Ui, w: i32, h: i32, icon: &str, heading: &str, note: &str) -> (i32, i32) {
    let x = (1120 - w) / 2;
    let y = (700 - h) / 2;
    panel(u, x, y, w, h, "");
    u.panel([x + 25, y + 25, 46, 46], Fill::Tint, 12);
    u.icon([x + 34, y + 34, 28, 28], icon, Style::Accent);
    u.text([x + 87, y + 25, w - 110, 44], heading, Style::Title);
    if !note.is_empty() {
        u.text([x + 26, y + 93, w - 52, 25], note, Style::Muted);
    }
    (x + 26, y + 133)
}

fn auth(s: &State, u: &mut Ui) {
    let page = s.page.as_str();
    let heading = PAGES
        .iter()
        .find(|(id, _)| *id == page)
        .map_or("로그인", |(_, name)| name);
    let (x, y) = dialog(
        u,
        508,
        535,
        "person.crop.circle",
        heading,
        if page == "flit.login" {
            "언제 어디서나 내 기기에 바로 연결"
        } else if page == "flit.reset" {
            "이메일 인증코드를 받아 새 비밀번호를 설정합니다."
        } else {
            ""
        },
    );
    if page == "flit.login" {
        u.button(
            [x, y + 7, 456, 39],
            "Apple로 계속",
            "flit.auth_apple",
            Button::Normal,
        );
        u.button(
            [x, y + 60, 456, 39],
            "Google로 계속",
            "flit.auth_google",
            Button::Normal,
        );
        u.text([x + 211, y + 118, 60, 24], "또는", Style::Muted);
        link(
            u,
            [x, y + 158, 456, 39],
            "이메일로 로그인",
            "flit.email",
            Button::Primary,
        );
        link(
            u,
            [x, y + 221, 456, 39],
            "회원가입",
            "flit.register",
            Button::Normal,
        );
    } else {
        caption(
            u,
            [x, y - 23, 456, 36],
            "이메일",
            "name@example.com",
            "flit.email_input",
            false,
        );
        if page == "flit.email" {
            caption(
                u,
                [x, y + 51, 456, 36],
                "비밀번호",
                "비밀번호",
                "flit.password",
                !s.on("flit.show_password"),
            );
            u.check(
                [x, y + 120, 233, 32],
                "비밀번호 보기",
                "toggle:flit.show_password",
                s.on("flit.show_password"),
            );
            u.button(
                [x, y + 175, 456, 38],
                "로그인",
                "flit.auth_submit",
                Button::Primary,
            );
            link(
                u,
                [x, y + 231, 213, 35],
                "비밀번호 재설정",
                "flit.reset",
                Button::Plain,
            );
            link(
                u,
                [x + 242, y + 231, 213, 35],
                "회원가입",
                "flit.register",
                Button::Plain,
            );
        } else {
            caption(
                u,
                [x, y + 49, 272, 34],
                "인증코드",
                "이메일 인증코드 6자리",
                "flit.email_code",
                false,
            );
            u.button(
                [x + 284, y + 75, 172, 34],
                "인증코드 받기",
                "flit.auth_code",
                Button::Normal,
            );
            if s.on("flit.demo_code") {
                u.text([x, y + 111, 456, 20], "예제 인증코드 123456", Style::Accent);
            }
            caption(
                u,
                [x, y + 135, 456, 34],
                "새 비밀번호",
                "비밀번호 (8자 이상)",
                "flit.password",
                true,
            );
            caption(
                u,
                [x, y + 206, 456, 34],
                "새 비밀번호 확인",
                "비밀번호 확인",
                "flit.password_confirm",
                true,
            );
            u.button(
                [x, y + 288, 456, 37],
                if page == "flit.register" {
                    "가입 완료"
                } else {
                    "비밀번호 재설정"
                },
                "flit.auth_verify",
                Button::Primary,
            );
        }
    }
    link(
        u,
        [x, y + 346, 116, 34],
        "뒤로",
        if page == "flit.login" {
            "flit.account"
        } else {
            "flit.login"
        },
        Button::Plain,
    );
}

fn connect(s: &State, u: &mut Ui) {
    let name = device(s);
    let (x, y) = dialog(u, 608, 466, "display", "원격 컴퓨터에 접속", name);
    u.panel([x, y + 11, 555, 128], Fill::Tint, 10);
    u.icon([x + 43, y + 28, 70, 60], "laptopcomputer", Style::Accent);
    u.icon(
        [x + 244, y + 45, 54, 30],
        "arrow.left.arrow.right",
        Style::Muted,
    );
    u.icon([x + 430, y + 28, 70, 59], "desktopcomputer", Style::Accent);
    u.text([x + 30, y + 93, 163, 26], "이 컴퓨터", Style::Body);
    u.text([x + 382, y + 93, 160, 26], name, Style::Body);
    u.text([x, y + 162, 540, 27], "모니터 연결 방식", Style::Heading);
    u.text(
        [x, y + 220, 540, 26],
        "원격 화면에 표시할 디스플레이를 선택합니다.",
        Style::Muted,
    );
    link(
        u,
        [x + 306, y + 267, 111, 36],
        "취소",
        "flit.home",
        Button::Normal,
    );
    u.button(
        [x + 430, y + 267, 125, 36],
        "연결",
        "flit.connect_start",
        Button::Primary,
    );
    options(
        u,
        s,
        [x + 292, y + 157, 263, 36],
        "flit.display",
        &["가상 디스플레이", "물리 디스플레이"],
    );
}

fn connection(s: &State, u: &mut Ui) {
    let is_access = s.page == "flit.access";
    title(
        u,
        29,
        if is_access {
            "접속 정보"
        } else {
            "연결 정보"
        },
        device(s),
    );
    panel(
        u,
        29,
        114,
        575,
        451,
        if is_access {
            "기기 정보"
        } else {
            "연결 세부 정보"
        },
    );
    let display_key = format!("flit.display.{}", device_id(s));
    let details = if is_access {
        [
            ("컴퓨터", device(s)),
            (
                "운영체제",
                if device_id(s).contains("Lenovo") {
                    "Windows"
                } else if device_id(s).contains("Ubuntu") {
                    "Linux"
                } else {
                    "macOS"
                },
            ),
            (
                "상태",
                if device_id(s).contains("Ubuntu") {
                    "오프라인"
                } else {
                    "온라인"
                },
            ),
            (
                "접속 방식",
                default(
                    s,
                    &display_key,
                    default(s, "flit.display", "가상 디스플레이"),
                ),
            ),
            ("파일 전송", "사용 가능"),
        ]
    } else {
        [
            ("연결", "직접 연결"),
            ("핑", "12 ms"),
            ("프레임률", "60 fps"),
            ("대역폭", "8.4 Mbps"),
            ("코덱", "H.264"),
        ]
    };
    for (i, (label, value)) in details.iter().enumerate() {
        let y = 174 + 55 * i as i32;
        u.text([48, y, 210, 31], *label, Style::Muted);
        u.text([272, y, 295, 31], *value, Style::Body);
        line(u, 48, y + 42, 536);
    }
    if is_access {
        caption(
            u,
            [48, 456, 358, 35],
            "컴퓨터 이름",
            "이름 변경",
            "flit.rename",
            false,
        );
        u.button(
            [419, 482, 163, 35],
            "이름 저장",
            "flit.rename_save",
            Button::Normal,
        );
        panel(u, 619, 114, 471, 451, "마지막 화면");
        u.panel([637, 167, 433, 251], Fill::Sidebar, 9);
        u.icon([814, 241, 75, 58], "display", Style::Muted);
        u.text(
            [770, 307, 200, 25],
            if s.on(&format!("flit.recent.{}", device_id(s))) {
                "원격 데스크탑"
            } else {
                "저장된 화면 없음"
            },
            Style::Muted,
        );
        u.button(
            [637, 453, 198, 36],
            if favorite(s, device_id(s)) {
                "즐겨찾기에서 삭제"
            } else {
                "즐겨찾기에 추가"
            },
            "flit.favorite_change",
            Button::Normal,
        );
        link(
            u,
            [909, 453, 161, 36],
            "파일 주고받기",
            "flit.files",
            Button::Normal,
        );
        link(
            u,
            [637, 505, 121, 36],
            "접속 설정",
            "flit.device_rules",
            Button::Normal,
        );
        link(
            u,
            [770, 505, 128, 36],
            "그룹 이동",
            "flit.group_devices",
            Button::Normal,
        );
        link(
            u,
            [909, 505, 161, 36],
            "연결",
            "flit.connect",
            Button::Primary,
        );
    } else {
        panel(u, 619, 114, 471, 451, "접속 도구");
        for (i, (label, page)) in [
            ("키 설정", "flit.keys"),
            ("펜 입력", "flit.pen"),
            ("가상 게임패드", "flit.gamepad"),
            ("파일", "flit.files"),
        ]
        .into_iter()
        .enumerate()
        {
            link(
                u,
                [640, 168 + 60 * i as i32, 425, 40],
                label,
                page,
                Button::Row,
            );
        }
    }
    link(
        u,
        [29, 592, 121, 35],
        "닫기",
        if is_access {
            "flit.home"
        } else {
            "flit.viewer"
        },
        Button::Normal,
    );
}

pub fn viewer(s: &State, u: &mut Ui) {
    u.panel([0, 0, 1120, 700], Fill::Dark, 0);
    u.panel([0, 0, 1120, 102], Fill::Sidebar, 0);
    link(
        u,
        [15, 8, 105, 35],
        "컴퓨터 목록",
        "flit.home",
        Button::Plain,
    );
    link(
        u,
        [133, 8, 210, 35],
        device(s),
        "flit.viewer",
        Button::Selected,
    );
    link(u, [352, 8, 95, 35], "새 접속", "flit.home", Button::Normal);
    for (i, (name, page)) in [
        ("모니터", "flit.viewer_displays"),
        ("화질", "flit.viewer_quality"),
        ("소리·제어", "flit.viewer_mode"),
        ("탭·창", "flit.viewer_tabs"),
    ]
    .into_iter()
    .enumerate()
    {
        link(
            u,
            [463 + 108 * i as i32, 8, 100, 35],
            name,
            page,
            Button::Normal,
        );
    }
    u.icon([937, 15, 21, 21], "waveform.path", Style::Green);
    u.text([963, 11, 139, 27], "직접 연결  12 ms", Style::Muted);
    line(u, 15, 50, 1090);
    link(
        u,
        [17, 60, 119, 33],
        "연결 정보",
        "flit.connection",
        Button::Normal,
    );
    link(u, [146, 60, 72, 33], "파일", "flit.files", Button::Normal);
    u.button(
        [228, 60, 105, 33],
        "클립보드",
        "go:flit.copy",
        Button::Normal,
    );
    link(u, [343, 60, 96, 33], "특수 키", "flit.keys", Button::Normal);
    u.button(
        [449, 60, 126, 33],
        "화면 가리기",
        "toggle:flit.hide_screen",
        if s.on("flit.hide_screen") {
            Button::Selected
        } else {
            Button::Normal
        },
    );
    u.button(
        [980, 60, 124, 33],
        "연결 끊기",
        "flit.disconnect",
        Button::Danger,
    );
    u.panel([45, 124, 1030, 542], Fill::Blue, 13);
    u.panel([65, 147, 158, 37], Fill::Dark, 8);
    u.text([78, 150, 132, 29], "원격 데스크탑", Style::White);
    u.panel([296, 225, 528, 300], Fill::Card, 12);
    u.panel([296, 225, 528, 39], Fill::Sidebar, 10);
    for (i, fill) in [Fill::Red, Fill::Amber, Fill::Green]
        .into_iter()
        .enumerate()
    {
        u.panel([310 + i as i32 * 16, 240, 10, 10], fill, 5);
    }
    u.text([534, 230, 140, 28], "Finder", Style::Body);
    u.panel([296, 264, 119, 261], Fill::Sidebar, 0);
    for (i, label) in ["즐겨찾기", "최근 사용", "문서", "다운로드"]
        .into_iter()
        .enumerate()
    {
        u.text([308, 279 + i as i32 * 40, 98, 27], label, Style::Muted);
    }
    for (i, label) in ["Documents", "Projects", "Downloads"]
        .into_iter()
        .enumerate()
    {
        let x = 432 + i as i32 * 124;
        u.icon([x + 21, 308, 53, 45], "folder.fill", Style::Accent);
        u.text([x, 360, 116, 25], label, Style::Body);
    }
    u.text(
        [70, 630, 530, 22],
        format!(
            "{}  /  {}  /  {}  /  {}",
            default(s, "flit.monitor", "모니터 1"),
            default(s, "flit.resolution", "1920 × 1080"),
            default(s, "flit.fps", "60 fps"),
            default(s, "flit.zoom", "화면에 맞춤"),
        ),
        Style::White,
    );
    if s.on("flit.hide_screen") {
        u.panel([837, 619, 209, 35], Fill::Dark, 8);
        u.text([851, 624, 179, 25], "원격 화면 가리기 활성", Style::White);
    }
    options(
        u,
        s,
        [587, 60, 125, 33],
        "flit.monitor",
        &["모니터 1", "모니터 2", "가상 모니터"],
    );
    options(
        u,
        s,
        [722, 60, 126, 33],
        "flit.quality",
        &["자동", "화질 우선", "반응속도 우선"],
    );
    options(
        u,
        s,
        [858, 60, 112, 33],
        "flit.playback",
        &["실시간 모드", "안정 모드"],
    );
}

pub fn files(s: &State, u: &mut Ui) {
    title(u, 27, "파일", device(s));
    u.icon([882, 39, 18, 18], "circle.fill", Style::Green);
    u.text([907, 34, 155, 27], "연결됨", Style::Green);
    link(u, [1004, 30, 86, 36], "닫기", "flit.home", Button::Normal);
    for (i, (label, key, files)) in [
        (
            "이 기기",
            "flit.local_location",
            [
                "Documents",
                "Downloads",
                "flit-notes.md",
                "sample-image.png",
            ],
        ),
        (
            device(s),
            "flit.remote_location",
            ["Documents", "Downloads", "project.zip", "release-notes.txt"],
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let x = 27 + i as i32 * 540;
        panel(u, x, 104, 522, 395, label);
        let location = default(s, key, "다운로드");
        u.text(
            [x + 17, 153, 320, 27],
            format!("현재 위치  /  {location}"),
            Style::Muted,
        );
        u.button(
            [x + 350, 150, 75, 34],
            "홈",
            format!("flit.file_open:{i}|홈"),
            Button::Normal,
        );
        u.button(
            [x + 432, 150, 72, 34],
            "새로고침",
            "flit.file_refresh",
            Button::Normal,
        );
        line(u, x + 17, 203, 487);
        u.text([x + 46, 210, 230, 23], "이름", Style::Small);
        u.text([x + 321, 210, 70, 23], "크기", Style::Small);
        u.text([x + 390, 210, 116, 23], "수정한 날짜", Style::Small);
        let files = match location {
            "Documents" => ["자료", "이전 버전", "meeting.txt", "report.pdf"],
            "Downloads" => ["자료", "이전 버전", "export.zip", "screenshot.png"],
            _ => files,
        };
        for (j, name) in files.into_iter().enumerate() {
            let y = 247 + j as i32 * 47;
            let file_key = format!("flit.file_{i}_{j}");
            if s.on(&file_key) {
                u.panel([x + 15, y - 4, 489, 41], Fill::Selected, 5);
            }
            u.check(
                [x + 20, y, 261, 34],
                name,
                format!("toggle:{file_key}"),
                s.on(&file_key),
            );
            if j < 2 {
                u.button(
                    [x + 254, y, 55, 33],
                    "열기",
                    format!("flit.file_open:{i}|{name}"),
                    Button::Plain,
                );
            }
            u.text(
                [x + 321, y + 1, 63, 31],
                if j < 2 {
                    "폴더"
                } else if j == 2 {
                    "24 KB"
                } else {
                    "1.8 MB"
                },
                Style::Muted,
            );
            u.text([x + 387, y + 1, 117, 31], "12월 18일", Style::Muted);
            line(u, x + 16, y + 38, 488);
        }
        u.button(
            [x + 17, 448, 141, 33],
            "모두 선택",
            format!("flit.file_select:{i}"),
            Button::Normal,
        );
        u.button(
            [x + 360, 448, 144, 33],
            if i == 0 {
                "보내기 →"
            } else {
                "← 받기"
            },
            if i == 0 {
                "flit.file_send"
            } else {
                "flit.file_receive"
            },
            Button::Primary,
        );
    }
    panel(u, 27, 517, 1062, 142, "전송");
    if s.get("flit.transfer").is_empty() {
        u.text([45, 563, 1010, 31], "전송한 항목 없음", Style::Muted);
    } else {
        u.text([45, 563, 925, 31], s.get("flit.transfer"), Style::Body);
        let phase = s.get("flit.transfer_phase");
        u.progress(
            [45, 607, 748, 8],
            if phase == "active" {
                0.45
            } else if phase == "done" {
                1.0
            } else {
                0.0
            },
        );
        if phase == "active" {
            u.button(
                [808, 590, 113, 35],
                "완료",
                "flit.transfer_done",
                Button::Primary,
            );
            u.button(
                [930, 590, 136, 35],
                "전송 취소",
                "flit.transfer_cancel",
                Button::Normal,
            );
        } else {
            u.button(
                [962, 590, 104, 35],
                "지우기",
                "flit.transfer_clear",
                Button::Normal,
            );
        }
    }
}

fn controls(s: &State, u: &mut Ui) {
    let info = match s.page.as_str() {
        "flit.keys" => (
            "키 설정",
            "원격 컴퓨터로 전달할 키를 설정합니다.",
            "keyboard",
        ),
        "flit.pen" => (
            "펜 입력",
            "입력 필압과 출력 필압을 조정합니다.",
            "pencil.tip",
        ),
        _ => (
            "가상 게임패드",
            "원격 컴퓨터에 표시할 게임패드 버튼을 설정합니다.",
            "gamecontroller",
        ),
    };
    title(u, 29, info.0, info.1);
    panel(u, 29, 121, 1060, 461, "");
    u.icon([54, 147, 43, 43], info.2, Style::Accent);
    if s.page == "flit.keys" {
        u.text([115, 155, 435, 33], "키 조합", Style::Heading);
        u.check(
            [55, 210, 540, 36],
            "시스템 단축키 전달",
            "remember:flit.shortcut_forward",
            s.on("flit.shortcut_forward"),
        );
        u.check(
            [55, 261, 540, 36],
            "한글 전환 키 전달",
            "remember:flit.korean_key",
            s.on("flit.korean_key"),
        );
        for (i, name) in ["Ctrl + Alt + Delete", "Alt + Tab", "Esc"]
            .into_iter()
            .enumerate()
        {
            u.button(
                [55 + 203 * i as i32, 329, 190, 36],
                name,
                format!("flit.send_key:{name}"),
                Button::Normal,
            );
        }
        options(
            u,
            s,
            [55, 397, 393, 37],
            "flit.keyboard_layout",
            &["원격 컴퓨터와 동일", "macOS", "Windows"],
        );
    } else if s.page == "flit.pen" {
        u.text([115, 155, 435, 33], "필압 곡선", Style::Heading);
        u.panel([75, 225, 519, 278], Fill::Tint, 9);
        let weight = if s.on("flit.pen_soft") { 19 } else { 13 };
        let mut x = 112;
        for i in 0..20 {
            let y = 468 - i * weight + i * i / 3;
            u.panel([x, y, 19, 4], Fill::Blue, 2);
            x += 22;
        }
        u.text([256, 510, 300, 30], "입력 필압 (약함 → 강함)", Style::Body);
        u.text([624, 259, 420, 26], "초기 작동압 (IAF)", Style::Heading);
        u.check(
            [624, 320, 400, 34],
            "약한 입력에서 필압 높이기",
            "toggle:flit.pen_soft",
            s.on("flit.pen_soft"),
        );
        u.button(
            [624, 385, 183, 36],
            "기본값으로 복원",
            "flit.pen_reset",
            Button::Normal,
        );
    } else {
        u.text([115, 155, 435, 33], "버튼 배치", Style::Heading);
        for (i, name) in ["위", "왼쪽", "오른쪽", "아래", "A", "B", "X", "Y"]
            .into_iter()
            .enumerate()
        {
            let x = 90 + i as i32 % 4 * 144;
            let y = 234 + (i as i32 / 4) * 84;
            u.button(
                [x, y, 123, 62],
                name,
                format!("flit.gamepad_button:{name}"),
                if s.get("flit.gamepad_button") == name {
                    Button::Selected
                } else {
                    Button::Normal
                },
            );
        }
        u.text([730, 247, 300, 27], "선택한 버튼", Style::Muted);
        u.text(
            [730, 282, 300, 32],
            default(s, "flit.gamepad_button", "선택한 항목 없음"),
            Style::Heading,
        );
    }
    link(
        u,
        [29, 606, 131, 35],
        "원격 화면",
        "flit.viewer",
        Button::Normal,
    );
}

fn dialogs(s: &State, u: &mut Ui) {
    let (icon, heading, message, primary, action, back) = match s.page.as_str() {
        "flit.approval" => (
            "person.badge.shield.checkmark",
            "원격 제어 요청이 왔습니다",
            "Minji Kim (minji@example.com) 님이 이 컴퓨터에 접속을 요청했습니다.",
            "허용",
            "flit.approve",
            "flit.host",
        ),
        "flit.update" => (
            "arrow.down.circle",
            "업데이트",
            "현재 버전의 업데이트 상태를 확인할 수 있습니다.",
            "업데이트 확인",
            "flit.update_check",
            "flit.settings",
        ),
        "flit.license" => (
            "key",
            "라이선스 키",
            "구매한 라이선스 키를 입력합니다.",
            "등록",
            "flit.license_register",
            "flit.account",
        ),
        "flit.plan" => (
            "creditcard",
            "요금제",
            "체험 14일 남음",
            "라이선스 등록",
            "go:flit.license",
            "flit.account",
        ),
        "flit.permissions" => (
            "lock.shield",
            "시스템 권한",
            "원격 제어와 소리 전송에 필요한 권한입니다.",
            "상태 다시 확인",
            "flit.permissions_check",
            "flit.settings",
        ),
        _ => (
            "display",
            "화면 보내기",
            "다른 기기에서 Flit Desktop을 열면 이 컴퓨터에 접속할 수 있습니다.",
            "접속 대기",
            "flit.host_ready",
            "flit.home",
        ),
    };
    let (x, y) = dialog(u, 700, 452, icon, heading, message);
    match s.page.as_str() {
        "flit.plan" => {
            for (i, name) in ["무료 체험", "All-in-One", "플랫폼별"]
                .into_iter()
                .enumerate()
            {
                let bx = x + 217 * i as i32;
                u.panel(
                    [bx, y + 13, 202, 132],
                    if i == 0 {
                        Fill::Selected
                    } else {
                        Fill::Sidebar
                    },
                    9,
                );
                u.text([bx + 13, y + 29, 177, 26], name, Style::Heading);
                u.text(
                    [bx + 13, y + 71, 176, 27],
                    if i == 0 {
                        "현재 이용 중"
                    } else {
                        "영구 이용"
                    },
                    Style::Muted,
                );
            }
        }
        "flit.license" => caption(
            u,
            [x, y + 26, 648, 37],
            "라이선스 키",
            "XXXX-XXXX-XXXX-XXXX",
            "flit.license_key",
            true,
        ),
        "flit.permissions" => {
            for (i, name) in ["화면 기록", "손쉬운 사용", "시스템 오디오"]
                .into_iter()
                .enumerate()
            {
                let y = y + 17 + i as i32 * 43;
                let key = format!("flit.permission_{i}");
                u.check([x, y, 620, 34], name, format!("toggle:{key}"), s.on(&key));
            }
        }
        "flit.host" => {
            u.panel([x, y + 5, 648, 150], Fill::Tint, 9);
            u.icon([x + 37, y + 39, 64, 56], "desktopcomputer", Style::Accent);
            u.text(
                [x + 127, y + 34, 477, 29],
                "Studio MacBook Pro",
                Style::Heading,
            );
            u.text(
                [x + 127, y + 78, 467, 29],
                if s.on("flit.host_waiting") {
                    "접속 대기 중"
                } else {
                    "연결 준비 완료"
                },
                Style::Green,
            );
            link(
                u,
                [x, y + 176, 154, 36],
                "요청 확인",
                "flit.approval",
                Button::Normal,
            );
        }
        "flit.update" => {
            u.text([x, y + 34, 620, 27], "Flit Desktop 3.1", Style::Heading);
            if s.on("flit.update_checked") {
                u.text(
                    [x, y + 78, 620, 27],
                    "예제에서 최신 버전을 사용 중입니다.",
                    Style::Green,
                );
            }
        }
        _ => u.text(
            [x, y + 34, 620, 27],
            default(s, "flit.guest_input", "보기만 허용"),
            Style::Heading,
        ),
    }
    if s.page == "flit.approval" {
        u.button(
            [x + 372, y + 241, 126, 37],
            "거부",
            "flit.decline",
            Button::Danger,
        );
    } else {
        link(u, [x + 372, y + 241, 126, 37], "닫기", back, Button::Normal);
    }
    u.button(
        [x + 514, y + 241, 134, 37],
        primary,
        action,
        Button::Primary,
    );
}

pub fn action(s: &mut State, a: &str) -> bool {
    if let Some((side, place)) = a
        .strip_prefix("flit.file_open:")
        .and_then(|value| value.split_once('|'))
    {
        let key = if side == "0" {
            "flit.local_location"
        } else {
            "flit.remote_location"
        };
        s.set(key, place);
        for j in 0..4 {
            s.set(&format!("flit.file_{side}_{j}"), "0");
        }
        return true;
    }
    if let Some(index) = a.strip_prefix("flit.file_select:") {
        let keys: Vec<_> = (0..4).map(|j| format!("flit.file_{index}_{j}")).collect();
        let selected = keys.iter().all(|key| s.on(key));
        for key in keys {
            s.set(&key, if selected { "0" } else { "1" });
        }
        return true;
    }
    if let Some(name) = a.strip_prefix("flit.gamepad_button:") {
        s.set("flit.gamepad_button", name);
        return true;
    }
    if let Some(name) = a.strip_prefix("flit.send_key:") {
        s.status = format!("예제 원격 화면에 {name} 키를 전달했습니다.");
        return true;
    }
    let status = match a {
        "flit.auth_apple" | "flit.auth_google" => {
            s.set("flit.account_name", "studio@example.com");
            s.set("flit.signed_out", "0");
            s.go("flit.account");
            "예제 계정으로 로그인했습니다."
        }
        "flit.auth_submit" | "submit:flit.email_input" | "submit:flit.password"
            if s.page == "flit.email" =>
        {
            let email = s.get("flit.email_input").trim().to_owned();
            if !valid_email(&email) || s.get("flit.password").is_empty() {
                "이메일과 비밀번호를 입력하십시오."
            } else {
                s.set("flit.account_name", email);
                s.set("flit.signed_out", "0");
                s.set("flit.password", "");
                s.go("flit.account");
                "예제 계정으로 로그인했습니다."
            }
        }
        "flit.auth_code" | "submit:flit.email_input" => {
            if valid_email(s.get("flit.email_input")) {
                s.set("flit.demo_code", "1");
                "예제 인증코드를 만들었습니다."
            } else {
                "올바른 이메일 주소를 입력하십시오."
            }
        }
        "flit.auth_verify"
        | "submit:flit.email_code"
        | "submit:flit.password"
        | "submit:flit.password_confirm" => {
            let password = s.get("flit.password");
            if !s.on("flit.demo_code")
                || s.get("flit.email_code") != "123456"
                || password.chars().count() < 8
                || password != s.get("flit.password_confirm")
            {
                "인증코드와 일치하는 새 비밀번호 (8자 이상)를 확인하십시오."
            } else {
                s.set("flit.demo_code", "0");
                s.set("flit.email_code", "");
                s.set("flit.password", "");
                s.set("flit.password_confirm", "");
                s.go("flit.email");
                "예제의 인증을 완료했습니다."
            }
        }
        "flit.connect_start" => {
            if device_id(s).contains("Ubuntu") {
                "원격 컴퓨터가 오프라인입니다."
            } else {
                s.set(&format!("flit.recent.{}", device_id(s)), "1");
                s.go("flit.viewer");
                "예제 원격 화면에 연결했습니다."
            }
        }
        "flit.disconnect" => {
            s.go("flit.home");
            "연결을 종료했습니다."
        }
        "flit.rename_save" | "submit:flit.rename" => {
            let name = s.get("flit.rename").trim().to_owned();
            if name.is_empty() {
                "컴퓨터 이름을 입력하십시오."
            } else {
                s.set(&format!("flit.name.{}", device_id(s)), name);
                s.set("flit.rename", "");
                "컴퓨터 이름을 저장했습니다."
            }
        }
        "flit.favorite_change" => {
            s.set(
                &format!("flit.favorite.{}", device_id(s)),
                if favorite(s, device_id(s)) { "0" } else { "1" },
            );
            "즐겨찾기를 변경했습니다."
        }
        "flit.file_refresh" => "예제 폴더 목록을 새로고침했습니다.",
        "flit.file_send" | "flit.file_receive" => {
            let left = a == "flit.file_send";
            let side = if left { 0 } else { 1 };
            let count = (0..4)
                .filter(|j| s.on(&format!("flit.file_{side}_{j}")))
                .count();
            if s.get("flit.transfer_phase") == "active" {
                "현재 전송을 먼저 완료하거나 취소하십시오."
            } else if count == 0 {
                "전송할 항목을 선택하십시오."
            } else {
                let direction = if left { "보내는 중" } else { "받는 중" };
                s.set("flit.transfer", format!("{direction}  /  항목 {count}개"));
                s.set("flit.transfer_phase", "active");
                s.set("flit.transfer_count", count.to_string());
                for j in 0..4 {
                    s.set(&format!("flit.file_{side}_{j}"), "0");
                }
                "예제 파일 전송을 시작했습니다."
            }
        }
        "flit.transfer_done" if s.get("flit.transfer_phase") == "active" => {
            s.set(
                "flit.transfer",
                format!("전송 완료  /  항목 {}개", s.get("flit.transfer_count")),
            );
            s.set("flit.transfer_phase", "done");
            "예제 파일 전송을 완료했습니다."
        }
        "flit.transfer_cancel" if s.get("flit.transfer_phase") == "active" => {
            s.set("flit.transfer", "전송 취소");
            s.set("flit.transfer_phase", "canceled");
            "예제 파일 전송을 취소했습니다."
        }
        "flit.transfer_clear" => {
            s.set("flit.transfer_phase", "");
            s.set("flit.transfer", "");
            "전송 내역을 지웠습니다."
        }
        "flit.pen_reset" => {
            s.set("flit.pen_soft", "0");
            "필압을 기본값으로 복원했습니다."
        }
        "flit.host_ready" => {
            s.set("flit.host_waiting", "1");
            "예제 화면에서 접속을 기다리는 중입니다."
        }
        "flit.approve" => {
            s.go("flit.viewer");
            "예제 원격 제어 요청을 허용했습니다."
        }
        "flit.decline" => {
            s.go("flit.host");
            "예제 원격 제어 요청을 거부했습니다."
        }
        "flit.update_check" => {
            s.set("flit.update_checked", "1");
            "예제 업데이트 상태를 확인했습니다."
        }
        "flit.permissions_check" => "예제 권한 상태를 확인했습니다.",
        "flit.license_register" | "submit:flit.license_key" => {
            if s.get("flit.license_key").trim().is_empty() {
                "라이선스 키를 입력하십시오."
            } else {
                s.set("flit.license_key", "");
                "예제 라이선스를 등록했습니다."
            }
        }
        _ => return false,
    };
    s.status = status.into();
    true
}

fn valid_email(email: &str) -> bool {
    email
        .split_once('@')
        .is_some_and(|(name, site)| !name.is_empty() && site.contains('.'))
}
