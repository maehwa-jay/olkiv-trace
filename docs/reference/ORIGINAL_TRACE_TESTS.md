# OLKIV TRACE | 검수 기준 및 현장 테스트

각 항목은 PASS / FAIL / BLOCKED / NOT_RUN / OUT_OF_SCOPE로 기록. PASS는 실제 실행 로그, 테스트명, 날짜 및 환경이 필요하다. 자동 테스트, native OS build, 실장비 검증을 각각 독립 게이트로 관리한다. 실패 테스트 삭제, 무조건 skip, mock을 실제 증거로 사용 금지.

| ID | 검증 | 합격 기준 |
|---|---|---|
| A01 | 디자인 | 승인 시안과 1440×900/1280×800 스크린샷 비교; toolbar 및 table/Inspector 정렬, resize, no clipping, keyboard focus |
| A02 | Demo/live 분리 | 신규 설치에 임시 live 데이터 없음; demo 전환 시 DEMO badge, live 전환 시 synthetic data 제거 및 별도 session |
| A03 | 프로파일 | 서로 다른 3개 이상의 IPv4 CIDR(2.0.0.0/24, 192.168.1.0/24, 10.10.20.0/24는 테스트 예시), arbitrary valid ports, import/export, 재시작, invalid input 거부; OS IP 변경 없음 |
| A04 | NIC | mock 및 실제 USB-LAN 열거, hot unplug/replug, NIC rename/reselect, route conflict warning, 캡처 중 NIC 제거 graceful stop |
| A05 | 권한 | BPF/Npcap unavailable, permission denied에서 앱 crash 없음, direct UDP/replay 사용 가능, 권한 도움말 |
| A06 | IPv4 UDP | loopback 및 실제 NIC 테스트, 임의 포트 12345/40000/54321 등(테스트 전용), bind conflict, broadcast receive, multicast join/leave; unsupported IPv6 기능 명시 |
| A07 | pcap | Ethernet/VLAN 및 지원 link type fixtures, truncated/fragmented/unsupported 안전 처리; BPF invalid error, no panic, capture stats unknown 처리 |
| A08 | D1 | 문서 벡터와 별도 독립 fixture, signed min/max 및 ±1, axis order, 0/255 camera ID, zoom/focus unsigned, checksum subtraction, length/header invalid, spare preservation |
| A09 | robustness | arbitrary length random input/property tests 및 fuzz smoke, 잘못된 datagram/파일에서 panic/무한 루프/할당 폭증 없음 |
| A10 | stream identity | 두 NIC/송신/목적지/ID로 스트림 분리; 동일 ID만으로 merge 금지; unknown endpoint 정확히 표시 |
| A11 | metrics | fake monotonic clock으로 fixed cadence, irregular cadence, silence, stale/recover, counter resets, known jitter; loss는 추정으로만 표시; drop counts 분리 |
| A12 | capture UI | IP/CIDR/port/ID/validity filter; selected packet stable inspector; non-D1 no decoded valid fields; pause 화면과 기록 독립 |
| A13 | evidence | ordinary switch에서 third-party unicast unknown; mirror에서 observed, receiver pcap에서도 app consumption unknown; operator confirmation 명시 |
| A14 | scan | 승인 없이는 no probes; CIDR limit/rate limit/cancel, no external default route, no control payload, ICMP no-response unknown |
| A15 | storage | pcapng round-trip multi-NIC, timestamp/link type preservation; direct UDP payload export separate; disk cap/full, safe cancel, malformed import |
| A16 | replay | 재생 속도/seek/pause, 원본 immutability, network send count zero, live/replay separation |
| A17 | export | JSON/CSV/HTML with metadata, source/uncertainty, anonymization; formula injection safe CSV, HTML escape, path traversal 방지 |
| A18 | load | 10×60pps 30분 soak, 600pps 처리, CPU/memory/queue/kernel drops/UI latency 기록, 목표 미달 시 원인과 실제 측정치 |
| A19 | localization | ko/en locale switch, no truncation, 키보드 접근, 색상 외 text status |
| A20 | 3D R2 | known poses, axis inversion/order, zero/90/180° fixture, raw/converted distinction, no fabricated lens calibration |
| A21 | Generator R2 | independent UDP receiver verifies D1 checksum/fields/rate; explicit approval/source/target, loopback default, timeout/stop/error, no restart autosend; production/control destination prohibited |
| A22 | Serial R2 | synthetic chunks/noise and hardware receive, config errors, resync, bounded buffer; no writes |
| A23 | security | IPC allowlist, no arbitrary shell, CSP, path validation, no secrets/telemetry; no auto privileged changes |
| A24 | release | clean checkout reproducible build, lockfiles, dependency licenses, offline install/run instructions, unsigned vs signed label, Npcap license compliance |

