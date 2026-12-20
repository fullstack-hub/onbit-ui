use super::{Button, Fill, PAGES, State, Style, Ui, check, choice, goto, heading, line, loc};

const COMMANDS: &[(&str, &str, &str)] = &[
    ("preview", "빠른 보기", "eye"),
    ("storage", "저장 공간", "chart.pie"),
    ("transfers", "전송 대기열", "arrow.up.arrow.down"),
    ("workspaces", "작업공간", "square.grid.2x2"),
    ("archive", "압축 파일 내용", "doc.zipper"),
    ("shelf", "파일 보관함", "tray"),
    ("sync", "폴더 비교 및 동기화", "arrow.left.arrow.right"),
    ("cleanup", "캐시 및 빌드 결과 정리", "sparkles"),
    ("network", "네트워크", "network"),
    ("index", "본문 색인 설정", "text.magnifyingglass"),
];

fn text(u: &mut Ui, y: i32, label: impl Into<String>) {
    u.text([315, y, 744, 26], label, Style::Body);
}

fn label(u: &mut Ui, y: i32, label: impl Into<String>) {
    u.text([315, y, 744, 24], label, Style::Muted);
}

fn button(u: &mut Ui, x: i32, y: i32, w: i32, label: &str, a: impl Into<String>, kind: Button) {
    u.button([x, y, w, 36], label, a, kind);
}

fn field(u: &mut Ui, y: i32, title: &str, hint: &str, key: &str, secret: bool) {
    label(u, y, title);
    u.field([315, y + 27, 744, 37], hint, key, secret);
}

fn footer(u: &mut Ui, title: &str, a: impl Into<String>, danger: bool) {
    line(u, 315, 589, 744);
    button(u, 784, 608, 104, "취소", "back", Button::Normal);
    button(
        u,
        900,
        608,
        159,
        title,
        a,
        if danger {
            Button::Danger
        } else {
            Button::Primary
        },
    );
}

fn card_row(u: &mut Ui, y: i32, icon: &str, title: impl Into<String>, info: impl Into<String>) {
    u.panel([315, y, 744, 57], Fill::Sidebar, 6);
    u.icon([328, y + 17, 22, 22], icon, Style::Accent);
    u.text([365, y + 4, 530, 25], title, Style::Body);
    u.text([365, y + 29, 640, 23], info, Style::Muted);
}

