#!/usr/bin/env bash
# Ralph Loop runner for Claude Code — OLKIV TRACE Field Kit
# Adapted from GDGCampusKorea/Devfest_AFK_Antigravity_Ralph_Guide (agy -> claude -p).
#
# Each iteration is a FRESH `claude -p` session: it re-reads PRD.md + progress.md, does ONE
# task, verifies it, marks it, and commits.
#
# Differences from the original:
#   - No --dangerously-skip-permissions (MASTER_PROMPT.md section 6). Uses auto mode plus the
#     deny list in ralph/claude-settings.json. Anything that would prompt is denied and logged.
#   - Blocked tasks become "- [!]" so independent tasks continue. "[!]" is never success.
#   - Leftover changes are saved as a "wip:" commit instead of halting the unattended run.
#   - Contract files (spec, acceptance, design, runner) may not change during the loop.
set -uo pipefail
REPO="$(cd "$(dirname "$0")" && pwd)"
cd "$REPO" || exit 1

if [ "$(uname)" = "Darwin" ] && [ -z "${RALPH_CAFFEINATED:-}" ] && command -v caffeinate >/dev/null; then
  RALPH_CAFFEINATED=1 exec caffeinate -i -s bash "$0" "$@"
fi

PRD="PRD.md"
PROGRESS="progress.md"
MODEL="${RALPH_MODEL:-}"                    # empty = account/settings default
MAX_ITERS="${RALPH_MAX_ITERS:-30}"
MAX_STALLS="${RALPH_MAX_STALLS:-3}"
MINUTES="${RALPH_MINUTES:-0}"               # 0 = no overall budget
ITER_TIMEOUT_MIN="${RALPH_ITER_TIMEOUT:-60}"
LIMIT_WAITS="${RALPH_LIMIT_WAITS:-24}"      # 15-minute waits allowed on usage limits
CONTRACT="MASTER_PROMPT.md OLKIV_TRACE_Task_16_Addendum.md OLKIV_TRACE_v0.2_Addendum.md CLAUDE.md docs/FIELD_ACCEPTANCE.md docs/reference design ralph.sh preflight.sh ralph"

LOCK_DIR="$REPO/.ralph.lock"
if ! mkdir "$LOCK_DIR" 2>/dev/null; then
  echo "🛑 이미 실행 중입니다 (.ralph.lock). 실행 중인 루프가 없다면 'rmdir .ralph.lock' 후 다시 시도하세요."
  exit 1
fi
CHILD=""
cleanup() {
  [ -n "$CHILD" ] && kill "$CHILD" 2>/dev/null
  rmdir "$LOCK_DIR" 2>/dev/null
}
trap cleanup EXIT
trap 'exit 130' INT TERM HUP

mkdir -p logs
RUN="$(date +%Y%m%d-%H%M%S)"
LOG="logs/ralph-$RUN.log"
say() { echo "$*" | tee -a "$LOG"; }

for c in claude git jq; do command -v "$c" >/dev/null || { say "🛑 $c 가 없습니다."; exit 1; }; done
is_clean()   { [ -z "$(git status --porcelain)" ]; }
count()      { grep -cE "$1" "$PRD" || true; }
open_tasks() { count '^- \[ \] '; }
done_tasks() { count '^- \[[xX]\] '; }
blocked()    { count '^- \[!\] '; }
all_tasks()  { count '^- \[[ xX!]\] '; }
criteria()   { grep -E '\*\*Done when:\*\*' "$PRD" | shasum | cut -d' ' -f1; }

[ "$(all_tasks)" -gt 0 ] || { say "🛑 $PRD 에 태스크가 없습니다."; exit 1; }
is_clean || { say "🛑 커밋되지 않은 변경이 있습니다. 커밋한 뒤 실행하세요."; git status -s; exit 1; }

BASE="$(git rev-parse HEAD)"
TOTAL="$(all_tasks)"
CRITERIA="$(criteria)"

finish() {
  say "── 결과: 완료 $(done_tasks) / 차단 $(blocked) / 남음 $(open_tasks) / 전체 $TOTAL"
  if [ "$(open_tasks)" -eq 0 ] && [ "$(blocked)" -eq 0 ]; then
    say "✅ 모든 태스크 완료. CANDIDATE 여부는 $PROGRESS 의 C17~C23 증거로 판단하세요. H01~H08 은 사람이 검증합니다."
    exit 0
  fi
  say "⚠️  부분 완료입니다. $PROGRESS 와 BLOCKED_REPORT.md 를 확인하세요."
  exit 2
}

PROMPT="You are running ONE iteration of a Ralph Loop in: $REPO
Read CLAUDE.md, MASTER_PROMPT.md, docs/FIELD_ACCEPTANCE.md, PRD.md and progress.md, then check git log and git status.
Follow the 'Agent Operating Rules' section of PRD.md exactly. Complete one task, then stop.
Nobody is watching: do not ask questions. A denied tool call is a limit, not an obstacle to work around."

args=(-p "$PROMPT" --permission-mode auto --permission-prompts none
      --settings ralph/claude-settings.json --strict-mcp-config
      --output-format stream-json --verbose)
[ -n "$MODEL" ] && args+=(--model "$MODEL")

