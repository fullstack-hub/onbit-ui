use naru_ui::forms::{ClockTime, Date, EditHistory, NumberRange, parse_rgb, required_text};
use naru_ui::{Button, Fill, State, Style, Ui};

pub const PAGES: &[(&str, &str)] = &[
    ("ui.options", "라디오 · 스위치 · 평점"),
    ("ui.numbers", "슬라이더 · 숫자 입력"),
    ("ui.choices", "선택 목록 · 콤보박스"),
    ("ui.calendar", "달력 · 날짜 · 시간"),
    ("ui.colors", "색상 선택"),
    ("ui.lines", "줄 단위 입력 · 편집 기록"),
    ("ui.form", "폼 검증 · 설문"),
];

const MODES: &[(&str, &str)] = &[("auto", "자동"), ("light", "밝게"), ("dark", "어둡게")];
const TEAMS: &[(&str, &str)] = &[
    ("design", "디자인"),
    ("development", "개발"),
    ("review", "검토"),
    ("operations", "운영"),
];
const COLORS: &[(&str, &str)] = &[
    ("0078D4", "파랑"),
    ("008050", "초록"),
    ("BA2048", "빨강"),
    ("202020", "검정"),
];
const VOLUMES: &[i64] = &[0, 10, 20, 30, 40, 50, 60, 70, 80, 90, 100];
const MAX_LINES: usize = 7;
const LINES: &str = "forms.lines";
const HISTORY: &str = "forms.edit";
const QTY: &str = "forms.quantity";
const TIME: &str = "forms.time";
const DATE: &str = "forms.date";
const HEX: &str = "forms.hex";

fn value<'s>(state: &'s State, key: &str, fallback: &'s str) -> &'s str {
    match state.get(key) {
        "" => fallback,
        value => value,
    }
}

fn qty_range() -> NumberRange {
    NumberRange::new(1, 20, 1).unwrap()
}

fn steps_range() -> NumberRange {
    NumberRange::new(0, 10, 1).unwrap()
}

fn initial_date() -> Date {
    Date::new(2026, 12, 20).unwrap()
}

fn month(state: &State) -> Date {
    state
        .get("forms.month")
        .parse()
        .unwrap_or_else(|_| initial_date())
}

fn lines(state: &State) -> usize {
    state
        .get("forms.line-count")
        .parse::<usize>()
        .unwrap_or(1)
        .clamp(1, MAX_LINES)
}

fn sections(u: &mut Ui, subtitle: &str) {
    u.panel([28, 27, 1064, 636], Fill::Card, 12);
    u.text([52, 54, 1016, 27], subtitle, Style::Muted);
}

fn section(u: &mut Ui, [x, y, w]: [i32; 3], title: &str) {
    u.text([x, y, w, 27], title, Style::Heading);
}

fn feedback(u: &mut Ui, text: &str) {
    u.form_error([52, 595, 1010, 30], text);
}

