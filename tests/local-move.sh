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
if [ "$MODE" = ok ] || [ "$MODE" = pair ]; then
  git -c core.fsmonitor=false -C "$CONNECTOID_WORKSPACE" -c core.untrackedCache=true \
    status --porcelain=v2 --branch --no-ahead-behind -z --untracked-files=normal --no-renames >/dev/null
  cmp "$SOURCE/.git/index" "$CONNECTOID_WORKSPACE/.git/index"
fi
if [ -n "${STALE_RUNTIME:-}" ]; then
  set -- "$1" "$2" "$3" "$4" "$5" "$6" -e "$FIXTURE/stale.ts" "$7" "$8"
fi
exec bun --no-env-file "$PI_TEST_CLI" "$@" >"$FIXTURE/probe.rpc" 2>"$FIXTURE/probe.log"
PI
chmod 700 "$FIXTURE/bin/pi"
export PATH="$FIXTURE/bin:$PATH"
unset CONNECTOID_REQUIRE_AGY CONNECTOID_AGY_MODEL AGY_BIN
if [[ $MODE == agy-missing ]]; then
  for tool in sh head tr sha256sum cut; do ln -s "$(command -v "$tool")" "$FIXTURE/bin/$tool"; done
fi
if [[ $MODE == agy-* && $MODE != agy-missing ]]; then
  if [[ $MODE != agy-switch ]]; then export CONNECTOID_REQUIRE_AGY=1 CONNECTOID_AGY_MODEL=fixture-agy; fi
  if [[ $MODE == agy-any ]]; then unset CONNECTOID_AGY_MODEL; fi
  cat > "$FIXTURE/bin/agy" <<'AGY'
#!/bin/sh
set -eu
test "$HOME" = "$FIXTURE/vps"
case "$*" in
  'login --status')
    touch "$FIXTURE/login"
    if [ "$MODE" = agy-signed-out ]; then echo 'Signed out'; exit 0; fi
    echo 'Signed in as fixture@example.invalid' ;;
  'acp --stdio')
    jq -es 'length==1 and .[0].method=="initialize" and .[0].params.protocolVersion==1' >/dev/null
    touch "$FIXTURE/acp"
    id=1; if [ "$MODE" = agy-broken ]; then id=2; fi
    jq -nc --argjson id "$id" '{jsonrpc:"2.0",id:$id,result:{protocolVersion:1,agentInfo:{name:"Antigravity ACP Server"}}}' ;;
  *) exit 84 ;;
esac
AGY
  chmod 700 "$FIXTURE/bin/agy"
  if [[ $MODE == agy-ok || $MODE == agy-other-model || $MODE == agy-any || $MODE == agy-fallback ]]; then
    mkdir -p "$FIXTURE/vps/.pi/agent/extensions"
    cat > "$FIXTURE/vps/.pi/agent/extensions/fixture.ts" <<'TS'
export default function register(pi) {
  if (process.env.AGY_ENGINE !== 'acp') throw Error('wrong probe engine');
  const id = process.env.MODE === 'agy-other-model' ? 'other' : 'fixture-agy';
  pi.registerProvider('antigravity', {api:'agy-bridge',apiKey:'fixture',baseUrl:'agy-bridge://antigravity',
    models:[{id,name:id,reasoning:false,input:['text'],cost:{input:0,output:0,cacheRead:0,cacheWrite:0},contextWindow:8192,maxTokens:2048}],
    streamSimple:()=>{throw Error('no provider turn during readiness')}});
}
TS
  fi
fi
git -C "$SOURCE" init -qb fixture
if [[ $MODE == ok || $MODE == pair ]]; then
  git -C "$SOURCE" -c user.name=Fixture -c user.email=fixture@example.invalid commit -qm initial --allow-empty --no-gpg-sign
fi
printf 'base\n' > "$SOURCE/edit"
git -C "$SOURCE" add edit
printf 'uncommitted-B\n' > "$SOURCE/edit"
printf 'existing VPS edit\n' > "$FIXTURE/vps/work/edit"
jq -nc --arg cwd "$SOURCE" '{type:"session",version:3,id:"A",cwd:$cwd,timestamp:"2026-01-01T00:00:00Z"}' > "$FIXTURE/A.jsonl"
printf '%s\n' '{"type":"message","id":"m1","parentId":null,"message":{"role":"user","content":"A-only marker","timestamp":1}}' >> "$FIXTURE/A.jsonl"
jq -nc --arg cwd "$SOURCE" '{type:"session",version:3,id:"B",cwd:$cwd,timestamp:"2026-01-01T00:00:00Z"}' > "$FIXTURE/B.jsonl"
printf '%s\n' '{"type":"message","id":"a1","parentId":null,"message":{"role":"user","content":"B-only marker","timestamp":1}}' >> "$FIXTURE/B.jsonl"
parent=a1
if [[ $MODE == agy-ok || $MODE == agy-fallback ]]; then
  printf '%s\n' '{"type":"model_change","id":"m2","parentId":"a1","provider":"antigravity","modelId":"fixture-agy","timestamp":2}' >> "$FIXTURE/B.jsonl"
  parent=m2
