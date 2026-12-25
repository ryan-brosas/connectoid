#!/usr/bin/env bash
# Real Rust mover and receiving Pi, offline provider, two fake Core panes and disposable homes.
set -euo pipefail
cd "$(dirname "$0")/.."
export MODE=${1:-ok}
export FIXTURE PI_FABRIC_ROOT CONNECTOID_BIN
FIXTURE=$(mktemp -d)
cleanup() {
  if [ "$?" != 0 ]; then
    for file in probe.log receiver.log submitted; do
      if [ -f "$FIXTURE/$file" ]; then tail -20 "$FIXTURE/$file"; fi
    done
    find "$FIXTURE/vps/work" -name probe.json -exec jq '{toolPath,entry:.runtime.entry.path,lazy:.runtime.lazyRuntime.path}' {} \;
    for dir in "$FIXTURE"/vps/work/connectoid.*/project; do
      if [ -d "$dir" ]; then diff -qr --no-dereference "$SOURCE" "$dir" || true; fi
    done
  fi
  rm -rf -- "$FIXTURE"
}
trap cleanup EXIT
export HOME="$FIXTURE/source" SOURCE="$FIXTURE/source/app" HC_TERMINAL_ID=t2
PI_FABRIC_ROOT=$(realpath "${PI_FABRIC_ROOT:-../pi-fabric}")
export RECEIVER="$PWD/tests/receiver.mjs"
export PI_CODING_AGENT_DIR="$HOME/.pi/agent"
mkdir -p "$SOURCE" "$FIXTURE/vps/work" "$FIXTURE/bin"
install -m 700 tests/fixtures/hc "$FIXTURE/bin/hc"
export PI_TEST_CLI="$PWD/node_modules/.bin/pi"
cat > "$FIXTURE/bin/pi" <<'PI'
#!/bin/sh
set -eu
if [ "$1" = --version ]; then
  if [ "$MODE" = pi-mismatch ] && [ "$HOME" = "$FIXTURE/vps" ]; then touch "$FIXTURE/injected"; echo 1.10.0; else echo 1.11.0; fi
  exit
fi
if [ -n "${STALE_RUNTIME:-}" ]; then
  set -- "$1" "$2" "$3" "$4" "$5" "$6" -e "$FIXTURE/stale.ts" "$7" "$8"
fi
exec bun --no-env-file "$PI_TEST_CLI" "$@" >"$FIXTURE/probe.rpc" 2>"$FIXTURE/probe.log"
PI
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
# Never let the simulated remote use the source package for its own inspection.
base="$FIXTURE/vps/fabric"
mkdir "$base"
cp -r "$PI_FABRIC_ROOT/dist" "$PI_FABRIC_ROOT/skillsets" "$PI_FABRIC_ROOT/package.json" "$base/"
if [[ $MODE == pair || $MODE == ok ]]; then
  mkdir -p "$FIXTURE/vps/.pi/agent"
  jq -n --arg base "$base" '{packages:[$base]}' > "$FIXTURE/vps/.pi/agent/settings.json"
fi
ln -s "$PI_FABRIC_ROOT/node_modules" "$base/node_modules"
case "$MODE" in
  pair|interrupted|missing|failed-load|pi-mismatch|rebound|changed-build|disconnected|cancel-update)
    chunk=$(grep -m1 -o 'chunks/chunk-[A-Za-z0-9_-]*\.js' "$base/dist/extension.js")
    printf '\n// same version, older imported chunk\n' >> "$base/dist/$chunk"
    cmp "$base/dist/extension.js" "$PI_FABRIC_ROOT/dist/extension.js"
    cmp "$base/package.json" "$PI_FABRIC_ROOT/package.json" ;;
esac
cp -r "$base" "$FIXTURE/second"
check_previous() {
  diff -qr --no-dereference "$base" "$FIXTURE/second"
  test ! -e "$FIXTURE/second/.connectoid-fabric-$build"
}
if [ "$MODE" = stale ]; then
  cat > "$FIXTURE/stale.ts" <<'TS'
