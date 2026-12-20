use super::{
    Button, Fill, State, Style, Ui, check, choice, goto, heading, line, loc, symbol_button,
};

const NAV: &[(&str, &str, &str)] = &[
    ("shortcuts", "단축키", "keyboard"),
    ("search-settings", "검색", "magnifyingglass"),
    ("global", "전역 검색", "globe"),
    ("links", "빠른 링크", "link"),
    ("settings", "일반", "gearshape"),
];

pub(super) fn show(s: &State, u: &mut Ui) {
    u.panel([0, 0, 222, 700], Fill::Sidebar, 0);
    u.panel([221, 0, 1, 700], Fill::Line, 0);
    u.icon([20, 19, 21, 21], "gearshape", Style::Accent);
    heading(u, 52, 18, "Bingo 설정");
    for (i, (route, label, icon)) in NAV.iter().enumerate() {
        let selected = s.page.strip_prefix("bingo.") == Some(*route);
        symbol_button(
            u,
            [10, 65 + i as i32 * 41, 198, 37],
            &format!("     {label}"),
            icon,
            goto(route),
            if selected {
                Button::ActiveRow
            } else {
                Button::Row
            },
        );
    }
    line(u, 16, 628, 190);
    symbol_button(
        u,
        [10, 643, 198, 36],
        "     파일 탐색기",
        "folder",
        goto("explorer"),
        Button::Row,
    );
    let current = NAV
        .iter()
        .find(|(route, _, _)| s.page.strip_prefix("bingo.") == Some(*route))
        .unwrap_or(&NAV[4]);
    u.text([250, 25, 800, 38], current.1, Style::Title);
    match current.0 {
        "shortcuts" => shortcuts(s, u),
        "search-settings" => search(s, u),
        "global" => global(s, u),
        "links" => links(s, u),
        _ => general(s, u),
    }
}

fn card(u: &mut Ui, y: i32, h: i32, title: &str) {
    u.panel([250, y, 837, h], Fill::Card, 11);
    heading(u, 269, y + 10, title);
}

fn general(s: &State, u: &mut Ui) {
    card(u, 82, 151, "화면");
    u.text([269, 124, 154, 34], "언어", Style::Body);
    let language = loc(s, "b.language", "시스템");
    u.button(
        [806, 121, 258, 35],
        format!("{language}  ⌄"),
        "toggle:b.language.open",
        Button::Normal,
    );
    line(u, 269, 166, 795);
    u.text([269, 176, 154, 34], "테마", Style::Body);
    for (i, option) in ["시스템", "밝게", "어둡게"].into_iter().enumerate() {
        choice(
            u,
            s,
            [806 + i as i32 * 87, 175, 84, 34],
            option,
            "b.theme",
            option,
            "시스템",
        );
    }
    card(u, 246, 132, "시작");
    check(
        u,
        s,
        [269, 287, 635, 32],
        "로그인할 때 Bingo 시작",
        "b.login",
        false,
    );
    u.button(
        [891, 325, 173, 33],
        "기본 파일 관리자",
        goto("file-manager"),
        Button::Normal,
    );
    u.text(
        [269, 326, 610, 28],
        "탐색기에서 폴더를 여는 방식",
        Style::Muted,
    );
    card(u, 391, 84, "알림");
    check(
        u,
        s,
        [269, 429, 720, 34],
        "본문 색인 완료 알림",
        "b.notice",
        true,
    );
    card(u, 488, 162, "라이선스 및 업데이트");
    u.button(
        [269, 526, 151, 35],
        "라이선스 관리",
        goto("license"),
        Button::Normal,
    );
    u.button(
        [429, 526, 154, 35],
        "업데이트 확인",
        goto("update"),
        Button::Normal,
    );
    check(
        u,
        s,
        [269, 571, 660, 32],
        "선택 업데이트 자동 확인",
        "b.update.auto",
        true,
    );
    choice(
        u,
        s,
        [760, 608, 142, 32],
        "설치 여부 묻기",
        "b.update.install",
        "ask",
        "ask",
    );
    choice(
        u,
        s,
        [913, 608, 151, 32],
        "다음 실행 때 설치",
        "b.update.install",
        "next",
        "ask",
    );
    if s.on("b.language.open") {
        u.panel([806, 159, 258, 233], Fill::Line, 7);
        u.panel([807, 160, 256, 231], Fill::Card, 6);
        for (i, choice) in [
            "시스템",
            "한국어",
            "English",
            "日本語",
            "Español",
            "Français",
            "Deutsch",
        ]
        .into_iter()
        .enumerate()
        {
            u.button(
                [812, 164 + i as i32 * 32, 246, 32],
                choice,
                format!("b-language:{choice}"),
                if language == choice {
                    Button::ActiveRow
                } else {
                    Button::Row
                },
            );
        }
    }
}

