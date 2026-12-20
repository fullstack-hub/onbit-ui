use super::{Button, Fill, State, Style, Ui, choice, goto, line, loc, symbol_button};

#[derive(Clone, Copy)]
struct File {
    name: &'static str,
    kind: &'static str,
    size: &'static str,
    date: &'static str,
    icon: &'static str,
}

impl File {
    fn row(self, name: impl Into<String>) -> (String, Self) {
        (name.into(), self)
    }
}

const FOLDER: File = File {
    name: "",
    kind: "폴더",
    size: "",
    date: "2026. 12. 18.",
    icon: "folder.fill",
};
const FILES: &[File] = &[
    File {
        name: "디자인",
        ..FOLDER
    },
    File {
        name: "리서치",
        ..FOLDER
    },
    File {
        name: "샘플 미디어",
        date: "2026. 12. 16.",
        ..FOLDER
    },
    File {
        name: "이전 버전",
        date: "2026. 12. 08.",
        ..FOLDER
    },
    File {
        name: "Bingo 소개.pdf",
        kind: "PDF 문서",
        size: "2.4 MB",
        date: "2026. 12. 19.",
        icon: "doc.richtext",
    },
    File {
        name: "Build notes.md",
        kind: "Markdown",
        size: "18 KB",
        date: "2026. 12. 18.",
        icon: "doc.text",
    },
    File {
        name: "Desktop preview.png",
        kind: "PNG 이미지",
        size: "1.6 MB",
        date: "2026. 12. 18.",
        icon: "photo",
    },
    File {
        name: "Demo walkthrough.mov",
        kind: "동영상",
        size: "48.2 MB",
        date: "2026. 12. 16.",
        icon: "film",
    },
    File {
        name: "Launch assets.zip",
        kind: "ZIP 압축 파일",
        size: "12.8 MB",
        date: "2026. 12. 15.",
        icon: "doc.zipper",
    },
    File {
        name: "Roadmap.xlsx",
        kind: "스프레드시트",
        size: "76 KB",
        date: "2026. 12. 12.",
        icon: "tablecells",
    },
    File {
        name: "팀 회의.m4a",
        kind: "오디오",
        size: "8.1 MB",
        date: "2026. 12. 10.",
        icon: "waveform",
    },
];

fn size_bytes(size: &str) -> u64 {
    let Some((number, unit)) = size.split_once(' ') else {
        return 0;
    };
    let multiplier = match unit {
        "KB" => 1000,
        "MB" => 1_000_000,
        "GB" => 1_000_000_000,
        _ => 1,
    };
    (number.parse::<f64>().unwrap_or_default() * multiplier as f64).round() as u64
}

pub(super) fn create_item(s: &mut State, prefix: &str, name: &str) {
    let location = loc(s, "b.location", "프로젝트");
    let next = s.get("b.item.serial").parse::<u64>().unwrap_or_default() + 1;
    let id = format!("{location}//{next}");
    let key = format!("{prefix}.{location}");
    let offset = format!("b.offset.{location}");
    s.set(&key, format!("{id}\n{}", s.get(&key)));
    s.set(&format!("b.name.{id}"), name);
    s.set("b.item.serial", next.to_string());
    s.set(&offset, "0");
    s.set("b.file", name);
}

fn files(s: &State, location: &str) -> Vec<(String, File)> {
    let source: Vec<_> = match location {
        "프로젝트" | "문서" | "최근 사용" => FILES.to_vec(),
        "디자인" => vec![FILES[6], FILES[8]],
        "리서치" => vec![FILES[4], FILES[5]],
        "샘플 미디어" | "다운로드" => vec![FILES[6], FILES[7], FILES[10]],
        "iCloud Drive" => vec![FILES[4], FILES[8]],
        "홈" | "데스크탑" | "Macintosh HD" => ["프로젝트", "문서", "다운로드"]
            .map(|name| File { name, ..FOLDER })
            .to_vec(),
        "휴지통" if s.on("b.trash.empty") => vec![],
        "휴지통" => vec![File {
            name: "Old draft.md",
            ..FILES[5]
        }],
        "업무" => vec![FILES[4], FILES[5], FILES[9]],
        "개인" => vec![FILES[7], FILES[10]],
        _ => vec![FILES[5]],
    };
    let mut rows: Vec<_> = source
        .into_iter()
        .filter(|file| {
            s.get(&format!("b.trash.{location}/{}", file.name))
                .is_empty()
        })
        .map(|file| {
            file.row(loc(
                s,
                &format!("b.name.{location}/{}", file.name),
                file.name,
            ))
        })
        .collect();
    for (prefix, kind) in [
        ("b.created", FOLDER),
        (
            "b.docs",
            File {
                kind: "문서",
                icon: "doc.text",
                ..FOLDER
            },
        ),
    ] {
        for name in s.get(&format!("{prefix}.{location}")).lines().rev() {
            if s.get(&format!("b.trash.{name}")).is_empty() {
                rows.insert(
                    0,
                    kind.row(loc(
                        s,
                        &format!("b.name.{name}"),
                        name.rsplit('/').next().unwrap_or(name),
                    )),
                );
            }
        }
    }
    if location == "휴지통" {
        for (key, value) in &s.values {
            if value == "1"
                && let Some(name) = key.strip_prefix("b.trash.")
                && name != "empty"
            {
                rows.push(FOLDER.row(loc(
                    s,
                    &format!("b.name.{name}"),
                    name.rsplit('/').next().unwrap_or(name),
                )));
            }
        }
    }
    if s.on("b.hidden") {
        rows.push(FILES[5].row(".gitignore"));
    }
    match s.get("b.sort") {
        "수정일" => rows.sort_by_key(|row| row.1.date),
        "종류" => rows.sort_by_key(|row| row.1.kind),
        "크기" => rows.sort_by_key(|row| size_bytes(row.1.size)),
        "이름" => rows.sort_by(|a, b| a.0.cmp(&b.0)),
        _ => (),
    }
    if s.on("b.reversed") {
        rows.reverse();
    }
    rows
}

