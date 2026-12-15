# OLKIV TRACE | 전체 개발 명세서 v1.0

Olkiv Labs · 2026-12-15 · 개발 기준: macOS Apple Silicon (MacBook Pro M4), Windows 11 확장

## 0. 제품 원칙
- 현장 엔지니어가 물리 연결 → IP 도달성 → 송신 관측 → 패킷 유효성 → 수신 호스트 관측 → 수신 앱 처리 여부를 분리해 진단하는 오프라인 데스크톱 계측 도구.
- 제조사 중립. G-KA, SEEDER, Disguise, Unreal은 장비 별칭/프로파일일 뿐 특정 IP, 포트 또는 제어 프로토콜이 고정되지 않는다.
- 읽기 전용 기본. 로봇 구동, 제어 명령, 안전장치 변경, 인증 우회, ARP 스푸핑, 자동 브리지/라우팅/방화벽 변경 금지. 능동 탐색과 테스트 송신은 명시적 승인 및 허가된 네트워크에서만 허용한다.
- 실제 관측, 사용자 입력, 추론, 시뮬레이션, 재생 데이터는 출처와 시간으로 구분한다. 화면 데모가 성공해도 실장비 연동 성공이 아니다.
- 초기 제품은 서버, 계정, 인터넷, LLM 없이 실행. 고객 로그 외부 전송 없음.

## 1. 지원 범위와 릴리스
| 릴리스 | 구현 범위 | 종료 조건 |
|---|---|---|
| R0 | 데스크톱 셸, 디자인 재현, 공통 타입, 네트워크 프로파일 CRUD, Demo | 화면/접근성/설정 테스트 |
| R1 | macOS 인터페이스 열거, 직접 UDP, libpcap, D1 해석, 스트림 및 진단, 기록/재생, 내보내기 | 자동 테스트 + M4 현장 테스트 별도 |
| R2 | Three.js 좌표 검증, 격리망 Generator, 시리얼 수신, Windows 백엔드 및 설치 | 좌표/송신/시리얼 자동 검증 + 각 OS 실장비 검증 |
| R3 | 고급 프로파일, 리포트 강화, 원격 에이전트(별도 보안 설계), 추가 프로토콜 | 별도 승인 및 상호운용 검증 |

R1이 첫 사용 가능한 제품. R2의 실제 네트워크 송신과 OS IP 설정 변경은 R1 기본 범위가 아니다. Windows 릴리스/서명 및 시리얼 장비 호환성은 실제 환경 확보 전 UNVERIFIED. PTP/ST2110, 제조사 SDK, RS-232/422 능동 명령, 앱 내부 소비 증명 자동화는 초기 범위 밖.

