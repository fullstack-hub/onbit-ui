use super::*;

pub(super) fn draw(s: &State, u: &mut Ui) {
    let label = PAGES.iter().find(|(id, _)| *id == s.page).unwrap().1;
    let (parent, note) = match s.page.as_str() {
        "flit.viewer_displays"
        | "flit.viewer_quality"
        | "flit.viewer_mode"
        | "flit.viewer_tabs" => ("flit.viewer", "원격 화면 예제"),
        "flit.device_rules" | "flit.group_devices" => ("flit.home", "예제 기기 설정"),
        "flit.share_expiry" => ("flit.shared_out", "예제 공유 설정"),
        "flit.term_attach" | "flit.term_layout" | "flit.term_blocks" => {
            ("flit.terminal", "예제 터미널")
        }
        _ => ("flit.term_history", "예제 세션 기록"),
    };
    title(u, 95, label, note);
    link(u, [871, 29, 150, 36], "닫기", parent, Button::Normal);
    panel(u, 94, 112, 931, 528, label);
    match s.page.as_str() {
        "flit.viewer_displays" => displays(s, u),
        "flit.viewer_quality" => {
            preference(
                s,
                u,
                187,
                "화질",
                "flit.quality",
                &["자동", "화질 우선", "반응속도 우선"],
            );
            preference(
                s,
                u,
                252,
                "최대 프레임률",
                "flit.fps",
                &["60 fps", "30 fps", "120 fps", "144 fps"],
            );
            preference(
                s,
                u,
                317,
                "재생 모드",
                "flit.playback",
                &["실시간 모드", "안정 모드"],
            );
        }
        "flit.viewer_mode" => {
            preference(
                s,
                u,
                187,
                "오디오 재생 위치",
                "flit.audio",
                &["이 기기", "원격 컴퓨터", "재생 안 함"],
            );
            preference(
                s,
                u,
                252,
                "입력 권한",
                "flit.session_input",
                &["보기만", "원격 제어"],
            );
            check(s, u, 323, "원격 화면 가리기", "flit.hide_screen");
            check(s, u, 374, "원격 커서 표시", "flit.remote_cursor");
        }
        "flit.viewer_tabs" => {
            let detached = s.on("flit.detached");
            u.text([120, 182, 765, 35], device(s), Style::Heading);
            u.text(
                [120, 225, 678, 35],
                if detached {
                    "분리된 창"
                } else {
                    "기본 창의 접속 탭"
                },
                Style::Muted,
            );
            u.button(
                [120, 280, 155, 38],
                if detached {
                    "모든 창 합치기"
                } else {
                    "탭을 창으로 분리"
                },
                "toggle:flit.detached",
                Button::Primary,
            );
            link(
                u,
                [287, 280, 160, 38],
                "화면으로 돌아가기",
                "flit.viewer",
                Button::Normal,
            );
        }
        "flit.device_rules" => {
            let device_id = device_id(s);
            u.text([120, 177, 710, 31], device(s), Style::Heading);
            preference(
                s,
                u,
                226,
                "연결 시 디스플레이",
                &format!("flit.display.{device_id}"),
                &["가상 디스플레이", "물리 디스플레이"],
            );
            preference(
                s,
                u,
                291,
                "원격 접속 권한",
                &format!("flit.device_control.{device_id}"),
                &["접속할 때마다 확인", "보기만", "원격 제어"],
            );
            check(
                s,
                u,
                363,
                "파일 전송 허용",
                &format!("flit.device_files.{device_id}"),
            );
            link(
                u,
                [120, 435, 154, 35],
                "접속 정보",
                "flit.access",
                Button::Normal,
            );
        }
        "flit.group_devices" => {
            u.text([120, 176, 720, 28], device(s), Style::Heading);
            let mut groups = vec!["이 컴퓨터", "사무실", "개발"];
            if !s.get("flit.new_group").is_empty() && !groups.contains(&s.get("flit.new_group")) {
                groups.push(s.get("flit.new_group"));
            }
            let key = format!("flit.group.{}", device_id(s));
            preference(s, u, 234, "그룹", &key, &groups);
            link(
                u,
                [120, 304, 153, 35],
                "그룹 목록",
                "flit.groups",
                Button::Normal,
            );
        }
        "flit.share_expiry" => {
            let revoked = s.on("flit.share_revoked");
            u.text(
                [120, 180, 760, 34],
                default(s, "flit.sent_invite", "Minji Kim"),
                Style::Heading,
            );
            u.text(
                [120, 230, 760, 34],
                if revoked {
                    "공유 종료"
                } else {
                    "공유 중"
                },
                Style::Muted,
            );
            if !revoked {
                preference(
                    s,
                    u,
                    284,
                    "만료 시점",
                    "flit.share_expiry",
                    &["만료 없음", "1시간", "1일", "7일"],
                );
                u.button(
                    [120, 357, 152, 40],
                    if s.on("flit.share_confirm") {
                        "공유 종료 확인"
                    } else {
                        "공유 종료"
                    },
                    if s.on("flit.share_confirm") {
                        "flit.share_revoke"
                    } else {
                        "toggle:flit.share_confirm"
                    },
                    Button::Danger,
                );
                if s.on("flit.share_confirm") {
                    u.button(
                        [284, 357, 152, 40],
                        "취소",
                        "toggle:flit.share_confirm",
                        Button::Normal,
                    );
                }
            } else {
                u.button(
                    [120, 284, 151, 39],
                    "예제 다시 공유",
                    "toggle:flit.share_revoked",
                    Button::Primary,
                );
            }
        }
        "flit.term_attach" => attachment(s, u),
        "flit.term_layout" => {
            preference(
                s,
                u,
                182,
                "분할 방향",
                "flit.term_direction",
                &["가로", "세로"],
            );
            caption(
                u,
                [120, 240, 380, 34],
                "작업공간 이름",
                "이름",
                "flit.workspace_name",
                false,
            );
            u.button(
                [513, 266, 132, 34],
                "이름 저장",
                "flit.workspace_save",
                Button::Primary,
            );
            u.text(
                [120, 324, 756, 30],
                default(s, "flit.workspace", "기본 작업공간"),
                Style::Heading,
            );
            link(
                u,
                [120, 376, 188, 36],
                "터미널에서 보기",
                "flit.terminal",
                Button::Normal,
            );
        }
        "flit.term_blocks" => {
            let folded = s.on("flit.block_folded");
            u.panel([120, 178, 878, 220], Fill::Dark, 8);
            u.text([143, 195, 315, 31], "git status", Style::Code);
            u.text(
                [143, 244, 693, 33],
                if folded {
                    "출력 3줄 접힘"
                } else {
                    "On branch main"
                },
                Style::Code,
            );
            if !folded {
                u.text(
                    [143, 283, 693, 32],
                    "Changes not staged for commit",
                    Style::Code,
                );
                u.text(
                    [143, 321, 693, 32],
                    "modified: core/src/lib.rs",
                    Style::Code,
                );
            }
            u.button(
                [824, 191, 153, 36],
                if folded {
                    "출력 펼치기"
                } else {
                    "출력 접기"
                },
                "toggle:flit.block_folded",
                Button::Normal,
            );
        }
        "flit.term_cleanup" => cleanup(s, u),
        _ => unreachable!("Flit page route {}", s.page),
    }
}

