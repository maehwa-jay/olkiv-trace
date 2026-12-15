# OLKIV TRACE — UI implementation contract

Use `OLKIV_TRACE_Studio.html` and `OLKIV_TRACE_Preview.png` as the visual reference for the Tauri desktop application. The HTML is an interactive design prototype only, not a capture engine.

## Design system
- Desktop first; 1440×900 reference, test 1280×800, allow resizable side panels in production. Main workspace must use available vertical space.
- Canvas #111418, panels #171B20, elevated surfaces #1C2127, borders #2A3037, main text #E5E9ED, muted text #8B98A5, healthy #72E5BE, warning #F1BD73, failure #EF8D8D, secondary series #8EB8FF.
- SF system font for UI, SF Mono or equivalent for IP, packet data and measurements. Default UI 12–13px, title 23px, numeric telemetry 26px. Tight spacing, 4–6px radii, no decorative cards, glassmorphism, marketing headlines, or unnecessary gradients. Accent is reserved for selection, live status and primary action.
- Top title bar 48px; capture toolbar 46px; left navigation default 206px; right inspector default 318px; bottom status 28px. Make panels resizable, persist widths, support keyboard navigation and accessible focus/contrast.
- Initial language English for field engineering terminology; implement Korean localization via resource files rather than hardcoded strings.

## Functional design
- Capture toolbar: interface selection, capture start/stop, display pause/resume (distinguish from stopping capture), explicit recording, export. Separate actual device link status from capture status.
- Capture workspace: stream count, measured rate, interarrival jitter, checksum failures; rate history; virtualized packet table; filter by IP/port/type/camera ID; selectable packet; stable inspector with decoded values and raw bytes. Pause display without losing recording; show buffer and dropped-capture counts. Never render simulated values as measured.
- Inspector: transport endpoints, D1 validation, XYZ/PTR, zoom/focus raw, payload, findings and evidence. Non-Free-D packets must not display a valid Free-D transform or checksum.
- Network map: show evidence source and timestamp; distinguish observed packet destination, endpoint network receipt and application consumption. A passive capture is not a physical topology discovery. Unknown must not be rendered as failed or connected.
- Tracking pose: real Three.js scene in production with explicit coordinate convention, raw/converted transforms, camera frustum, orbit/pan/zoom and freeze. Prototype SVG is illustrative only.
- Test generator: no transmission by default. Require explicit destination, interface, camera ID, rate and opt-in start; stop control always available. Synthetic traffic must be isolated from live production/robot control systems.
- Sessions: local bounded recording, PCAP/PCAPNG plus metadata, export/replay. No external network required. Demo prototype only exports JSON in memory.
- Settings: expected rate per stream, retention, localization, theme, capture permissions, clear diagnostic status. Do not elevate the entire application or silently install capture drivers.

## Ralph Loop acceptance gates
1. Implement shell and design tokens; compare 1440×900 and 1280×800 screenshots to reference. No clipped primary controls or overlapping panels.
2. Connect typed data contracts; empty, permission-denied, disconnected, stale, malformed, unknown and simulated states each have explicit labels.
3. Replace simulated data with actual verified capture in production mode; keep a clearly labeled demo mode. Do not mark hardware verification passed on mocked tests.
4. Validate packet selection, filter, pause/resume, recording, export, keyboard focus and screen resize via automated UI tests. Ensure inspector values match selected packet, not latest packet.
5. Validate decoder with independent known-good and malformed D1 fixture data; do not treat the prototype generator as the only correctness oracle. Document assumptions and source specification.
6. Capture engine tests must prove bounded queues and truthful drop accounting; hardware validation on Apple Silicon is a separate gate. Windows support remains unverified until tested.
7. At each iteration update progress.md with tests run, screenshots, unresolved defects, and next action. Stop only once acceptance criteria are satisfied or blocked, stating blockers. Never claim real device integration from simulated UI alone.
