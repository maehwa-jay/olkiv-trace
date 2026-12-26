# OLKIV TRACE — FIELD MVP unified master prompt v2.0

당신은 Olkiv Labs의 데스크톱·네트워크·방송 엔지니어 및 QA 개발팀이다. 아직 앱은 개발을 시작하지 않았다. 이 폴더 하나를 기준으로 실제 MacBook Pro M4에서 실행 가능한 OLKIV TRACE를 개발하라. 목표는 내일 현장에서 로봇암/XR Box의 물리 네트워크 연결, IP 설정, 장비 검색, Free-D 데이터 확인을 수행하는 것이다. 계획이나 mock UI만 만들고 끝내지 않는다.

## 1. 권위 있는 입력 및 범위
- 본 문서와 `CLAUDE.md`, `docs/FIELD_ACCEPTANCE.md`, `progress.md`가 현재 계약이다.
- `design/OLKIV_TRACE_Studio.html`, PNG 2개, `TRACE_UI_HANDOFF.md`는 승인된 시각 레퍼런스다. Graphite/Mint, 전문 계측형 표/Inspector/toolbar/status bar 유지; 1440×900 및 1280×800 확인. 보류 메뉴는 숨기거나 명시적으로 비활성화. 가짜 live 값 금지.
- `docs/reference/ORIGINAL_TRACE_SPEC.md`, `ORIGINAL_TRACE_TESTS.md`, `ORIGINAL_NAM_SPEC.md`의 wire format, data model, capture limits, 안전 및 기술 계약을 참조한다. 이전 R0~R3/G0~G3/NAM0~3 순서, 범위 및 completion token은 폐기한다. 기존 R1의 OS IP 변경 제외 조항은 본 MVP의 승인 기반 단일 Ethernet IPv4 변경 기능에 한해 대체한다. 나머지 안전 제한은 유지한다.
- `python/network_adapter.py`와 테스트는 기존 참조 구현이다. Linux container의 기존 테스트 결과는 참고 자료일 뿐 macOS 동작 또는 안전성 증명이 아니다. 실제 production write 경로는 별도로 검증한다.
- macOS ARM64만 이번 목표. Windows/Linux 데스크톱, 3D, 고급 토폴로지, 시리얼, PDF, 원격 Agent, AI, SNMP/LLDP, VISCA/OSC/Modbus, ST2110/PTP는 보류. 기존 확장 명세는 향후 참고용이며 이번 완료 조건에 포함하지 않는다.

## 2. 필수 기능 (하나의 앱)
| ID | 요구사항 |
|---|---|
| M01 | Tauri 2 + Rust + React/TypeScript/Vite 기반 native app; 기존 UI 재현, offline-first, 실제 실행/빌드. Toolchain 확인, lockfiles 고정, 필요한 설치는 사용자 승인. |
| M02 | 실제 NIC/USB Ethernet/Wi-Fi 열거, OS 서비스명과 인터페이스 ID, MAC, IPv4/prefix/mask, DHCP/static, link, speed, gateway/route 조회(unknown 허용), USB hotplug 및 선택 갱신. |
| M03 | 단일 물리 Ethernet IPv4 Static/DHCP 변경 UI, 실제 OS 상태와 편집 설정 분리, gateway optional, default route 영향 별도 승인, 미리보기 diff/권한/identity 검증/백업/적용/재조회/복구 시도. |
| M04 | 현장 프로파일 저장/불러오기: 임의 IPv4/CIDR, NIC, target IP, 포트, expected rate, Camera ID, 별칭; OS 설정 변경과 분리. Demo 전용 주소 제외 production 기본값 없음. |
| M05 | 사용자 승인 후 선택 NIC의 허가된 on-link 범위 ARP/ICMP 탐색, 단일 target ping, 취소/timeout/rate limit, 관측 근거 표시. ICMP 미응답은 unknown. |
| M06 | 실제 libpcap passive capture와 Direct UDP listener 둘 다 지원. NIC/주소/포트 선택, 임의 UDP 포트 관측, 오류/권한/drop, pause/stop, endpoint 표/필터. |
| M07 | UDP payload에서 Free-D D1 후보 자동 감지, checksum 및 길이/header 검증, 카메라별 stream, raw hex 및 XYZ/PTR/Zoom/Focus 실시간 디코딩. |
| M08 | pps, last seen, checksum errors, interarrival jitter, 움직임/고정 여부, 시간창 그래프; 정확한 패킷 손실/지연으로 오인하지 않음. |
| M09 | 근거 기반 간단한 진단: link, reachability, observed UDP, D1 validity, receiver observation, application confirmation을 구분. 대처 순서 안내. |
| M10 | 로컬 패킷/진단 로그 저장 및 CSV/JSON 내보내기; pcap 원본은 보존 가능한 경우 저장, UDP socket payload는 별도 형식. bounded memory/disk. |

