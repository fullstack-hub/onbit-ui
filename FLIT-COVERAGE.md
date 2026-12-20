# Flit Desktop 원본과 갤러리 대조

Flit Desktop 소스 `91c3a8e3`에서 데스크탑 UI를 읽고 Flit 갤러리 59개 화면에 대응시켰습니다. 원본의 기능을 모의 상태에 연결해 표시와 조작을 확인합니다.

## 화면과 동작

| 원본 파일 또는 모듈 | 갤러리에서 확인하는 동작 | 남은 차이 |
| --- | --- | --- |
| `flit-gpui/app.rs`, `home.rs`, `home/{store,card_dialogs,os_art}.rs` | 기기 카드, 목록과 즐겨찾기, 최근 접속, 검색 대신 목록 탐색, 이름 변경, 오프라인 안내, 그룹 생성·삭제·선택·이동, 접속 정보와 기기별 설정 | 카드 드래그, 사용자 그룹 여러 개 관리, 마지막 화면 캡처 이미지 |
| `home/{access_tab,shared,expiry}.rs`, `guest_approval.rs`, `guest_overlay.rs` | 초대 입력·취소, 접근 권한, 만료 선택, 공유 종료 확인·취소, 공유받은 기기, 접속 승인과 거절, 손님 안내 | 만료 시계, 사용자별 기기 선택 수정, 원격 창 오버레이 |
| `home/{settings,settings_tab,relay}.rs`, `turn_page.rs`, `turn_page/guide.rs` | 계정, 로그아웃 확인, 설정 드롭다운과 체크박스, 접속 규칙, 직접 중계와 중계 안내, 연결 시험·설정 저장·삭제 | 실제 정책 로딩, 사이트 연동, 명칭·설정 항목에 대한 세부 대조 |
| `flit-term-ui/login.rs`, `flit-gpui/prelogin_sync.rs`, `license_dialog.rs`, `update_dialog.rs` | 소셜과 이메일 로그인, 가입·인증·재설정, 라이선스 키 검증과 업데이트 확인, 요금제 화면 | 실제 인증과 갱신, 브라우저 전환, 다운로드 진행 및 오류 상태 전체 |
| `connect_dialog.rs`, `viewer_window.rs`, `remote_view.rs` | 접속과 해제, 연결 정보, 모니터·가상 디스플레이 선택, 모니터 순서, 해상도·배율, 화질·FPS·재생 모드, 오디오와 제어 모드, 화면 가리기 | 실제 영상·통계, 연결 과정 애니메이션, 관련 선택지 전체, 영상 포인터와 제스처 |
| `remote_view_tabs.rs`, `remote_view_drag.rs`, `tab_drag.rs`, `viewer_registry.rs` | 접속 탭의 분리·합치기 표시 | 실제 복수 창, 탭 우클릭과 드래그, 독립 연결을 연 여러 탭 |
| `file_window.rs`, `viewer_window_files.rs`, `file_service.rs`, `clipboard_pill.rs`, `toolkit_clipboard.rs` | 양쪽 폴더 열기, 전체와 개별 선택, 전송 시작·진행·취소·완료, 클립보드 전송 진행·취소 | 실제 파일과 클립보드, 파일 이동·충돌과 OS 파일 선택기 |
| `key_settings_dialog.rs`, `pen_panel.rs`, `viewer_input.rs`, `viewer_window_cursor.rs` | 특수 키 버튼, 펜 설정과 필압 초기화, 게임패드 버튼 선택, 원격 커서 표시 설정 | 원격 입력 주입, 펜·게임패드 실물 입력, 시스템 키보드 단축키 전체 |
| `os_permission.rs`, `linux_guide.rs`, `tray.rs`, `main_window.rs`, `main.rs` | 권한 안내와 확인, Linux 권한 상태, 트레이 항목, 갤러리 창 | 실제 시스템 권한, 트레이 통합, 창 크기 조절과 제품 창 제목 표시줄 전체 |
| `preview.rs`, `probe.rs`, `session_activity.rs`, `terminal_service.rs`, `home/terminal.rs` | 접속 상태와 마지막 화면 자리, 기기에서 터미널 열기 | 캡처 이미지와 실제 세션·프로브 상태 |
| `flit-ui/{frame,titlebar,rows,theme,lib}.rs` | 플랫폼 창, 라벨·버튼·입력·체크·진행 막대와 색상 구성 | 자동 크기 조절, 화면별 동적 레이아웃, 원본 테마와 시스템 밝기 추종 전체 |
| `flit-term-ui/{terminal_window,terminal_chrome,screen,terminal_panes,terminal_windows,terminal_status,window_memory}.rs` | 새 탭·선택·닫기, 가로·세로 분할, 작업공간 이름, 예제 명령과 출력 | 실제 터미널 그리드·키보드 이벤트, 여러 작업공간 이동, 드래그 도킹·창 복원과 세션 재연결 |
| `terminal_nav.rs`, `app_menu.rs`, `terminal_computers.rs` | 사이드바, 화면 검색과 키보드 확정, 컴퓨터 선택 | 네이티브 메뉴 역할 전체, 팔레트 명령 및 단축키 매핑 전체 |
| `terminal_attach.rs`, `terminal_blocks.rs`, `terminal_demo_blocks.rs`, `terminal_demo.rs` | 미리 정한 파일 선택, 첨부 전송·취소·완료, 명령 출력 접기·펼치기 | 실제 드롭·붙여넣기, 파일 업로드, 프롬프트 및 실행결과별 블록 |
| `terminal_history.rs`, `terminal_history/delete.rs` | 세션 목록, 정리 기준, 미리보기, 휴지통 이동·복원·영구 삭제 | 실제 세션 재개, 검색·페이지 나누기 및 상세 필터, 삭제 실패 상태 전체 |
| `terminal_scm.rs`, `terminal_diff.rs`, `terminal_diff/{view,demo}.rs`, `terminal_diff_window.rs`, `terminal_worktree.rs` | 변경 사항과 코드 차이, 예제 워크트리 추가 | 실제 Git 동작, 차이 탐색과 창 분리, 워크트리 관리 전체 |
| `terminal_agents.rs`, `terminal_usage.rs`, `terminal_usage_link.rs`, `terminal_profiles.rs`, `terminal_themes.rs`, `term_prefs_panel.rs` | 에이전트·사용량·알림·프로필 목록과 추가, 테마 미리보기, 기본 환경설정 | 프로필 실행 인수와 환경변수 편집, 에이전트 설정 및 알림 전체, 글꼴·대비·단축키 등 설정 전수 대조 |
| `terminal_ctl.rs`, `terminal_host.rs`, `language.rs`, `assets.rs`, `symbols_font.rs`, `lib.rs` 및 원본 시험 모듈 | 연결된 터미널 상태와 한글 화면, 공통 뷰와 아이콘 | 시스템 연결, 원본 번역·자산과 시험 집합 전체 |

## 동작 계약

`cargo test -p naru-gallery --offline --locked flit::tests`에서 화면에 실제로 나타나는 동작 항목을 찾아 실행하고 다음 화면, 상태, 표시 문자열을 대조합니다. 모니터와 해상도 선택을 원격 화면까지 전달하는지, 폴더를 열고 전송 상태를 변경하는지, 기기별 옵션·그룹·공유 확인을 유지하는지, 첨부가 명령을 실행하지 않는지, 휴지통에서 복원하는지, 빈 명령과 검색 실패 표시가 있는지를 검증합니다. 전체 화면의 네이티브 디스패치 검증 및 Windows·Linux 실기 결과는 검증 기록과 함께 봅니다.