## 2. 화면 및 기능 ID
| ID | 화면 | 기능 / 합격 조건 |
|---|---|---|
| NET-01 | Network | OS NIC 이름, 안정적 ID 또는 MAC 기반 재식별, IPv4/IPv6 주소·prefix·link 상태·속도(알 수 없으면 unknown), MAC, 라우트 조회; USB hotplug 감지 및 선택 갱신 |
| NET-02 | Network Profiles | 이름, NIC 선택, 임의 CIDR 및 대상 IP/포트, 장비 별칭, 기대 rate, Camera ID, multicast group, 캡처 설정 CRUD 및 JSON import/export, 재실행 후 유지 |
| NET-03 | Network Scan | 허가 범위의 제한된 ARP/ICMP 탐색, 선택형 TCP connect 검사(사용자가 지정한 포트만); 취소, 타임아웃, rate limit, 결과 근거; ICMP 미응답≠오프라인 |
| NET-04 | Network Settings | 기본 읽기 전용 OS 주소/라우팅 조회, 설정 화면 안내; 자동 IP 변경 없음. 향후 선택적 권한 helper는 별도 설계 |
| CAP-01 | Capture | 인터페이스별 pcap 시작/중지, BPF 사전 검증, 캡처 에러/권한/드롭, 스냅길이·링버퍼, 동시 NIC 모니터링 |
| CAP-02 | Capture | 주소 지정 UDP listen, IPv4 broadcast 수신, multicast 가입 시 NIC 지정, bind 충돌/방화벽 힌트, 실제 관측 endpoint와 unknown 표시 |
| CAP-03 | Capture | 캡처/화면 pause/기록을 독립 상태로, IP/CIDR/port/transport/Camera ID/direction/유효성 필터, 선택된 packet 상세 유지, 가상 스크롤 |
| FD-01 | Free-D | 임의 UDP 포트에서 D1 후보 감지(길이+header+checksum), 다중 스트림 분리, raw/decoded/validation 결과, malformed 표시 |
| FD-02 | Free-D | pps, interarrival 간격/jitter, gap 추정, 체크섬 불량, last seen, XYZ/PTR, zoom/focus raw, 시간창 그래프, 상태 고정/변화 검증 |
| TOP-01 | Topology | 관측한 송신/수신 endpoint 그래프, 시간/근거/NIC, 수동 선언 장비 및 물리 연결은 별도 스타일; 수신 앱 처리 확인과 구분 |
| DIA-01 | Diagnostics | 규칙 기반 원인 후보, 근거 packet ID, 신뢰도(확인/추정/미관측), 반증 조건 및 다음 검사; 자동 조작 금지 |
| SES-01 | Sessions | PCAP/PCAPNG 저장 및 재생, UDP listen 전용은 payload + metadata 별도 형식, session 메타·이벤트 SQLite, 크기 제한/디스크 부족 대응 |
| REP-01 | Reports | JSON/CSV 및 인쇄 가능한 HTML 리포트, 마스킹 선택, 결과/근거/미확인/환경, 오프라인. PDF는 R2에서 로컬 인쇄/생성 검증 |
| VIS-01 | 3D Tracking (R2) | 실제 Three.js 카메라 frustum, 궤적, 좌표축, orbit/pan/zoom, raw/converted, 축 매핑·부호·원점 조절, freeze 및 명시적 시각화 한계 |
| GEN-01 | Generator (R2) | 격리 테스트망에 한정한 D1 데이터 전송, loopback 기본, 수동 destination/source NIC/IP/port/rate/ID, 시작 확인, stop, 송신 통계 |
| SER-01 | Serial (R2) | USB serial 열거, read-only RS-422/232 D1 stream framing, 설정 가능한 baud/parity/data/stop/flow, 재동기화·오류 표시 |
| SYS-01 | Settings | 언어, 테마, 캡처 권한 도움말, 보관 정책, 저장 위치, 기본 프로파일, 진단 정보, 라이선스 |

## 3. 네트워크 요구사항 — 하드코딩 금지 계약
### 3.1 설정을 세 계층으로 분리
1. 실제 OS NIC 구성: OS가 관리하는 IP, mask/prefix, DHCP/static, gateway, routes. R1에서는 조회 및 macOS/Windows 설정 안내만. 수정한 프로파일이 OS 주소를 바꾸지 않는다. DHCP/Static 인터페이스에서 모두 캡처 가능하도록 설계.
2. TRACE 프로파일: 탐색 범위(CIDR 여러 개), 대상 IP 및 포트, 캡처 NIC, optional BPF, 예상 rate/threshold, 장비 별칭, 수신 주소/port, multicast group. 여러 사이트 저장 및 선택. 입력 시 IPv4/prefix/port 검증, 중복 CIDR 처리, NIC 제거 시 재선택 필요.
3. Generator: 송신 NIC/source address, 대상 IP/port, mode, rate, Camera ID. 프로파일의 목적지 복사는 명시적 승인 후 가능. live capture와 분리. 저장한 generator 세션이 재시작 시 자동 송신하지 않는다.