## M4 현장 검증 (사용자 승인 후만)
- H01: MacBook Pro M4에서 실제 USB-C Ethernet 허브 연결. OS 네트워크 이름/주소와 TRACE 표시 비교. macOS 버전/허브 모델/칩셋 기록. HyperDrive 구매 여부 또는 호환성은 미확인.
- H02: 현장 승인된 테스트망에서 장비 NIC와 TRACE NIC를 연결. OS 실제 주소는 시스템 설정에서 사용자가 변경. TRACE에서 사이트별 프로파일만 바꿔 동일 앱으로 서로 다른 대역의 실제 D1 수신 확인. 운영 중인 장비 설정을 무단 수정하지 않음.
- H03: 송신기 또는 테스트 PC → TRACE Direct UDP. 임의 승인된 포트/Camera ID, pps 및 체크섬을 Wireshark 등 독립 계측값과 비교. loopback 테스트로 대체하지 않음.
- H04: 정상 스위치 제3자 캡처와 승인된 port mirror/TAP 비교. 캡처 지점 및 observed/unknown 상태 검증. 스위치 포트 구성을 사용자 승인 없이 변경하지 않음.
- H05: G-KA/SEEDER 실제 D1 stream 각각 기록. 제조사별 좌표/렌즈 raw 확인. 로봇 이동은 승인된 현장 오퍼레이터만 수행, TRACE는 관측만. 장비 없이 테스트할 경우 BLOCKED.
- H06: Disguise/Unreal 수신 앱의 실제 transform 변화 또는 사용자가 확인한 증거와 TRACE 관측 비교. 앱 수신 증명과 단순 패킷 관측 분리.
- H07: USB disconnect/reconnect 및 권한 제한, IP 대역 전환 후 복구. 실운영 장비에 영향을 주지 않는 상황에서만 테스트.
- H08: R2 Windows 11 실제 설치/Npcap 권한/USB LAN 및 capture. VM/CI는 build evidence로만 기록. USB serial hardware 및 테스트 generator는 별도 격리망 검증.

## Gate matrix
- G0 (R0): A01–A04 중 UI/profile/mock 범위, A19, A23 설계 및 A24 build. Native 실제 항목 제외를 명시.
- G1 (R1 engineering candidate): A01–A19, A23–A24 자동/로컬 가능한 범위. R2 및 hardware는 별도. BLOCKED/NOT_RUN 항목은 release status에 표시.
- G2 (R1 verified on M4): G1 + H01–H07, 실패 및 미실행 없이 실제 증거 확보. 부분 검증 시 해당 장비만 verified.
- G3 (R2): G2 + A20–A22 및 해당 Windows/serial/generator H08. Windows native 검증 전 Windows 지원 확정 금지.

## 실행 로그 템플릿
| Gate/Test | Status | Command or procedure | Evidence path | Environment | Remaining issue |
|---|---|---|---|---|---|
| A01 | NOT_RUN | | | | |

개발 환경이 없거나 장비 사용 권한이 없는 경우 blocker로 남긴다. 자동 검수 완료와 제품 출시 승인, 장비 안전성은 동일하지 않다.
