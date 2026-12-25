#!/usr/bin/env bash
# Real Rust mover and receiving Pi, offline provider, two fake Core panes and disposable homes.
set -euo pipefail
cd "$(dirname "$0")/.."
export FIXTURE=$(mktemp -d)
trap 'rc=$?; if [ "$rc" != 0 ] && test -e "$FIXTURE/receiver.log"; then tail -25 "$FIXTURE/receiver.log"; fi; rm -rf -- "$FIXTURE"' EXIT
export HOME="$FIXTURE/source" SOURCE="$FIXTURE/source/app" HC_TERMINAL_ID=t2
export PI_FABRIC_ROOT=$(realpath "${PI_FABRIC_ROOT:-../pi-fabric}") RECEIVER="$PWD/tests/receiver.mjs"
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
printf 'A-only marker\n' > "$FIXTURE/A.jsonl"
jq -nc --arg cwd "$SOURCE" '{type:"session",version:3,id:"B",cwd:$cwd,timestamp:"2026-01-01T00:00:00Z"}' > "$FIXTURE/B.jsonl"
printf '%s\n' '{"type":"message","id":"a1","parentId":null,"message":{"role":"user","content":"B-only marker","timestamp":1}}' >> "$FIXTURE/B.jsonl"
printf '%s' '{"type":"message","id":"a2","parentId":"a1","message":{"role":"user","timestamp":2,"content":"completed before ' >> "$FIXTURE/B.jsonl"
bin=${CONNECTOID_BIN:-target/debug/connectoid}
"$bin" move B "$SOURCE" "$FIXTURE/B.jsonl" fixture "$FIXTURE/vps/work" --confirm
test "$("$bin" progress B)" = '"destination_ready"'
test "$(cat "$FIXTURE/vps/delivered")" = B
test "$(cat "$FIXTURE/vps/work/edit")" = 'existing VPS edit'
test "$(cat "$FIXTURE/A.jsonl")" = 'A-only marker'
test -z "$(find "$FIXTURE/vps" -name 'A.jsonl')"
cmp "$SOURCE/edit" "$(cat "$FIXTURE/cwd")/edit"
echo 'B resumed in receiving Pi; Fabric delivered the edit; A and existing VPS edit preserved (simulated Core).'
