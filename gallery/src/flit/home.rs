use super::*;

const NAV: &[(&str, &str, &str)] = &[
    ("desktopcomputer", "내 기기", "flit.home"),
    ("star", "즐겨찾기", "flit.favorites"),
    ("clock", "최근 접속", "flit.recent"),
    ("folder", "내 기기 그룹", "flit.groups"),
    ("person.2", "내가 공유받은 컴퓨터", "flit.shared_in"),
    (
        "arrow.up.right.square",
        "내가 공유한 컴퓨터",
        "flit.shared_out",
    ),
    ("info.circle", "도움말", "flit.relay_help"),
    ("cloud", "Flit 중계 서버", "flit.relay_flit"),
    ("server.rack", "직접 중계", "flit.relay"),
    ("person.crop.circle", "계정", "flit.account"),
    ("gearshape", "설정", "flit.settings"),
];

const DEVICES: &[(&str, &str, &str, &str, bool)] = &[
    (
        "Studio MacBook Pro",
        "macOS",
        "laptopcomputer",
        "이 컴퓨터",
        true,
    ),
    ("Studio Mac mini", "macOS", "macmini", "사무실", true),
    (
        "Lenovo Workstation",
        "Windows",
        "desktopcomputer",
        "사무실",
        true,
    ),
    ("Ubuntu Studio", "Linux", "desktopcomputer", "개발", false),
];

fn sidebar(s: &State, u: &mut Ui) {
    u.panel([0, 0, 218, 700], Fill::Sidebar, 0);
    u.panel([217, 0, 1, 700], Fill::Line, 0);
    u.panel([18, 23, 36, 36], Fill::Blue, 9);
    u.icon([25, 29, 22, 22], "bolt.horizontal.fill", Style::White);
    u.text([65, 24, 140, 32], "Flit Desktop", Style::Heading);
    for (label, y) in [
        ("컴퓨터 목록", 84),
        ("공유 컴퓨터", 263),
        ("중계 서버", 371),
        ("계정과 설정", 509),
    ] {
        u.text([22, y, 175, 20], label, Style::Small);
    }
    for (i, (icon, name, page)) in NAV.iter().enumerate() {
        let y = [109, 145, 181, 217, 288, 324, 396, 432, 468, 534, 570][i];
        let active = s.page == *page;
        link(
            u,
            [15, y, 187, 34],
            "",
            page,
            if active {
                Button::ActiveRow
            } else {
                Button::Row
            },
        );
        u.icon(
            [23, y + 7, 20, 20],
            icon,
            if active { Style::Accent } else { Style::Muted },
        );
        u.text(
            [52, y + 3, 143, 28],
            *name,
            if active { Style::Accent } else { Style::Body },
        );
    }
    line(u, 16, 626, 184);
    u.icon([24, 646, 22, 22], "terminal", Style::Muted);
    link(
        u,
        [50, 639, 153, 36],
        "터미널",
        "flit.terminal",
        Button::Row,
    );
}

pub fn render(s: &State, u: &mut Ui) {
    sidebar(s, u);
    match s.page.as_str() {
        "flit.home" | "flit.favorites" | "flit.recent" | "flit.groups" | "flit.shared_in" => {
            computers(s, u)
        }
        "flit.shared_out" | "flit.invite" => sharing(s, u),
        "flit.account" | "flit.settings" | "flit.access_rules" => settings(s, u),
        _ => relay(s, u),
    }
}

