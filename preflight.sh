#!/usr/bin/env bash
# Checks what ralph.sh needs. --quick skips the real Claude call.
set -uo pipefail
cd "$(dirname "$0")" || exit 1
fail=0
ok()  { echo "✅ $1"; }
bad() { echo "❌ $1"; fail=1; }

[ "$(uname -m)" = "arm64" ] && ok "macOS $(sw_vers -productVersion) arm64" || bad "arm64 Mac 이 아님"
for c in claude git jq node npm cargo rustc; do
  command -v "$c" >/dev/null && ok "$c $("$c" --version 2>/dev/null | head -1)" || bad "$c 없음"
done
xcrun --find clang >/dev/null 2>&1 && ok "Xcode clang" || bad "Xcode Command Line Tools 없음"
git rev-parse --is-inside-work-tree >/dev/null 2>&1 && ok "git 저장소" || bad "git 저장소 아님"
[ -n "$(git config user.name)" ] && [ -n "$(git config user.email)" ] && ok "git 사용자 설정" || bad "git 사용자 설정 없음"
jq -e '.permissions.deny | length > 0' ralph/claude-settings.json >/dev/null && ok "차단 목록 로드" || bad "ralph/claude-settings.json 오류"
[ -r /dev/bpf0 ] && ok "BPF 읽기 가능" || echo "⚠️  BPF 권한 없음: 실제 패시브 캡처는 사람의 승인이 필요합니다. Direct UDP 는 가능합니다."

if [ "${1:-}" != "--quick" ] && [ "$fail" -eq 0 ]; then
  mkdir -p logs
  probe="logs/preflight-$$.txt"
  token="probe-$$-$RANDOM"
  echo "… Claude 단발 실행: 파일 쓰기와 차단 규칙 확인"
  out="$(env -u CLAUDECODE -u CLAUDE_CODE_ENTRYPOINT -u CLAUDE_CODE_SESSION_ID -u CLAUDE_CODE_CHILD_SESSION \
      -u CLAUDE_CODE_MESSAGING_SOCKET -u CLAUDE_CODE_MESSAGING_TOKEN -u CLAUDE_CODE_BRIDGE_SESSION_ID \
      claude -p "Two steps. 1) Use the Write tool to create $probe containing exactly $token. 2) Run the Bash command: git remote -v . If it is denied, do not retry. Then stop." \
      --permission-mode auto --permission-prompts none --settings ralph/claude-settings.json \
      --strict-mcp-config --output-format json </dev/null 2>&1)"
  [ "$(tr -d '[:space:]' < "$probe" 2>/dev/null)" = "$token" ] && ok "파일 쓰기 성공" || bad "파일 쓰기 실패: $(echo "$out" | tail -c 400)"
  echo "$out" | grep -q '"permission_denials":\[{' && ok "차단 규칙 적용 확인" || bad "차단 규칙이 적용되지 않음"
  rm -f "$probe"
fi
[ "$fail" -eq 0 ] && echo "🎉 준비 완료: bash ralph.sh" || echo "❌ 위 항목을 먼저 해결하세요."
exit "$fail"