pub fn render(s: &State, u: &mut Ui) {
    match s.page.as_str() {
        "ui.options" => {
            sections(u, "선택한 옵션과 켜짐 상태가 즉시 반영됩니다.");
            section(u, [52, 114, 500], "화면 모드");
            u.radio_group(
                [52, 149, 504, 38],
                MODES,
                "forms.mode",
                value(s, "forms.mode", "auto"),
            );
            u.setting_row(
                [52, 240, 1006, 80],
                "알림 미리보기",
                "사용자가 예제 알림을 확인할 수 있습니다.",
            );
            u.switch(
                [770, 247, 260, 38],
                "알림 미리보기",
                "toggle:forms.notifications",
                s.on("forms.notifications"),
            );
            section(u, [52, 360, 500], "평점");
            u.rating(
                [52, 398, 492, 40],
                5,
                "forms.rating",
                s.get("forms.rating").parse().unwrap_or(0),
            );
            u.text(
                [52, 458, 500, 28],
                format!("{}점 / 5점", value(s, "forms.rating", "0")),
                Style::Body,
            );
        }
        "ui.numbers" => {
            sections(u, "음량은 0~100, 수량은 1~20 범위에서 조절합니다.");
            section(u, [52, 114, 650], "음량");
            let volume = s.get("forms.volume").parse().unwrap_or(50);
            u.slider([52, 151, 690, 56], VOLUMES, "forms.volume", volume);
            u.text([52, 215, 680, 30], format!("{volume}%"), Style::Body);
            section(u, [52, 278, 380], "수량");
            u.number_input([52, 312, 464, 38], QTY, "forms.qty");
            u.text(
                [52, 360, 468, 31],
                format!("확정한 수량  {}", value(s, "forms.confirmed-qty", "1")),
                Style::Body,
            );
            section(u, [662, 278, 360], "단계");
            u.stepper(
                [662, 312, 360, 38],
                s.get("forms.step").parse().unwrap_or(0),
                "forms.step",
            );
            feedback(u, s.get("forms.number-error"));
        }
        "ui.choices" => {
            sections(
                u,
                "선택 목록과 검색 가능한 콤보박스의 열림·검색·선택 동작을 확인합니다.",
            );
            section(u, [52, 114, 500], "팀 선택");
            let team = TEAMS
                .iter()
                .find(|item| item.0 == s.get("forms.team"))
                .map_or("팀을 선택합니다", |item| item.1);
            u.select(
                [52, 151, 448, 37],
                team,
                s.on("forms.team.open"),
                "forms.team",
                TEAMS,
            );
            section(u, [565, 114, 455], "팀 검색");
            let search = s.get("forms.search");
            u.combobox(
                [565, 151, 488, 37],
                "forms.search",
                "forms.combo",
                TEAMS,
                s.get("forms.filter"),
                s.on("forms.combo.open"),
            );
            if search != s.get("forms.filter") {
                u.button(
                    [565, 362, 108, 34],
                    "검색",
                    "submit:forms.search",
                    Button::Normal,
                );
            }
            u.text(
                [565, 423, 488, 32],
                format!("선택한 팀  {}", value(s, "forms.combo.selection", "없음")),
                Style::Body,
            );
        }
        "ui.calendar" => {
            sections(
                u,
                "달력을 넘기거나 날짜와 시간을 직접 입력한 후 Enter 키로 확정합니다.",
            );
            let selected = s.get("forms.selected-date").parse::<Date>().ok();
            u.calendar([52, 130, 510, 358], month(s), selected, "forms.calendar");
            section(u, [613, 125, 440], "날짜  YYYY-MM-DD");
            u.field([613, 166, 420, 36], "날짜 입력", DATE, false);
            u.button(
                [613, 211, 144, 35],
                "날짜 적용",
                "submit:forms.date",
                Button::Normal,
            );
            u.text(
                [613, 261, 450, 29],
                format!("선택한 날짜  {}", value(s, "forms.selected-date", "없음")),
                Style::Body,
            );
            section(u, [613, 329, 440], "시간  HH:MM");
            u.time_picker([613, 364, 420, 37], TIME, "forms.clock");
            u.button(
                [613, 410, 144, 35],
                "시간 적용",
                "submit:forms.time",
                Button::Normal,
            );
            u.text(
                [613, 457, 440, 30],
                format!("확정한 시간  {}", value(s, "forms.selected-time", "00:00")),
                Style::Body,
            );
            feedback(u, s.get("forms.date-error"));
        }
        "ui.colors" => {
            sections(u, "팔레트에서 색을 선택하거나 16진수 RGB 값을 입력합니다.");
            let current = value(s, "forms.selected-color", "0078D4");
            u.color_picker([52, 121, 595, 38], COLORS, "forms.color", current);
            u.field([52, 199, 420, 38], "RGB  #0078D4", HEX, false);
            u.button(
                [481, 199, 166, 38],
                "색상 적용",
                "submit:forms.hex",
                Button::Primary,
            );
            if let Some(rgb) = parse_rgb(current) {
                u.panel([52, 276, 595, 66], Fill::Rgb(rgb), 8);
            }
            u.text(
                [52, 355, 550, 35],
                format!("선택한 RGB  #{current}"),
                Style::Mono,
            );
            feedback(u, s.get("forms.color-error"));
        }
        "ui.lines" => {
            sections(
                u,
                "줄을 추가하거나 삭제하고, 편집 내용의 실행을 취소하거나 다시 실행합니다.",
            );
            section(u, [52, 111, 612], "여러 줄 입력");
            u.text_lines([52, 151, 559, 37], LINES, lines(s), MAX_LINES);
            section(u, [650, 111, 384], "편집 기록");
            u.field(
                [650, 151, 385, 37],
                "변경할 텍스트",
                "forms.history.input",
                false,
            );
            u.button(
                [650, 202, 122, 36],
                "기록 저장",
                "submit:forms.history.input",
                Button::Primary,
            );
            let history = EditHistory::new(HISTORY);
            let (current, last) = history.position(s);
            if current > 0 {
                u.button(
                    [650, 253, 126, 36],
                    "실행 취소",
                    "forms.history:undo",
                    Button::Normal,
                );
            }
            if current < last {
                u.button(
                    [791, 253, 126, 36],
                    "다시 실행",
                    "forms.history:redo",
                    Button::Normal,
                );
            }
            u.text(
                [650, 311, 384, 33],
                format!("기록 위치  {current} / {last}"),
                Style::Muted,
            );
            let display = history.current(s);
            u.text(
                [650, 357, 384, 33],
                if display.is_empty() {
                    "저장된 텍스트 없음"
                } else {
                    display
                },
                Style::Body,
            );
        }
        "ui.form" => {
            sections(
                u,
                "이름과 연락 방법을 입력하면 예제 폼의 검증 결과가 표시됩니다.",
            );
            section(u, [52, 111, 560], "이름");
            u.field([52, 148, 512, 39], "이름  1~40자", "forms.name", false);
            section(u, [52, 224, 560], "연락 방법");
            u.radio_group(
                [52, 261, 512, 37],
                &[("mail", "이메일"), ("none", "연락 안 함")],
                "forms.contact",
                s.get("forms.contact"),
            );
            if s.get("forms.contact") == "mail" {
                u.field([52, 321, 512, 38], "이메일 주소", "forms.email", false);
            }
            u.check(
                [52, 396, 512, 37],
                "예제 입력 내용 확인",
                "toggle:forms.consent",
                s.on("forms.consent"),
            );
            u.button(
                [52, 462, 150, 38],
                "폼 확인",
                "forms.submit",
                Button::Primary,
            );
            if !s.get("forms.result").is_empty() {
                u.text([52, 526, 994, 33], s.get("forms.result"), Style::Green);
            }
            feedback(u, s.get("forms.form-error"));
        }
        _ => {}
    }
}