fn computers(s: &State, u: &mut Ui) {
    let is_groups = s.page == "flit.groups";
    let is_shared = s.page == "flit.shared_in";
    let name = PAGES
        .iter()
        .find(|(id, _)| *id == s.page)
        .map_or("내 기기", |(_, title)| *title);
    title(
        u,
        250,
        name,
        if is_shared {
            "다른 계정에서 공유받은 컴퓨터에 접속할 수 있습니다."
        } else {
            ""
        },
    );
    u.button(
        [960, 31, 130, 34],
        "새로고침",
        "flit.refresh",
        Button::Normal,
    );
    if is_groups {
        caption(
            u,
            [250, 84, 260, 34],
            "그룹 이름",
            "새 그룹 이름",
            "flit.group_name",
            false,
        );
        u.button(
            [521, 110, 94, 34],
            "새 그룹",
            "flit.group_create",
            Button::Primary,
        );
        u.button(
            [630, 110, 90, 34],
            "그룹 편집",
            "toggle:flit.group_edit",
            Button::Normal,
        );
        if s.on("flit.group_edit") {
            u.button(
                [736, 110, 100, 34],
                "그룹 삭제",
                "flit.group_delete",
                Button::Danger,
            );
        }
    } else if s.page == "flit.home" {
        u.panel([250, 82, 840, 48], Fill::Tint, 9);
        u.icon([265, 94, 24, 24], "checkmark.circle.fill", Style::Green);
        u.text(
            [302, 90, 420, 30],
            "이 컴퓨터의 연결 준비 완료",
            Style::Body,
        );
        link(
            u,
            [937, 89, 137, 34],
            "화면 보내기",
            "flit.host",
            Button::Plain,
        );
    }

    let group_filter = default(s, "flit.group_filter", "전체 그룹");
    let list = if is_shared {
        vec![(
            "Design Studio",
            "macOS",
            "desktopcomputer",
            "Minji Kim",
            true,
        )]
    } else {
        DEVICES
            .iter()
            .copied()
            .filter(|(name, _, _, group, _)| match s.page.as_str() {
                "flit.favorites" => favorite(s, name),
                "flit.recent" => s.on(&format!("flit.recent.{name}")),
                "flit.groups" => {
                    group_filter == "전체 그룹"
                        || default(s, &format!("flit.group.{name}"), group) == group_filter
                }
                _ => true,
            })
            .collect()
    };
    let start = if is_groups { 194 } else { 150 };
    if list.is_empty() {
        panel(u, 250, start, 840, 270, "");
        u.icon([640, start + 58, 56, 56], "desktopcomputer", Style::Muted);
        u.text(
            [570, start + 130, 320, 30],
            match s.page.as_str() {
                "flit.favorites" => "즐겨찾기한 컴퓨터 없음",
                "flit.recent" => "최근에 접속한 컴퓨터 없음",
                _ => "이 그룹에 기기 없음",
            },
            Style::Heading,
        );
    }
    for (i, device) in list.iter().enumerate() {
        let x = 250 + (i % 2) as i32 * 427;
        let y = start + (i / 2) as i32 * 230;
        computer_card(s, u, x, y, *device);
    }
    if is_groups {
        let mut groups = vec!["전체 그룹", "사무실", "개발", "이 컴퓨터"];
        if !s.get("flit.new_group").is_empty() {
            groups.push(s.get("flit.new_group"));
        }
        options(u, s, [250, 152, 260, 34], "flit.group_filter", &groups);
    }
}

fn computer_card(
    s: &State,
    u: &mut Ui,
    x: i32,
    y: i32,
    (name, os, icon, group, online): (&str, &str, &str, &str, bool),
) {
    panel(u, x, y, 414, 213, "");
    let displayed = device_name(s, name);
    let group = default(s, &format!("flit.group.{name}"), group);
    u.panel(
        [x + 12, y + 12, 390, 91],
        if os == "Windows" {
            Fill::Tint
        } else {
            Fill::Sidebar
        },
        9,
    );
    u.icon(
        [x + 171, y + 24, 70, 65],
        icon,
        if online { Style::Accent } else { Style::Muted },
    );
    u.text([x + 15, y + 111, 315, 24], displayed, Style::Heading);
    u.text(
        [x + 15, y + 139, 195, 20],
        format!("{os}  /  {group}"),
        Style::Muted,
    );
    u.icon(
        [x + 334, y + 115, 11, 11],
        "circle.fill",
        if online { Style::Green } else { Style::Muted },
    );
    u.text(
        [x + 351, y + 108, 55, 24],
        if online { "온라인" } else { "오프라인" },
        Style::Small,
    );
    let action = |page| format!("device:{page}|{name}");
    u.button(
        [x + 15, y + 169, 84, 32],
        "접속 정보",
        action("flit.access"),
        Button::Normal,
    );
    u.button(
        [x + 106, y + 169, 72, 32],
        "파일",
        if s.page == "flit.shared_in" {
            "flit.shared_file".into()
        } else if online {
            action("flit.files")
        } else {
            "flit.offline".into()
        },
        Button::Normal,
    );
    u.button(
        [x + 185, y + 169, 86, 32],
        "터미널",
        if online {
            action("flit.terminal")
        } else {
            "flit.offline".into()
        },
        Button::Normal,
    );
    u.button(
        [x + 309, y + 169, 90, 32],
        "연결",
        if online {
            action("flit.connect")
        } else {
            "flit.offline".into()
        },
        if online {
            Button::Primary
        } else {
            Button::Normal
        },
    );
}