- 실환경 기본값: 프로파일 이름 없음/자동 NIC 후보 표시, 탐색 범위는 선택된 NIC에서 계산한 connected subnet을 제안(실행 전 확인), IP/포트 입력 비워두기. Demo에만 문서용 IP 192.0.2.x / 198.51.100.x / 203.0.113.x 및 가상 NIC 사용. 기존 디자인의 IP는 전부 예시이며 production 코드에 복제 금지.
- 2.0.0.0/24처럼 공인 주소 범위를 폐쇄망에서 사용하는 경우도 지원. 외부망으로 잘못 라우팅될 위험 표시, 선택 NIC와 on-link 경로 확인; 범위 자동 확장/기본 게이트웨이 경유 탐색 금지. IPv4 Free-D R1, IPv6 인터페이스/주소 표시는 지원하고 IPv6 패킷 해석/송수신은 별도 테스트 전 experimental/unsupported로 명시.
- NIC는 장치명만 영구 저장하지 말고 MAC/OS 식별자/사용자 선택으로 재식별. 실제 en5/en7, USB-LAN 명칭, GUID는 OS에서 열거. 동일 subnet의 다중 NIC 또는 VPN route 충돌 경고. NIC 별 캡처는 독립 가능. UDP source bind가 NIC 지정과 동일하다고 가정하지 말고 OS 라우팅/인터페이스 제어 확인; 모호하면 송신 차단.
- 프로파일 전환은 진행 중 작업 종료/유지 여부를 묻고 기록. 패킷 display filter 변경은 원본 캡처와 별개. 캡처 필터 변경은 세션 메타데이터 기록. 스캔과 필터 범위는 별개. 범위가 /16 등 너무 크면 기본 256개 주소로 제한하고 사용자가 더 작은 범위를 선택; 직접 타깃 목록 우선.
- 능동 스캔 기본 OFF; 사용자 허가 확인, 기본 최대 20 probes/sec, 동시 8, 최대 256개 주소/실행; 취소 및 결과 타임아웃. ARP는 로컬 L2에서만. TCP connect 기본 OFF, 제어포트에 application payload를 보내지 않음. 이 수치는 보수적인 설계 기본값이며 장비/현장 규정 우선.

### 3.2 캡처 위치와 증거
- Direct UDP: TRACE에 실제 도착한 UDP payload와 OS 제공 endpoint 메타만 보인다. destination을 알 수 없으면 unknown; MAC, 원래 wire frame을 추정해 PCAP으로 위조 금지. 포트 자동 탐지는 pcap 관측에서 수행(임의 포트 전체 bind 금지).
- Passive capture: libpcap/Npcap으로 선택 NIC의 관측 범위만 분석. 일반 스위치의 다른 호스트 간 유니캐스트가 보이지 않을 수 있음. Port mirror/TAP, 송신/수신 호스트 캡처, 또는 임시 TRACE 목적지 설정(현장 승인) 안내. Promiscuous가 이 한계를 해결한다고 표현 금지.
- CapturePoint = local_nic | mirror | tap | sender_host | receiver_host | direct_udp | offline_replay | demo. 사용자 선언 위치와 자동 검증 여부를 분리 저장.
- 다중 관측 지점에서 동일 패킷 중복 관측을 실제 손실/중복 송신으로 단정 금지. 스트림 기본 키 = capture point + interface ID + transport + src/dst endpoint + Camera ID(불명 가능). raw 수치와 수신 여부를 각 관측 지점별로 표시.
- 단계별 상태: Link available, Reachability confirmed/unknown, UDP observed/not observed, D1 valid/invalid, Receiver host observed/unknown, Application confirmed/unknown. 수신 호스트 pcap은 앱 소비를 증명하지 않음. 앱 확인은 operator confirmation 또는 향후 검증된 SDK/log integration만 가능.
- 끊김 발생 시 자동 연결/재캡처는 사용자 옵션으로만; 재연결 전 이전 상태 stale 처리. Wi-Fi/USB-LAN/Thunderbolt NIC 모두 열거하되 무선 monitor mode는 초기 범위 아님.

## 4. Free-D D1 wire contract
Vinten Installation Manual v1.4.4 Appendix A/B 기준. UDP payload 정확히 29 bytes. 모든 multibyte big-endian. 아래 offset은 0-based.
| Offset | Size | Field | Decode |
|---|---:|---|---|
| 0 | 1 | Type | 0xD1 |
| 1 | 1 | Camera ID | u8 |
| 2..4 | 3 | Pan | signed i24 / 32768 deg |
| 5..7 | 3 | Tilt | signed i24 / 32768 deg |
| 8..10 | 3 | Roll | signed i24 / 32768 deg |
| 11..13 | 3 | X | signed i24 / 64 mm |
| 14..16 | 3 | Y | signed i24 / 64 mm |
| 17..19 | 3 | Z | signed i24 / 64 mm |
| 20..22 | 3 | Zoom | u24 raw (vendor calibration 별도) |
| 23..25 | 3 | Focus | u24 raw (vendor calibration 별도) |
| 26..27 | 2 | Spare | u16 raw |
| 28 | 1 | Checksum | (0x40 - sum(bytes[0..28])) mod 256 |