pub(super) fn show(s: &State, u: &mut Ui) {
    let id = s.page.strip_prefix("bingo.").unwrap_or("preview");
    let title = PAGES
        .iter()
        .find(|(key, _)| *key == s.page)
        .map(|(_, title)| *title)
        .unwrap_or("빠른 보기");
    u.panel([0, 0, 250, 700], Fill::Sidebar, 0);
    u.panel([249, 0, 1, 700], Fill::Line, 0);
    u.icon([20, 22, 22, 22], "folder.fill", Style::Accent);
    heading(u, 55, 19, "파일 탐색기");
    for (i, (route, title, icon)) in COMMANDS.iter().enumerate() {
        super::symbol_button(
            u,
            [10, 71 + i as i32 * 43, 225, 36],
            &format!("     {title}"),
            icon,
            goto(route),
            if *route == id {
                Button::ActiveRow
            } else {
                Button::Row
            },
        );
    }
    button(
        u,
        18,
        627,
        208,
        "탐색기로 돌아가기",
        goto("explorer"),
        Button::Normal,
    );
    u.panel([284, 45, 806, 620], Fill::Line, 14);
    u.panel([285, 46, 804, 618], Fill::Card, 13);
    u.text([315, 69, 700, 38], title, Style::Title);
    button(u, 992, 71, 67, "닫기", "back", Button::Plain);
    line(u, 315, 121, 744);
    match id {
        "preview" => preview(s, u),
        "media" => media(s, u),
        "storage" => storage(s, u),
        "transfers" => transfers(s, u),
        "workspaces" => {
            card_row(
                u,
                150,
                "square.grid.2x2",
                loc(s, "b.workspace", "프로젝트 검토"),
                "탭 2개, 분할 보기",
            );
            button(
                u,
                901,
                160,
                144,
                "작업공간 열기",
                "b-workspace-open",
                Button::Normal,
            );
            field(
                u,
                258,
                "작업공간 이름",
                "예: 출시 준비",
                "b.workspace.input",
                false,
            );
            footer(u, "현재 작업공간 저장", "submit:b.workspace.input", false);
        }
        "archive" => archive(s, u),
        "shelf" => {
            let name = loc(s, "b.shelf", "Desktop preview.png");
            if name != "없음" {
                card_row(u, 150, "doc.on.doc", name, "프로젝트");
                button(
                    u,
                    896,
                    160,
                    146,
                    "보관함에서 제거",
                    "set:b.shelf=없음",
                    Button::Normal,
                );
            } else {
                text(u, 176, "보관함이 비어 있습니다.");
            }
            label(
                u,
                230,
                "탐색기의 파일 작업에서 선택한 항목을 보관함에 추가할 수 있습니다.",
            );
            footer(u, "탐색기 열기", goto("explorer"), false);
        }
        "sync" => sync(s, u),
        "cleanup" => cleanup(s, u),
        "network" => {
            card_row(
                u,
                150,
                "externaldrive.connected.to.line.below",
                "Design NAS",
                "SMB 파일 공유",
            );
            button(u, 902, 159, 142, "연결", "b-connect:design", Button::Normal);
            card_row(u, 221, "desktopcomputer", "Studio Mac", "SMB 파일 공유");
            button(u, 902, 230, 142, "연결", "b-connect:studio", Button::Normal);
            label(
                u,
                315,
                if s.get("b.server").is_empty() {
                    "예제 네트워크에서 파일 공유 컴퓨터 2대를 찾았습니다."
                } else {
                    s.get("b.server")
                },
            );
            footer(u, "주소로 연결", goto("server"), false);
        }
        "server" => {
            field(
                u,
                159,
                "서버 주소",
                "smb://server.example.com/share",
                "b.server.input",
                false,
            );
            label(u, 240, "SMB, SFTP 및 WebDAV 주소를 입력할 수 있습니다.");
            card_row(
                u,
                304,
                "clock.arrow.circlepath",
                "최근 서버",
                loc(s, "b.server", "smb://sample-nas.local/team"),
            );
            button(
                u,
                901,
                314,
                144,
                "최근 서버 연결",
                "b-connect:sample",
                Button::Normal,
            );
            button(
                u,
                315,
                405,
                180,
                "연결된 볼륨",
                goto("volumes"),
                Button::Normal,
            );
            footer(u, "연결", "submit:b.server.input", false);
        }
        "similar" => {
            text(
                u,
                150,
                format!("기준 파일: {}", loc(s, "b.file", "Desktop preview.png")),
            );
            card_row(u, 200, "photo", "Desktop preview.png", "유사도 97%");
            card_row(u, 269, "doc.richtext", "Bingo 소개.pdf", "유사도 84%");
            heading(u, 315, 369, "태그 추천");
            for (i, label) in ["화면", "디자인", "프로젝트"].into_iter().enumerate() {
                check(
                    u,
                    s,
                    [315 + i as i32 * 153, 417, 139, 35],
                    label,
                    &format!("b.similar.{i}"),
                    true,
                );
            }
            footer(u, "태그 적용", "b-tags-suggested", false);
        }
        "semantic" => {
            text(
                u,
                158,
                "의미 검색 모델을 설치하면 파일 내용으로 검색하고 비슷한 파일을 찾을 수 있습니다.",
            );
            card_row(
                u,
                215,
                "text.magnifyingglass",
                "문서 의미 검색",
                "예제 모델, 310 MB",
            );
            card_row(
                u,
                289,
                "photo.on.rectangle",
                "이미지 의미 검색",
                "예제 모델, 420 MB",
            );
            u.progress([315, 399, 744, 9], if s.on("b.model") { 1.0 } else { 0.0 });
            label(
                u,
                421,
                if s.on("b.model") {
                    "모델 설치 완료 (예제)"
                } else {
                    "설치 대기"
                },
            );
            footer(
                u,
                if s.on("b.model") {
                    "색인 설정 열기"
                } else {
                    "모델 설치"
                },
                if s.on("b.model") {
                    goto("index")
                } else {
                    "set:b.model=1".into()
                },
                false,
            );
        }
        "index" => {
            check(
                u,
                s,
                [315, 150, 744, 36],
                "실시간 색인 사용",
                "b.index.live",
                true,
            );
            check(
                u,
                s,
                [315, 199, 744, 36],
                "의미 검색 사용",
                "b.index.semantic",
                false,
            );
            card_row(
                u,
                250,
                "folder",
                "색인 범위",
                loc(s, "b.index.folder", "~/문서/프로젝트"),
            );
            card_row(
                u,
                321,
                "folder.badge.minus",
                "제외할 폴더",
                loc(s, "b.index.exclude", "node_modules, .git, target"),
            );
            u.progress(
                [315, 423, 744, 9],
                if s.on("b.index.done") { 1.0 } else { 0.66 },
            );
            label(
                u,
                443,
                if s.on("b.index.done") {
                    "색인 완료, 240개 파일"
                } else {
                    "색인 대기, 158 / 240개 파일"
                },
            );
            button(
                u,
                315,
                501,
                161,
                "검색 설정 열기",
                goto("search-settings"),
                Button::Normal,
            );
            footer(u, "색인 시작", "set:b.index.done=1", false);
        }
        "new-folder" => {
            text(
                u,
                151,
                format!("만들 위치: {}", loc(s, "b.location", "프로젝트")),
            );
            field(u, 203, "폴더 이름", "새 폴더", "b.folder.input", false);
            footer(u, "만들기", "submit:b.folder.input", false);
        }
        "rename" => {
            card_row(
                u,
                150,
                "doc",
                loc(s, "b.file", "Bingo 소개.pdf"),
                "현재 이름",
            );
            field(u, 238, "새 이름", "파일 이름", "b.rename.input", false);
            footer(u, "이름 변경", "submit:b.rename.input", false);
        }
        "batch" => {
            label(u, 148, "항목 2개, 확장자 유지");
            field(u, 180, "찾을 글자", "예: Desktop", "b.batch.find", false);
            field(u, 254, "바꿀 글자", "예: Bingo", "b.batch.replace", false);
            field(
                u,
                328,
                "앞에 붙일 글자",
                "예: 2026-",
                "b.batch.prefix",
                false,
            );
            check(
                u,
                s,
                [315, 399, 744, 34],
                "번호 붙이기",
                "b.batch.number",
                false,
            );
            for (i, name) in ["Desktop preview.png", "Desktop notes.md"]
                .into_iter()
                .enumerate()
            {
                let new = batch_name(s, name, i + 1);
                label(u, 447 + i as i32 * 34, format!("{name}  →  {new}"));
            }
            footer(u, "이름 변경", "b-batch-apply", false);
        }
        "conflict" => {
            text(u, 153, "같은 이름의 항목이 대상 폴더에 있습니다.");
            card_row(u, 204, "doc", "Bingo 소개.pdf", "이미 있는 항목, 2.4 MB");
            card_row(
                u,
                275,
                "doc.on.doc",
                "Bingo 소개.pdf",
                "복사할 항목, 2.7 MB",
            );
            button(
                u,
                315,
                410,
                217,
                "겹치는 항목 건너뛰기",
                "b-conflict:건너뛰기",
                Button::Normal,
            );
            button(u, 548, 410, 142, "대치", "b-conflict:대치", Button::Normal);
            footer(u, "둘 다 보관", "b-conflict:둘 다 보관", false);
        }
        "tags" => {
            text(
                u,
                153,
                format!("선택한 항목: {}", loc(s, "b.file", "Bingo 소개.pdf")),
            );
            field(u, 210, "태그", "예: 업무, 디자인", "b.tags.input", false);
            label(u, 298, loc(s, "b.tags", "추가한 태그 없음"));
            footer(u, "저장", "submit:b.tags.input", false);
        }
        "purge" | "empty-trash" => {
            text(
                u,
                155,
                if id == "purge" {
                    "선택한 항목을 영구히 삭제하시겠습니까?"
                } else {
                    "휴지통의 항목을 모두 영구히 삭제하시겠습니까?"
                },
            );
            card_row(u, 213, "trash", "Old draft.md", "휴지통, 18 KB");
            footer(
                u,
                if id == "purge" {
                    "영구 삭제"
                } else {
                    "휴지통 비우기"
                },
                "b-empty-trash",
                true,
            );
        }
        "compress" => {
            card_row(
                u,
                150,
                "doc.zipper",
                loc(s, "b.file", "Bingo 소개.pdf"),
                "선택한 항목 1개",
            );
            field(
                u,
                228,
                "압축 파일 이름",
                "프로젝트.zip",
                "b.compress.input",
                false,
            );
            for (i, format) in ["ZIP", "TAR", "TAR.GZ"].into_iter().enumerate() {
                choice(
                    u,
                    s,
                    [315 + i as i32 * 99, 312, 91, 34],
                    format,
                    "b.archive.format",
                    format,
                    "ZIP",
                );
            }
            footer(u, "압축", "submit:b.compress.input", false);
        }
        "password" => {
            text(u, 152, "암호가 걸린 압축 파일입니다.");
            field(u, 207, "암호", "압축 파일 암호", "b.archive.password", true);
            footer(u, "확인", "submit:b.archive.password", false);
        }
        "extract" => {
            card_row(
                u,
                150,
                "doc.zipper",
                loc(s, "b.archive.name", "Launch assets.zip"),
                "항목 3개",
            );
            u.progress(
                [315, 266, 744, 9],
                if s.on("b.extracted") { 1.0 } else { 0.0 },
            );
            label(
                u,
                287,
                if s.on("b.extracted") {
                    "압축 풀기 완료"
                } else {
                    "준비 중"
                },
            );
            footer(u, "압축 풀기", "set:b.extracted=1", false);
        }
        "style" => {
            text(
                u,
                150,
                format!("폴더: {}", loc(s, "b.location", "프로젝트")),
            );
            heading(u, 315, 208, "폴더 색");
            for (i, (label, fill)) in [
                ("기본", Fill::Tint),
                ("파랑", Fill::Blue),
                ("초록", Fill::Green),
                ("노랑", Fill::Amber),
                ("빨강", Fill::Red),
            ]
            .into_iter()
            .enumerate()
            {
                let x = 315 + i as i32 * 113;
                u.panel([x + 24, 258, 48, 48], fill, 10);
                choice(
                    u,
                    s,
                    [x, 323, 96, 35],
                    label,
                    "b.folder.color",
                    label,
                    "기본",
                );
            }
            footer(u, "저장", "b-folder-color", false);
        }
        "file-manager" => {
            text(u, 155, "Bingo를 기본 파일 관리자로 사용하시겠습니까?");
            label(
                u,
                200,
                if s.on("b.manager") {
                    "Bingo가 기본 파일 관리자입니다. (예제)"
                } else {
                    "현재 기본 파일 관리자: Finder"
                },
            );
            footer(u, "Bingo 사용", "set:b.manager=1", false);
        }
        "cloud" => {
            card_row(
                u,
                150,
                "icloud.and.arrow.down",
                loc(s, "b.file", "Bingo 소개.pdf"),
                "iCloud Drive",
            );
            text(u, 237, "이 Mac의 다운로드를 제거하시겠습니까?");
            label(
                u,
                280,
                "필요할 때 iCloud Drive에서 파일을 다시 내려받을 수 있습니다.",
            );
            footer(u, "다운로드 제거", "b-cloud-remove", true);
        }
        "link-edit" => {
            field(u, 151, "이름", "예: 프로젝트 위키", "b.link.input", false);
            field(
                u,
                224,
                "주소",
                "URL 또는 파일·폴더 경로",
                "b.link.target",
                false,
            );
            label(u, 311, "열 앱: 기본 앱");
            for (i, icon) in ["링크", "웹", "폴더", "문서", "별"].into_iter().enumerate() {
                choice(
                    u,
                    s,
                    [315 + i as i32 * 100, 354, 91, 35],
                    icon,
                    "b.link.icon",
                    icon,
                    "링크",
                );
            }
            footer(u, "저장", "b-link-save", false);
        }
        _ => {
            text(u, 158, "선택한 예제 항목을 열 수 없습니다.");
            footer(u, "확인", goto("explorer"), false);
        }
    }
}