deadline=0
[ "$MINUTES" -gt 0 ] && deadline=$(( $(date +%s) + MINUTES * 60 ))
say "▶ tasks=$TOTAL max_iters=$MAX_ITERS minutes=$MINUTES model=${MODEL:-default} log=$LOG"

stalls=0; waits=0; i=1
while [ "$i" -le "$MAX_ITERS" ]; do
  [ "$(open_tasks)" -eq 0 ] && finish
  if [ -e .ralph.stop ]; then rm -f .ralph.stop; say "⏸ 중지 요청(.ralph.stop)에 따라 태스크 사이에서 멈춥니다."; finish; fi

  limit=$(( ITER_TIMEOUT_MIN * 60 ))
  if [ "$deadline" -gt 0 ]; then
    left=$(( deadline - $(date +%s) ))
    [ "$left" -lt 180 ] && { say "⏰ 시간 예산을 다 썼습니다."; finish; }
    [ "$left" -lt "$limit" ] && limit=$left
  fi

  task="$(grep -m1 -E '^- \[ \] ' "$PRD" | cut -c7-100)"
  say "───── iteration $i/$MAX_ITERS $(date +%H:%M) | $task"
  before="$(( $(done_tasks) + $(blocked) ))"
  OUT="logs/iter-$RUN-$(printf %02d "$i").jsonl"

  # Start clean: this runner may itself have been launched from a Claude Code session.
  env -u CLAUDECODE -u CLAUDE_CODE_ENTRYPOINT -u CLAUDE_CODE_SESSION_ID -u CLAUDE_CODE_CHILD_SESSION \
      -u CLAUDE_CODE_MESSAGING_SOCKET -u CLAUDE_CODE_MESSAGING_TOKEN -u CLAUDE_CODE_BRIDGE_SESSION_ID \
      claude "${args[@]}" >"$OUT" 2>"$OUT.err" </dev/null &
  CHILD=$!
  start=$(date +%s); timed_out=0
  while kill -0 "$CHILD" 2>/dev/null; do
    if [ $(( $(date +%s) - start )) -ge "$limit" ]; then
      timed_out=1
      kill "$CHILD" 2>/dev/null; sleep 10; kill -9 "$CHILD" 2>/dev/null
      break
    fi
    sleep 5
  done
  wait "$CHILD"; rc=$?; CHILD=""

  result="$(jq -cR 'fromjson? | select(.type == "result")' "$OUT" | tail -1)"
  text="$(printf '%s' "$result" | jq -r '.result // empty' 2>/dev/null)"
  is_error="$(printf '%s' "$result" | jq -r '.is_error // false' 2>/dev/null)"
  printf '%s\n' "$text" | tail -25 >>"$LOG"
  printf '%s' "$result" | jq -r '"   turns=\(.num_turns // "?") denied=\(.permission_denials | length)"' 2>/dev/null | tee -a "$LOG"

  if { [ "$rc" -ne 0 ] || [ "$is_error" = "true" ]; } &&
     printf '%s\n%s' "$text" "$(tail -5 "$OUT.err")" | grep -qiE 'usage limit|rate limit|limit reached|hit your .*limit|overloaded'; then
    waits=$((waits + 1))
    [ "$waits" -gt "$LIMIT_WAITS" ] && { say "🛑 사용량 한도가 풀리지 않아 중단합니다."; finish; }
    say "⏳ 사용량 한도 또는 과부하. 15분 뒤 같은 태스크를 다시 시도합니다 ($waits/$LIMIT_WAITS)."
    is_clean || { git add -A && git commit -qm "wip: interrupted by usage limit"; }
    sleep 900
    continue
  fi

  if ! is_clean; then
    git add -A && git commit -qm "wip: leftover changes from iteration $i"
    say "💾 남은 변경을 wip 커밋으로 보존했습니다."
  fi

  # shellcheck disable=SC2086
  if ! git diff --quiet "$BASE" HEAD -- $CONTRACT; then
    say "🛑 계약 파일이 루프 중에 변경되어 중단합니다:"
    # shellcheck disable=SC2086
    git diff --stat "$BASE" HEAD -- $CONTRACT | tee -a "$LOG"
    exit 1
  fi
  if [ "$(all_tasks)" -ne "$TOTAL" ] || [ "$(criteria)" != "$CRITERIA" ]; then
    say "🛑 PRD 태스크 수 또는 Done when 기준이 변경되어 중단합니다."
    exit 1
  fi

  after="$(( $(done_tasks) + $(blocked) ))"
  if [ "$after" -gt "$before" ]; then
    say "✔ 완료 $(done_tasks) / 차단 $(blocked) / 전체 $TOTAL  ($(git log -1 --format='%h %s'))"
    stalls=0
  else
    stalls=$((stalls + 1))
    why="태스크 미완료"
    [ "$rc" -ne 0 ] && why="claude rc=$rc"
    [ "$timed_out" -eq 1 ] && why="타임아웃"
    say "⚠ 진전 없음: $why. 정체 $stalls/$MAX_STALLS"
    [ "$stalls" -ge "$MAX_STALLS" ] && { say "🛑 연속 정체로 중단합니다."; finish; }
    sleep 20
  fi
  i=$((i + 1))
done
say "⚠️  최대 반복 $MAX_ITERS 회에 도달했습니다."
finish