- i24: u24의 bit23이 1이면 0x1000000을 빼서 sign extend. checksum XOR 금지. 파서 먼저 길이, type, checksum 검증. 모든 29-byte UDP가 Free-D 아님. valid checksum과 header는 D1 후보로 분류; 제조사/송신 장치 확인은 별도. 규격 각도 범위 초과는 의미 경고로 분리. Spare 보존, zoom/focus mm로 무근거 변환 금지.
- 하나의 datagram에 여러 D1 또는 vendor extension이 있는 경우 기본 unsupported, 명시적 검증 프로파일에서만 해석. IP fragmentation, truncation 및 unsupported link type은 조용히 잘못 해석하지 않고 별도 사유 표시.
- 기본 테스트 벡터: D1 01 + 26 zero bytes + 6E (모든 수치 0). 별도 벡터: Pan 00 80 00 = +1°, Tilt FF 80 00 = -1°, X 00 00 40 = +1 mm, Y FF FF C0 = -1 mm. fixture 전체 패킷은 독립 구현/문서 예제로 검산하고 출처 저장. PTZOptics 공식 펌웨어 문서 D1 예제도 독립 fixture 후보(실제 바이트/체크섬 검증 후 채택). encoder로 만든 fixture만으로 decoder 검증 금지.
- no sequence number/timecode in D1. pps=N/window seconds; interarrival jitter=연속 유효 패킷 간격 표준편차(단위 ms, 창 명시). expected interval=1000/expected pps. gap estimate는 설정된 기준 rate와 tolerance에서 추정, 정확한 손실률/one-way latency 표기 금지. pcap kernel drops 및 app queue drops 별도. 시스템 monotonic clock으로 live 상태, 기록은 UTC timestamp와 clock source; replay는 파일 timestamp.
- expected rate는 optional, 23.976/24/25/29.97/30/50/59.94/60 등 preset 또는 사용자 입력(영상 fps와 실제 packet rate 동일하다고 가정 금지). 기본 stale 경고 max(0.5s, 5 expected intervals), unknown rate일 때 2s; 프로파일별 수정 가능. static transform은 정상 정지 상태일 수 있음. 사용자 'motion test' 시작 시에만 freeze 의심을 판단.

