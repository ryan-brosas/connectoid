#!/usr/bin/env bash
# Real Rust mover and receiving Pi, offline provider, two fake Core panes and disposable homes.
set -euo pipefail
cd "$(dirname "$0")/.."
export MODE=${1:-ok}
export FIXTURE PI_FABRIC_ROOT CONNECTOID_BIN
FIXTURE=$(mktemp -d)
trap 'rc=$?; if [ "$rc" != 0 ] && test -e "$FIXTURE/receiver.log"; then tail -25 "$FIXTURE/receiver.log"; fi; rm -rf -- "$FIXTURE"' EXIT
export HOME="$FIXTURE/source" SOURCE="$FIXTURE/source/app" HC_TERMINAL_ID=t2
PI_FABRIC_ROOT=$(realpath "${PI_FABRIC_ROOT:-../pi-fabric}")
export RECEIVER="$PWD/tests/receiver.mjs"
export PI_CODING_AGENT_DIR="$HOME/.pi/agent"
mkdir -p "$SOURCE" "$FIXTURE/vps/work" "$FIXTURE/bin"
install -m 700 tests/fixtures/hc "$FIXTURE/bin/hc"
printf '%s\n' '#!/bin/sh' 'echo 1.11.0' > "$FIXTURE/bin/pi"
chmod 700 "$FIXTURE/bin/pi"
export PATH="$FIXTURE/bin:$PATH"
git -C "$SOURCE" init -qb fixture
printf 'base\n' > "$SOURCE/edit"
git -C "$SOURCE" add edit
printf 'uncommitted-B\n' > "$SOURCE/edit"
printf 'existing VPS edit\n' > "$FIXTURE/vps/work/edit"
jq -nc --arg cwd "$SOURCE" '{type:"session",version:3,id:"A",cwd:$cwd,timestamp:"2026-01-01T00:00:00Z"}' > "$FIXTURE/A.jsonl"
printf '%s\n' '{"type":"message","id":"m1","parentId":null,"message":{"role":"user","content":"A-only marker","timestamp":1}}' >> "$FIXTURE/A.jsonl"
jq -nc --arg cwd "$SOURCE" '{type:"session",version:3,id:"B",cwd:$cwd,timestamp:"2026-01-01T00:00:00Z"}' > "$FIXTURE/B.jsonl"
printf '%s\n' '{"type":"message","id":"a1","parentId":null,"message":{"role":"user","content":"B-only marker","timestamp":1}}' >> "$FIXTURE/B.jsonl"
printf '%s' '{"type":"message","id":"a2","parentId":"a1","message":{"role":"user","timestamp":2,"content":"completed before ' > "$FIXTURE/partial"
CONNECTOID_BIN=$(realpath "${CONNECTOID_BIN:-target/debug/connectoid}")
bin=$CONNECTOID_BIN
if [[ $MODE == pair || $MODE == switch ]]; then
  bun tests/pair.mjs
  if [ "$MODE" = switch ]; then
    for _ in {1..100}; do
      if grep -q '^"cancelled"' "$FIXTURE/submitted"; then break; fi
      sleep 0.03
    done
    grep -q '^"cancelled"' "$FIXTURE/submitted"
    test ! -e "$FIXTURE/closed"
    test ! -e "$FIXTURE/launches"
    echo 'Pi reload cancelled the waiting Rust mover'
    exit 0
  fi
else
  cat "$FIXTURE/partial" >> "$FIXTURE/B.jsonl"
  rc=0
  "$bin" move B "$SOURCE" "$FIXTURE/B.jsonl" fixture "$FIXTURE/vps/work" --confirm || rc=$?
  case "$MODE" in
    ok|retry|late) test "$rc" = 0 ;;
    *)
      test "$rc" != 0
      phase=$("$bin" progress B | jq -r .)
      case "$MODE" in
        cancel|cancel-copy) test "$phase" = cancelled ;;
        refuse-close) test "$phase" = close_unconfirmed ;;
        wrong) test "$phase" = refused ;;
        blocked|symlink|stale|replaced) test -e "$FIXTURE/injected"; test "$phase" = refused ;;
        ambiguous) test "$phase" = recovery_needed; test -e "$FIXTURE/closed"; test "$(wc -l < "$FIXTURE/launches")" = 1 ;;
        failed-resume) test "$phase" = recovered; test -e "$FIXTURE/closed"; test "$(cat "$HOME/delivered")" = B; test "$(wc -l < "$FIXTURE/launches")" = 2 ;;
        *) exit 2 ;;
      esac
      if [[ $MODE != ambiguous && $MODE != failed-resume ]]; then
        test ! -e "$FIXTURE/closed" && test ! -e "$FIXTURE/launches" || exit 1
      fi
      printf '%s: %s\n' "$MODE" "$phase"
      exit 0 ;;
  esac
fi
test "$("$bin" progress B)" = '"destination_ready"'
test "$(cat "$FIXTURE/vps/delivered")" = B
if [ "${CONNECTOID_TRACE:-}" = resume ]; then cat "$FIXTURE/argv"; fi
test "$(cat "$FIXTURE/vps/work/edit")" = 'existing VPS edit'
grep -q 'A-only marker' "$FIXTURE/A.jsonl"
! grep -q 'B-only marker' "$FIXTURE/A.jsonl"
test "$(wc -l < "$FIXTURE/launches")" = 1
test "$(find "$FIXTURE/vps" -name 'move_B.jsonl' | wc -l)" = 1
if [ "$MODE" = retry ]; then test "$(find "$FIXTURE/vps" -name project -type d | wc -l)" = 2; fi
test -z "$(find "$FIXTURE/vps" -name 'A.jsonl')"
cmp "$SOURCE/edit" "$(cat "$FIXTURE/cwd")/edit"
echo 'B resumed in receiving Pi; Fabric delivered the edit; A and existing VPS edit preserved (simulated Core).'