fn shortcuts(s: &State, u: &mut Ui) {
    card(u, 82, 233, "전역 단축키");
    u.text(
        [269, 122, 700, 26],
        "어느 앱에서든 아래 단축키로 Bingo를 열 수 있습니다.",
        Style::Muted,
    );
    for (i, (label, binding)) in [
        ("전역 검색 열기", "⌥ Space"),
        ("파일 탐색기 열기", "⌥ ⇧ Space"),
        ("빠른 링크 열기", "⌥ ⇧ L"),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 155 + i as i32 * 45;
        line(u, 269, y, 795);
        let key = format!("b.shortcut.{i}");
        check(
            u,
            s,
            [269, y + 4, 382, 34],
            label,
            &format!("{key}.enabled"),
            true,
        );
        u.button(
            [699, y + 5, 146, 33],
            loc(s, &key, binding),
            format!("b-shortcut:{i}"),
            Button::Normal,
        );
        u.button(
            [858, y + 5, 88, 33],
            "기본값",
            format!("set:{key}="),
            Button::Plain,
        );
    }
    card(u, 327, 212, "파일 탐색기 단축키");
    for (i, label) in ["Mac 스타일", "Windows 스타일", "사용자 정의"]
        .into_iter()
        .enumerate()
    {
        choice(
            u,
            s,
            [269 + i as i32 * 160, 366, 146, 34],
            label,
            "b.shortcuts.layout",
            label,
            "Mac 스타일",
        );
    }
    let win = s.get("b.shortcuts.layout") == "Windows 스타일";
    for (i, (label, mac, windows)) in [
        ("새 탭", "⌘ T", "Ctrl+T"),
        ("주소 입력", "⌘ L", "Ctrl+L"),
        ("이름 변경", "Return", "F2"),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 411 + i as i32 * 34;
        line(u, 269, y, 795);
        u.text([269, y + 2, 450, 30], label, Style::Body);
        u.text(
            [750, y + 2, 300, 30],
            if win { windows } else { mac },
            Style::Mono,
        );
    }
    card(u, 551, 87, "명령 사용법");
    u.button(
        [269, 592, 119, 33],
        "명령 사용법",
        goto("help"),
        Button::Normal,
    );
    if !s.get("b.shortcut.edit").is_empty() {
        u.panel([480, 244, 383, 178], Fill::Line, 11);
        u.panel([481, 245, 381, 176], Fill::Card, 10);
        heading(u, 502, 260, "새 키 조합");
        u.field(
            [502, 298, 340, 37],
            "예: ⌥ Space",
            "b.shortcut.input",
            false,
        );
        u.button(
            [643, 359, 87, 33],
            "취소",
            "set:b.shortcut.edit=",
            Button::Normal,
        );
        u.button(
            [742, 359, 100, 33],
            "저장",
            "b-shortcut-save",
            Button::Primary,
        );
    }
}