const SIDEBAR: &[(&str, &[(&str, &str)])] = &[
    (
        "즐겨찾기",
        &[
            ("최근 사용", "clock"),
            ("홈", "house"),
            ("데스크탑", "desktopcomputer"),
            ("문서", "doc.on.doc"),
            ("다운로드", "arrow.down.circle"),
            ("프로젝트", "folder"),
        ],
    ),
    (
        "위치",
        &[
            ("Macintosh HD", "internaldrive"),
            ("iCloud Drive", "icloud"),
            ("네트워크", "network"),
            ("휴지통", "trash"),
        ],
    ),
    ("태그", &[("업무", "circle.fill"), ("개인", "circle.fill")]),
];

pub(super) fn show(s: &State, u: &mut Ui) {
    let search = s.page == "bingo.search";
    let location = loc(s, "b.location", "프로젝트");
    let left = if s.on("b.sidebar.hidden") { 0 } else { 196 };
    let info = s.on("b.info");
    let body = 1120 - left - if info { 240 } else { 0 };
    let selected = loc(s, "b.file", "Bingo 소개.pdf");
    let rows = files(s, location);
    if left > 0 {
        u.panel([0, 0, left, 700], Fill::Sidebar, 0);
        u.panel([left - 1, 0, 1, 700], Fill::Line, 0);
        u.icon([16, 14, 20, 20], "folder.fill", Style::Accent);
        u.text([45, 11, 142, 27], "Bingo", Style::Heading);
        let mut y = 54;
        for (section, links) in SIDEBAR {
            u.text([17, y, 160, 20], *section, Style::Small);
            y += 24;
            for (name, symbol) in *links {
                let action = if *name == "네트워크" {
                    goto("network")
                } else {
                    format!("b-nav:{name}")
                };
                let style = if location == *name && !search {
                    Button::ActiveRow
                } else {
                    Button::Row
                };
                symbol_button(
                    u,
                    [8, y, 178, 30],
                    &format!("     {name}"),
                    symbol,
                    action,
                    style,
                );
                y += 30;
            }
            y += 12;
        }
        line(u, 14, 633, 166);
        symbol_button(
            u,
            [8, 646, 178, 33],
            "     설정",
            "gearshape",
            goto("settings"),
            Button::Row,
        );
    }
    u.panel([left, 0, 1120 - left, 49], Fill::Card, 0);
    let tools = [
        ("chevron.left", "b-nav-back"),
        ("chevron.right", "b-nav-next"),
        ("arrow.up", "b-nav:홈"),
        ("sidebar.left", "toggle:b.sidebar.hidden"),
    ];
    for (i, (icon, a)) in tools.into_iter().enumerate() {
        symbol_button(
            u,
            [left + 12 + i as i32 * 34, 8, 31, 32],
            "",
            icon,
            a,
            Button::Plain,
        );
    }
    u.text(
        [left + 153, 9, 230, 30],
        if search { "검색" } else { location },
        Style::Heading,
    );
    for (i, (icon, a)) in [
        ("rectangle.split.2x1", "toggle:b.split"),
        ("info.circle", "toggle:b.info"),
        ("ellipsis.circle", "b-menu:more"),
    ]
    .into_iter()
    .enumerate()
    {
        symbol_button(
            u,
            [996 + i as i32 * 36, 8, 34, 32],
            "",
            icon,
            a,
            Button::Plain,
        );
    }
    u.field([748, 8, 238, 33], "검색", "b.query", false);

    u.panel([left, 49, 1120 - left, 36], Fill::Sidebar, 0);
    let (active, count) = tabs(s);
    for i in 0..count {
        let x = left + 8 + i as i32 * 166;
        let name = if i == active {
            location
        } else {
            loc(
                s,
                &tab_key(i),
                if i == 0 {
                    "프로젝트"
                } else {
                    "다운로드"
                },
            )
        };
        u.button(
            [x, 51, 132, 32],
            name,
            match i {
                0 => "b-tab:first".into(),
                1 => "b-tab:second".into(),
                _ => format!("b-tab:select:{i}"),
            },
            if i == active {
                Button::Selected
            } else {
                Button::Plain
            },
        );
        if i > 0 {
            symbol_button(
                u,
                [x + 133, 51, 31, 32],
                "",
                "xmark",
                if i == 1 {
                    "b-tab:close".into()
                } else {
                    format!("b-tab:close:{i}")
                }
                .as_str(),
                Button::Plain,
            );
        }
    }
    symbol_button(
        u,
        [1080, 51, 32, 32],
        "",
        "plus",
        "b-tab:new",
        Button::Plain,
    );
    line(u, left, 85, 1120 - left);
    let command = [
        ("새로 만들기", "b-menu:new", 108),
        ("열기", "b-open", 57),
        ("이름 변경", "go:bingo.rename", 81),
        ("보기 방식", "b-menu:view", 85),
        ("정렬", "b-menu:sort", 58),
        ("파일 작업", "b-menu:actions", 89),
    ];
    let mut x = left + 10;
    for (label, a, w) in command {
        u.button([x, 92, w, 32], label, a, Button::Plain);
        x += w + 4;
    }
    u.button(
        [1001, 92, 106, 32],
        "전송 대기열",
        goto("transfers"),
        Button::Plain,
    );
    line(u, left, 131, 1120 - left);

    if search {
        results(s, u, left, body, &rows);
    } else if s.on("b.split") {
        let w = body / 2;
        listing(s, u, left, 132, w, &rows, selected, location);
        u.panel([left + w, 132, 1, 526], Fill::Line, 0);
        listing(
            s,
            u,
            left + w + 1,
            132,
            body - w - 1,
            &files(s, "다운로드"),
            selected,
            "다운로드",
        );
    } else {
        listing(s, u, left, 132, body, &rows, selected, location);
    }
    if info {
        inspector(u, selected);
    }
    line(u, left, 658, 1120 - left);
    u.button([left + 6, 662, 71, 31], "홈", "b-nav:홈", Button::Plain);
    u.text(
        [left + 78, 664, 430, 27],
        format!("›  {location}"),
        Style::Muted,
    );
    u.text(
        [955, 664, 156, 27],
        format!("항목 {}개", rows.len()),
        Style::Muted,
    );
    menus(s, u, left);
}