import {copyFileSync,writeFileSync} from 'node:fs';
export default function stale(pi) {
  pi.on('session_start',async()=>{
    const old = await new Promise(reply=>pi.events.emit('pi-fabric:program:run:v1',{code:`return (await fabric.tools.call({ref:'prewalk.status',args:{}})).runtime`,reply}));
    if (!old.ok) throw Error('no old runtime');
    copyFileSync(process.env.FIXTURE+'/updated',process.env.STALE_RUNTIME);
    writeFileSync(process.env.FIXTURE+'/injected',old.value.lazyRuntime.loadedSha256);
  });
}
TS
fi
"$bin" status B "$SOURCE" > "$FIXTURE/status"
start=$(date +%s%N)
"$bin" check fixture > "$FIXTURE/check"
check_ms=$(( ($(date +%s%N) - start) / 1000000 ))
build=$(jq -er '.build' "$FIXTURE/check")
test ! -e "$FIXTURE/updates"
test ! -e "$FIXTURE/probes"
check_previous
case "$MODE" in
  disconnected) jq -e '.state=="disconnected" and .machine_id==null' "$FIXTURE/check" >/dev/null; exit 0 ;;
  pi-mismatch) jq -e '.state=="pi_mismatch"' "$FIXTURE/check" >/dev/null ;;
  pair) jq -e '.state=="update_needed"' "$FIXTURE/check" >/dev/null ;;
  ok|stale) jq -e '.state=="disk_match"' "$FIXTURE/check" >/dev/null ;;
  rebound) touch "$FIXTURE/rebound" ;;
  changed-build) build=wrong-build ;;
esac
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
    test ! -e "$FIXTURE/updates"
    echo 'Pi reload cancelled the waiting Rust mover'
    exit 0
  fi
else
  cat "$FIXTURE/partial" >> "$FIXTURE/B.jsonl"
  rc=0
  "$bin" move B "$SOURCE" "$FIXTURE/B.jsonl" fixture "$FIXTURE/vps/work" --confirm fake1 "$build" || rc=$?
  case "$MODE" in
    ok|retry|late) test "$rc" = 0 ;;
    *)
      test "$rc" != 0
      phase=$("$bin" progress B | jq -r .)
      case "$MODE" in
        cancel|cancel-copy|cancel-update) test "$phase" = cancelled ;;
        refuse-close) test "$phase" = close_unconfirmed ;;
        wrong) test "$phase" = refused ;;
        blocked|symlink|stale|replaced|full|interrupted|missing|failed-load|pi-mismatch|rebound) test -e "$FIXTURE/injected"; test "$phase" = refused ;;
        changed-build) test "$phase" = refused ;;
        ambiguous) test "$phase" = recovery_needed; test -e "$FIXTURE/closed"; test "$(wc -l < "$FIXTURE/launches")" = 1 ;;
        failed-resume) test "$phase" = recovered; test -e "$FIXTURE/closed"; test "$(cat "$HOME/delivered")" = B; test "$(wc -l < "$FIXTURE/launches")" = 2 ;;
        *) exit 2 ;;
      esac
      if [[ $MODE != ambiguous && $MODE != failed-resume ]]; then
        test ! -e "$FIXTURE/closed" && test ! -e "$FIXTURE/launches" || exit 1
      fi
      check_previous
      test ! -e "$FIXTURE/vps/.connectoid-fabric-$build"
      case "$MODE" in
        stale)
          proof=$(find "$FIXTURE/vps/work" -name probe.json)
          jq -e --arg old "$(cat "$FIXTURE/injected")" '.read and .runtime.lazyRuntime.stale and .runtime.lazyRuntime.loadedSha256==$old and .runtime.lazyRuntime.diskSha256!=$old' "$proof" >/dev/null ;;
        pi-mismatch|changed-build|rebound) test ! -e "$FIXTURE/updates" ;;
        interrupted|missing|failed-load|cancel-update)
          test "$(wc -l < "$FIXTURE/updates")" = 1
          if [ "$MODE" = interrupted ]; then test ! -e "$FIXTURE/probes"; else test -s "$FIXTURE/probes"; fi
          # Continue from the still-local conversation without modifying the fixture's source transcript.
          cp "$FIXTURE/B.jsonl" "$FIXTURE/continue.jsonl"
          (cd "$SOURCE"; bun "$RECEIVER" --session "$FIXTURE/continue.jsonl" -e "$PI_FABRIC_ROOT/dist/extension-bootstrap.js")
          test "$(cat "$HOME/delivered")" = B
          # The unmodified package can still execute a real read in a fresh Pi.
          prior="$FIXTURE/prior"
          mkdir "$prior"; cp pi/receipt.ts "$prior/"
          (cd "$prior"; HOME="$FIXTURE/vps" PI_CODING_AGENT_DIR="$FIXTURE/vps/.pi/agent" CONNECTOID_WORKSPACE="$prior" CONNECTOID_PROBE=1 \
            timeout 35s pi --offline --mode rpc --no-session -e "$base/dist/extension-bootstrap.js" -e "$prior/receipt.ts" </dev/null >/dev/null)
          jq -e --arg path "$base/dist/extension-bootstrap.js" '.read and .toolPath==$path and .runtime.entry.stale==false' "$prior/probe.json" >/dev/null
          check_previous ;;
      esac
      if [ ! -e "$FIXTURE/closed" ]; then
        grep -q 'B-only marker' "$FIXTURE/B.jsonl"
        test "$(cat "$SOURCE/edit")" = uncommitted-B
        "$bin" status B "$SOURCE" | jq -e '.session.id=="B"' >/dev/null
      fi
      printf '%s: %s\n' "$MODE" "$phase"
      exit 0 ;;
  esac