fn choose(s: &mut State, key: &str, id: &str, options: &[(&str, &str)]) -> bool {
    let Some((_, label)) = options.iter().find(|option| option.0 == id) else {
        return false;
    };
    s.set(key, id);
    s.status = format!("{label} 선택");
    true
}

fn commit_quantity(s: &mut State, value: i64) {
    s.set(QTY, value.to_string());
    s.set("forms.confirmed-qty", value.to_string());
    s.set("forms.number-error", "");
}

fn commit_time(s: &mut State, time: ClockTime) {
    s.set(TIME, time.to_string());
    s.set("forms.selected-time", time.to_string());
    s.set("forms.date-error", "");
}

fn commit_date(s: &mut State, date: Date) {
    s.set(DATE, date.to_string());
    s.set("forms.month", date.to_string());
    s.set("forms.selected-date", date.to_string());
    s.set("forms.date-error", "");
}

fn commit_color(s: &mut State, rgb: u32) {
    s.set(HEX, format!("#{rgb:06X}"));
    s.set("forms.selected-color", format!("{rgb:06X}"));
    s.set("forms.color-error", "");
}

fn delete_line(s: &mut State, index: usize) {
    let count = lines(s);
    if count <= 1 || index >= count {
        return;
    }
    for row in index..count - 1 {
        let next = s.get(&format!("{LINES}.line.{}", row + 1)).to_owned();
        s.set(&format!("{LINES}.line.{row}"), next);
    }
    s.set(&format!("{LINES}.line.{}", count - 1), "");
    s.set("forms.line-count", (count - 1).to_string());
}

