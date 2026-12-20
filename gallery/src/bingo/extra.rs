use super::*;

pub(super) fn page(s: &State, u: &mut Ui) {
    let id = s.page.as_str();
    let title = PAGES.iter().find(|p| p.0 == id).unwrap().1;
    let file = loc(s, "b.file", "Bingo 소개.pdf");
    u.panel([182, 64, 756, 570], Fill::Card, 16);
    u.text([218, 95, 670, 40], title, Style::Title);
    u.text([218, 145, 670, 26], file, Style::Muted);
    line(u, 218, 188, 684);
    match id {
        "bingo.tray" => {
            for (i, (name, a)) in [
                ("Bingo 열기", "go:bingo.explorer"),
                ("전역 검색", "go:bingo.launcher"),
                ("설정", "go:bingo.settings"),
                ("업데이트 확인", "go:bingo.update"),
                ("Bingo 종료", "toggle:b.quit"),
            ]
            .into_iter()
            .enumerate()
            {
                u.button([222, 205 + i as i32 * 53, 670, 46], name, a, Button::Row);
            }
            if s.on("b.quit") {
                u.text(
                    [220, 486, 620, 32],
                    "예제의 종료 요청을 받았습니다. 갤러리는 계속 실행됩니다.",
                    Style::Muted,
                );
            }
        }
        "bingo.permissions" => {
            let mut bits = 0;
            for (i, name) in ["소유자", "그룹", "기타"].iter().enumerate() {
                let y = 253 + i as i32 * 63;
                u.text([220, y, 145, 32], *name, Style::Body);
                for (j, access) in ["읽기", "쓰기", "실행"].iter().enumerate() {
                    let n = 8 - i * 3 - j;
                    let key = format!("b.mode.{n}");
                    let default = 0o644 & (1 << n) != 0;
                    check(
                        u,
                        s,
                        [406 + j as i32 * 151, y, 131, 32],
                        access,
                        &key,
                        default,
                    );
                    if loc(s, &key, if default { "1" } else { "0" }) == "1" {
                        bits |= 1 << n
                    }
                }
            }
            u.text(
                [218, 451, 300, 36],
                format!("권한  {bits:03o}"),
                Style::Mono,
            );
            u.button(
                [715, 449, 171, 37],
                "권한 적용",
                format!("b-save-mode:{bits:03o}"),
                Button::Primary,
            );
            u.text(
                [220, 505, 520, 30],
                format!("적용된 권한  {}", loc(s, "b.mode.saved", "644")),
                Style::Muted,
            );
        }
        "bingo.template" => {
            u.field([222, 220, 660, 39], "파일 이름", "b.template.name", false);
            for (i, (label, ext)) in [
                ("텍스트", "txt"),
                ("마크다운", "md"),
                ("표", "csv"),
                ("JSON", "json"),
            ]
            .into_iter()
            .enumerate()
            {
                choice(
                    u,
                    s,
                    [222 + i as i32 * 165, 284, 151, 36],
                    label,
                    "b.ext",
                    ext,
                    "txt",
                );
            }
            u.text(
                [224, 360, 650, 38],
                format!(
                    "{}.{}",
                    loc(s, "b.template.name", "제목 없음"),
                    loc(s, "b.ext", "txt")
                ),
                Style::Heading,
            );
            u.button(
                [705, 450, 179, 36],
                "파일 만들기",
                "submit:b.template.name",
                Button::Primary,
            );
        }
        "bingo.share" => {
            for (i, label) in ["링크 복사", "메일", "메시지", "AirDrop"]
                .iter()
                .enumerate()
            {
                choice(
                    u,
                    s,
                    [224, 209 + i as i32 * 55, 652, 43],
                    label,
                    "b.channel",
                    label,
                    "링크 복사",
                )
            }
            u.button([719, 465, 160, 37], "공유", "b-share", Button::Primary);
        }
        "bingo.volumes" => {
            if s.on("b.forgot") {
                u.text([220, 220, 615, 35], "연결 기록 없음", Style::Heading);
                u.button(
                    [220, 336, 160, 36],
                    "서버 연결",
                    "go:bingo.network",
                    Button::Normal,
                );
                return;
            }
            let current = loc(s, "b.server", "smb://sample-nas.local/team");
            u.text([220, 220, 615, 35], current, Style::Heading);
            u.text(
                [220, 276, 600, 30],
                if s.on("b.ejected") {
                    "연결 해제됨"
                } else {
                    "연결됨"
                },
                Style::Accent,
            );
            u.button(
                [220, 336, 160, 36],
                if s.on("b.ejected") {
                    "다시 연결"
                } else {
                    "꺼내기"
                },
                "toggle:b.ejected",
                Button::Normal,
            );
            u.button([390, 336, 160, 36], "기록 삭제", "b-forget", Button::Normal);
            u.button(
                [560, 336, 160, 36],
                "서버 연결",
                goto("server"),
                Button::Primary,
            );
            if s.on("b.forgot") {
                u.text(
                    [221, 415, 630, 30],
                    "저장된 최근 서버가 없습니다.",
                    Style::Muted,
                );
            }
        }
        "bingo.ffmpeg" | "bingo.archive-progress" => {
            let codec = id == "bingo.ffmpeg";
            let key = if codec { "b.codec" } else { "b.extract" };
            let phase = loc(s, key, "대기");
            u.text(
                [220, 228, 600, 36],
                if codec {
                    "미디어 재생 도구 다운로드"
                } else {
                    loc(s, "b.archive.name", "Launch assets.zip")
                },
                Style::Heading,
            );
            let pct = match phase {
                "진행 중" => 46,
                "완료" => 100,
                _ => 0,
            };
            u.progress([220, 301, 660, 15], pct as f64 / 100.);
            u.text(
                [220, 338, 660, 31],
                format!("{phase}    {pct}%"),
                Style::Mono,
            );
            let (label, next) = match phase {
                "진행 중" => ("완료 보기", "완료"),
                "실패" | "취소됨" => ("다시 시도", "진행 중"),
                "완료" => ("처음으로", "대기"),
                _ => ("시작", "진행 중"),
            };
            u.button(
                [220, 415, 145, 36],
                label,
                format!("set:{key}={next}"),
                Button::Primary,
            );
            if phase == "진행 중" {
                u.button(
                    [380, 415, 145, 36],
                    "취소",
                    format!("set:{key}=취소됨"),
                    Button::Normal,
                );
                u.button(
                    [540, 415, 145, 36],
                    "실패 보기",
                    format!("set:{key}=실패"),
                    Button::Normal,
                );
            }
            if phase == "완료" {
                u.button(
                    [539, 415, 220, 36],
                    "열기",
                    goto(if codec { "media" } else { "archive" }),
                    Button::Normal,
                );
            }
        }
        "bingo.thumbnail" => {
            u.panel([220, 210, 675, 194], Fill::Black, 10);
            u.icon([524, 259, 64, 64], "film", Style::White);
            let n = loc(s, "b.frame", "0").parse::<usize>().unwrap_or_default();
            u.text(
                [460, 337, 245, 30],
                format!("{n:02}초  /  60초"),
                Style::Code,
            );
            u.progress([220, 420, 675, 10], n as f64 / 60.);
            for i in 0..=6 {
                let v = i * 10;
                choice(
                    u,
                    s,
                    [220 + i * 97, 453, 89, 35],
                    &format!("{v}초"),
                    "b.frame",
                    &v.to_string(),
                    "0",
                );
            }
            u.button(
                [220, 505, 180, 35],
                "재생 도구",
                goto("ffmpeg"),
                Button::Plain,
            );
            u.button(
                [708, 505, 186, 35],
                "재생 화면",
                goto("media"),
                Button::Normal,
            );
        }
        "bingo.index-notice" => {
            u.icon([220, 221, 42, 42], "checkmark.circle", Style::Green);
            u.text([285, 225, 523, 35], "파일 본문 색인 완료", Style::Heading);
            u.text(
                [220, 305, 640, 30],
                "문서 142개 중 139개 완료, 접근 권한이 없는 항목 3개",
                Style::Body,
            );
            u.button(
                [220, 391, 157, 38],
                "색인 설정",
                goto("index"),
                Button::Normal,
            );
            u.button(
                [390, 391, 157, 38],
                "접근 권한",
                goto("access"),
                Button::Normal,
            );
            u.button([560, 391, 157, 38], "검색", goto("search"), Button::Primary);
        }
        _ => unreachable!(),
    }
    u.button([755, 562, 134, 36], "닫기", "back", Button::Normal);
}
pub(super) fn action(s: &mut State, a: &str) -> bool {
    if let Some(mode) = a.strip_prefix("b-save-mode:") {
        s.set("b.mode.saved", mode);
    } else {
        match a {
            "b-share" => {
                s.status = format!(
                    "{} 공유 요청을 확인했습니다. 실제 전송은 하지 않습니다.",
                    loc(s, "b.channel", "링크 복사")
                )
            }
            "b-forget" => {
                s.set("b.server", "");
                s.set("b.forgot", "1");
                s.set("b.ejected", "1");
            }
            "submit:b.template.name" => {
                let stem = loc(s, "b.template.name", "제목 없음").trim();
                if stem.is_empty()
                    || stem.contains(['/', '\\', '\n', '\r'])
                    || matches!(stem, "." | "..")
                {
                    s.status = "파일 이름을 확인하십시오.".into();
                    return true;
                }
                let name = format!("{stem}.{}", loc(s, "b.ext", "txt"));
                let key = format!("b.docs.{}", loc(s, "b.location", "프로젝트"));
                let existing = s.get(&key);
                if super::explorer::exists(s, &name) {
                    s.go("bingo.conflict");
                    return true;
                }
                s.set(&key, format!("{name}\n{existing}"));
                s.set("b.file", name);
                s.set("b.template.name", "");
                s.go("bingo.explorer");
            }
            _ => return false,
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use crate::*;
    #[test]
    fn document_lifecycle() {
        let mut g = Gallery::open("bingo.template");
        g.edit("b.template.name", "자료".into());
        g.dispatch("submit:b.template.name");
        assert_eq!(g.state.get("b.file"), "자료.txt");
        for next in ["자료2.txt", "자료3.txt"] {
            g.dispatch("go:bingo.rename");
            g.edit("b.rename.input", next.into());
            g.dispatch("submit:b.rename.input");
            assert!(super::super::explorer::exists(&g.state, next));
        }
        g.dispatch("b-trash");
        assert!(!super::super::explorer::exists(&g.state, "자료3.txt"));
        g.dispatch("b-empty-trash");
        assert_eq!(g.state.get("b.trash.자료.txt"), "purged");
    }
    #[test]
    fn forget_and_reconnect() {
        let mut g = Gallery::open("bingo.volumes");
        g.dispatch("b-forget");
        assert!(g.render().items.iter().any(|i| i.text == "연결 기록 없음"));
        for address in ["bad", "smb://sample.local/files"] {
            g.edit("b.server.input", address.into());
            g.dispatch("submit:b.server.input");
            assert_eq!(g.state.on("b.forgot"), address == "bad");
        }
        assert!(!g.state.on("b.ejected"));
    }
}
