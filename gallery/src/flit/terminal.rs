use super::*;

const NAV: &[(&str, &str)] = &[
    ("터미널", "flit.terminal"),
    ("컴퓨터", "flit.term_computers"),
    ("에이전트", "flit.term_agents"),
    ("알림 센터", "flit.term_notices"),
    ("세션 기록", "flit.term_history"),
    ("소스 제어", "flit.term_scm"),
    ("워크트리", "flit.term_worktree"),
    ("사용량", "flit.term_usage"),
    ("프로필", "flit.term_profiles"),
    ("테마", "flit.term_themes"),
    ("설정", "flit.term_settings"),
];

fn chrome(s: &State, u: &mut Ui) {
    u.panel([0, 0, 1120, 57], Fill::Sidebar, 0);
    u.icon([13, 13, 27, 27], "terminal.fill", Style::Accent);
    u.text([51, 10, 197, 34], "Flit Terminal", Style::Heading);
    link(
        u,
        [762, 11, 134, 35],
        "빠른 이동",
        "flit.term_palette",
        Button::Normal,
    );
    u.button(
        [907, 11, 99, 35],
        "새 터미널",
        "flit.term_new",
        Button::Primary,
    );
    link(
        u,
        [1016, 11, 88, 35],
        "내 기기",
        "flit.home",
        Button::Normal,
    );
    line(u, 0, 56, 1120);
    u.panel([0, 57, 217, 643], Fill::Sidebar, 0);
    u.text([18, 74, 167, 23], "터미널", Style::Muted);
    for (index, (name, page)) in NAV.iter().enumerate() {
        link(
            u,
            [15, 110 + index as i32 * 41, 187, 36],
            name,
            page,
            if s.page == *page {
                Button::ActiveRow
            } else {
                Button::Row
            },
        );
    }
    for (i, (label, page)) in [
        ("파일 첨부", "flit.term_attach"),
        ("작업공간", "flit.term_layout"),
        ("명령 블록", "flit.term_blocks"),
    ]
    .into_iter()
    .enumerate()
    {
        link(
            u,
            [15, 562 + 31 * i as i32, 187, 29],
            label,
            page,
            Button::Row,
        );
    }
    u.text([18, 663, 184, 23], device(s), Style::Muted);
}

pub fn shell(s: &State, u: &mut Ui) {
    chrome(s, u);
    u.panel([217, 57, 903, 643], Fill::Dark, 0);
    let count = s.get("flit.term_count").parse::<usize>().unwrap_or(1);
    for i in 1..=count {
        let name = format!("zsh {i}");
        u.button(
            [228 + 123 * (i as i32 - 1), 68, 117, 35],
            &name,
            format!("flit.term_tab:{i}"),
            if default(s, "flit.term_tab", "1") == i.to_string() {
                Button::Selected
            } else {
                Button::Normal
            },
        );
    }
    u.button(
        [904, 68, 102, 35],
        "분할 보기",
        "toggle:flit.term_split",
        Button::Normal,
    );
    u.button(
        [1014, 68, 93, 35],
        "탭 닫기",
        "flit.term_close",
        Button::Normal,
    );
    line(u, 227, 111, 882);
    let split = s.on("flit.term_split");
    let vertical = split && s.get("flit.term_direction") == "세로";
    let pane_w = if split && !vertical { 427 } else { 866 };
    u.panel(
        [229, 128, pane_w, if vertical { 254 } else { 465 }],
        Fill::Black,
        9,
    );
    let selected_tab = default(s, "flit.term_tab", "1");
    let command_key = format!("flit.term_log_{selected_tab}");
    let command = default(s, &command_key, "pwd");
    let output_key = format!("flit.term_output_{selected_tab}");
    let output = default(s, &output_key, "~/Projects/flit-desktop");
    for (i, (value, style)) in [
        ("studio@mac-mini  ~/Projects/flit-desktop", Style::Code),
        ("main  •  zsh", Style::Code),
        ("", Style::Code),
        (command, Style::Code),
        (output, Style::Code),
    ]
    .into_iter()
    .enumerate()
    {
        u.text([248, 149 + i as i32 * 31, pane_w - 36, 29], value, style);
    }
    u.text(
        [249, 334, pane_w - 36, 29],
        "studio@mac-mini  %",
        Style::Code,
    );
    if split {
        let (x, y, w, h) = if vertical {
            (229, 392, 866, 201)
        } else {
            (672, 128, 426, 465)
        };
        u.panel([x, y, w, h], Fill::Black, 9);
        u.text(
            [x + 23, y + 22, w - 45, 28],
            "studio@mac-mini  %",
            Style::Code,
        );
    }
    if !s.get("flit.attachment").is_empty() {
        u.text([249, 587, 780, 24], s.get("flit.attachment"), Style::Code);
    }
    u.field(
        [229, 615, 751, 38],
        "예제 명령 (pwd, ls, git status, clear)",
        "flit.command",
        false,
    );
    u.button(
        [989, 615, 109, 38],
        "실행",
        "flit.term_command",
        Button::Primary,
    );
    u.text(
        [230, 666, 603, 23],
        "zsh   /   UTF-8   /   로컬 예제 세션",
        Style::Code,
    );
}