#[allow(clippy::too_many_arguments)]
fn listing(
    s: &State,
    u: &mut Ui,
    x: i32,
    y: i32,
    w: i32,
    rows: &[(String, File)],
    selected: &str,
    location: &str,
) {
    let view = loc(s, "b.view", "목록");
    let limit = if matches!(view, "아이콘" | "썸네일") {
        (w / 130).max(2) as usize * 4
    } else {
        13
    };
    let path_w = if rows.len() > limit { w - 168 } else { w - 25 };
    let rows = page_rows(s, u, rows, limit, x + w - 146, y + 3, location);
    u.text(
        [x + 17, y + 8, path_w, 25],
        format!("Macintosh HD  ›  홈  ›  {location}"),
        Style::Muted,
    );
    line(u, x, y + 38, w);
    if rows.is_empty() {
        u.icon([x + w / 2 - 16, y + 158, 32, 32], "tray", Style::Muted);
        u.text(
            [x + w / 2 - 84, y + 204, 230, 24],
            "이 폴더는 비어 있습니다.",
            Style::Muted,
        );
        return;
    }
    match view {
        "아이콘" | "썸네일" => {
            let cols = (w / 130).max(2);
            for (i, (name, file)) in rows.iter().enumerate() {
                let x = x + 13 + i as i32 % cols * (w - 20) / cols;
                let y = y + 49 + i as i32 / cols * 98;
                item_card(u, x, y, (w - 20) / cols - 8, name, *file, selected);
            }
        }
        "열" => {
            let left_w = w / 2;
            listing_rows(u, x, y + 39, left_w, rows, selected, true, false);
            u.panel([x + left_w, y + 39, 1, 470], Fill::Line, 0);
            u.icon([x + left_w + 45, y + 111, 54, 54], "doc", Style::Accent);
            u.text(
                [x + left_w + 45, y + 184, left_w - 50, 28],
                selected,
                Style::Heading,
            );
            u.button(
                [x + left_w + 45, y + 225, 111, 33],
                "빠른 보기",
                goto("preview"),
                Button::Normal,
            );
        }
        _ => listing_rows(
            u,
            x,
            y + 39,
            w,
            rows,
            selected,
            view == "간단한 목록",
            view == "월별 그룹",
        ),
    }
}