fn preference(s: &State, u: &mut Ui, y: i32, label: &str, key: &str, values: &[&str]) {
    u.text([120, y, 231, 34], label, Style::Body);
    options(u, s, [365, y, 385, 34], key, values);
}

fn check(s: &State, u: &mut Ui, y: i32, label: &str, key: &str) {
    u.check([120, y, 400, 36], label, format!("toggle:{key}"), s.on(key));
}

fn displays(s: &State, u: &mut Ui) {
    preference(
        s,
        u,
        181,
        "디스플레이",
        "flit.monitor",
        &["모니터 1", "모니터 2", "가상 모니터"],
    );
    preference(
        s,
        u,
        240,
        "해상도",
        "flit.resolution",
        &[
            "1920 × 1080",
            "2560 × 1440",
            "원격 화면에 맞춤",
            "이 창에 맞춤",
        ],
    );
    preference(
        s,
        u,
        299,
        "화면 배율",
        "flit.zoom",
        &["화면에 맞춤", "1:1", "늘이기"],
    );
    u.text(
        [120, 372, 775, 32],
        if s.on("flit.display_reverse") {
            "모니터 2 → 모니터 1"
        } else {
            "모니터 1 → 모니터 2"
        },
        Style::Body,
    );
    u.button(
        [120, 421, 169, 36],
        "표시 순서 바꾸기",
        "toggle:flit.display_reverse",
        Button::Normal,
    );
}