fn search(s: &State, u: &mut Ui) {
    card(u, 82, 197, "본문 색인");
    check(
        u,
        s,
        [269, 124, 700, 34],
        "실시간 색인 사용",
        "b.index.live",
        true,
    );
    u.text(
        [269, 164, 775, 28],
        "선택한 폴더의 변경사항을 검색에 반영합니다.",
        Style::Muted,
    );
    u.button(
        [269, 214, 130, 35],
        "본문 색인 설정",
        goto("index"),
        Button::Normal,
    );
    u.button(
        [407, 214, 155, 35],
        "의미 검색 모델",
        goto("semantic"),
        Button::Normal,
    );
    card(u, 292, 178, "색인할 폴더");
    u.text(
        [269, 337, 560, 29],
        loc(s, "b.index.folder", "~/문서/프로젝트"),
        Style::Mono,
    );
    u.field([269, 385, 600, 36], "폴더 경로", "b.index.input", false);
    u.button(
        [885, 385, 175, 36],
        "색인 폴더 추가",
        "submit:b.index.input",
        Button::Normal,
    );
    card(u, 483, 167, "제외할 폴더");
    u.text(
        [269, 529, 775, 29],
        loc(s, "b.index.exclude", "node_modules, .git, target"),
        Style::Mono,
    );
    u.field(
        [269, 575, 600, 36],
        "제외할 폴더 이름",
        "b.index.exclude.input",
        false,
    );
    u.button(
        [885, 575, 175, 36],
        "제외 폴더 추가",
        "submit:b.index.exclude.input",
        Button::Normal,
    );
}

fn global(s: &State, u: &mut Ui) {
    card(u, 82, 141, "검색 결과 종류");
    u.text(
        [269, 122, 730, 27],
        "전역 검색의 결과에 표시할 종류를 고릅니다.",
        Style::Muted,
    );
    for (i, label) in ["명령", "앱", "파일", "폴더"].into_iter().enumerate() {
        check(
            u,
            s,
            [269 + i as i32 * 164, 165, 148, 34],
            label,
            &format!("b.global.kind.{i}"),
            true,
        );
    }
    card(u, 237, 213, "웹사이트 검색");
    for (i, (prefix, label, host)) in [
        ("g", "Google", "google.com"),
        ("w", "Wikipedia", "wikipedia.org"),
        ("gh", "GitHub", "github.com"),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 277 + i as i32 * 36;
        line(u, 269, y, 795);
        u.text([270, y + 2, 100, 31], prefix, Style::Mono);
        u.text([390, y + 2, 224, 31], label, Style::Body);
        u.text([700, y + 2, 265, 31], host, Style::Muted);
    }
    if !s.get("b.site").is_empty() {
        u.text([270, 389, 496, 31], s.get("b.site"), Style::Body);
    }
    u.button(
        [921, 399, 143, 32],
        "사이트 추가",
        "toggle:b.site.open",
        Button::Normal,
    );
    card(u, 462, 172, "검색 기록");
    u.text(
        [269, 512, 700, 30],
        if s.on("b.history.clear") {
            "기록 없음"
        } else {
            "프로젝트, Bingo 소개.pdf"
        },
        Style::Body,
    );
    u.button(
        [269, 563, 124, 35],
        "기록 지우기",
        "b-history-clear",
        Button::Normal,
    );
    if s.on("b.site.open") {
        u.panel([455, 232, 460, 237], Fill::Line, 11);
        u.panel([456, 233, 458, 235], Fill::Card, 10);
        heading(u, 474, 248, "사이트 추가");
        u.field([474, 288, 135, 36], "접두어", "b.site.prefix", false);
        u.field([619, 288, 275, 36], "이름", "b.site.name", false);
        u.field(
            [474, 333, 420, 36],
            "https://example.com?q={query}",
            "b.site.url",
            false,
        );
        u.button(
            [711, 405, 80, 35],
            "취소",
            "toggle:b.site.open",
            Button::Normal,
        );
        u.button([803, 405, 92, 35], "저장", "b-site-save", Button::Primary);
    }
}

fn links(s: &State, u: &mut Ui) {
    card(u, 82, 500, "빠른 링크");
    u.text(
        [269, 122, 760, 29],
        "자주 여는 웹사이트, 파일, 폴더를 전역 검색에서 열 수 있습니다.",
        Style::Muted,
    );
    u.button(
        [939, 108, 124, 34],
        "링크 추가",
        goto("link-edit"),
        Button::Primary,
    );
    if !s.on("b.link.deleted") {
        let name = loc(s, "b.link.saved", "프로젝트 위키");
        let target = loc(s, "b.link.saved-target", "https://example.com/wiki");
        line(u, 269, 175, 795);
        u.icon([272, 190, 21, 21], "link", Style::Accent);
        u.text([306, 180, 400, 26], name, Style::Body);
        u.text([306, 207, 530, 24], target, Style::Muted);
        u.button(
            [865, 186, 89, 35],
            "편집",
            goto("link-edit"),
            Button::Normal,
        );
        u.button([963, 186, 89, 35], "삭제", "b-link-delete", Button::Normal);
    } else {
        u.text([270, 187, 770, 31], "저장한 빠른 링크 없음", Style::Muted);
    }
}