fn sharing(s: &State, u: &mut Ui) {
    if s.page == "flit.invite" {
        title(
            u,
            250,
            "다른 사람 초대",
            "받는 사람이 이 이메일로 Flit Desktop에 로그인하면 컴퓨터가 공유됩니다.",
        );
        panel(u, 250, 111, 840, 410, "");
        caption(
            u,
            [270, 139, 530, 36],
            "받는 사람 이메일",
            "name@example.com",
            "flit.invite_email",
            false,
        );
        u.text([270, 218, 320, 24], "허용할 컴퓨터", Style::Heading);
        for (i, (name, _, _, _, _)) in DEVICES.iter().enumerate() {
            let key = format!("flit.invite_{i}");
            u.check(
                [
                    270 + 380 * (i % 2) as i32,
                    252 + 34 * (i / 2) as i32,
                    340,
                    32,
                ],
                *name,
                format!("toggle:{key}"),
                s.on(&key),
            );
        }
        caption(
            u,
            [270, 332, 530, 36],
            "메모 (선택)",
            "공유 목적",
            "flit.invite_note",
            false,
        );
        link(
            u,
            [826, 465, 105, 36],
            "취소",
            "flit.shared_out",
            Button::Normal,
        );
        u.button(
            [947, 465, 123, 36],
            "초대 보내기",
            "flit.invite_submit",
            Button::Primary,
        );
        return;
    }
    title(u, 250, "내가 공유한 컴퓨터", "");
    link(
        u,
        [946, 30, 143, 36],
        "다른 사람 초대",
        "flit.invite",
        Button::Primary,
    );
    panel(u, 250, 103, 840, 136, "허용한 계정");
    u.text(
        [270, 154, 500, 27],
        if s.on("flit.share_revoked") {
            "허용한 계정 없음"
        } else {
            "Minji Kim · Studio Mac mini"
        },
        Style::Muted,
    );
    link(
        u,
        [876, 148, 189, 37],
        "공유 설정",
        "flit.share_expiry",
        Button::Normal,
    );
    panel(u, 250, 258, 840, 136, "보낸 초대");
    let email = s.get("flit.sent_invite");
    if email.is_empty() {
        u.text([270, 309, 770, 27], "대기 중인 초대 없음", Style::Muted);
    } else {
        u.text([270, 306, 490, 27], email, Style::Body);
        u.text([270, 334, 220, 22], "공유 대기", Style::Muted);
        u.button(
            [949, 306, 119, 33],
            "초대 취소",
            "flit.invite_cancel",
            Button::Danger,
        );
    }
}