fn page_rows<'a>(
    s: &State,
    u: &mut Ui,
    rows: &'a [(String, File)],
    limit: usize,
    x: i32,
    y: i32,
    location: &str,
) -> &'a [(String, File)] {
    if rows.len() <= limit {
        return rows;
    }
    let key = format!("b.offset.{location}");
    let page = s
        .get(&key)
        .parse::<usize>()
        .unwrap_or_default()
        .min((rows.len() - 1) / limit);
    if page > 0 {
        u.button(
            [x, y, 66, 30],
            "이전",
            format!("set:{key}={}", page - 1),
            Button::Plain,
        );
    }
    if (page + 1) * limit < rows.len() {
        u.button(
            [x + 68, y, 66, 30],
            "다음",
            format!("set:{key}={}", page + 1),
            Button::Plain,
        );
    }
    &rows[page * limit..rows.len().min((page + 1) * limit)]
}

fn item_card(u: &mut Ui, x: i32, y: i32, w: i32, name: &str, file: File, selected: &str) {
    u.button(
        [x, y, w, 88],
        "",
        format!("b-file:{name}"),
        if selected == name {
            Button::Selected
        } else {
            Button::Plain
        },
    );
    u.icon(
        [x + (w - 34) / 2, y + 9, 34, 36],
        file.icon,
        if file.kind == "폴더" {
            Style::Accent
        } else {
            Style::Muted
        },
    );
    u.text([x + 5, y + 53, w - 10, 28], name, Style::Body);
}

#[allow(clippy::too_many_arguments)]
fn listing_rows(
    u: &mut Ui,
    x: i32,
    y: i32,
    w: i32,
    rows: &[(String, File)],
    selected: &str,
    simple: bool,
    grouped: bool,
) {
    u.panel([x, y, w, 31], Fill::Sidebar, 0);
    let wide = !simple && w > 600;
    let medium = !simple && w > 375;
    u.button([x + 8, y, 60, 30], "이름", "set:b.sort=이름", Button::Plain);
    if medium {
        u.button(
            [x + w - if wide { 354 } else { 159 }, y, 65, 30],
            "종류",
            "set:b.sort=종류",
            Button::Plain,
        );
    }
    if wide {
        u.button(
            [x + w - 213, y, 70, 30],
            "수정일",
            "set:b.sort=수정일",
            Button::Plain,
        );
        u.button(
            [x + w - 85, y, 58, 30],
            "크기",
            "set:b.sort=크기",
            Button::Plain,
        );
    }
    let mut y = y + 32;
    if grouped {
        u.text([x + 16, y, w - 25, 27], "2026년 12월", Style::Heading);
        y += 29;
    }
    for (i, (name, file)) in rows.iter().take(13).enumerate() {
        if i % 2 == 1 {
            u.panel([x + 5, y, w - 10, 31], Fill::Sidebar, 4);
        }
        u.button(
            [x + 5, y, w - 10, 31],
            "",
            format!("b-file:{name}"),
            if name == selected {
                Button::ActiveRow
            } else {
                Button::Row
            },
        );
        u.icon(
            [x + 18, y + 7, 18, 18],
            file.icon,
            if file.kind == "폴더" {
                Style::Accent
            } else {
                Style::Muted
            },
        );
        let name_w = if wide {
            w - 397
        } else if medium {
            w - 199
        } else {
            w - 52
        };
        u.text([x + 44, y + 2, name_w, 27], name, Style::Body);
        if medium {
            u.text(
                [x + w - if wide { 345 } else { 150 }, y + 2, 125, 27],
                file.kind,
                Style::Muted,
            );
        }
        if wide {
            u.text([x + w - 202, y + 2, 110, 27], file.date, Style::Muted);
            u.text([x + w - 75, y + 2, 70, 27], file.size, Style::Muted);
        }
        y += 32;
    }
}

fn inspector(u: &mut Ui, name: &str) {
    let x = 880;
    u.panel([x, 132, 240, 526], Fill::Sidebar, 0);
    u.panel([x, 132, 1, 526], Fill::Line, 0);
    u.text([x + 16, 144, 208, 24], "파일 정보", Style::Heading);
    u.panel([x + 16, 183, 208, 128], Fill::Card, 9);
    u.icon([x + 93, 217, 54, 54], "doc.richtext", Style::Accent);
    u.text([x + 16, 326, 218, 30], name, Style::Heading);
    let file = FILES
        .iter()
        .find(|file| file.name == name)
        .copied()
        .unwrap_or(FOLDER);
    for (i, (title, value)) in [
        ("종류", file.kind),
        ("크기", file.size),
        ("수정일", file.date),
        ("위치", "프로젝트"),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 373 + i as i32 * 32;
        line(u, x + 16, y, 208);
        u.text([x + 16, y + 2, 48, 28], title, Style::Muted);
        u.text([x + 89, y + 2, 132, 28], value, Style::Body);
    }
    u.button(
        [x + 16, 528, 208, 35],
        "빠른 보기",
        goto("preview"),
        Button::Normal,
    );
    u.button(
        [x + 16, 571, 208, 35],
        "태그 추가",
        goto("tags"),
        Button::Normal,
    );
}