pub(super) fn window(s: &State, u: &mut Ui) {
    u.panel([0, 0, 1120, 700], Fill::Sidebar, 0);
    u.panel([233, 72, 654, 553], Fill::Line, 17);
    u.panel([234, 73, 652, 551], Fill::Card, 16);
    let (title, icon) = match s.page.as_str() {
        "bingo.onboarding" => ("Bingo 시작하기", "sparkles"),
        "bingo.license" => ("Bingo 라이선스", "key"),
        "bingo.update" => ("업데이트 확인", "arrow.trianglehead.clockwise"),
        "bingo.about" => ("Bingo 정보", "folder.fill"),
        _ => ("명령 사용법", "terminal"),
    };
    u.panel([271, 106, 54, 54], Fill::Tint, 13);
    u.icon([285, 119, 26, 26], icon, Style::Accent);
    u.text([343, 111, 499, 40], title, Style::Title);
    line(u, 270, 178, 579);
    match s.page.as_str() {
        "bingo.onboarding" => onboarding(s, u),
        "bingo.license" => license(s, u),
        "bingo.update" => update(s, u),
        "bingo.about" => {
            heading(u, 270, 206, "Bingo");
            u.text(
                [270, 248, 578, 34],
                "파일 탐색기와 빠른 전역 검색",
                Style::Body,
            );
            u.text([270, 294, 578, 31], "버전 1.0.8", Style::Mono);
            u.text([270, 332, 578, 31], "네이티브 UI 예제", Style::Muted);
            u.button(
                [270, 516, 155, 36],
                "업데이트 확인",
                goto("update"),
                Button::Normal,
            );
            u.button([725, 516, 124, 36], "닫기", "back", Button::Primary);
        }
        _ => {
            let tips = [
                ("파일", "이름이나 확장자를 입력하면 파일을 찾습니다."),
                (
                    "앱",
                    "앱 이름을 입력하면 검색 결과에서 앱을 선택할 수 있습니다.",
                ),
                ("계산", "2 + 3처럼 계산식을 입력하면 결과를 표시합니다."),
                (
                    "웹사이트",
                    "g 검색어처럼 접두어를 입력해 사이트를 고릅니다.",
                ),
                ("빠른 링크", "저장한 빠른 링크의 이름을 검색합니다."),
            ];
            for (i, (label, desc)) in tips.into_iter().enumerate() {
                let y = 207 + i as i32 * 54;
                u.text([270, y, 120, 32], label, Style::Heading);
                u.text([402, y, 446, 32], desc, Style::Body);
                line(u, 270, y + 40, 578);
            }
            u.button(
                [687, 536, 162, 35],
                "전역 검색 열기",
                goto("launcher"),
                Button::Primary,
            );
        }
    }
}

