use crate::{Button, Fill, State, Style, Ui};

mod explorer;
mod extra;
mod settings;
mod sheets;

pub const PAGES: &[(&str, &str)] = &[
    ("bingo.explorer", "파일 탐색기"),
    ("bingo.launcher", "전역 검색"),
    ("bingo.search", "탐색기 검색"),
    ("bingo.preview", "빠른 보기"),
    ("bingo.storage", "저장 공간"),
    ("bingo.transfers", "전송 대기열"),
    ("bingo.workspaces", "저장한 작업공간"),
    ("bingo.archive", "압축 파일 내용"),
    ("bingo.shelf", "파일 보관함"),
    ("bingo.sync", "폴더 비교 및 동기화"),
    ("bingo.cleanup", "캐시 및 빌드 결과 정리"),
    ("bingo.network", "네트워크"),
    ("bingo.server", "서버 연결"),
    ("bingo.similar", "비슷한 파일 찾기"),
    ("bingo.semantic", "의미 검색 모델"),
    ("bingo.index", "본문 색인 설정"),
    ("bingo.settings", "설정"),
    ("bingo.shortcuts", "단축키"),
    ("bingo.search-settings", "검색 설정"),
    ("bingo.global", "전역 검색 설정"),
    ("bingo.links", "빠른 링크"),
    ("bingo.onboarding", "첫 설정"),
    ("bingo.license", "라이선스"),
    ("bingo.update", "업데이트"),
    ("bingo.about", "Bingo 정보"),
    ("bingo.new-folder", "새 폴더"),
    ("bingo.rename", "이름 변경"),
    ("bingo.batch", "일괄 이름 변경"),
    ("bingo.conflict", "같은 이름의 항목"),
    ("bingo.tags", "태그 추가"),
    ("bingo.purge", "영구 삭제"),
    ("bingo.empty-trash", "휴지통 비우기"),
    ("bingo.compress", "압축"),
    ("bingo.password", "암호 입력"),
    ("bingo.extract", "압축 풀기"),
    ("bingo.style", "폴더 사용자 지정"),
    ("bingo.file-manager", "기본 파일 관리자"),
    ("bingo.cloud", "다운로드 제거"),
    ("bingo.link-edit", "빠른 링크 편집"),
    ("bingo.help", "명령 사용법"),
    ("bingo.media", "미디어 재생"),
    ("bingo.error", "열 수 없음"),
    ("bingo.menu", "앱 메뉴"),
    ("bingo.access", "전체 디스크 접근"),
    ("bingo.denied", "폴더 접근 오류"),
    ("bingo.prompt", "의미 검색 설치 안내"),
    ("bingo.tray", "트레이 메뉴"),
    ("bingo.permissions", "파일 접근 권한"),
    ("bingo.template", "템플릿에서 새 파일"),
    ("bingo.share", "선택 항목 공유"),
    ("bingo.volumes", "네트워크 볼륨"),
    ("bingo.ffmpeg", "미디어 재생 도구"),
    ("bingo.archive-progress", "압축 작업 진행"),
    ("bingo.thumbnail", "영상 썸네일 탐색"),
    ("bingo.index-notice", "색인 완료 알림"),
];

pub fn render(s: &State, u: &mut Ui) {
    u.panel([0, 0, 1120, 700], Fill::Canvas, 0);
    match s.page.as_str() {
        "bingo.menu" | "bingo.access" | "bingo.denied" | "bingo.prompt" => {
            crate::states::draw(s, u)
        }
        "bingo.explorer" | "bingo.search" => explorer::show(s, u),
        "bingo.launcher" => explorer::launcher(s, u),
        "bingo.settings"
        | "bingo.shortcuts"
        | "bingo.search-settings"
        | "bingo.global"
        | "bingo.links" => settings::show(s, u),
        "bingo.onboarding" | "bingo.license" | "bingo.update" | "bingo.about" | "bingo.help" => {
            settings::window(s, u)
        }
        "bingo.tray"
        | "bingo.permissions"
        | "bingo.template"
        | "bingo.share"
        | "bingo.volumes"
        | "bingo.ffmpeg"
        | "bingo.archive-progress"
        | "bingo.thumbnail"
        | "bingo.index-notice" => extra::page(s, u),
        _ => sheets::show(s, u),
    }
}

pub fn action(s: &mut State, a: &str) {
    if extra::action(s, a)
        || explorer::action(s, a)
        || settings::action(s, a)
        || sheets::action(s, a)
    {
        return;
    }
    if let Some((key, value)) = a.strip_prefix("set:").and_then(|body| body.split_once('=')) {
        s.set(key, value);
        return;
    }
    if let Some(status) = a.strip_prefix("status:") {
        s.status = status.into();
    }
}

fn loc<'a>(s: &'a State, key: &str, fallback: &'a str) -> &'a str {
    match s.get(key) {
        "" => fallback,
        value => value,
    }
}

fn goto(id: &str) -> String {
    format!("go:bingo.{id}")
}

fn line(u: &mut Ui, x: i32, y: i32, w: i32) {
    u.panel([x, y, w, 1], Fill::Line, 0);
}

fn heading(u: &mut Ui, x: i32, y: i32, name: &str) {
    u.text([x, y, 500, 24], name, Style::Heading);
}

fn check(u: &mut Ui, s: &State, r: [i32; 4], label: &str, key: &str, default: bool) {
    let on = match s.get(key) {
        "" => default,
        "1" => true,
        _ => false,
    };
    u.check(
        r,
        label,
        format!("set:{key}={}", if on { 0 } else { 1 }),
        on,
    );
}

fn choice(u: &mut Ui, s: &State, r: [i32; 4], label: &str, key: &str, value: &str, default: &str) {
    let style = if loc(s, key, default) == value {
        Button::Selected
    } else {
        Button::Normal
    };
    u.button(r, label, format!("set:{key}={value}"), style);
}

fn symbol_button(
    u: &mut Ui,
    r: [i32; 4],
    label: &str,
    symbol: &str,
    action: impl Into<String>,
    style: Button,
) {
    let [x, y, w, h] = r;
    u.button(r, label, action, style);
    u.icon(
        [
            x + if label.is_empty() { (w - 16) / 2 } else { 10 },
            y + (h - 16) / 2,
            16,
            16,
        ],
        symbol,
        Style::Muted,
    );
}