pub fn page(s: &State, u: &mut Ui) {
    chrome(s, u);
    let name = PAGES
        .iter()
        .find(|(id, _)| *id == s.page)
        .map_or("터미널", |(_, name)| name);
    u.text([239, 82, 855, 36], name, Style::Title);
    match s.page.as_str() {
        "flit.term_palette" => {
            panel(u, 239, 136, 853, 467, "");
            u.field(
                [257, 156, 818, 40],
                "세션, 명령, 설정 검색",
                "flit.term_query",
                false,
            );
            let query = s.get("flit.term_query").trim().to_lowercase();
            let mut results = NAV
                .iter()
                .filter(|(name, _)| query.is_empty() || name.to_lowercase().contains(&query));
            for (i, (name, page)) in results.by_ref().take(8).enumerate() {
                link(
                    u,
                    [258, 216 + i as i32 * 43, 815, 37],
                    name,
                    page,
                    Button::Row,
                );
            }
            if !query.is_empty()
                && !NAV
                    .iter()
                    .any(|(name, _)| name.to_lowercase().contains(&query))
            {
                u.text([259, 218, 800, 30], "일치하는 항목 없음", Style::Muted);
            }
        }
        "flit.term_computers" => {
            section(
                u,
                "이 컴퓨터",
                &[
                    ("Studio MacBook Pro", "macOS"),
                    ("Studio Mac mini", "원격 연결 가능"),
                    ("Lenovo Workstation", "원격 연결 가능"),
                ],
            );
            for (i, name) in [
                "Studio MacBook Pro",
                "Studio Mac mini",
                "Lenovo Workstation",
            ]
            .into_iter()
            .enumerate()
            {
                u.button(
                    [945, 204 + i as i32 * 54, 127, 34],
                    "열기",
                    format!("device:flit.terminal|{name}"),
                    Button::Primary,
                );
            }
        }
        "flit.term_agents" => {
            section(u, "세션", &[("Codex", "승인 대기"), ("셸", "실행 중")]);
            link(
                u,
                [936, 204, 136, 34],
                "세션 열기",
                "flit.terminal",
                Button::Primary,
            );
            link(
                u,
                [936, 258, 136, 34],
                "세션 열기",
                "flit.terminal",
                Button::Primary,
            );
        }
        "flit.term_notices" => {
            section(
                u,
                "알림",
                if s.on("flit.notices_clear") {
                    &[("알림 없음", "")]
                } else if s.on("flit.notices_read") {
                    &[("Codex 세션", "읽음")]
                } else {
                    &[("Codex 세션", "승인 대기 중")]
                },
            );
            u.button(
                [793, 204, 136, 34],
                "모두 읽음",
                "toggle:flit.notices_read",
                Button::Normal,
            );
            u.button(
                [937, 204, 136, 34],
                "모두 지우기",
                "toggle:flit.notices_clear",
                Button::Normal,
            );
        }
        "flit.term_history" => {
            let label = if s.on("flit.history_removed") {
                "휴지통"
            } else {
                "최근 사용"
            };
            let removed = matches!(s.get("flit.cleanup_phase"), "trash" | "deleted");
            if removed {
                section(u, label, &[("zsh", "Studio MacBook Pro")]);
            } else {
                section(
                    u,
                    label,
                    &[
                        ("flit-desktop", "Codex  /  Studio Mac mini"),
                        ("zsh", "Studio MacBook Pro"),
                    ],
                );
            }
            link(
                u,
                [802, 204, 123, 34],
                "다시 열기",
                "flit.terminal",
                Button::Primary,
            );
            u.button(
                [933, 204, 141, 34],
                if s.on("flit.history_removed") {
                    "복원"
                } else {
                    "휴지통으로 이동"
                },
                "toggle:flit.history_removed",
                Button::Normal,
            );
            link(
                u,
                [892, 362, 182, 39],
                "세션 기록 정리",
                "flit.term_cleanup",
                Button::Normal,
            );
        }
        "flit.term_scm" => {
            section(
                u,
                "변경 사항",
                &[("core/src/lib.rs", "수정됨"), ("README.md", "추가됨")],
            );
            link(
                u,
                [934, 204, 139, 34],
                "변경 내용",
                "flit.term_diff",
                Button::Primary,
            );
            link(
                u,
                [934, 258, 139, 34],
                "변경 내용",
                "flit.term_diff",
                Button::Normal,
            );
        }
        "flit.term_diff" => {
            panel(u, 239, 136, 853, 437, "core/src/lib.rs");
            for (i, (line, fill)) in [
                ("@@ -1,3 +1,4 @@", Fill::Dark),
                ("  use crate::session::Session;", Fill::Dark),
                ("- let profile = Profile::default();", Fill::Red),
                ("+ let profile = profiles.selected();", Fill::Green),
                ("  let session = Session::new(profile);", Fill::Dark),
            ]
            .into_iter()
            .enumerate()
            {
                let y = 200 + 42 * i as i32;
                u.panel([258, y, 814, 36], fill, 4);
                u.text([271, y + 3, 788, 29], line, Style::Code);
            }
            link(
                u,
                [934, 503, 140, 34],
                "소스 제어",
                "flit.term_scm",
                Button::Normal,
            );
        }
        "flit.term_worktree" => {
            section(
                u,
                "워크트리",
                &[
                    ("flit-desktop", "main"),
                    (
                        default(s, "flit.worktree_saved", "review-tab-layout"),
                        "작업 브랜치",
                    ),
                ],
            );
            caption(
                u,
                [259, 360, 643, 36],
                "새 워크트리",
                "브랜치 이름",
                "flit.worktree",
                false,
            );
            u.button(
                [929, 386, 144, 36],
                "만들기",
                "flit.worktree_add",
                Button::Primary,
            );
        }
        "flit.term_usage" => {
            panel(u, 239, 136, 853, 452, "에이전트 사용량");
            for (i, (name, progress)) in [
                ("Codex  /  오늘", 0.41),
                ("Codex  /  주간", 0.26),
                ("Claude Code  /  현재 세션", 0.63),
            ]
            .into_iter()
            .enumerate()
            {
                let y = 196 + i as i32 * 104;
                u.text([259, y, 725, 30], name, Style::Body);
                u.progress([259, y + 40, 803, 9], progress);
            }
        }
        "flit.term_profiles" => {
            section(
                u,
                "프로필",
                &[
                    ("기본 셸", "zsh"),
                    ("원격 셸", "Studio Mac mini"),
                    (default(s, "flit.profile_saved", "Codex"), "사용자 프로필"),
                ],
            );
            caption(
                u,
                [259, 385, 644, 36],
                "새 프로필",
                "프로필 이름",
                "flit.profile",
                false,
            );
            u.button(
                [928, 411, 145, 36],
                "추가",
                "flit.profile_add",
                Button::Primary,
            );
        }
        "flit.term_themes" => {
            panel(u, 239, 136, 853, 403, "테마");
            u.panel(
                [259, 210, 813, 246],
                match s.get("flit.term_theme") {
                    "라이트" => Fill::Tint,
                    "Solarized Dark" => Fill::Blue,
                    _ => Fill::Dark,
                },
                10,
            );
            u.text(
                [279, 230, 760, 29],
                "studio@mac-mini ~/Projects %",
                if s.get("flit.term_theme") == "라이트" {
                    Style::Mono
                } else {
                    Style::Code
                },
            );
            options(
                u,
                s,
                [775, 155, 297, 37],
                "flit.term_theme",
                &["시스템에 따름", "라이트", "다크", "Solarized Dark"],
            );
        }
        _ => {
            panel(u, 239, 136, 853, 403, "터미널 설정");
            u.check(
                [259, 193, 660, 37],
                "알림 소리",
                "remember:flit.term_sound",
                s.on("flit.term_sound"),
            );
            u.check(
                [259, 248, 660, 37],
                "세션 복원",
                "remember:flit.term_restore",
                s.on("flit.term_restore"),
            );
            u.check(
                [259, 303, 660, 37],
                "실행한 명령 구분",
                "remember:flit.term_blocks",
                s.on("flit.term_blocks"),
            );
            u.text([259, 365, 495, 30], "글자 크기", Style::Body);
            link(
                u,
                [259, 436, 149, 34],
                "프로필",
                "flit.term_profiles",
                Button::Normal,
            );
            link(
                u,
                [421, 436, 149, 34],
                "테마",
                "flit.term_themes",
                Button::Normal,
            );
            options(
                u,
                s,
                [846, 362, 223, 36],
                "flit.term_font",
                &["13 pt", "12 pt", "14 pt", "16 pt", "18 pt"],
            );
        }
    }
}