fn onboarding(s: &State, u: &mut Ui) {
    let step = loc(s, "b.onboarding", "index");
    let steps = [
        ("index", "색인 범위"),
        ("access", "손쉬운 사용"),
        ("shortcut", "전역 단축키"),
    ];
    for (i, (value, label)) in steps.into_iter().enumerate() {
        choice(
            u,
            s,
            [270 + i as i32 * 194, 198, 189, 34],
            label,
            "b.onboarding",
            value,
            "index",
        );
    }
    match step {
        "access" => {
            heading(u, 270, 275, "손쉬운 사용 권한");
            u.text(
                [270, 323, 580, 29],
                "전역 단축키와 선택한 글의 빠른 링크에 필요한 권한입니다.",
                Style::Body,
            );
            u.button(
                [270, 377, 199, 37],
                "시스템 설정 미리보기",
                "toggle:b.onboarding.access",
                Button::Normal,
            );
            u.text(
                [484, 379, 300, 33],
                if s.on("b.onboarding.access") {
                    "허용됨 (예제)"
                } else {
                    "허용 안 됨"
                },
                if s.on("b.onboarding.access") {
                    Style::Green
                } else {
                    Style::Muted
                },
            );
        }
        "shortcut" => {
            heading(u, 270, 275, "전역 단축키");
            u.text(
                [270, 323, 580, 29],
                "어느 앱에서든 이 단축키로 Bingo 검색을 엽니다.",
                Style::Body,
            );
            u.button(
                [270, 377, 144, 37],
                loc(s, "b.shortcut.0", "⌥ Space"),
                goto("shortcuts"),
                Button::Normal,
            );
        }
        _ => {
            heading(u, 270, 275, "이 컴퓨터의 파일을 내용으로 검색하기");
            u.text(
                [270, 323, 580, 29],
                "색인할 폴더를 정하면 문서와 사진, 영상, 소리의 내용을 찾습니다.",
                Style::Body,
            );
            for (i, (label, value)) in [
                ("홈 폴더 색인", "홈 폴더"),
                ("폴더 선택", "프로젝트"),
                ("나중에", "선택한 범위 없음"),
            ]
            .into_iter()
            .enumerate()
            {
                choice(
                    u,
                    s,
                    [270 + i as i32 * 160, 377, 146, 37],
                    label,
                    "b.onboarding.scope",
                    value,
                    "선택한 범위 없음",
                );
            }
            u.text(
                [270, 434, 578, 28],
                loc(s, "b.onboarding.scope", "선택한 범위 없음"),
                Style::Muted,
            );
        }
    }
    if step != "index" {
        u.button(
            [270, 536, 102, 36],
            "이전",
            if step == "access" {
                "set:b.onboarding=index"
            } else {
                "set:b.onboarding=access"
            },
            Button::Normal,
        );
    }
    let (label, action) = match step {
        "index" => ("다음", "set:b.onboarding=access"),
        "access" => ("다음", "set:b.onboarding=shortcut"),
        _ => ("시작하기", "b-onboarding-done"),
    };
    u.button([721, 536, 128, 36], label, action, Button::Primary);
}

fn license(s: &State, u: &mut Ui) {
    let registered = s.on("b.license.registered");
    let trial = s.on("b.license.trial");
    u.text(
        [270, 214, 578, 31],
        if registered {
            "라이선스 사용 중"
        } else if trial {
            "체험 중, 10일 남음"
        } else {
            "시작 전"
        },
        Style::Heading,
    );
    if registered {
        u.text([270, 257, 578, 31], "이 Mac에 등록됨 (예제)", Style::Green);
        u.button(
            [270, 319, 175, 36],
            "이 Mac에서 해제",
            "toggle:b.license.confirm",
            Button::Normal,
        );
        if s.on("b.license.confirm") {
            u.text(
                [270, 400, 578, 34],
                "이 Mac에서 라이선스를 해제하시겠습니까?",
                Style::Body,
            );
            u.button(
                [270, 442, 116, 34],
                "해제",
                "b-license-deactivate",
                Button::Danger,
            );
        }
    } else {
        u.text(
            [270, 262, 578, 30],
            "구매 이메일로 받은 키를 입력합니다.",
            Style::Body,
        );
        u.field(
            [270, 310, 420, 38],
            "1A2B-3C4D-5E6F-7A8B",
            "b.license.key",
            true,
        );
        u.button(
            [706, 310, 143, 38],
            "키 등록",
            "submit:b.license.key",
            Button::Primary,
        );
        u.button(
            [270, 379, 137, 37],
            "체험 시작",
            "set:b.license.trial=1",
            Button::Normal,
        );
    }
    u.button([746, 536, 103, 35], "닫기", "back", Button::Normal);
}