fi
printf '{"type":"message","id":"a2","parentId":"%s","message":{"role":"user","timestamp":2,"content":"completed before ' "$parent" > "$FIXTURE/partial"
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
state="$HOME/.local/state/connectoid"
check_outcome() {
  local files=("$state"/outcome.*.json)
  test "${#files[@]}" = 1
  outcome=${files[0]}
  test "$(stat -c %a "$outcome")" = 600
  jq -e --arg expected "$1" '
    (keys == ["close_to_ready_ms","elapsed_ms","last_completed","model_override","outcome","queue_ms","resume","retries","staging_ms","transfers","workspace_match"]) and
    .outcome==$expected and .model_override==null and
    .elapsed_ms >= (.queue_ms + .staging_ms + (.close_to_ready_ms // 0)) and
    all(.transfers[]; keys==["bytes","elapsed_ms","kind","verified"] and .bytes>0 and .elapsed_ms>=0 and .verified)
  ' "$outcome" >/dev/null
  if grep -Eq 'fake-secret|private-marker|fixture|marker|uncommitted|/|B.jsonl|fake1' "$outcome"; then exit 1; fi
  if [ -f "$FIXTURE/uploaded" ]; then
    diff -u "$FIXTURE/uploaded" <(jq -r '.transfers[].bytes' "$outcome")
  else
    jq -e '.transfers==[]' "$outcome" >/dev/null
  fi
  if [ "${CONNECTOID_TRACE:-}" = metrics ]; then jq -c . "$outcome"; fi
}
"$bin" status B "$SOURCE" > "$FIXTURE/status"
start=$(date +%s%N)
"$bin" check fixture > "$FIXTURE/check"
check_ms=$(( ($(date +%s%N) - start) / 1000000 ))
build=$(jq -er '.build' "$FIXTURE/check")
test ! -e "$FIXTURE/updates"
test ! -e "$FIXTURE/probes"
check_previous
test ! -e "$state"
test ! -e "$FIXTURE/held"
test ! -e "$FIXTURE/was-busy"
test ! -e "$FIXTURE/login"
test ! -e "$FIXTURE/acp"
if [[ $MODE == agy-missing ]]; then
  jq -ec '{agy,state} | select(.agy==false and .state=="disk_match")' "$FIXTURE/check"
  bun tests/pair.mjs
  test ! -e "$FIXTURE/closed" && test ! -e "$FIXTURE/launches" && test ! -e "$state" || exit 1
  echo 'Both Pi entry points kept Antigravity local without the CLI'
  exit 0
fi
case "$MODE" in
  disconnected) jq -e '.state=="disconnected" and .machine_id==null' "$FIXTURE/check" >/dev/null; exit 0 ;;
  pi-mismatch) jq -e '.state=="pi_mismatch"' "$FIXTURE/check" >/dev/null ;;
  pair) jq -e '.state=="update_needed"' "$FIXTURE/check" >/dev/null ;;
  ok|stale) jq -e '.state=="disk_match"' "$FIXTURE/check" >/dev/null ;;
  rebound) touch "$FIXTURE/rebound" ;;
  changed-build) build=wrong-build ;;
esac
if [[ $MODE == pair || $MODE == switch || $MODE == agy-switch ]]; then
  bun tests/pair.mjs
  if [[ $MODE == switch || $MODE == agy-switch ]]; then
    for _ in {1..100}; do
      if grep -q '^"cancelled"' "$FIXTURE/submitted"; then break; fi
      sleep 0.03
    done
    grep -q '^"cancelled"' "$FIXTURE/submitted"
    test ! -e "$FIXTURE/closed"
    test ! -e "$FIXTURE/launches"
    test ! -e "$FIXTURE/updates"
    check_outcome cancelled
    echo "$MODE cancelled the waiting Rust mover"
    exit 0
  fi