fn preview(s: &State, u: &mut Ui) {
    let name = loc(s, "b.file", "Bingo 소개.pdf");
    label(u, 144, name);
    let media = name.ends_with(".mov") || name.ends_with(".m4a");
    if name.ends_with(".pdf") {
        u.panel([450, 185, 474, 350], Fill::Sidebar, 7);
        u.panel([485, 204, 404, 314], Fill::Canvas, 2);
        u.icon([520, 236, 33, 33], "folder.fill", Style::Accent);
        u.text([520, 280, 320, 43], "Bingo", Style::Title);
        u.text(
            [520, 337, 320, 29],
            "파일 탐색기와 전역 검색",
            Style::Heading,
        );
        line(u, 520, 383, 329);
        u.text(
            [520, 411, 330, 27],
            "탭, 분할 보기, 이름 및 내용 검색",
            Style::Body,
        );
        u.text([520, 449, 330, 27], "작업공간과 전송 대기열", Style::Body);
    } else {
        u.panel([315, 187, 744, 350], Fill::Sidebar, 9);
        u.icon(
            [657, 294, 64, 64],
            if media {
                "play.rectangle"
            } else {
                "photo.on.rectangle.angled"
            },
            Style::Accent,
        );
        u.text([591, 381, 318, 31], name, Style::Heading);
    }
    button(
        u,
        315,
        608,
        140,
        "파일 정보 보기",
        "b-preview-info",
        Button::Normal,
    );
    footer(
        u,
        if media { "재생" } else { "완료" },
        if media { goto("media") } else { "back".into() },
        false,
    );
}