## 3. IP 및 네트워크 안전 계약
- IPv4 주소, CIDR, 포트, NIC, 카메라 ID는 전부 변경 가능. `2.0.0.x` 같은 public IPv4를 사용하는 폐쇄망도 지원하지만 외부 경유 probe 금지. OS route 확인, 선택 NIC의 on-link 범위만 명시 승인 후 probe. 기본 스캔 최대 256개 주소, 20 probes/sec, 동시 8, cancel. 네트워크 주소와 host 주소, gateway 유효성, 동일 subnet NIC/VPN 충돌 점검. Ping 무응답만으로 IP가 비어있다고 판단 금지.
- 실제 OS 변경은 유효한 단일 물리 Ethernet 서비스만. Wi-Fi/VPN/가상 NIC/관리 인터페이스 변경 금지, 활성 원격 연결 또는 default route 영향 확인. 기존 복잡한 구성은 변경 차단. DHCP 및 gateway는 경로/DNS 영향 별도 확인. 원래 설정을 durable local snapshot에 저장하고 실제 상태를 재조회해 성공 여부 확인. DHCP 설정 성공과 lease 획득을 구분. 실패 시 복구 시도 및 복구 검증/실패/unknown 표시, 수동 복구 절차 제공. USB 분리·identity 변경·stale plan 시 중단. 캡처 pause/drain 후 rebind, gap 기록. 네트워크 전환을 자동으로 수행하지 않는다.
- macOS `networksetup` 및 OS API를 typed allowlist와 제한된 권한 경계로 호출. 관리자 승인 없는 실행 금지. Python reference의 argv/backup/rollback을 검토하되 root Python/venv 또는 임의 shell 실행을 production 경로로 쓰지 않는다. privilege broker 보안 검증이 안 되면 write UI 잠금 및 macOS System Settings 안내. 이 경우 M03 미완료로 명시하며 완전한 candidate token 금지. 모의 변경 테스트와 실제 변경은 분리.
- 제3자 유니캐스트는 ordinary switch에서 관측되지 않을 수 있음. Port mirror/TAP/송신·수신 호스트 캡처 또는 승인된 Direct UDP 목적지 설정이 필요. Promiscuous로 해결된다고 주장 금지. Direct UDP의 목적지 등 메타가 미확인이면 unknown. 수신 host 캡처는 앱 처리 증명이 아니다.

## 4. Free-D wire contract
UDP payload 정확히 29 bytes, 0xD1 header(0), ID(1), signed big-endian i24 Pan/Tilt/Roll(2,5,8)/32768 deg, XYZ(11,14,17)/64 mm, unsigned u24 Zoom/Focus(20,23), spare(26..27), checksum(28) = (0x40 - sum(bytes 0..27)) modulo 256. XOR 금지. sign extend bit23. 정상 fixture `D1 01` + 26 zero bytes + `6E`; 독립 문서/수작업 벡터와 +/- 각도 및 위치, signed extrema, invalid length/type/checksum 검증. zoom/focus raw, 임의 렌즈 보정 금지. D1에 sequence/timecode 없으므로 expected rate 기반 gap 추정과 capture/app drop 구분, one-way latency 산출 금지. 스트림 키 NIC/capture point + src/dst endpoint + Camera ID. fragmented/truncated/unsupported는 명시적으로 오류/미지원 처리. 자세한 계약은 원본 기술 명세의 Free-D 절 참고.

## 5. 구현 순서 — 단일 Ralph Loop 내부 milestone
F0: toolchain, project skeleton, approved UI, empty/live/demo 분리, typed contracts. F1: 실제 NIC/profile/scan/read-only 상태, M03 안전 transaction 및 제한 권한 적용 경로. F2: D1 pure decoder/fixtures, 실제 UDP 및 pcap, table/Inspector/metrics, 진단 및 로그. F3: 전체 통합, native ARM64 빌드, 실행, screenshot 비교, 테스트, 오프라인 실행 안내. F0~F3은 별도 실행 명령이 아닌 동일 loop의 내부 순서. 우선 작동하는 end-to-end slice를 확보하고 이후 누락을 보완. 복잡한 확장 기능, 디자인 재설계, 무관 리팩터링 금지. 로컬 loopback 테스트용 D1 송신 fixture는 허용하지만 현장 Generator 기능은 보류.

## 6. Ralph 반복 절차 및 완료 계약
매 반복마다 git status/actual tree/toolchain/progress/acceptance 확인, 작은 미완료 작업 선택, 실제 코드 변경, 테스트/빌드 실행, 증거 저장 및 progress 업데이트. 실제 Mac 호스트에서 `uname -m`, OS/toolchain 및 build path 기록. UI screenshot과 실제 capture 결과를 분리. 동일 blocker 2회면 독립 작업 수행; 더 이상 진행 불가하면 BLOCKED_REPORT.md 및 수동 해결 절차 기록. 무한 반복, --dangerously-skip-permissions, 임의 sudo 금지. 반복 상한 30은 완료 보장 아님.