fn results(s: &State, u: &mut Ui, x: i32, w: i32, source: &[(String, File)]) {
    let mode = loc(s, "b.mode", "이름");
    choice(
        u,
        s,
        [x + 16, 143, 74, 34],
        "이름",
        "b.mode",
        "이름",
        "이름",
    );
    choice(
        u,
        s,
        [x + 98, 143, 74, 34],
        "내용",
        "b.mode",
        "내용",
        "이름",
    );
    u.button(
        [x + w - 142, 143, 129, 34],
        "본문 색인 설정",
        goto("index"),
        Button::Normal,
    );
    let query = s.get("b.query").trim().to_lowercase();
    let filter = s.get("b.kind");
    let rows: Vec<_> = source
        .iter()
        .filter(|(name, file)| {
            let matches_query = query.is_empty()
                || name.to_lowercase().contains(&query)
                || (mode == "내용"
                    && format!("프로젝트 출시 디자인 {}", file.kind).contains(&query));
            matches_query && (filter.is_empty() || filter == "전체" || file.kind.contains(filter))
        })
        .cloned()
        .collect();
    let y = 190;
    for (i, label) in [
        "전체",
        "폴더",
        "문서",
        "이미지",
        "동영상",
        "오디오",
        "압축 파일",
    ]
    .into_iter()
    .enumerate()
    {
        choice(
            u,
            s,
            [x + 16 + i as i32 * 74, y, 70, 31],
            label,
            "b.kind",
            label,
            "전체",
        );
    }
    u.text(
        [x + 17, 230, w - 170, 27],
        format!("검색 결과 {}개", rows.len()),
        Style::Muted,
    );
    if rows.is_empty() {
        u.icon(
            [x + w / 2 - 16, 370, 32, 32],
            "magnifyingglass",
            Style::Muted,
        );
        u.text(
            [x + w / 2 - 65, 414, 200, 28],
            "검색 결과 없음",
            Style::Muted,
        );
    } else {
        let rows = page_rows(s, u, &rows, 11, x + w - 146, 226, "검색");
        listing_rows(u, x, 267, w, rows, s.get("b.file"), false, false);
    }
}

fn menus(s: &State, u: &mut Ui, x: i32) {
    let menu = s.get("b.menu");
    let (x, y, entries): (i32, i32, &[(&str, &str)]) = match menu {
        "new" => (
            x + 10,
            126,
            &[
                ("템플릿에서 새 파일", "go:bingo.template"),
                ("새 폴더", "go:bingo.new-folder"),
                ("작업공간 저장", "go:bingo.workspaces"),
                ("새 탭", "b-tab:new"),
            ],
        ),
        "actions" => (
            x + 412,
            126,
            &[
                ("공유", "go:bingo.share"),
                ("접근 권한", "go:bingo.permissions"),
                ("빠른 보기", "go:bingo.preview"),
                ("일괄 이름 변경", "go:bingo.batch"),
                ("태그 추가", "go:bingo.tags"),
                ("보관함에 추가", "b-shelve"),
                ("압축", "go:bingo.compress"),
                ("폴더 사용자 지정", "go:bingo.style"),
                ("비슷한 파일 찾기", "go:bingo.similar"),
                ("휴지통으로 이동", "b-trash"),
                ("휴지통 비우기", "go:bingo.empty-trash"),
            ],
        ),
        "view" => (
            x + 265,
            126,
            &[
                ("목록", "b-view:목록"),
                ("간단한 목록", "b-view:간단한 목록"),
                ("아이콘", "b-view:아이콘"),
                ("썸네일", "b-view:썸네일"),
                ("열", "b-view:열"),
                ("월별 그룹", "b-view:월별 그룹"),
                ("숨김 파일 표시 전환", "b-view:hidden"),
            ],
        ),
        "sort" => (
            x + 350,
            126,
            &[
                ("이름", "b-sort:이름"),
                ("수정일", "b-sort:수정일"),
                ("종류", "b-sort:종류"),
                ("크기", "b-sort:크기"),
                ("정렬 방향 전환", "b-sort:reverse"),
            ],
        ),
        "more" => (
            882,
            49,
            &[
                ("트레이 메뉴", "go:bingo.tray"),
                ("네트워크 볼륨", "go:bingo.volumes"),
                ("전역 검색", "go:bingo.launcher"),
                ("폴더별 저장 공간", "go:bingo.storage"),
                ("파일 보관함", "go:bingo.shelf"),
                ("저장한 작업공간", "go:bingo.workspaces"),
                ("폴더 비교 및 동기화", "go:bingo.sync"),
                ("캐시 및 빌드 결과 정리", "go:bingo.cleanup"),
                ("서버 연결", "go:bingo.server"),
                ("설정", "go:bingo.settings"),
                ("Bingo 정보", "go:bingo.about"),
            ],
        ),
        _ => return,
    };
    u.panel(
        [x - 1, y - 1, 225, entries.len() as i32 * 32 + 14],
        Fill::Line,
        10,
    );
    u.panel([x, y, 223, entries.len() as i32 * 32 + 12], Fill::Card, 9);
    for (i, (label, a)) in entries.iter().enumerate() {
        let style = if a.strip_prefix("b-view:") == Some(loc(s, "b.view", "목록"))
            || a.strip_prefix("b-sort:") == Some(loc(s, "b.sort", "이름"))
        {
            Button::ActiveRow
        } else {
            Button::Row
        };
        u.button([x + 5, y + 6 + i as i32 * 32, 213, 31], *label, *a, style);
    }
}