## 5. 데이터 경로 및 아키텍처
```
NIC / PCAP file / Direct UDP / Serial
    -> CaptureProvider (Rust, cancellable worker)
    -> bounded ingress + counters -> raw recorder (pcapng / payload log)
    -> link/IP/transport classifier -> FreeD decoder -> stream metrics
    -> evidence / rule engine -> event batches (Tauri IPC) -> React UI
                                      -> SQLite metadata / report
```
- Tauri 2 + Rust workspace + React/TypeScript/Vite + pnpm + Zustand 또는 equivalent, TanStack Virtual, ECharts 또는 uPlot, Three.js R2, SQLite migrations, Vitest, Playwright 및 Rust unit/integration/property/fuzz. 선택한 라이브러리의 버전 lockfile, 라이선스, OS 지원 확인 후 고정. pcap crate/OS native libpcap, Windows Npcap dependency detection. Windows free/demo Npcap 임의 번들 금지. Node 서버 없이 packaged 실행.
- 구조: `src/` (desktop UI), `src-tauri/` (command facade/capabilities), `crates/trace-core/` (pure decoder, metrics, rules, profile), `crates/trace-capture/` (NIC/pcap/UDP), `crates/trace-storage/` (sessions/migrations), `crates/trace-cli/` (headless decode/fixture 검증), `tests/fixtures/`, `docs/`, `design/`. 기존 repo가 있으면 먼저 확인해 적응.
- CaptureProvider interface: enumerate(), start(config)->CaptureHandle, stop(), stats(), events(); 구현 DemoProvider/PcapProvider/UdpProvider/ReplayProvider/SerialProvider. Demo/Replay는 live transport 생성 금지. Worker shutdown/join, cancellation token, bounded channels, backpressure/drop policy, socket timeout, no unbounded task spawning. Capture buffer overflow와 UI history eviction을 구분.
- 데이터 모델: NetworkInterface{id,osName,mac,addresses[],linkState,speed?,routes[]}; Profile{id,schemaVersion,name,nicRefs[],scanCidrs[],targets[],listenConfigs[],expectedRate?,thresholds,aliases,coordinateMapping?}; PacketEnvelope{id,sessionId,sourceKind,capturePoint,interfaceId,timestamp,clockSource,transport,src?,dst?,wireLength?,capturedLength?,payload,linkType?,validation}; FreeDFrame{cameraId,rawFields,panDeg,tiltDeg,rollDeg,xMm,yMm,zMm,zoomRaw,focusRaw,spare,checksum}; StreamStats{key,window,pps,interarrivalStdMs?,estimatedGaps?,captureDrops?,appDrops,lastSeen,valid,invalid}; Finding{ruleId,severity,certainty,evidenceIds[],observedAt,messageKey,actions[]}; Session{id,start,end,mode,profileSnapshot,appVersion,capturePoints[],files[],counters,limitations}.
- Commands typed request/response/result: list_interfaces, list_routes, profile_list/save/delete/import/export, capture_start/stop/status, set_display_filter (UI-only where possible), get_packet, stream_list, scan_start/cancel, session_start/stop/list/replay/export, report_export, settings_get/set; generator_start/stop/status only R2. Events `packet_batch`, `stream_update`, `capture_status`, `finding`, `interface_change`, `session_status`; batch 10–20Hz rather than each packet UI update. Explicit session IDs to avoid stale cross-session event. Error codes PERMISSION_DENIED, IFACE_GONE, BIND_FAILED, INVALID_CONFIG, FILTER_INVALID, CAPTURE_UNAVAILABLE, STORAGE_FULL, UNSUPPORTED, CANCELLED.
- IPC allowlist minimal; no arbitrary shell/file read from UI; CSP local bundled assets, validate paths and imports, no remote JS or eval, no secrets/logs telemetry. OS capture permissions: no root GUI; macOS BPF read access via documented approved mechanism (e.g. trusted ChmodBPF installation if policy permits). No broad chmod or sudo unattended. Windows driver detection and official install guidance, Npcap license review prior to commercial packaging.

## 6. 화면 디자인 — 기존 승인 시안 유지
`design/OLKIV_TRACE_Studio.html`, `design/OLKIV_TRACE_Preview.png`, `design/OLKIV_TRACE_Network.png`, `design/TRACE_UI_HANDOFF.md`를 시각적 기준으로 사용. 기존 HTML은 mock이며 Tauri UI 구현 시 데이터 소스 교체. 디자인 규칙과 기술 명세 충돌 시 증거/안전/실데이터 기준 우선.
- 1440×900 기준, 1280×800 최소 검수. 상단 title 48, toolbar 46, 좌측 206, 우측 318, 하단 28px 기준. Resize 가능한 패널, 저장된 레이아웃 복구, Inspector collapse, keyboard focus, 메뉴 접근, 색상 외 상태 label. Primary controls 잘리지 않아야 함.
- Graphite #111418, Panel #171B20, Elevated #1C2127, Border #2A3037, Text #E5E9ED, Muted #8B98A5, Signal mint #72E5BE, Warning #F1BD73, Error #EF8D8D. 시스템 UI 12–13px, 고정폭 IP/telemetry, radius 4–6. SaaS hero, 큰 둥근 KPI 카드, 과한 gradient/그림자 금지. 영어 기본, 한국어 locale resource, 날짜 ISO/locale 명확화.
- Capture 중심: toolbar에서 mode/NIC/start-stop/record/filter; 중앙 metric strip/graph/packet table; 우측 inspector 선택 패킷과 raw hex offset highlight; 아래 status/drops/event log. UI pause와 capture stop 구분, 화면 pause에서도 원본 기록 계속(기록 중이라면). 필터는 packet 수집을 몰래 멈추지 않음. 무효 패킷에서 decoded pose 정상 표시 금지.
- Network 화면은 live observed flow와 user-defined topology 구분. Session/Report/Settings 일관된 shell. 빈 상태, 권한 거부, NIC 제거, stale, unknown, malformed, disk full, demo/replay를 각각 캡처 화면에 표시. Demo 모드 항상 표시, 실제 데이터와 섞지 않음.
- 스크린샷 검수 1440×900, 1280×800, macOS Retina scaling. 픽셀 복제에만 집착하지 말고 데이터 밀도/정렬/작동성 우선. 변경 이유를 design review log에 기록.