fn media(s: &State, u: &mut Ui) {
    label(u, 146, loc(s, "b.file", "Demo walkthrough.mov"));
    u.panel([315, 181, 744, 353], Fill::Black, 8);
    u.icon(
        [655, 304, 60, 60],
        if s.on("b.playing") {
            "pause.circle"
        } else {
            "play.circle"
        },
        Style::White,
    );
    button(
        u,
        315,
        551,
        105,
        if s.on("b.playing") {
            "일시 정지"
        } else {
            "재생"
        },
        "toggle:b.playing",
        Button::Normal,
    );
    button(
        u,
        315,
        603,
        154,
        "썸네일 탐색",
        goto("thumbnail"),
        Button::Normal,
    );
    button(
        u,
        480,
        603,
        154,
        "재생 도구",
        goto("ffmpeg"),
        Button::Normal,
    );
    let second = s.get("b.frame").parse::<u32>().unwrap_or(0);
    u.progress([441, 568, 486, 7], second as f64 / 66.);
    u.text(
        [945, 550, 133, 39],
        format!("{}:{:02} / 1:06", second / 60, second % 60),
        Style::Mono,
    );
}

fn storage(s: &State, u: &mut Ui) {
    label(u, 148, "~/문서/프로젝트");
    heading(u, 315, 181, "사용 공간 73.1 MB");
    let map = [
        ("샘플 미디어", "48.2 MB", Fill::Blue, 449),
        ("디자인", "13.4 MB", Fill::Tint, 282),
    ];
    let mut x = 315;
    for (name, size, fill, w) in map {
        u.panel([x, 225, w, 189], fill, 8);
        let style = if fill == Fill::Blue {
            Style::White
        } else {
            Style::Body
        };
        u.text([x + 19, 248, w - 32, 37], name, style);
        u.text([x + 19, 289, w - 32, 34], size, style);
        u.button(
            [x + 19, 357, 126, 33],
            "폴더 선택",
            format!("set:b.storage.folder={name}"),
            Button::Normal,
        );
        x += w + 13;
    }
    card_row(
        u,
        429,
        "folder",
        loc(s, "b.storage.folder", "리서치"),
        if s.get("b.storage.folder").is_empty() {
            "11.5 MB"
        } else {
            "선택한 폴더"
        },
    );
    footer(
        u,
        "선택한 폴더 열기",
        format!("b-nav:{}", loc(s, "b.storage.folder", "리서치")),
        false,
    );
}