fn section(u: &mut Ui, name: &str, items: &[(&str, &str)]) {
    panel(u, 239, 136, 853, 446, name);
    for (i, (name, content)) in items.iter().enumerate() {
        let y = 195 + i as i32 * 54;
        u.text([259, y, 320, 29], *name, Style::Body);
        u.text([590, y, 349, 29], *content, Style::Muted);
        line(u, 258, y + 46, 813);
    }
}

pub fn action(s: &mut State, a: &str) {
    if let Some(value) = a.strip_prefix("flit.term_tab:") {
        s.set("flit.term_tab", value);
        return;
    }
    let status = match a {
        "flit.term_new" => {
            let count = s.get("flit.term_count").parse::<usize>().unwrap_or(1);
            if count >= 5 {
                "열 수 있는 예제 탭은 5개입니다."
            } else {
                s.set("flit.term_count", (count + 1).to_string());
                s.set("flit.term_tab", (count + 1).to_string());
                s.go("flit.terminal");
                "새 터미널을 열었습니다."
            }
        }
        "flit.term_close" => {
            let count = s.get("flit.term_count").parse::<usize>().unwrap_or(1);
            if count <= 1 {
                "열린 터미널이 하나입니다."
            } else {
                let selected = default(s, "flit.term_tab", "1")
                    .parse::<usize>()
                    .unwrap_or(1);
                for i in selected..count {
                    for key in ["log", "output"] {
                        let next = s.get(&format!("flit.term_{key}_{}", i + 1)).to_owned();
                        s.set(&format!("flit.term_{key}_{i}"), next);
                    }
                }
                s.set(&format!("flit.term_log_{count}"), "");
                s.set(&format!("flit.term_output_{count}"), "");
                s.set("flit.term_count", (count - 1).to_string());
                s.set("flit.term_tab", selected.min(count - 1).to_string());
                "터미널 탭을 닫았습니다."
            }
        }
        "flit.term_command" | "submit:flit.command" => {
            let command = s.get("flit.command").trim().to_owned();
            let tab = default(s, "flit.term_tab", "1").to_owned();
            if command.is_empty() {
                s.status = "실행할 명령을 입력하십시오.".into();
                return;
            }
            let (command, output) = match command.as_str() {
                "pwd" => (command, "~/Projects/flit-desktop"),
                "ls" => (command, "Cargo.toml    crates    docs    README.md"),
                "git status" => (command, "On branch main    2 changed files"),
                "clear" => (" ".into(), " "),
                _ => (command, "예제 명령 목록: pwd, ls, git status, clear"),
            };
            s.set(&format!("flit.term_log_{tab}"), command);
            s.set(&format!("flit.term_output_{tab}"), output);
            s.set("flit.command", "");
            "예제 명령을 처리했습니다."
        }
        "flit.profile_add"
        | "submit:flit.profile"
        | "flit.worktree_add"
        | "submit:flit.worktree" => {
            let profile = a.contains("profile");
            let key = if profile {
                "flit.profile"
            } else {
                "flit.worktree"
            };
            let value = s.get(key).trim().to_owned();
            if value.is_empty() {
                "이름을 입력하십시오."
            } else {
                s.set(&format!("{key}_saved"), value);
                s.set(key, "");
                if profile {
                    "예제 프로필을 추가했습니다."
                } else {
                    "예제 워크트리를 만들었습니다."
                }
            }
        }
        "submit:flit.term_query" => {
            let query = s.get("flit.term_query").trim().to_lowercase();
            if query.is_empty() {
                "검색어를 입력하십시오."
            } else if let Some((_, page)) = NAV
                .iter()
                .find(|(name, _)| name.to_lowercase().contains(&query))
            {
                s.go(page);
                "일치하는 화면을 열었습니다."
            } else {
                "일치하는 항목이 없습니다."
            }
        }
        _ => return,
    };
    s.status = status.into();
}