## 7. 진단 엔진
| Rule | 관측 조건 | 출력 및 다음 검사 |
|---|---|---|
| D01 | NIC 없음 / 권한 부족 | 연결/권한 상태를 분리, 장치/드라이버 확인 |
| D02 | target이 선택 NIC에 on-link 아님 | route/subnet 확인; routed 구성일 수 있으므로 단정 금지 |
| D03 | 동일 IP에 복수 MAC 관측 | 충돌 의심; failover/가상 MAC 가능, 시간/ARP 근거 |
| D04 | ICMP 미응답 | 미확인; ARP 및 승인된 서비스 검사 안내 |
| D05 | UDP 미관측 | 관측 위치/필터/목적지/송출 설정 점검 |
| D06 | D1 길이/header/checksum 오류 | malformed 후보, 원본 bytes 및 사유 표시 |
| D07 | valid D1, 앱 미반응 | 앱 포트/ID/방화벽/좌표 설정 및 receiver-side 관측 안내 |
| D08 | expected rate 대비 큰 gap | 불안정 추정; capture drops/CPU/송신 rate 검증 |
| D09 | motion test에서 pose 변화 없음 | 정지/좌표 고정/트래킹 데이터 소스 검사 |
| D10 | 복수 sender 동일 camera ID | 특정 receiver에서 충돌 가능; endpoint 구분 |
| D11 | Zoom 변화, focus 변화 없음 | 사용자 focus test 중에만 경고; raw 값 및 렌즈 연결 확인 |
| D12 | OS capture drops 증가 | 계측 제한; 네트워크 손실과 구분, filter/buffer/부하 점검 |

- 보고서: 관측 사실 / 해석 / 다음 단계 / 확인되지 않은 사항 분리. severity와 certainty 독립. 앱 자체 결론으로 제조사 결함이나 물리적 안전성 판정 금지.
- 제조사 프로파일은 사용자가 추가 수정하는 JSON template. 초기 G-KA XR Box, SEEDER, Disguise, Unreal 이름만 제공, IP/port 비워둠. Unreal 기본 포트는 참고 preset일 뿐 자동 적용 금지. 제조사 전용 포트/명령은 공식 자료 및 승인 없으면 구현하지 않음.