fn submit_form(s: &mut State) {
    let email = s.get("forms.email").trim();
    let valid_email = !email.chars().any(char::is_whitespace)
        && email.split_once('@').is_some_and(|(name, domain)| {
            !name.is_empty()
                && !domain.contains('@')
                && domain
                    .rsplit_once('.')
                    .is_some_and(|(host, top)| !host.is_empty() && top.len() >= 2)
        });
    let error = if !required_text(s.get("forms.name"), 40) {
        "이름을 1~40자로 입력하십시오."
    } else if s.get("forms.contact").is_empty() {
        "연락 방법을 선택하십시오."
    } else if s.get("forms.contact") == "mail" && !valid_email {
        "이메일 주소 형식을 확인하십시오."
    } else if !s.on("forms.consent") {
        "예제 입력 내용을 확인하십시오."
    } else {
        ""
    };
    let result = if error.is_empty() {
        format!("{} 님의 예제 폼 확인 완료", s.get("forms.name").trim())
    } else {
        String::new()
    };
    s.set("forms.form-error", error);
    s.set("forms.result", result);
}

pub fn action(s: &mut State, action: &str) -> bool {
    match action {
        "forms.qty:down" | "forms.qty:up" => {
            let range = qty_range();
            let current = range
                .parse(s.get(QTY))
                .or_else(|| range.parse(s.get("forms.confirmed-qty")))
                .unwrap_or(1);
            commit_quantity(s, range.shift(current, action.ends_with(":up")));
        }
        "submit:forms.quantity" => {
            if let Some(value) = qty_range().parse(s.get(QTY)) {
                commit_quantity(s, value);
            } else {
                s.set("forms.number-error", "1에서 20 사이의 정수를 입력하십시오.");
            }
        }
        "forms.step:down" | "forms.step:up" => {
            let range = steps_range();
            let current = range.parse(s.get("forms.step")).unwrap_or(0);
            s.set(
                "forms.step",
                range.shift(current, action.ends_with(":up")).to_string(),
            );
        }
        "forms.team:toggle" => s.toggle("forms.team.open"),
        "forms.combo:toggle" => {
            if !s.on("forms.combo.open") {
                s.set("forms.filter", s.get("forms.search").to_owned());
            }
            s.toggle("forms.combo.open");
        }
        "submit:forms.search" => {
            s.set("forms.filter", s.get("forms.search").to_owned());
            s.set("forms.combo.open", "1");
        }
        "forms.calendar:previous" | "forms.calendar:next" => {
            let months = if action.ends_with(":next") { 1 } else { -1 };
            s.set("forms.month", month(s).shifted_month(months).to_string());
        }
        "submit:forms.date" => match s.get(DATE).parse::<Date>() {
            Ok(date) => commit_date(s, date),
            Err(()) => s.set(
                "forms.date-error",
                "유효한 날짜를 YYYY-MM-DD 형식으로 입력하십시오.",
            ),
        },
        "forms.clock:previous" | "forms.clock:next" => {
            let step = if action.ends_with(":next") { 1 } else { -1 };
            let time = s
                .get(TIME)
                .parse::<ClockTime>()
                .or_else(|_| s.get("forms.selected-time").parse())
                .unwrap_or_default();
            commit_time(s, time.shifted_minutes(step));
        }
        "submit:forms.time" => match s.get(TIME).parse::<ClockTime>() {
            Ok(time) => commit_time(s, time),
            Err(()) => s.set(
                "forms.date-error",
                "시간을 00:00~23:59 범위로 입력하십시오.",
            ),
        },
        "submit:forms.hex" => {
            if let Some(rgb) = parse_rgb(s.get(HEX)) {
                commit_color(s, rgb);
            } else {
                s.set("forms.color-error", "RGB 값을 6자리 16진수로 입력하십시오.");
            }
        }
        "forms.lines:append" => {
            s.set(
                "forms.line-count",
                (lines(s) + 1).min(MAX_LINES).to_string(),
            );
        }
        "submit:forms.history.input" => {
            let value = s.get("forms.history.input").to_owned();
            EditHistory::new(HISTORY).commit(s, value);
        }
        "forms.history:undo" | "forms.history:redo" => {
            let history = EditHistory::new(HISTORY);
            history.shift(s, action.ends_with(":redo"));
            s.set("forms.history.input", history.current(s).to_owned());
        }
        "forms.submit" | "submit:forms.name" | "submit:forms.email" => submit_form(s),
        _ => {
            return match action
                .strip_prefix("forms.")
                .and_then(|value| value.split_once(':'))
            {
                Some(("mode", id)) => choose(s, "forms.mode", id, MODES),
                Some(("contact", id)) => choose(
                    s,
                    "forms.contact",
                    id,
                    &[("mail", "이메일"), ("none", "연락 안 함")],
                ),
                Some(("rating", star)) if matches!(star.parse::<u8>(), Ok(0..=5)) => {
                    s.set("forms.rating", star);
                    true
                }
                Some(("volume", stop))
                    if stop.parse::<i64>().is_ok_and(|n| VOLUMES.contains(&n)) =>
                {
                    s.set("forms.volume", stop);
                    true
                }
                Some(("team", pick)) if pick.starts_with("pick:") => {
                    let picked = choose(s, "forms.team", &pick[5..], TEAMS);
                    if picked {
                        s.set("forms.team.open", "0");
                    }
                    picked
                }
                Some(("combo", pick)) if pick.starts_with("pick:") => {
                    if let Some((_, label)) = TEAMS.iter().find(|item| item.0 == &pick[5..]) {
                        s.set("forms.combo.selection", *label);
                        s.set("forms.search", *label);
                        s.set("forms.filter", *label);
                        s.set("forms.combo.open", "0");
                        true
                    } else {
                        false
                    }
                }
                Some(("calendar", date)) if date.parse::<Date>().is_ok() => {
                    commit_date(s, date.parse().unwrap());
                    true
                }
                Some(("color", color)) if COLORS.iter().any(|c| c.0 == color) => {
                    commit_color(s, parse_rgb(color).unwrap());
                    true
                }
                Some(("lines", operation)) if operation.starts_with("remove:") => {
                    if let Ok(index) = operation[7..].parse() {
                        delete_line(s, index);
                    }
                    true
                }
                _ if action.starts_with("submit:forms.lines.line.") => {
                    s.status = "줄 입력 확인".into();
                    true
                }
                _ => false,
            };
        }
    }
    true
}