fn attachment(s: &State, u: &mut Ui) {
    let chosen = s.get("flit.attach_file");
    let phase = s.get("flit.attach_phase");
    preference(
        s,
        u,
        185,
        "첨부 항목",
        "flit.attach_file",
        &["선택한 파일 없음", "회의록.txt", "스크린샷.png"],
    );
    let (status, progress) = match phase {
        "upload" => ("첨부 파일 전송 중", 0.55),
        "done" => ("첨부 완료", 1.0),
        "canceled" => ("첨부 취소", 0.0),
        _ => ("첨부할 예제 파일을 선택하십시오.", 0.0),
    };
    u.text([120, 257, 755, 32], status, Style::Body);
    u.progress([120, 305, 818, 17], progress);
    if phase == "upload" {
        u.button(
            [120, 350, 146, 38],
            "전송 완료",
            "flit.attach_done",
            Button::Primary,
        );
        u.button(
            [277, 350, 146, 38],
            "전송 취소",
            "flit.attach_cancel",
            Button::Normal,
        );
    } else if phase == "done" {
        u.text(
            [120, 350, 776, 31],
            default(s, "flit.attachment", ""),
            Style::Mono,
        );
        link(
            u,
            [120, 400, 170, 36],
            "터미널로 돌아가기",
            "flit.terminal",
            Button::Primary,
        );
    } else if !chosen.is_empty() && chosen != "선택한 파일 없음" {
        u.button(
            [120, 350, 147, 38],
            "첨부 시작",
            "flit.attach_start",
            Button::Primary,
        );
    }
}

fn cleanup(s: &State, u: &mut Ui) {
    preference(
        s,
        u,
        180,
        "정리 기준",
        "flit.cleanup_period",
        &["30일 이상", "7일 이상", "모든 세션"],
    );
    let phase = s.get("flit.cleanup_phase");
    u.text(
        [120, 250, 827, 32],
        match phase {
            "preview" => "정리 대상 · flit-desktop 세션 1개",
            "trash" => "휴지통 · flit-desktop 세션 1개",
            "restored" => "세션을 복원했습니다.",
            "deleted" => "세션을 영구 삭제했습니다.",
            _ => "미리보기에서 정리할 세션을 확인합니다.",
        },
        Style::Body,
    );
    let buttons: &[(&str, &str, Button)] = match phase {
        "preview" => &[
            ("휴지통으로 이동", "flit.cleanup_move", Button::Danger),
            ("취소", "flit.cleanup_cancel", Button::Normal),
        ],
        "trash" => &[
            ("복원", "flit.cleanup_restore", Button::Primary),
            ("영구 삭제", "flit.cleanup_delete", Button::Danger),
        ],
        _ => &[("미리보기", "flit.cleanup_preview", Button::Primary)],
    };
    for (i, (label, command, button)) in buttons.iter().enumerate() {
        u.button(
            [120 + i as i32 * 165, 316, 151, 40],
            *label,
            *command,
            *button,
        );
    }
}

pub(super) fn action(s: &mut State, a: &str) -> bool {
    let status = match a {
        "flit.share_revoke" if s.on("flit.share_confirm") => {
            s.set("flit.share_confirm", "0");
            s.set("flit.share_revoked", "1");
            "예제 공유를 종료했습니다."
        }
        "flit.attach_start" if !matches!(s.get("flit.attach_file"), "" | "선택한 파일 없음") =>
        {
            s.set("flit.attach_phase", "upload");
            "예제 파일을 전송하고 있습니다."
        }
        "flit.attach_done" if s.get("flit.attach_phase") == "upload" => {
            let file = s.get("flit.attach_file");
            s.set("flit.attachment", format!("첨부/{file}"));
            s.set("flit.attach_phase", "done");
            "예제 첨부를 완료했습니다."
        }
        "flit.attach_cancel" if s.get("flit.attach_phase") == "upload" => {
            s.set("flit.attach_phase", "canceled");
            s.set("flit.attachment", "");
            "첨부를 취소했습니다."
        }
        "flit.workspace_save" | "submit:flit.workspace_name" => {
            let name = s.get("flit.workspace_name").trim().to_owned();
            if name.is_empty() {
                "작업공간 이름을 입력하십시오."
            } else {
                s.set("flit.workspace", name);
                s.set("flit.workspace_name", "");
                "작업공간 이름을 저장했습니다."
            }
        }
        "flit.cleanup_preview" => {
            s.set("flit.cleanup_phase", "preview");
            "대상 세션을 확인하십시오."
        }
        "flit.cleanup_move" if s.get("flit.cleanup_phase") == "preview" => {
            s.set("flit.cleanup_phase", "trash");
            "세션을 휴지통으로 이동했습니다."
        }
        "flit.cleanup_cancel" if s.get("flit.cleanup_phase") == "preview" => {
            s.set("flit.cleanup_phase", "");
            "정리를 취소했습니다."
        }
        "flit.cleanup_restore" if s.get("flit.cleanup_phase") == "trash" => {
            s.set("flit.cleanup_phase", "restored");
            "세션을 복원했습니다."
        }
        "flit.cleanup_delete" if s.get("flit.cleanup_phase") == "trash" => {
            s.set("flit.cleanup_phase", "deleted");
            "예제 세션을 영구 삭제했습니다."
        }
        _ => return false,
    };
    s.status = status.into();
    true
}