## 8. 기록, 재생, 성능, 프라이버시
- Raw pcap/pcapng는 실제 link type, timestamp, original/captured length, NIC 정보 보존. pcapng 다중 인터페이스 ID 정확성 검증. UDP socket-only 세션은 별도 JSONL/binary payload 형식. Replay 절대 wire 송신하지 않음. 재생 속도 0.25/0.5/1/2x 및 seek(가능한 범위), pause. 메타 schema migration, 원본 read-only.
- 기본 메모리 목표 10,000 row ring + 제한된 payload bytes, stream window 60s, 이벤트 batch 10Hz, 기록 기본 OFF, session disk cap 1GB 기본(사용자 수정). 이 수치는 개발 목표. Disk full/queue saturation 시 visible warning 및 데이터 손실 집계, 자동 무제한 저장 금지. 고객 자료는 명시적 저장 및 마스킹된 JSON/CSV/HTML export 가능. raw pcap에는 고객 IP 및 payload가 포함될 수 있어 export 경고. 보관 기간 기본 7일 제안; 자동 삭제는 명시적 opt-in. DB/파일 로컬 경로에 저장.
- 목표 부하: 독립 D1 stream 10개 × 60pps, 30분 soak에서 crash/hang 없음, 앱 자체 drop 0 목표(측정치 보고), UI 95% frame/IPC latency 측정 기준 문서화, packet→UI p95 250ms 이하 목표, 30분 후 지속적 메모리 증가 없는지 확인. 비관련 대량 트래픽에서는 제한 및 capture drops 정직하게 표시. 테스트 환경/CPU/RAM/NIC/OS 명기.
- 3D mapping: source Z-up, zero pan/tilt 시 +Y 방향, 회전 부호 Vinten Appendix B 기준을 검증. renderer 좌표계와 raw를 명시적으로 분리. basis transform, order, quaternion 기준과 ±90/180°/known translation fixture 작성. lens calibration 없으면 FOV는 illustrative 표시; 로봇 joint state/실제 충돌/안전 영역 추정 금지.
- Generator R2: loopback default, explicit allow-listed isolated test target, 사용자 승인, source bind 및 route 확인, rate cap 기본 120pps, timeout 기본 60초, always-visible stop, shutdown/socket error 즉시 중지. live production ID collision 경고, multicast/broadcast 송신은 별도 opt-in 및 테스트, 로봇 제어망 송신 금지. D1 only, D0 또는 제조사 제어/안전 명령 미지원. `send_to` 성공은 로컬 송신 큐 성공일 뿐 수신 보장 아님.
- Serial R2: 사용자가 장비 매뉴얼에 맞게 설정, 기본 수신 전용. RS-422/RS-232는 전기 규격이 다름, 핀아웃/종단/접지/절연을 임의 단정하지 않음. USB serial adapter와 제조사 cable 별도. D1 header 탐색, 29 bytes+checksum, malformed에서 한 바이트씩 resync, bounded buffer; 쓰기/제어 금지. 실제 하드웨어 검증 전 지원 확정 금지.

## 9. 검증 및 배포
`docs/ACCEPTANCE_TESTS.md`를 단일 검수표로 사용. CI에서 formatter/lint/typecheck/build/unit/integration/UI tests, fixtures 및 screenshot artifacts. R1 Mac native build + 설치/권한/실제 NIC 검증 필수. Windows CI build ≠ Windows 하드웨어 검증. Mac signing/notarization, Windows code signing은 자격증명 및 비용 승인 필요; 없는 경우 unsigned development artifact로만 명시. 라이선스 목록과 설치 문서 포함. 버그/제약사항 및 재현 절차를 release notes에 기재. 테스트를 우회하거나 실패를 숨기지 않는다.

## 10. 외부 참고자료
- Free-D Vinten Installation Manual Appendix A/B: https://manualmachine.com/vintenradamec/freed/1773651-user-manual/ (제조사 문서의 미러)
- D1 layout: https://www.manualsdir.com/manuals/641433/vinten-radamec-free-d.html?page=30
- Vizrt Free-D checksum 설명: https://documentation.vizrt.com/viz-virtual-studio-admin-guide/1.8/Description_of_the_FreeD_Protocol.html
- 독립 fixture 후보: https://docs.ptzoptics.com/docs/cameras/move-4k/firmware/changelog/
- Tauri 2 prerequisites: https://v2.tauri.app/start/prerequisites/
- Npcap guide / OEM: https://npcap.com/guide/ / https://npcap.com/oem/
- macOS libpcap/BPF: https://github.com/the-tcpdump-group/libpcap/blob/master/doc/README.macos
- Ralph Loop official: https://github.com/anthropics/claude-plugins-official/tree/main/plugins/ralph-loop
- 사용자 기존 참고 가이드(Antigravity 중심): https://github.com/GDGCampusKorea/Devfest_AFK_Antigravity_Ralph_Guide

사양 문서와 공식 Ralph 명령은 작성 시 확인. 프로젝트 코드 및 장비별 실측 자료는 제공되지 않았으므로 실제 포트/동작/호환성/성능은 검증 전 가정하지 않는다.
