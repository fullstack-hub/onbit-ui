# Bingo 화면 대응

기준은 bingo ae505b30의 rust/crates/bingo-gpui/src 및 bingo-ui/src/widgets.rs입니다. 55개 등록 화면은 고정 예제 데이터에 대한 UI 상태입니다.

| 원본 영역 | 갤러리에서 확인할 항목 | 남은 차이 |
| --- | --- | --- |
| explorer, explorer_main, panel | 탭, 사이드바, 정렬, 보기, 두 패널, 정보, 경로, 파일 선택과 메뉴 | 가상 스크롤, 드래그와 연속 선택, 실제 복수 창 |
| explorer 대화상자 | 폴더와 템플릿, 이름 변경, 충돌, 휴지통, 권한, 공유, 서버와 연결 기록, 압축 진행 | 파일 시스템 변경과 OS 공유 창, 사용자별 실제 권한 |
| content_search, spotlight, shell | 검색, 런처, 색인 안내, 트레이 메뉴 | 실제 색인과 시스템 트레이, 전역 호출 |
| preview, media_player, ffmpeg_ui | 미리보기, 썸네일, 재생 상태, 코덱 진행 | 영상 디코딩, 렌더링 및 오디오 |
| settings, hotkeys, shortcut_recorder, onboarding | 환경설정, 단축키, 초기 설정 단계 | 모든 키 조합의 녹화와 OS 등록, 시스템 권한 |
| login, license_view, update_ui | 로그인, 라이선스, 업데이트 상태 | 인증, 결제 및 설치 |

기본 요소는 텍스트, 패널, 아이콘, 버튼, 입력란, 체크박스, 진행 표시입니다. IconButton, ToolButton, tool_group, group_icon_button, PrimaryButton, SecondaryButton, quiet_button, row_button은 버튼과 아이콘의 조합으로 표현합니다. filter_chip, status_pill, icon_badge, property_row, empty_state_with_actions, sheet_scaffold, field_chrome, text_field는 패널과 텍스트 및 입력 요소를 조합합니다. Dropdown과 dropdown_menu는 화면 위 목록과 선택 동작으로 표현합니다. scrolling_dropdown_menu의 스크롤과 NavKey 이동, 비활성 행 건너뛰기 등 모든 키보드 동작의 동등성은 확인되지 않았습니다. 화면 대응은 각 위젯의 모든 옵션이나 픽셀 일치를 의미하지 않습니다.