fn update(s: &State, u: &mut Ui) {
    let phase = loc(s, "b.update.phase", "ready");
    let status = match phase {
        "available" => "새 업데이트가 있습니다",
        "downloaded" => "설치 준비 완료",
        "installed" => "최신 버전 사용 중",
        _ => "업데이트 확인 대기",
    };
    heading(u, 270, 215, status);
    u.text(
        [270, 260, 578, 30],
        if phase == "installed" {
            "현재 버전 1.0.9"
        } else {
            "현재 버전 1.0.8"
        },
        Style::Body,
    );
    if matches!(phase, "available" | "downloaded") {
        u.text([270, 306, 578, 30], "새 버전 1.0.9 (예제)", Style::Accent);
        u.progress(
            [270, 362, 579, 8],
            if phase == "available" { 0.0 } else { 1.0 },
        );
    }
    let (label, next) = match phase {
        "available" => ("업데이트 준비", "downloaded"),
        "downloaded" => ("설치 및 재시작", "installed"),
        "installed" => ("다시 확인", "installed"),
        _ => ("업데이트 확인", "available"),
    };
    u.button([546, 536, 119, 36], "닫기", "back", Button::Normal);
    u.button(
        [680, 536, 169, 36],
        label,
        format!("set:b.update.phase={next}"),
        Button::Primary,
    );
}

pub(super) fn action(s: &mut State, a: &str) -> bool {
    if let Some(language) = a.strip_prefix("b-language:") {
        s.set("b.language", language);
        s.set("b.language.open", "0");
        s.status = format!("언어 설정: {language}");
    } else if let Some(index) = a.strip_prefix("b-shortcut:") {
        s.set("b.shortcut.edit", index);
        s.set("b.shortcut.input", "");
    } else {
        match a {
            "b-shortcut-save" | "submit:b.shortcut.input" => {
                let key = format!("b.shortcut.{}", s.get("b.shortcut.edit"));
                save(s, "b.shortcut.input", &key, "키 조합을 저장했습니다.");
                if !s.get("b.shortcut.input").is_empty() {
                    s.set("b.shortcut.edit", "");
                }
            }
            "submit:b.index.input" => save(
                s,
                "b.index.input",
                "b.index.folder",
                "색인할 폴더를 추가했습니다.",
            ),
            "submit:b.index.exclude.input" => save(
                s,
                "b.index.exclude.input",
                "b.index.exclude",
                "제외할 폴더를 추가했습니다.",
            ),
            "b-history-clear" => {
                s.set("b.history.clear", "1");
                s.status = "검색 기록을 지웠습니다.".into();
            }
            "b-site-save" | "submit:b.site.url" => {
                let (prefix, name, url) = (
                    s.get("b.site.prefix").trim(),
                    s.get("b.site.name").trim(),
                    s.get("b.site.url").trim(),
                );
                if prefix.is_empty() || name.is_empty() || !url.contains("{query}") {
                    s.status = "접두어, 이름, {query}를 포함한 주소를 입력합니다.".into();
                } else {
                    s.set("b.site", format!("{prefix}   {name}"));
                    s.set("b.site.open", "0");
                    s.status = "검색 사이트를 추가했습니다.".into();
                }
            }
            "b-link-delete" => {
                s.set("b.link.deleted", "1");
                s.status = "빠른 링크를 삭제했습니다.".into();
            }
            "b-onboarding-done" => {
                s.go("bingo.explorer");
                s.status = "첫 설정을 완료했습니다.".into();
            }
            "submit:b.license.key" => {
                let key = s.get("b.license.key").trim();
                let valid = key.split('-').count() == 4
                    && key.split('-').all(|part| {
                        part.len() == 4 && part.bytes().all(|b| b.is_ascii_alphanumeric())
                    });
                if valid {
                    s.set("b.license.registered", "1");
                    s.set("b.license.key", "");
                    s.status = "예제 라이선스를 등록했습니다.".into();
                } else {
                    s.status = "라이선스 키 형식을 확인합니다.".into();
                }
            }
            "b-license-deactivate" => {
                s.set("b.license.confirm", "0");
                s.set("b.license.registered", "0");
                s.status = "예제 라이선스를 해제했습니다.".into();
            }
            _ => return false,
        }
    }
    true
}

fn save(s: &mut State, input: &str, key: &str, done: &str) {
    let text = s.get(input).trim().to_owned();
    if text.is_empty() {
        s.status = "값을 입력합니다.".into();
    } else {
        s.set(key, text);
        s.status = done.into();
    }
}