fn transfers(s: &State, u: &mut Ui) {
    let active = !s.on("b.transfer.pause");
    card_row(
        u,
        150,
        "doc.zipper",
        "Launch assets.zip",
        if active {
            "복사 중, 8.1 / 12.8 MB"
        } else {
            "일시 정지, 8.1 / 12.8 MB"
        },
    );
    button(
        u,
        900,
        160,
        140,
        if active { "일시 정지" } else { "계속" },
        "toggle:b.transfer.pause",
        Button::Normal,
    );
    u.progress([315, 223, 744, 8], 0.63);
    if !s.on("b.transfer.clear") {
        card_row(
            u,
            252,
            "checkmark.circle",
            "Bingo 소개.pdf",
            "복사 완료, 2.4 MB",
        );
    }
    footer(u, "완료 항목 지우기", "set:b.transfer.clear=1", false);
}

fn archive(s: &State, u: &mut Ui) {
    label(u, 145, loc(s, "b.archive.name", "Launch assets.zip"));
    let inside = s.on("b.archive.inside");
    button(
        u,
        315,
        184,
        118,
        "최상위",
        "set:b.archive.inside=0",
        Button::Normal,
    );
    if !inside {
        card_row(u, 241, "folder.fill", "Images", "폴더");
        button(
            u,
            900,
            250,
            144,
            "폴더 열기",
            "set:b.archive.inside=1",
            Button::Normal,
        );
    }
    for (i, row) in if inside {
        [("Logo.png", "1.2 MB"), ("Banner.png", "2.9 MB")]
    } else {
        [("README.md", "8 KB"), ("Preview.png", "1.6 MB")]
    }
    .into_iter()
    .enumerate()
    {
        let y = 313 + i as i32 * 65;
        card_row(u, y, "doc", row.0, row.1);
        choice(
            u,
            s,
            [900, y + 9, 144, 34],
            "선택",
            "b.archive.row",
            row.0,
            "",
        );
    }
    button(
        u,
        315,
        608,
        174,
        "선택 파일 추출",
        goto("extract"),
        Button::Normal,
    );
    footer(u, "모두 압축 풀기", goto("extract"), false);
}