fn settings(s: &State, u: &mut Ui) {
    title(u, 250, "계정과 설정", "");
    for (i, (name, page)) in [
        ("계정", "flit.account"),
        ("설정", "flit.settings"),
        ("접속 규칙", "flit.access_rules"),
    ]
    .into_iter()
    .enumerate()
    {
        link(
            u,
            [250 + 118 * i as i32, 77, 110, 35],
            name,
            page,
            if s.page == page {
                Button::Selected
            } else {
                Button::Normal
            },
        );
    }
    match s.page.as_str() {
        "flit.account" => {
            panel(u, 250, 132, 840, 139, "계정");
            u.icon([270, 189, 37, 37], "person.crop.circle.fill", Style::Accent);
            let signed_out = s.on("flit.signed_out");
            u.text(
                [326, 185, 530, 35],
                if signed_out {
                    "로그인되지 않음"
                } else {
                    default(s, "flit.account_name", "studio@example.com")
                },
                Style::Body,
            );
            if signed_out {
                link(
                    u,
                    [948, 188, 118, 36],
                    "로그인",
                    "flit.login",
                    Button::Primary,
                );
            } else {
                u.button(
                    [948, 188, 118, 36],
                    "로그아웃",
                    "toggle:flit.logout_confirm",
                    Button::Normal,
                );
            }
            panel(u, 250, 286, 840, 160, "요금제");
            u.text([270, 342, 280, 27], "무료 체험", Style::Heading);
            u.text([270, 375, 390, 24], "체험 14일 남음", Style::Muted);
            link(
                u,
                [804, 343, 120, 36],
                "라이선스 키",
                "flit.license",
                Button::Normal,
            );
            link(
                u,
                [941, 343, 125, 36],
                "요금제 보기",
                "flit.plan",
                Button::Primary,
            );
            if s.on("flit.logout_confirm") {
                panel(u, 439, 447, 465, 178, "이 계정에서 로그아웃하시겠습니까?");
                u.text(
                    [457, 500, 400, 26],
                    "이 컴퓨터의 Flit Desktop 로그인 상태가 해제됩니다.",
                    Style::Body,
                );
                u.button(
                    [668, 560, 95, 36],
                    "취소",
                    "toggle:flit.logout_confirm",
                    Button::Normal,
                );
                u.button(
                    [773, 560, 109, 36],
                    "로그아웃",
                    "flit.logout",
                    Button::Danger,
                );
            }
        }
        "flit.access_rules" => {
            panel(u, 250, 132, 840, 330, "다른 계정의 접속");
            for (i, (name, help)) in [
                (
                    "접속 방식",
                    "이 컴퓨터에만 적용됩니다. 같은 계정으로 로그인한 기기는 바로 연결됩니다.",
                ),
                (
                    "다른 계정의 조작",
                    "바꾸면 접속 중인 다른 계정에도 바로 적용됩니다.",
                ),
                ("소리 재생", "보기만 허용한 접속의 소리가 나는 곳입니다."),
            ]
            .into_iter()
            .enumerate()
            {
                let y = 188 + i as i32 * 82;
                u.text([270, y, 500, 23], name, Style::Body);
                u.text([270, y + 26, 564, 24], help, Style::Muted);
                line(u, 270, y + 65, 794);
            }
            options(
                u,
                s,
                [844, 194, 219, 36],
                "flit.guest_approval",
                &["바로 연결", "매번 확인"],
            );
            options(
                u,
                s,
                [844, 275, 219, 36],
                "flit.guest_input",
                &["보기만 허용", "조작 허용"],
            );
            options(
                u,
                s,
                [844, 357, 219, 36],
                "flit.guest_audio",
                &["둘 다", "이 컴퓨터", "접속한 컴퓨터"],
            );
        }
        _ => {
            panel(u, 250, 132, 840, 290, "일반");
            for (y, label) in [(179, "언어"), (225, "테마"), (271, "연결 방식")] {
                u.text([270, y, 430, 32], label, Style::Body);
                line(u, 269, y + 38, 796);
            }
            for (y, text, k) in [
                (320, "로그인 시 자동 시작", "flit.auto_launch"),
                (366, "원격 제어 종료 시 자동 잠금", "flit.auto_lock"),
            ] {
                u.check([269, y, 565, 36], text, format!("remember:{k}"), s.on(k));
            }
            panel(u, 250, 439, 840, 205, "지원");
            u.text([270, 486, 400, 26], "Flit Desktop", Style::Body);
            u.text([270, 519, 450, 25], "버전 3.1", Style::Muted);
            link(
                u,
                [905, 483, 163, 36],
                "업데이트 확인",
                "flit.update",
                Button::Normal,
            );
            link(
                u,
                [905, 531, 163, 36],
                "시스템 권한",
                "flit.permissions",
                Button::Normal,
            );
            link(
                u,
                [905, 579, 163, 36],
                "사용 가이드",
                "flit.relay_help",
                Button::Normal,
            );
            options(
                u,
                s,
                [839, 177, 225, 34],
                "flit.lang",
                &["한국어", "English", "日本語"],
            );
            options(
                u,
                s,
                [839, 223, 225, 34],
                "flit.theme",
                &["시스템에 따름", "라이트", "다크"],
            );
            options(
                u,
                s,
                [839, 269, 225, 34],
                "flit.new_connection",
                &["새 탭", "새 창"],
            );
        }
    }
}