else
  cat "$FIXTURE/partial" >> "$FIXTURE/B.jsonl"
  rc=0
  "$bin" move B "$SOURCE" "$FIXTURE/B.jsonl" fixture "$FIXTURE/vps/work" --confirm fake1 "$build" | tee "$FIXTURE/phase" || rc=$?
  case "$MODE" in
    ok|retry|late|agy-ok|agy-any) test "$rc" = 0 ;;
    *)
      test "$rc" != 0
      phase=$("$bin" progress B | jq -r .)
      case "$MODE" in
        cancel|cancel-copy|cancel-update|cancel-changed) test "$phase" = cancelled; jq -e '.=="cancelled"' "$FIXTURE/phase" >/dev/null ;;
        refuse-close) test "$phase" = close_unconfirmed ;;
        wrong) test "$phase" = refused ;;
        blocked|symlink|stale|replaced|full|interrupted|missing|failed-load|pi-mismatch|rebound) test -e "$FIXTURE/injected"; test "$phase" = refused ;;
        changed-build) test "$phase" = refused ;;
        agy-signed-out|agy-broken|agy-no-bridge|agy-other-model)
          test "$phase" = refused; test -f "$FIXTURE/login"
          if [[ $MODE == agy-signed-out ]]; then test ! -e "$FIXTURE/acp"; else test -f "$FIXTURE/acp"; fi
          if [[ $MODE == agy-no-bridge || $MODE == agy-other-model ]]; then test -f "$FIXTURE/probes"; fi ;;
        ambiguous|agy-fallback) test "$phase" = recovery_needed; test -e "$FIXTURE/closed"; test "$(wc -l < "$FIXTURE/launches")" = 1 ;;
        failed-resume|wrong-cwd) test "$phase" = recovered; test -e "$FIXTURE/closed"; test "$(cat "$HOME/delivered")" = B; test "$(wc -l < "$FIXTURE/launches")" = 2 ;;
        *) exit 2 ;;
      esac
      check_outcome "$phase"
      case "$MODE" in
        wrong-cwd) jq -e '.last_completed=="transcript_verified" and .workspace_match==false and .resume=="refused" and .close_to_ready_ms==null' "$outcome" >/dev/null ;;
        failed-resume) jq -e '.workspace_match==null and .resume=="refused"' "$outcome" >/dev/null ;;
        ambiguous|agy-fallback) jq -e '.workspace_match==null and .resume=="unknown"' "$outcome" >/dev/null ;;
        cancel|cancel-changed|wrong) jq -e '.resume==null and .transfers==[]' "$outcome" >/dev/null ;;
        agy-signed-out|agy-broken) jq -e '.transfers==[] and .resume==null' "$outcome" >/dev/null ;;
        stale|missing|failed-load|agy-no-bridge|agy-other-model) jq -e '.last_completed=="files_verified" and .resume==null' "$outcome" >/dev/null ;;
      esac
      if [[ $MODE == agy-fallback ]]; then
        jq -e '.read and .id=="B" and .agyModel==null' "$(dirname "$(cat "$FIXTURE/cwd")")/started.json" >/dev/null
      fi
      if [[ $MODE != ambiguous && $MODE != agy-fallback && $MODE != failed-resume && $MODE != wrong-cwd ]]; then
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
check_outcome destination_ready
jq -e '.last_completed=="resumed" and .workspace_match and .resume=="verified" and .close_to_ready_ms>0 and .staging_ms>0 and .transfers[-1].kind=="final_transcript"' "$outcome" >/dev/null
if [ "$MODE" = retry ]; then
  jq -e '.retries==1 and .queue_ms>=900 and ([.transfers[]|select(.kind=="project")]|length)==2 and ([.transfers[]|select(.kind=="initial_transcript")]|length)==2' "$outcome" >/dev/null
else
  jq -e '.retries==0' "$outcome" >/dev/null
fi
test "$(cat "$FIXTURE/vps/delivered")" = B
if [[ $MODE == agy-ok ]]; then
  test -f "$FIXTURE/login"; test -f "$FIXTURE/acp"
  jq -e '.agyModel=="fixture-agy"' "$(dirname "$(cat "$FIXTURE/cwd")")/started.json" >/dev/null
fi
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
launches=$(wc -l < "$FIXTURE/launches")
test "$launches" = 1
if [ "$MODE" = pair ]; then printf 'Duplicate launches: %d\n' "$((launches - 1))"; fi
test "$(find "$FIXTURE/vps" -name 'move_B.jsonl' | wc -l)" = 1
if [ "$MODE" = retry ]; then
  test -f "$FIXTURE/held" && test -f "$FIXTURE/was-busy" && test -f "$FIXTURE/turn-completed" || exit 1
  test "$(find "$FIXTURE/vps" -name project -type d | wc -l)" = 2
  test "$(grep -l 'completed edit' "$FIXTURE"/vps/work/connectoid.*/project/edit | wc -l)" = 1
fi
test -z "$(find "$FIXTURE/vps" -name 'A.jsonl')"
cmp "$SOURCE/edit" "$(cat "$FIXTURE/cwd")/edit"
echo 'B resumed in receiving Pi; Fabric delivered the edit; A and existing VPS edit preserved (simulated Core).'
