# OLKIV TRACE — Field Kit v2.0

**이 ZIP 하나만 사용한다. 이전 DevKit/AdapterKit을 따로 복사하거나 실행하지 않는다.** macOS ARM64 앱이 구현되어 있다. 현장 사용법은 `docs/QUICKSTART.md`, 검수 결과와 실행 경로는 `progress.md`를 본다. 승인된 UI 원본, 기존 기술 명세, Python 참조 모듈, 통합 마스터 프롬프트를 포함한다. 목표: 2026-12-16 macOS M4 현장 사용 후보.

## 시작

반복마다 새 Claude 세션을 여는 `ralph.sh`로 개발한다. [GDG Ralph 가이드](https://github.com/GDGCampusKorea/Devfest_AFK_Antigravity_Ralph_Guide)의 Antigravity용 루프를 Claude Code용으로 옮긴 것이다. `MASTER_PROMPT.md`가 유일한 실행 명세이고, `PRD.md`는 이를 반복 단위로 나눈 태스크 목록이다.

```bash
bash preflight.sh                     # 환경, 파일 쓰기, 차단 규칙 점검
bash ralph.sh                         # 최대 30회 반복
RALPH_MINUTES=120 bash ralph.sh       # 시간 예산 지정
```

- 중간 점검: `git log --oneline -5`, `tail progress.md`, `tail -50 "$(ls -t logs/ralph-*.log | head -1)"`
- 중단: 실행 중인 터미널에서 Ctrl+C. 다시 실행하면 첫 번째 `- [ ]` 태스크부터 이어간다.
- 태스크 표시: `[x]` 완료, `[!]` 차단(통과 아님, `BLOCKED_REPORT.md` 참고), `[ ]` 남음
- 종료 코드: 0 전체 완료, 1 오류 또는 계약 파일 변경, 2 부분 완료
- 설정: `RALPH_MODEL`, `RALPH_MAX_ITERS`(30), `RALPH_MAX_STALLS`(3), `RALPH_ITER_TIMEOUT`(60분), `RALPH_MINUTES`(0 = 제한 없음)
- 권한: `--dangerously-skip-permissions`는 쓰지 않는다. auto 모드와 `ralph/claude-settings.json`의 차단 목록(sudo, 네트워크 설정 변경, git push, 계약 파일 수정 등)을 쓴다. 차단 목록은 실수를 막는 장치이며 완전한 샌드박스는 아니다.

## 결과 확인
`progress.md`의 실제 빌드 경로와 실행 방법을 확인한다. 자동 검수 완료는 CANDIDATE이며 실제 독/네트워크/Free-D 확인 후에만 FIELD_READY. 기존 Wireshark와 macOS 네트워크 설정을 예비 수단으로 유지한다. 실제 IP 변경이 안전하게 구현·검증되지 않았다면 앱의 변경 버튼을 잠그고 시스템 설정 안내를 제공한다(완전한 MVP로 판정하지 않는다).