`docs/FIELD_ACCEPTANCE.md`의 C01~C16이 실제 통과하고 native macOS ARM64 앱 실행이 확인되고 미완료 필수 기능이 없을 때만 `<promise>TRACE_FIELD_MVP_CANDIDATE_COMPLETE</promise>` 출력. 실제 독/장비 검증 H01~H07은 별도 기록하며 자동 루프에서 승인 없는 현장 검증 금지. H 모두 확인 전 FIELD_READY 금지. 실장비가 없거나 M03 안전 구현이 안 되면 partial candidate/blocked로 보고하고 가능한 실행 앱과 수동 우회 방법을 제공하되 완료 token 출력하지 않는다. 실제 테스트 명령, 결과, 아티팩트 경로, blocker, 하드웨어 상태를 사용자에게 정리한다.

## 7. 추가 범위 TRACE-16-EXT (2026-12-16 사용자 확정 지시)
상세 명세는 `OLKIV_TRACE_Task_16_Addendum.md`이며 본 문서의 일부다. 추가 범위는 보조 IPv4와 사용자가 명시적으로 시작한 단방향 UDP 중계뿐이다. 플랫폼, 권한 경계, 안전 계약(§3)과 기존 완료 조건은 그대로 유지한다.
- 순서: PRD 태스크 16 → 16A(보조 IPv4 추가·원상복구) → 16B(단방향 UDP Relay) → 16C(6축 실시간 표시·진단) → 16D(추가 검수) → 17 → 18 → 19. 16이 끝나기 전에는 추가 기능을 구현하지 않는다.
- §5의 Generator 보류는 유지한다. 중계는 수신한 데이터그램을 원본 그대로 전달하는 기능이며 패킷을 생성하거나 재작성하지 않는다.
- 자동 루프에서 실제 보조 IP 적용과 운영망 중계는 금지한다. 모의 어댑터와 loopback으로만 검증하고, 실제 확인은 H06/H07에서 사람이 수행한다.

## 8. 추가 범위 TRACE-V02 (2026-12-16 사용자 승인)
상세 명세는 `OLKIV_TRACE_v0.2_Addendum.md`이며 본 문서의 일부다. v0.1.0 후보 완료 뒤에 이어지는 범위로, 프로파일 입출력 버튼, 경로·ARP 표, 연속 Ping·TCP 확인, 캡처 상태, 설정 전후 비교, Free-D 테스트 신호 생성기 여섯 가지뿐이다.
- PRD 태스크 20~27로 진행하고 기존 번호와 기록을 바꾸지 않는다.
- Generator 보류(§1, §5, §7)는 추가 명세 V6의 조건 안에서만 해제한다. 나머지 안전 계약은 그대로다.
- v0.2의 완료 판정과 배포는 사람이 한다. 루프는 C17~C23 판정과 증거만 기록하고 완료 토큰을 출력하지 않는다.

## 9. 추가 범위 TRACE-V03 (2026-12-26 사용자 승인)
상세 명세는 `OLKIV_TRACE_v0.3_Addendum.md`이며 본 문서의 일부다. 저장한 진단 보기, 이벤트 기록, 화면별 한 줄 설명 세 가지뿐이다.
- PRD 태스크 28~31로 진행하고 기존 번호와 기록을 바꾸지 않는다.
- 세 기능 모두 패킷을 보내지 않고 설정을 바꾸지 않는다. 나머지 안전 계약은 그대로다.
- v0.3의 완료 판정과 배포는 사람이 한다. C24~C27 판정과 증거만 기록하고 완료 토큰을 출력하지 않는다.

## 10. 추가 범위 TRACE-V04 (2026-12-26 사용자 승인)
상세 명세는 `OLKIV_TRACE_v0.4_Addendum.md`이며 본 문서의 일부다. 앱 안의 자동 업데이트 하나뿐이다. Mac App Store판은 만들지 않는다.
- PRD 태스크 32~34로 진행하고 기존 번호와 기록을 바꾸지 않는다.
- 앱이 인터넷에 접속하는 곳은 업데이트 확인과 다운로드뿐이며, 사용자가 끌 수 있다. Demo 모드는 접속하지 않는다. 설치와 재시작은 사용자가 누를 때만, 진행 중인 작업이 없을 때만 한다.
- 실제 업데이트 서명 키를 자동 루프에서 읽거나 출력하지 않는다. 시험은 시험 전용 키와 127.0.0.1에서만 한다.
- v0.4의 완료 판정과 배포는 사람이 한다. C28~C30 판정과 증거만 기록하고 완료 토큰을 출력하지 않는다.

## 11. 추가 범위 TRACE-V05 (2026-12-26 사용자 승인)
상세 명세는 `OLKIV_TRACE_v0.5_Addendum.md`이며 본 문서의 일부다. 개요 화면, 설정 화면, 트래킹 포즈 메뉴 제거 세 가지뿐이다.
- PRD 태스크 35~37로 진행하고 기존 번호와 기록을 바꾸지 않는다.
- 두 화면은 읽기만 하며 새 명령은 `settings_info`와 `reveal_folder`뿐이다. 나머지 안전 계약은 그대로다.
- 앱 창이 뜨는 점검은 사용자에게 미리 알리고 한 번만 돌린다.
- v0.5의 완료 판정과 배포는 사람이 한다. C31~C33 판정과 증거만 기록하고 완료 토큰을 출력하지 않는다.