fn relay(s: &State, u: &mut Ui) {
    match s.page.as_str() {
        "flit.relay_help" => {
            title(
                u,
                250,
                "중계 서버 도움말",
                "직접 연결이 어려울 때 두 컴퓨터 사이의 영상과 파일을 중계합니다.",
            );
            panel(u, 250, 114, 840, 170, "직접 연결");
            u.text(
                [271, 171, 780, 24],
                "두 컴퓨터가 통신할 수 있는 경로가 있으면 직접 연결합니다.",
                Style::Body,
            );
            panel(u, 250, 309, 840, 232, "중계 연결");
            u.text(
                [271, 365, 780, 24],
                "직접 연결할 수 없을 때 중계 서버를 사용합니다.",
                Style::Body,
            );
            link(
                u,
                [271, 428, 170, 36],
                "Flit 중계 서버",
                "flit.relay_flit",
                Button::Normal,
            );
            link(
                u,
                [458, 428, 170, 36],
                "직접 중계 설정",
                "flit.relay",
                Button::Normal,
            );
        }
        "flit.relay_flit" => {
            title(u, 250, "Flit 중계 서버", "");
            panel(u, 250, 112, 840, 310, "Flit 중계");
            u.icon([274, 177, 54, 54], "cloud", Style::Accent);
            u.text(
                [347, 177, 720, 26],
                "직접 연결할 수 없을 때 Flit 중계 서버를 사용할 수 있습니다.",
                Style::Body,
            );
            u.text(
                [347, 214, 718, 23],
                "전송되는 영상과 파일은 종단간 암호화로 보호됩니다.",
                Style::Muted,
            );
            link(
                u,
                [346, 269, 150, 36],
                "요금제 보기",
                "flit.plan",
                Button::Primary,
            );
        }
        _ => {
            title(
                u,
                250,
                "직접 중계",
                "두 컴퓨터가 서로 바로 연결되지 않을 때 이 서버를 거쳐 연결합니다.",
            );
            panel(u, 250, 116, 528, 436, "중계 서버(TURN)");
            u.check(
                [269, 161, 340, 32],
                "중계 서버 사용",
                "toggle:flit.turn_on",
                s.on("flit.turn_on"),
            );
            caption(
                u,
                [269, 208, 487, 34],
                "서버 주소",
                "turn:relay.example.com:3478",
                "flit.turn_url",
                false,
            );
            caption(
                u,
                [269, 283, 487, 34],
                "사용자 이름",
                "사용자 이름",
                "flit.turn_user",
                false,
            );
            caption(
                u,
                [269, 358, 487, 34],
                "비밀번호",
                "비밀번호",
                "flit.turn_pass",
                !s.on("flit.turn_show"),
            );
            u.button(
                [269, 460, 120, 35],
                "연결 테스트",
                "flit.turn_test",
                Button::Normal,
            );
            u.button(
                [403, 460, 137, 35],
                if s.on("flit.turn_show") {
                    "비밀번호 숨기기"
                } else {
                    "비밀번호 보기"
                },
                "toggle:flit.turn_show",
                Button::Normal,
            );
            u.button(
                [646, 460, 109, 35],
                "저장",
                "flit.turn_save",
                Button::Primary,
            );
            panel(u, 795, 116, 294, 436, "저장된 서버");
            if s.get("flit.turn_saved").is_empty() {
                u.text([814, 166, 250, 26], "저장된 서버 없음", Style::Muted);
            } else {
                u.text([814, 166, 250, 26], s.get("flit.turn_saved"), Style::Body);
                u.button(
                    [814, 210, 119, 34],
                    "불러오기",
                    "flit.turn_load",
                    Button::Normal,
                );
                u.button(
                    [946, 210, 116, 34],
                    "삭제",
                    "flit.turn_delete",
                    Button::Danger,
                );
            }
            link(
                u,
                [810, 500, 247, 35],
                "설정 가이드 보기",
                "flit.relay_help",
                Button::Normal,
            );
        }
    }
}