pub(super) fn launcher(s: &State, u: &mut Ui) {
    u.panel([0, 0, 1120, 700], Fill::Sidebar, 0);
    u.panel([182, 80, 756, 550], Fill::Line, 17);
    u.panel([183, 81, 754, 548], Fill::Card, 16);
    u.icon([207, 106, 22, 22], "magnifyingglass", Style::Accent);
    u.field(
        [241, 95, 631, 42],
        "앱, 파일, 폴더 및 명령 검색",
        "b.launch.query",
        false,
    );
    symbol_button(
        u,
        [880, 99, 36, 34],
        "",
        "gearshape",
        goto("global"),
        Button::Plain,
    );
    line(u, 183, 151, 754);
    for (i, label) in ["전체", "파일", "폴더", "명령", "설정", "앱"]
        .iter()
        .enumerate()
    {
        choice(
            u,
            s,
            [207 + i as i32 * 116, 157, 106, 30],
            label,
            "b.launch.kind",
            label,
            "전체",
        );
    }
    let filter = loc(s, "b.launch.kind", "전체");
    let q = s.get("b.launch.query").trim().to_lowercase();
    if let Ok(n) = q.parse::<f64>() {
        launcher_row(
            s,
            u,
            189,
            0,
            &format!("{n}"),
            "계산기",
            "equal.circle",
            "status:결과를 선택했습니다.",
        );
    } else if let Some((left, right)) = q.split_once('+') {
        match (left.trim().parse::<f64>(), right.trim().parse::<f64>()) {
            (Ok(l), Ok(r)) => launcher_row(
                s,
                u,
                189,
                0,
                &format!("{}", l + r),
                "계산기",
                "equal.circle",
                "status:결과를 선택했습니다.",
            ),
            _ => u.text([209, 188, 580, 30], "검색 결과 없음", Style::Muted),
        };
    } else {
        let rows = [
            ("파일 탐색기", "명령", "folder.fill", "go:bingo.explorer"),
            ("Bingo 소개.pdf", "파일", "doc.richtext", "go:bingo.preview"),
            ("디자인", "폴더", "folder.fill", "b-nav:디자인"),
            ("빠른 링크", "설정", "link", "go:bingo.links"),
            ("설정", "명령", "gearshape", "go:bingo.settings"),
            (
                "계산기",
                "앱 예제",
                "calculator",
                "status:검색 창에서 계산식을 입력할 수 있습니다.",
            ),
        ];
        u.text(
            [208, 191, 650, 25],
            if q.is_empty() {
                "최근 사용"
            } else {
                "검색 결과"
            },
            Style::Muted,
        );
        let mut count = 0;
        for (label, detail, icon, action) in rows {
            if (filter == "전체" || detail.starts_with(filter))
                && (q.is_empty() || format!("{label} {detail}").to_lowercase().contains(&q))
            {
                launcher_row(s, u, 221 + count * 54, count, label, detail, icon, action);
                count += 1;
            }
        }
        if count == 0 {
            u.text([208, 236, 650, 28], "검색 결과 없음", Style::Muted);
        }
    }
    line(u, 183, 570, 754);
    u.button(
        [203, 582, 107, 32],
        "명령 사용법",
        goto("help"),
        Button::Plain,
    );
    u.button(
        [780, 582, 134, 32],
        "파일 탐색기 열기",
        goto("explorer"),
        Button::Plain,
    );
}

#[allow(clippy::too_many_arguments)]
fn launcher_row(
    _s: &State,
    u: &mut Ui,
    y: i32,
    i: i32,
    label: &str,
    detail: &str,
    icon: &str,
    action: &str,
) {
    u.button(
        [197, y, 726, 49],
        "",
        action,
        if i == 0 {
            Button::ActiveRow
        } else {
            Button::Row
        },
    );
    u.panel([208, y + 7, 36, 35], Fill::Tint, 8);
    u.icon([217, y + 15, 18, 18], icon, Style::Accent);
    u.text([260, y + 3, 505, 28], label, Style::Body);
    u.text([260, y + 29, 505, 17], detail, Style::Muted);
    if i == 0 {
        u.text([872, y + 6, 40, 32], "↵", Style::Muted);
    }
}

