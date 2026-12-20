use naru_ui::{widgets::*, *};
pub const PAGES: &[(&str, &str)] = &[
    ("ui.navigation", "탐색과 도구 모음"),
    ("ui.details", "그룹과 아코디언"),
    ("ui.overlays", "대화상자와 알림"),
    ("ui.messages", "메시지와 첨부"),
    ("ui.tokens", "표식과 바로 가기"),
    ("ui.activity", "진행 표시와 상태"),
    ("ui.code", "코드와 변경 비교"),
    ("ui.media", "캔버스와 프레임"),
    ("ui.icons", "플랫폼 기본 아이콘"),
    ("ui.system", "시스템 연동"),
];
pub fn cases() -> Vec<String> {
    [
        "overlays|show:dialog",
        "overlays|show:sheet",
        "overlays|show:popover",
        "overlays|show:tooltip",
        "overlays|show:hover",
        "overlays|show:notification",
        "overlays|show:alert",
        "messages|show:attach",
        "messages|show:send",
        "tokens|show:remove",
        "activity|show:load",
        "details|show:fold",
        "code|show:diff",
        "media|show:play",
        "system|show:menu",
        "icons|show:icons2",
        "icons|show:icons1",
    ]
    .into_iter()
    .map(|s| format!("@case:ui.{s}"))
    .collect()
}
fn num(s: &State, key: &str) -> usize {
    s.get(key).parse().unwrap_or_default()
}
fn entries<'a>(pairs: &'a [(&str, &str)]) -> Vec<Choice<'a>> {
    pairs.iter().map(|(a, b)| Choice::new(a, b)).collect()
}
pub fn render(s: &State, u: &mut Ui) {
    let (_, title) = PAGES.iter().find(|v| v.0 == s.page).unwrap();
    u.panel([0, 0, 1120, 700], Fill::Canvas, 0);
    u.text([40, 22, 760, 42], *title, Style::Title);
    u.text([882, 30, 200, 26], "NARU   /   COMPONENTS", Style::Small);
    u.separator([40, 80, 1040, 1]);
    let phase = num(s, "phase");
    let selected = num(s, "nav");
    match s.page.as_str() {
        "ui.navigation" => {
            let names = ["최근 작업", "즐겨찾기", "보관함"];
            let items = entries(&[
                ("최근 작업", "show:nav0"),
                ("즐겨찾기", "show:nav1"),
                ("보관함", "show:nav2"),
            ]);
            u.navigation(
                [42, 106, 220, 156],
                Navigation::Sidebar,
                &items,
                Some(selected),
            );
            u.navigation(
                [294, 106, 475, 40],
                Navigation::Tabs,
                &items,
                Some(selected),
            );
            u.navigation(
                [800, 106, 280, 40],
                Navigation::Toolbar,
                &entries(&[("새 항목", "show:add"), ("지우기", "show:clear")]),
                None,
            );
            u.navigation(
                [294, 165, 327, 36],
                Navigation::Breadcrumb,
                &entries(&[
                    ("홈", "show:nav0"),
                    ("작업공간", "show:nav1"),
                    (names[selected], "show:nav2"),
                ]),
                None,
            );
            let count = num(s, names[selected]);
            if count == 0 {
                u.surface(
                    [294, 226, 786, 200],
                    Surface::Empty,
                    "항목 없음",
                    "새 항목을 추가하면 이곳에 표시됩니다.",
                    &entries(&[("항목 추가", "show:add")]),
                )
            } else {
                u.description_list(
                    [294, 226, 770, 130],
                    &[
                        ("분류", names[selected]),
                        ("항목 수", &count.to_string()),
                        ("저장 위치", "현재 창"),
                    ],
                )
            }
            u.field([42, 468, 450, 40], "명령 검색 후 Enter", "cmd", false);
            let filtered: Vec<_> = items
                .into_iter()
                .filter(|i| i.label.contains(s.get("cmd")))
                .collect();
            if filtered.is_empty() {
                u.text([42, 530, 400, 32], "일치하는 명령 없음", Style::Muted)
            } else {
                u.navigation([42, 520, 450, 138], Navigation::Command, &filtered, None)
            }
        }
        "ui.details" => {
            let open = s.get("section").parse::<usize>().ok().filter(|&n| n < 3);
            u.accordion(
                [40, 110, 480, 260],
                &entries(&[
                    ("일반", "show:part0"),
                    ("표시", "show:part1"),
                    ("동기화", "show:part2"),
                ]),
                open,
                open.map(|i| {
                    [
                        "기본 동작을 관리합니다.",
                        "테마와 글자 크기를 조정합니다.",
                        "연결된 기기 사이의 변경 사항을 관리합니다.",
                    ][i]
                })
                .unwrap_or(""),
            );
            u.surface(
                [555, 110, 525, 178],
                Surface::Group,
                "표시 옵션",
                "현재 창의 표시 방식을 설정합니다.",
                &entries(&[("밝게", "show:light"), ("어둡게", "show:dark")]),
            );
            let dark = s.on("dark");
            u.panel(
                [555, 306, 525, 104],
                if dark { Fill::Dark } else { Fill::Card },
                8,
            );
            u.text(
                [582, 336, 426, 38],
                "전체 창에 테마 적용",
                if dark { Style::White } else { Style::Heading },
            );
            u.disclosure([40, 422, 480, 38], "상세 정보", "show:fold", s.on("fold"));
            if s.on("fold") {
                u.description_list(
                    [40, 478, 480, 152],
                    &[
                        ("방식", "기본 컨트롤"),
                        ("언어", "한국어"),
                        ("색상", if dark { "어둡게" } else { "밝게" }),
                    ],
                )
            }
        }
        "ui.overlays" => {
            for enter in ["show:hover", "show:tooltip"] {
                u.gestures.push(Gesture::Hover {
                    enter: enter.into(),
                    leave: "show:close".into(),
                });
            }
            let buttons = [
                ("대화상자", "dialog"),
                ("시트", "sheet"),
                ("팝오버", "popover"),
                ("도움말", "tooltip"),
                ("호버 카드", "hover"),
                ("알림", "notification"),
                ("경고", "alert"),
            ];
            let active = s.get("overlay");
            let modal = matches!(active, "dialog" | "sheet");
            if !modal {
                for (i, (name, id)) in buttons.iter().enumerate() {
                    u.button(
                        [40, 106 + i as i32 * 63, 220, 42],
                        *name,
                        format!("show:{id}"),
                        Button::Normal,
                    )
                }
            }
            if let Some((title, _)) = buttons.iter().find(|b| b.1 == active) {
                let kind = match active {
                    "dialog" => Surface::Dialog,
                    "sheet" => Surface::Sheet,
                    "popover" => Surface::Popover,
                    "tooltip" => Surface::Tooltip,
                    "hover" => Surface::HoverCard,
                    "notification" => Surface::Notification,
                    _ => Surface::Alert,
                };
                let r = match active {
                    "sheet" => [600, 98, 490, 580],
                    "notification" => [610, 492, 470, 158],
                    "tooltip" => [292, 285, 402, 140],
                    "hover" => [292, 350, 448, 185],
                    _ => [308, 174, 570, 258],
                };
                let options = if modal || active == "alert" {
                    entries(&[("취소", "show:close"), ("적용", "show:apply")])
                } else {
                    entries(&[("닫기", "show:close")])
                };
                u.surface(
                    r,
                    kind,
                    title,
                    match active {
                        "tooltip" => "항목의 위치와 크기를 확인합니다.",
                        "hover" => "디자인 팀    최근 수정 10분 전",
                        "notification" => "파일을 저장했습니다.",
                        "alert" => "저장하지 않은 변경 사항이 있습니다.",
                        _ => "변경 사항을 현재 창에 적용하시겠습니까?",
                    },
                    &options,
                );
            } else {
                u.text(
                    [316, 192, 685, 42],
                    "왼쪽에서 표시할 항목을 선택하십시오.",
                    Style::Muted,
                )
            }
            u.text(
                [42, 625, 465, 35],
                format!("적용 횟수  {}", num(s, "applied")),
                Style::Muted,
            );
        }
        "ui.messages" => {
            u.token([40, 110, 44, 44], Token::Avatar, "나", "");
            u.surface(
                [104, 110, 640, 94],
                Surface::Bubble,
                "작업공간",
                "메시지를 입력하고 Enter를 누르십시오.",
                &[],
            );
            let messages: Vec<_> = s.get("messages").lines().collect();
            let skip = num(s, "skip").min(messages.len().saturating_sub(3));
            for (i, m) in messages.iter().rev().skip(skip).take(3).enumerate() {
                u.surface(
                    [236, 221 + (2 - i as i32) * 92, 840, 82],
                    Surface::Bubble,
                    "보낸 메시지",
                    m,
                    &[],
                )
            }
            u.button(
                [40, 310, 142, 38],
                "이전 메시지",
                "show:older",
                Button::Normal,
            );
            u.button(
                [40, 360, 142, 38],
                "최신 메시지",
                "show:newer",
                Button::Normal,
            );
            if s.on("attach") {
                u.token(
                    [40, 526, 340, 36],
                    Token::Attachment,
                    &format!("{}  첨부 해제", s.get("file.name")),
                    "show:attach",
                )
            }
            u.field([40, 582, 694, 44], "메시지", "draft", false);
            u.button([748, 582, 150, 44], "첨부", "show:attach", Button::Normal);
            u.button([910, 582, 165, 44], "보내기", "show:send", Button::Primary);
        }
        "ui.tokens" => {
            u.token([40, 118, 52, 52], Token::Avatar, "김", "");
            u.token([110, 124, 120, 38], Token::Badge, "관리자", "");
            u.token([252, 124, 92, 38], Token::Marker, "온라인", "");
            u.token([370, 124, 132, 38], Token::Shortcut, "Ctrl + K", "");
            u.token(
                [530, 124, 205, 38],
                Token::Link,
                "명령 목록 열기",
                "go:ui.navigation",
            );
            for i in 0..4 {
                if !s.on(&format!("tag{i}")) {
                    u.token(
                        [40 + i * 179, 218, 164, 38],
                        Token::Tag,
                        &format!("{}   삭제", ["기획", "검토", "디자인", "개발"][i as usize]),
                        &format!("show:tag{i}"),
                    )
                }
            }
            u.button(
                [40, 296, 182, 40],
                "태그 초기화",
                "show:tags",
                Button::Normal,
            );
            u.button(
                [238, 296, 182, 40],
                "모두 삭제",
                "show:remove",
                Button::Normal,
            );
            u.carousel(
                [40, 400, 630, 45],
                &["개요", "설계", "시험"],
                num(s, "slide"),
                "show:prev",
                "show:next",
            );
            u.icon(
                [40, 480, 104, 104],
                ["folder", "gearshape", "checkmark.circle"][num(s, "slide")],
                Style::Accent,
            )
        }
        "ui.activity" => {
            u.button(
                [40, 118, 184, 42],
                if s.on("running") {
                    "일시 정지"
                } else {
                    "시작"
                },
                "show:load",
                Button::Primary,
            );
            u.button(
                [240, 118, 160, 42],
                "한 단계",
                "show:advance",
                Button::Normal,
            );
            u.button([416, 118, 160, 42], "초기화", "show:zero", Button::Normal);
            u.activity([40, 196, 60, 50], Activity::Spinner, phase);
            u.text(
                [120, 200, 430, 38],
                format!("{}%", phase % 101),
                Style::Heading,
            );
            u.progress([40, 270, 760, 16], (phase % 101) as f64 / 100.);
            for i in 0..3 {
                u.activity(
                    [40, 344 + i * 46, 575 - 90 * i, 28],
                    if i == 0 {
                        Activity::Skeleton
                    } else {
                        Activity::Shimmer
                    },
                    phase,
                )
            }
            u.status_bar(
                [40, 574, 1038, 48],
                if s.on("running") {
                    "처리 중"
                } else {
                    "대기 중"
                },
                "상태 표시줄",
            )
        }
        "ui.code" => {
            u.text_area([40, 100, 1040, 142], "Rust 소스", "source");
            for (i, (label, event)) in [
                ("구문 강조", "submit:source"),
                ("기준 저장", "show:snapshot"),
                ("비교 전환", "show:diff"),
                ("이전 줄", "show:up"),
                ("다음 줄", "show:down"),
                ("왼쪽", "show:left"),
                ("오른쪽", "show:right"),
            ]
            .iter()
            .enumerate()
            {
                u.button(
                    [40 + i as i32 * 149, 255, 138, 36],
                    *label,
                    *event,
                    Button::Normal,
                );
            }
            let source = s.get("source");
            let left = num(s, "code.left");
            let top = num(s, "code.top");
            let rect = [40, 310, 1040, 312];
            if s.on("diff") {
                let changes = code::changes(s.get("baseline"), source);
                for (i, c) in changes.iter().skip(top).take(12).enumerate() {
                    let (sign, style) = match (c.old, c.new) {
                        (None, _) => ("+", Style::Green),
                        (_, None) => ("-", Style::Red),
                        _ => (" ", Style::Mono),
                    };
                    let n = |v: Option<usize>| v.map(|v| v.to_string()).unwrap_or_default();
                    let txt: String = c
                        .text
                        .trim_end_matches(['\n', '\r'])
                        .chars()
                        .skip(left)
                        .take(112)
                        .collect();
                    u.text(
                        [40, 310 + i as i32 * 26, 1040, 26],
                        format!("{:>4} {:>4} {sign}  {txt}", n(c.old), n(c.new)),
                        style,
                    );
                }
            } else {
                u.rust_source(rect, source, top, left);
            }
            u.text(
                [40, 638, 1040, 30],
                format!(
                    "{}    {}행  {}열부터 표시",
                    if s.on("diff") {
                        "변경 비교"
                    } else {
                        "Rust"
                    },
                    top + 1,
                    left + 1
                ),
                Style::Muted,
            );
        }
        "ui.media" => {
            let mut img = Canvas::new(24, 16);
            let cx = (phase % 16) as i32;
            img.line([0, 14], [23, 14], Fill::Line);
            for i in 0..6 {
                img.line([cx, 5 + i], [cx + 5, 5 + i], Fill::Blue)
            }
            img.line([0, 12], [12, 1], Fill::Green);
            img.line([12, 1], [23, 12], Fill::Green);
            img.draw(u, [40, 118, 576, 384]);
            u.button(
                [40, 528, 175, 42],
                if s.on("playing") { "정지" } else { "재생" },
                "show:play",
                Button::Primary,
            );
            u.button(
                [230, 528, 166, 42],
                "다음 프레임",
                "show:advance",
                Button::Normal,
            );
            u.text(
                [420, 528, 290, 42],
                format!("프레임  {}", phase % 16 + 1),
                Style::Mono,
            );
        }
        "ui.icons" => {
            let group = num(s, "icons");
            for (i, name) in ICON_NAMES.iter().skip(group * 25).take(25).enumerate() {
                let x = 40 + i as i32 % 5 * 210;
                let y = 106 + i as i32 / 5 * 98;
                u.icon([x + 4, y, 33, 33], name, Style::Accent);
                u.button(
                    [x, y + 38, 203, 40],
                    *name,
                    format!("show:symbol{name}"),
                    Button::Row,
                );
            }
            u.navigation(
                [40, 611, 570, 40],
                Navigation::Tabs,
                &entries(&[
                    ("1", "show:icons0"),
                    ("2", "show:icons1"),
                    ("3", "show:icons2"),
                ]),
                Some(group),
            )
        }
        "ui.system" => {
            u.field([40, 118, 655, 40], "클립보드 텍스트", "clip", false);
            for (i, (t, e)) in [
                ("복사", "copy"),
                ("붙여넣기", "paste"),
                ("메뉴", "menu"),
                ("읽기", "speak"),
                ("접근성 알림", "announce"),
            ]
            .iter()
            .enumerate()
            {
                u.button(
                    [40 + 182 * i as i32, 180, 170, 40],
                    *t,
                    format!("show:{e}"),
                    Button::Normal,
                )
            }
            if s.on("menu") {
                u.navigation(
                    [402, 230, 260, 114],
                    Navigation::Menu,
                    &entries(&[
                        ("복사", "show:copy"),
                        ("붙여넣기", "show:paste"),
                        ("닫기", "show:menu"),
                    ]),
                    None,
                )
            }
            u.status_bar([40, 418, 1035, 50], &s.status, "알림 영역")
        }
        _ => unreachable!(),
    }
}
pub fn action(s: &mut State, a: &str) -> bool {
    let e = match a {
        "submit:draft" => "send",
        "submit:cmd" => {
            s.status = "명령 목록을 갱신했습니다.".into();
            return true;
        }
        "submit:source" | "submit:clip" => {
            if a == "submit:source" {
                s.set("code.top", "0");
                s.set("code.left", "0");
                s.set("diff", "0");
            }
            s.status = "입력 완료".into();
            return true;
        }
        "@tick"
            if (s.page == "ui.media" && s.on("playing"))
                || (s.page == "ui.activity" && s.on("running")) =>
        {
            "advance"
        }
        _ => match a.strip_prefix("show:") {
            Some(v) => v,
            None => return false,
        },
    };
    match e {
        "dialog" | "sheet" | "popover" | "hover" | "tooltip" | "notification" | "alert" => {
            s.set("overlay", e)
        }
        "apply" | "close" => {
            s.set("overlay", "");
            if e == "apply" {
                s.set("applied", (num(s, "applied") + 1).to_string());
                s.status = "적용했습니다.".into();
            }
        }
        "add" | "clear" => {
            let k = ["최근 작업", "즐겨찾기", "보관함"][num(s, "nav")];
            s.set(k, if e == "add" { num(s, k) + 1 } else { 0 }.to_string());
        }
        "attach" => {
            s.set("file.name", "기획안.pdf");
            s.toggle(e)
        }
        "diff" => {
            s.toggle(e);
            s.set("code.top", "0");
        }
        "snapshot" => {
            s.set("baseline", s.get("source").to_owned());
            s.set("code.top", "0");
            s.status = "비교 기준을 저장했습니다.".into();
        }
        "up" | "down" | "left" | "right" => {
            let key = if matches!(e, "up" | "down") {
                "code.top"
            } else {
                "code.left"
            };
            let n = num(s, key);
            let n = if matches!(e, "up" | "left") {
                n.saturating_sub(12)
            } else {
                let source = s.get("source");
                let limit = if key == "code.top" {
                    if s.on("diff") {
                        code::changes(s.get("baseline"), source).len()
                    } else {
                        source.lines().count()
                    }
                } else {
                    source
                        .lines()
                        .chain(s.get("baseline").lines())
                        .map(|v| v.chars().count())
                        .max()
                        .unwrap_or_default()
                };
                n.saturating_add(12).min(limit.saturating_sub(1) / 12 * 12)
            };
            s.set(key, n.to_string());
        }
        "fold" | "menu" => s.toggle(e),
        "light" | "dark" => s.set("dark", if e == "dark" { "1" } else { "0" }),
        "part0" | "part1" | "part2" => {
            let id = &e[4..];
            s.set("section", if s.get("section") == id { "" } else { id })
        }
        "nav0" | "nav1" | "nav2" => s.set("nav", &e[3..]),
        "icons0" | "icons1" | "icons2" => s.set("icons", &e[5..]),
        "tag0" | "tag1" | "tag2" | "tag3" => s.set(e, "1"),
        "tags" | "remove" => {
            for i in 0..4 {
                s.set(&format!("tag{i}"), if e == "tags" { "0" } else { "1" })
            }
        }
        "prev" | "next" => s.set(
            "slide",
            ((num(s, "slide") + if e == "prev" { 2 } else { 1 }) % 3).to_string(),
        ),
        "play" => s.toggle("playing"),
        "load" => s.toggle("running"),
        "zero" => {
            s.set("phase", "0");
            s.set("running", "0");
        }
        "advance" => s.set(
            "phase",
            ((num(s, "phase") + 1) % (16 * 101 * 12)).to_string(),
        ),
        "older" | "newer" => {
            let max = s.get("messages").lines().count().saturating_sub(3);
            let n = num(s, "skip");
            s.set(
                "skip",
                if e == "older" {
                    (n + 1).min(max)
                } else {
                    n.saturating_sub(1)
                }
                .to_string(),
            );
            s.status = format!("메시지 위치  {}", num(s, "skip") + 1);
        }
        "send" => {
            let message = format!(
                "{}{}",
                s.get("draft").trim(),
                if s.on("attach") {
                    format!("   [{}]", s.get("file.name"))
                } else {
                    String::new()
                }
            );
            if message.is_empty() {
                s.status = "내용을 입력하십시오.".into()
            } else {
                s.append_message("messages", &message, 100);
                s.set("draft", "");
                s.set("attach", "0");
                s.set("skip", "0");
            }
        }
        "copy" | "paste" | "speak" | "announce" => {
            s.set("menu", "0");
            s.status = match e {
                "copy" => "복사 요청",
                "paste" => "붙여넣기 요청",
                "announce" => "접근성 알림 요청",
                _ => "읽기 요청",
            }
            .into()
        }
        _ if e.starts_with("symbol") => s.status = e[6..].into(),
        _ => return false,
    }
    true
}
pub fn init_code(s: &mut State) {
    s.set(
        "source",
        "fn main() {\n    let answer = 42;\n    println!(\"결과 {answer}\");\n}",
    );
    s.set("baseline", "fn main() {\n    let answer = 0;\n}");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transitions() {
        let mut s = State::default();
        s.go("ui.overlays");
        action(&mut s, "show:dialog");
        action(&mut s, "show:apply");
        assert_eq!(s.get("applied"), "1");
        assert_eq!(s.get("overlay"), "");
        s.go("ui.messages");
        s.set("draft", "자료");
        action(&mut s, "show:attach");
        action(&mut s, "submit:draft");
        assert_eq!(s.get("messages"), "자료   [기획안.pdf]");
        assert_eq!(s.get("draft"), "");
        s.go("ui.activity");
        action(&mut s, "show:load");
        action(&mut s, "@tick");
        assert_eq!(s.get("phase"), "1");
        action(&mut s, "show:load");
        assert!(!action(&mut s, "@tick"));
    }
}