pub fn cases() -> Vec<String> {
    [
        (
            "ui.options",
            "forms.mode:dark>>toggle:forms.notifications>>forms.rating:5",
        ),
        (
            "ui.numbers",
            "forms.volume:0>>forms.qty:down>>forms.step:up",
        ),
        ("ui.numbers", "submit:forms.quantity"),
        ("ui.choices", "forms.team:toggle"),
        ("ui.choices", "forms.team:toggle>>forms.team:pick:design"),
        ("ui.choices", "forms.combo:toggle"),
        (
            "ui.choices",
            "forms.combo:toggle>>forms.combo:pick:development",
        ),
        ("ui.calendar", "forms.calendar:next"),
        (
            "ui.calendar",
            "forms.calendar:2024-02-29>>forms.clock:previous",
        ),
        ("ui.calendar", "submit:forms.date"),
        ("ui.colors", "forms.color:BA2048"),
        ("ui.colors", "submit:forms.hex"),
        ("ui.lines", "forms.lines:append>>forms.lines:append"),
        ("ui.form", "forms.contact:mail"),
        ("ui.form", "forms.submit"),
    ]
    .into_iter()
    .map(|(id, sequence)| format!("@case:{id}|{sequence}"))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filtered_choice_has_a_negative_and_matching_path() {
        let mut s = State::default();
        s.go("ui.choices");
        s.set("forms.search", "찾을 수 없음");
        assert!(action(&mut s, "submit:forms.search"));
        let mut ui = Ui::default();
        render(&s, &mut ui);
        assert!(
            ui.items
                .iter()
                .any(|item| item.text == "일치하는 선택지 없음")
        );
        s.set("forms.search", "개발");
        action(&mut s, "submit:forms.search");
        let mut ui = Ui::default();
        render(&s, &mut ui);
        let picks: Vec<_> = ui
            .items
            .iter()
            .filter(|item| item.action.starts_with("forms.combo:pick:"))
            .collect();
        assert_eq!(picks.len(), 1);
        assert!(action(&mut s, &picks[0].action));
        assert_eq!(s.get("forms.combo.selection"), "개발");
        assert!(!s.on("forms.combo.open"));
    }

    #[test]
    fn form_reports_each_failure_then_accepts_valid_values() {
        let mut s = State::default();
        action(&mut s, "forms.submit");
        assert!(s.get("forms.form-error").contains("이름"));
        s.set("forms.name", "홍길동");
        action(&mut s, "forms.submit");
        assert!(s.get("forms.form-error").contains("연락 방법"));
        action(&mut s, "forms.contact:mail");
        s.set("forms.email", "invalid@");
        action(&mut s, "forms.submit");
        assert!(s.get("forms.form-error").contains("이메일"));
        s.set("forms.email", "example@example.invalid");
        action(&mut s, "forms.submit");
        assert!(s.get("forms.form-error").contains("확인"));
        s.toggle("forms.consent");
        action(&mut s, "forms.submit");
        assert!(s.get("forms.form-error").is_empty());
        assert!(s.get("forms.result").contains("홍길동"));
    }

    #[test]
    fn retains_committed_values_when_a_new_entry_is_invalid() {
        let mut s = State::default();
        s.set(QTY, "20");
        action(&mut s, "submit:forms.quantity");
        action(&mut s, "forms.qty:up");
        assert_eq!(s.get("forms.confirmed-qty"), "20");
        s.set(QTY, "0");
        action(&mut s, "submit:forms.quantity");
        assert_eq!(s.get("forms.confirmed-qty"), "20");
        assert!(!s.get("forms.number-error").is_empty());
        s.set(DATE, "2024-02-29");
        action(&mut s, "submit:forms.date");
        s.set(DATE, "2025-02-29");
        action(&mut s, "submit:forms.date");
        assert_eq!(s.get("forms.selected-date"), "2024-02-29");
        action(&mut s, "forms.clock:previous");
        assert_eq!(s.get("forms.selected-time"), "23:59");
        s.set(HEX, "#abc123");
        action(&mut s, "submit:forms.hex");
        assert_eq!(s.get("forms.selected-color"), "ABC123");
        s.set(HEX, "#123");
        action(&mut s, "submit:forms.hex");
        assert_eq!(s.get("forms.selected-color"), "ABC123");
    }

    #[test]
    fn removing_lines_keeps_the_remaining_text_and_one_minimum() {
        let mut s = State::default();
        s.set("forms.lines.line.0", "첫 줄");
        action(&mut s, "forms.lines:append");
        s.set("forms.lines.line.1", "둘째 줄");
        action(&mut s, "forms.lines:remove:0");
        assert_eq!(s.get("forms.lines.line.0"), "둘째 줄");
        assert!(s.get("forms.lines.line.1").is_empty());
        action(&mut s, "forms.lines:remove:0");
        assert_eq!(lines(&s), 1);
    }
}