fi
test "$("$bin" progress B)" = '"destination_ready"'
test "$(cat "$FIXTURE/vps/delivered")" = B
check_previous
installed=$base
if [ "$MODE" = pair ]; then
  test "$(wc -l < "$FIXTURE/updates")" = 1
  installed="$FIXTURE/vps/.connectoid-fabric-$build"
  cmp "$installed/dist/$chunk" "$PI_FABRIC_ROOT/dist/$chunk"
  diff -qr "$installed/skillsets" "$PI_FABRIC_ROOT/skillsets"
  "$bin" check fixture | jq -e '.state=="disk_match"' >/dev/null
  test "$(wc -l < "$FIXTURE/updates")" = 1
else
  test ! -e "$FIXTURE/updates"
fi
proof=$(dirname "$(cat "$FIXTURE/cwd")")/started.json
jq -e --arg root "$installed" --arg sha "$(sha256sum < "$PI_FABRIC_ROOT/dist/fabric-runtime-state.js" | cut -d' ' -f1)" '.id=="B" and .read and .runtime.lazyRuntime.path==($root+"/dist/fabric-runtime-state.js") and .runtime.lazyRuntime.loadedSha256==$sha and .runtime.lazyRuntime.stale==false' "$proof" >/dev/null
if [ "${CONNECTOID_TRACE:-}" = resume ]; then cat "$FIXTURE/argv"; fi
if [ "${CONNECTOID_TRACE:-}" = timing ]; then
  setup_ms=$(( ($(cat "$FIXTURE/end") - $(cat "$FIXTURE/start")) / 1000000 ))
  printf '%s check_ms=%d setup_ms=%d\n' "$MODE" "$check_ms" "$setup_ms"
fi
test "$(cat "$FIXTURE/vps/work/edit")" = 'existing VPS edit'
grep -q 'A-only marker' "$FIXTURE/A.jsonl"
! grep -q 'B-only marker' "$FIXTURE/A.jsonl"
test "$(wc -l < "$FIXTURE/launches")" = 1
test "$(find "$FIXTURE/vps" -name 'move_B.jsonl' | wc -l)" = 1
if [ "$MODE" = retry ]; then test "$(find "$FIXTURE/vps" -name project -type d | wc -l)" = 2; fi
test -z "$(find "$FIXTURE/vps" -name 'A.jsonl')"
cmp "$SOURCE/edit" "$(cat "$FIXTURE/cwd")/edit"
echo 'B resumed in receiving Pi; Fabric delivered the edit; A and existing VPS edit preserved (simulated Core).'