pub(super) fn action(s: &mut State, a: &str) -> bool {
    if let Some(path) = a.strip_prefix("b-nav:") {
        go_location(s, path);
    } else if let Some(name) = a.strip_prefix("b-file:") {
        if s.get("b.file") == name {
            return action(s, "b-open");
        }
        s.set("b.file", name);
        s.set("b.menu", "");
        s.status = format!("{name} 선택됨");
    } else if let Some(sort) = a.strip_prefix("set:b.sort=") {
        if s.get("b.sort") == sort {
            s.toggle("b.reversed");
        } else {
            s.set("b.sort", sort);
            s.set("b.reversed", "0");
        }
        s.status = format!(
            "{} {}",
            sort,
            if s.on("b.reversed") {
                "내림차순"
            } else {
                "오름차순"
            }
        );
    } else if let Some(menu) = a.strip_prefix("b-menu:") {
        let next = if s.get("b.menu") == menu { "" } else { menu };
        s.set("b.menu", next);
    } else if let Some(sort) = a.strip_prefix("b-sort:") {
        s.set("b.menu", "");
        if sort == "reverse" {
            s.toggle("b.reversed")
        } else {
            s.set("b.sort", sort)
        }
    } else if let Some(view) = a.strip_prefix("b-view:") {
        s.set("b.menu", "");
        if view == "hidden" {
            s.toggle("b.hidden")
        } else {
            s.set("b.view", view)
        }
    } else {
        match a {
            "submit:b.query" => {
                s.set("b.offset.검색", "0");
                s.go("bingo.search")
            }
            "submit:b.launch.query" => {
                s.status = "검색을 완료했습니다. 목록에서 결과를 선택할 수 있습니다.".into();
            }
            "b-nav-back" => {
                let target = loc(s, "b.previous", "홈").to_owned();
                let next = loc(s, "b.location", "프로젝트").to_owned();
                go_location(s, &target);
                s.set("b.next", next);
            }
            "b-nav-next" => {
                let target = s.get("b.next").to_owned();
                if target.is_empty() {
                    s.status = "다음 위치 없음".into();
                } else {
                    go_location(s, &target);
                }
            }
            event if event.starts_with("b-tab:") => switch_tab(s, event),
            "b-open" => {
                let name = loc(s, "b.file", "Bingo 소개.pdf").to_owned();
                let file = files(s, loc(s, "b.location", "프로젝트"))
                    .into_iter()
                    .find(|row| row.0 == name)
                    .map(|row| row.1);
                match file.map(|file| file.kind) {
                    Some("폴더") => go_location(s, &name),
                    Some("ZIP 압축 파일") => s.go("bingo.archive"),
                    Some("동영상" | "오디오") => s.go("bingo.media"),
                    _ => s.go("bingo.preview"),
                }
            }
            "b-shelve" => {
                let name = loc(s, "b.file", "Bingo 소개.pdf").to_owned();
                s.set("b.shelf", name);
                s.set("b.menu", "");
                s.status = "파일 보관함에 추가했습니다.".into();
            }
            "b-trash" => {
                let name = loc(s, "b.file", "Bingo 소개.pdf").to_owned();
                let original = original_name(s, &name);
                s.set(&format!("b.trash.{original}"), "1");
                s.set("b.file", "");
                s.set("b.menu", "");
                s.status = format!("{name}을(를) 휴지통으로 옮겼습니다.");
            }
            _ => return false,
        }
    }
    true
}