fn sync(s: &State, u: &mut Ui) {
    label(u, 146, "왼쪽 폴더: ~/문서/프로젝트");
    field(
        u,
        182,
        "오른쪽 폴더",
        "비교할 폴더 경로",
        "b.sync.target",
        false,
    );
    button(u, 315, 268, 120, "비교", "b-sync-compare", Button::Normal);
    if s.on("b.sync.compared") {
        card_row(u, 329, "doc.text", "Build notes.md", "오른쪽에 복사");
        card_row(u, 397, "doc.on.doc", "Bingo 소개.pdf", "충돌");
        button(
            u,
            900,
            407,
            145,
            "선택 검토",
            goto("conflict"),
            Button::Normal,
        );
        label(u, 479, "항목 2개 차이");
    } else {
        label(u, 332, "비교를 눌러 파일 내용과 하위 폴더를 확인합니다.");
    }
    footer(u, "동기화", "b-sync-apply", false);
}

fn cleanup(s: &State, u: &mut Ui) {
    let done = s.on("b.cleanup.done");
    label(
        u,
        146,
        if done {
            "선택한 예제 항목을 정리했습니다."
        } else {
            "프로젝트에서 발견한 정리 가능 항목"
        },
    );
    if !done {
        for (i, (name, detail)) in [
            ("node_modules", "412 MB, 개발 의존성"),
            ("target", "276 MB, 빌드 결과"),
            (".cache", "31 MB, 캐시"),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 191 + i as i32 * 81;
            card_row(u, y, "folder", name, detail);
            check(
                u,
                s,
                [908, y + 10, 130, 36],
                "선택",
                &format!("b.cleanup.{i}"),
                true,
            );
        }
    }
    footer(u, "선택 항목 정리", "set:b.cleanup.done=1", true);
}