pub fn action(s: &mut State, a: &str) -> bool {
    let status = match a {
        "flit.refresh" => "컴퓨터 목록을 새로고침했습니다.",
        "flit.offline" => "원격 컴퓨터가 오프라인입니다.",
        "flit.shared_file" => "파일 전송은 같은 계정의 컴퓨터에서만 사용할 수 있습니다.",
        "flit.group_create" | "submit:flit.group_name" => {
            let name = s.get("flit.group_name").trim().to_owned();
            if name.is_empty() {
                "그룹 이름을 입력하십시오."
            } else {
                s.set("flit.new_group", &name);
                s.set("flit.group_filter", name);
                s.set("flit.group_name", "");
                "그룹을 만들었습니다."
            }
        }
        "flit.group_delete" => {
            let group = s.get("flit.new_group").to_owned();
            for (id, _, _, _, _) in DEVICES {
                let key = format!("flit.group.{id}");
                if s.get(&key) == group {
                    s.set(&key, "");
                }
            }
            s.set("flit.new_group", "");
            s.set("flit.group_filter", "");
            "추가한 그룹을 삭제했습니다."
        }
        "flit.invite_submit" | "submit:flit.invite_email" | "submit:flit.invite_note" => {
            let email = s.get("flit.invite_email").trim().to_owned();
            if !email
                .split_once('@')
                .is_some_and(|(name, site)| !name.is_empty() && site.contains('.'))
            {
                "이메일 형식이 올바르지 않습니다."
            } else if !(0..4).any(|i| s.on(&format!("flit.invite_{i}"))) {
                "허용할 컴퓨터를 선택하십시오."
            } else {
                s.set("flit.sent_invite", email);
                s.set("flit.invite_email", "");
                s.set("flit.invite_note", "");
                s.go("flit.shared_out");
                "예제에 보낸 초대를 추가했습니다."
            }
        }
        "flit.invite_cancel" => {
            s.set("flit.sent_invite", "");
            "초대를 취소했습니다."
        }
        "flit.logout" => {
            s.set("flit.logout_confirm", "0");
            s.set("flit.signed_out", "1");
            "예제 계정에서 로그아웃했습니다."
        }
        "flit.turn_test"
        | "flit.turn_save"
        | "submit:flit.turn_url"
        | "submit:flit.turn_user"
        | "submit:flit.turn_pass" => {
            let address = s.get("flit.turn_url").trim().to_owned();
            if address.is_empty() {
                "서버 주소를 입력하십시오."
            } else if s.get("flit.turn_user").is_empty() || s.get("flit.turn_pass").is_empty() {
                "사용자 이름과 비밀번호를 입력하십시오."
            } else if a == "flit.turn_test" {
                "예제 연결 테스트를 완료했습니다."
            } else {
                s.set("flit.turn_saved", address);
                "중계 서버 설정을 저장했습니다."
            }
        }
        "flit.turn_load" => {
            let address = s.get("flit.turn_saved").to_owned();
            s.set("flit.turn_url", address);
            "서버 주소를 불러왔습니다."
        }
        "flit.turn_delete" => {
            s.set("flit.turn_saved", "");
            "저장된 서버를 삭제했습니다."
        }
        _ => return false,
    };
    s.status = status.into();
    true
}
