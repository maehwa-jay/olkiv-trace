# Repository rules — OLKIV TRACE Field Kit

- `MASTER_PROMPT.md`가 유일한 개발 범위 및 실행 명세이며 `docs/FIELD_ACCEPTANCE.md`와 `progress.md`를 함께 읽는다. 이전 기술 명세는 `docs/reference/`에 보존되어 있으며 기존 게이트/순서/범위/완료 토큰을 실행하지 않는다. 현행 문서 우선.
- 신규 프로젝트로 시작한다. 승인된 `design/`의 HTML/PNG/hand-off를 시각 기준으로 활용하며 실제 계측 소프트웨어를 구현한다. 기존 HTML은 mock 전용.
- 실제 IP/포트/NIC는 사용자 입력·실제 OS 열거만 사용. 특정 제조사/주소 하드코딩 금지. Demo/Live 분리. 가짜 데이터로 성공 판정 금지.
- 앱은 읽기 전용 기본. 자동 개발 루프에서 실제 NIC/route/firewall 변경, sudo, 로봇 제어, 운영망 스캔, 실장비 송출, 드라이버 설치 금지. 명시적 사용자 승인 및 격리망에서만 사람 주도로 검증. 로컬 loopback fixture 허용.
- 전체 GUI root 실행, arbitrary shell IPC, 비밀번호 수집, 고객 데이터 외부 전송 금지. 테스트 삭제/실패 숨김 금지. 실제 하드웨어와 모의 테스트 구분. 불필요한 기능 추가 금지.
- 반복마다 코드, 테스트, 증거, blocker를 progress.md에 기록. 완료 토큰은 현재 마스터 프롬프트의 조건에서만 사용.