fn batch_name(s: &State, name: &str, index: usize) -> String {
    let pattern = s.get("b.batch.find");
    let changed = if pattern.is_empty() {
        name.to_owned()
    } else {
        name.replace(pattern, s.get("b.batch.replace"))
    };
    let number = if s.on("b.batch.number") {
        format!("{index:02}-")
    } else {
        String::new()
    };
    format!("{}{number}{changed}", s.get("b.batch.prefix"))
}

pub(super) fn action(s: &mut State, a: &str) -> bool {
    if let Some(choice) = a.strip_prefix("b-conflict:") {
        s.go("bingo.explorer");
        s.status = format!("같은 이름의 항목 처리: {choice}");
    } else if let Some(server) = a.strip_prefix("b-connect:") {
        s.set("b.server", format!("smb://{server}.example.com/share"));
        s.status = "예제 서버를 연결했습니다.".into();
    } else {
        match a {
            "submit:b.folder.input" => {
                let name = s.get("b.folder.input").trim().to_owned();
                if name.is_empty()
                    || name.contains(['/', '\\', '\n', '\r'])
                    || matches!(name.as_str(), "." | "..")
                {
                    s.status = "사용할 수 있는 폴더 이름을 입력합니다.".into();
                } else {
                    let location = loc(s, "b.location", "프로젝트").to_owned();
                    if super::explorer::exists(s, &name) {
                        s.go("bingo.conflict");
                        return true;
                    }
                    let key = format!("b.created.{location}");
                    let old = s.get(&key);
                    let names = if old.is_empty() {
                        name.clone()
                    } else {
                        format!("{name}\n{old}")
                    };
                    s.set(&key, names);
                    s.set("b.file", name.clone());
                    s.set("b.folder.input", "");
                    complete(s, &format!("{name} 폴더를 만들었습니다."));
                }
            }
            "submit:b.rename.input" => {
                let name = s.get("b.rename.input").trim().to_owned();
                if matches!(name.as_str(), "." | "..")
                    || name.is_empty()
                    || name.contains(['/', '\\', '\n', '\r'])
                {
                    s.status = "사용할 수 있는 파일 이름을 입력합니다.".into();
                } else {
                    let selected = loc(s, "b.file", "Bingo 소개.pdf");
                    if selected != name && super::explorer::exists(s, &name) {
                        s.go("bingo.conflict");
                        return true;
                    }
                    let key = format!("b.name.{}", super::explorer::original_name(s, selected));
                    s.set(&key, &name);
                    s.set("b.file", &name);
                    s.set("b.rename.input", "");
                    complete(s, "이름을 바꿨습니다.");
                }
            }
            "submit:b.batch.find" | "submit:b.batch.replace" | "submit:b.batch.prefix" => {
                s.status = "이름 변경 미리보기를 갱신했습니다.".into()
            }
            "b-batch-apply" => {
                let first = batch_name(s, "Desktop preview.png", 1);
                let second = batch_name(s, "Build notes.md", 2);
                s.set("b.name.Desktop preview.png", first);
                s.set("b.name.Build notes.md", second);
                complete(s, "항목 2개의 이름을 바꿨습니다.");
            }
            "submit:b.workspace.input" => {
                if copy_value(s, "b.workspace.input", "b.workspace") {
                    s.status = "현재 작업공간을 저장했습니다.".into();
                }
            }
            "b-workspace-open" => {
                s.set("b.split", "1");
                s.set("b.tab.exists", "1");
                complete(s, "저장한 작업공간을 열었습니다.");
            }
            "submit:b.tags.input" => {
                if copy_value(s, "b.tags.input", "b.tags") {
                    complete(s, "태그를 저장했습니다.");
                }
            }
            "b-tags-suggested" => {
                let tags: Vec<_> = ["화면", "디자인", "프로젝트"]
                    .into_iter()
                    .enumerate()
                    .filter(|(i, _)| s.get(&format!("b.similar.{i}")) != "0")
                    .map(|(_, label)| label)
                    .collect();
                s.set("b.tags", tags.join(", "));
                complete(s, "선택한 추천 태그를 적용했습니다.");
            }
            "b-empty-trash" => {
                for (k, v) in &mut s.values {
                    if k.starts_with("b.trash.") && v == "1" {
                        *v = "purged".into()
                    }
                }
                s.set("b.trash.empty", "1");
                complete(s, "예제 휴지통을 비웠습니다.");
            }
            "submit:b.compress.input" => {
                let input = loc(s, "b.compress.input", "프로젝트.zip").to_owned();
                s.set("b.archive.name", input);
                s.go("bingo.archive");
                s.status = "예제 압축 파일의 내용입니다.".into();
            }
            "submit:b.archive.password" => {
                if s.get("b.archive.password").is_empty() {
                    s.status = "압축 파일의 암호를 입력합니다.".into();
                } else {
                    s.set("b.archive.password", "");
                    s.go("bingo.archive");
                }
            }
            "submit:b.server.input" => {
                let input = s.get("b.server.input").trim();
                if ["smb://", "sftp://", "https://"].iter().any(|prefix| {
                    input
                        .strip_prefix(prefix)
                        .is_some_and(|host| !host.is_empty())
                }) {
                    s.set("b.server", input.to_owned());
                    s.set("b.forgot", "");
                    s.set("b.ejected", "");
                    s.go("bingo.network");
                    s.status = "예제 서버를 연결했습니다.".into();
                } else {
                    s.status = "프로토콜을 포함한 서버 주소를 입력합니다.".into();
                }
            }
            "b-sync-compare" | "submit:b.sync.target" => {
                s.set("b.sync.compared", "1");
                s.status = "폴더 비교를 완료했습니다.".into();
            }
            "b-sync-apply" => {
                if s.on("b.sync.compared") {
                    s.set("b.sync.compared", "0");
                    complete(s, "예제 폴더를 동기화했습니다.");
                } else {
                    s.status = "먼저 폴더를 비교합니다.".into();
                }
            }
            "b-folder-color" => complete(s, "폴더 색을 저장했습니다."),
            "b-cloud-remove" => complete(s, "예제 항목의 다운로드를 제거했습니다."),
            "b-preview-info" => {
                s.set("b.info", "1");
                s.go("bingo.explorer");
            }
            "b-link-save" | "submit:b.link.target" | "submit:b.link.input" => {
                if s.get("b.link.input").trim().is_empty()
                    || s.get("b.link.target").trim().is_empty()
                {
                    s.status = "이름과 주소를 모두 입력합니다.".into();
                } else {
                    let name = s.get("b.link.input").trim().to_owned();
                    let target = s.get("b.link.target").trim().to_owned();
                    s.set("b.link.saved", name);
                    s.set("b.link.saved-target", target);
                    s.set("b.link.deleted", "0");
                    s.go("bingo.links");
                    s.status = "빠른 링크를 저장했습니다.".into();
                }
            }
            _ => return false,
        }
    }
    true
}

fn copy_value(s: &mut State, input: &str, saved: &str) -> bool {
    let value = s.get(input).trim().to_owned();
    if value.is_empty() {
        s.status = "값을 입력합니다.".into();
        return false;
    }
    s.set(saved, value);
    true
}

fn complete(s: &mut State, status: &str) {
    s.set("b.menu", "");
    s.go("bingo.explorer");
    s.status = status.into();
}