fn tabs(s: &State) -> (usize, usize) {
    let n = s
        .get("b.tab.count")
        .parse::<usize>()
        .unwrap_or(1)
        .max(1 + usize::from(s.on("b.tab.exists")))
        .min(5);
    (
        s.get("b.tab.active")
            .parse::<usize>()
            .unwrap_or_default()
            .min(n - 1),
        n,
    )
}
fn tab_key(i: usize) -> String {
    format!("b.tab.path.{i}")
}
fn switch_tab(s: &mut State, a: &str) {
    let (active, mut count) = tabs(s);
    let current = loc(s, "b.location", "프로젝트").to_owned();
    s.set(&tab_key(active), current);
    let mut next = match a {
        "b-tab:new" if count == 5 => {
            s.status = "탭을 최대 5개까지 열 수 있습니다.".into();
            return;
        }
        "b-tab:new" => {
            count += 1;
            s.set(&tab_key(count - 1), "다운로드");
            count - 1
        }
        "b-tab:first" => 0,
        "b-tab:second" | "b-tab:close" => 1,
        _ => a
            .rsplit(':')
            .next()
            .and_then(|i| i.parse().ok())
            .unwrap_or(active),
    };
    if next >= count {
        return;
    }
    if a.starts_with("b-tab:close") && next > 0 {
        for i in next..count - 1 {
            s.set(&tab_key(i), s.get(&tab_key(i + 1)).to_owned());
        }
        count -= 1;
        next = if active > next {
            active - 1
        } else {
            active.min(count - 1)
        };
    } else if active == next && s.page == "bingo.explorer" {
        return;
    }
    s.set("b.tab.exists", if count > 1 { "1" } else { "0" });
    s.set("b.tab.active", next.to_string());
    s.set("b.tab.count", count.to_string());
    let target = loc(
        s,
        &tab_key(next),
        if next == 0 {
            "프로젝트"
        } else {
            "다운로드"
        },
    )
    .to_owned();
    go_location(s, &target);
}
fn go_location(s: &mut State, path: &str) {
    let previous = loc(s, "b.location", "프로젝트").to_owned();
    if previous != path {
        s.set("b.previous", previous);
        s.set("b.next", "");
    }
    s.set("b.location", path);
    s.set("b.menu", "");
    s.set("b.file", "");
    s.go("bingo.explorer");
}

pub(super) fn original_name(s: &State, display: &str) -> String {
    let location = loc(s, "b.location", "프로젝트");
    let prefix = format!("{location}/");
    s.values
        .iter()
        .find_map(|(key, value)| {
            let id = key.strip_prefix("b.name.")?;
            (id.starts_with(&prefix)
                && value == display
                && s.get(&format!("b.trash.{id}")).is_empty())
            .then(|| id.to_owned())
        })
        .unwrap_or_else(|| format!("{location}/{display}"))
}
pub(super) fn exists(s: &State, name: &str) -> bool {
    files(s, loc(s, "b.location", "프로젝트"))
        .iter()
        .any(|r| r.0 == name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Application, Gallery};
    #[test]
    fn sizes_and_search_follow_live_rows() {
        let mut g = Gallery::open("bingo.explorer");
        g.dispatch("set:b.sort=크기");
        let rows = files(&g.state, "프로젝트");
        let sizes: Vec<_> = rows
            .iter()
            .map(|r| r.1.size)
            .filter(|v| !v.is_empty())
            .collect();
        assert_eq!(
            sizes,
            [
                "18 KB", "76 KB", "1.6 MB", "2.4 MB", "8.1 MB", "12.8 MB", "48.2 MB"
            ]
        );
        g.dispatch("set:b.sort=크기");
        assert_eq!(files(&g.state, "프로젝트")[0].1.size, "48.2 MB");
        g.dispatch("go:bingo.search");
        assert_eq!(
            g.render()
                .items
                .iter()
                .find(|i| i.action.starts_with("b-file:"))
                .unwrap()
                .action,
            format!("b-file:{}", rows.last().unwrap().0)
        );
    }
    #[test]
    fn duplicate_names_are_local_and_reusable() {
        let mut g = Gallery::open("bingo.explorer");
        for folder in ["프로젝트", "문서"] {
            g.dispatch(&format!("b-nav:{folder}"));
            g.edit("b.folder.input", "새 항목".into());
            g.dispatch("submit:b.folder.input");
            assert!(exists(&g.state, "새 항목"));
        }
        g.dispatch("b-trash");
        assert!(!exists(&g.state, "새 항목"));
        assert_eq!(files(&g.state, "프로젝트")[0].0, "새 항목");
        g.edit("b.folder.input", "새 항목".into());
        g.dispatch("submit:b.folder.input");
        assert!(exists(&g.state, "새 항목"));
        g.dispatch("b-empty-trash");
        assert!(exists(&g.state, "새 항목"));
        g.edit("b.folder.input", "새 항목".into());
        g.dispatch("submit:b.folder.input");
        assert_eq!(g.state.page, "bingo.conflict");
    }
    #[test]
    fn overflow_rows_remain_accessible() {
        let mut g = Gallery::open("bingo.explorer");
        for i in 0..18 {
            create_item(&mut g.state, "b.docs", &format!("{i}.txt"));
        }
        for view in ["목록", "아이콘", "월별 그룹"] {
            g.dispatch(&format!("b-view:{view}"));
            g.dispatch("set:b.offset.프로젝트=0");
            let mut count = 0;
            for _ in 0..4 {
                let ui = g.render();
                count += ui
                    .items
                    .iter()
                    .filter(|i| i.action.starts_with("b-file:"))
                    .count();
                let Some(button) = ui
                    .items
                    .iter()
                    .find(|i| i.text == "다음" && i.action.starts_with("set:b.offset."))
                else {
                    break;
                };
                g.dispatch(&button.action);
            }
            assert_eq!(count, files(&g.state, "프로젝트").len());
        }
    }
}
