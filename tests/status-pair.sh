#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
d=$(mktemp -d)
panes=()
cleanup() {
  local rc=$?
  for pane in "${panes[@]}"; do
    if hc get "$pane" --json | jq -e --arg token "$d" '.labels["connectoid.test"]==$token' >/dev/null; then
      hc kill "$pane" >/dev/null 2>&1 || true
      hc rm "$pane" >/dev/null || rc=1
    else
      rc=1
    fi
  done
  rm -rf -- "$d"
  exit "$rc"
}
trap cleanup EXIT
cat > "$d/hc" <<'HC'
#!/bin/sh
set -eu
printf '%s\n' "$*" >> "$STATUS_PAIR/$STATUS_ID.calls"
case "$*" in
  'ls --json')
    if [ "$STATUS_CASE" = empty ]; then
      result=$("$REAL_HC" "$@")
      printf '%s\n' "$result" | jq '.machines=[]'
      exit
    fi ;;
  "get $HC_TERMINAL_ID --json") ;;
  *) exit 92 ;;
esac
exec "$REAL_HC" "$@"
HC
chmod 700 "$d/hc"
for host in connected empty; do
  mkdir "$d/$host"
  a=$(uuidgen); b=$(uuidgen)
  for id in "$a" "$b"; do
    other=$a; if [ "$id" = "$a" ]; then other=$b; fi
    pane=$(hc run --bg --json --no-notify --cwd "$PWD" --label "connectoid.test=$d" --label reflex.kind=pi --label "reflex.session=$id" -- \
      env REAL_HC="$(command -v hc)" STATUS_ID="$id" STATUS_OTHER="$other" STATUS_CASE="$host" STATUS_PAIR="$d/$host" \
      CONNECTOID_BIN="${CONNECTOID_BIN:-$PWD/target/release/connectoid}" PATH="$d:$PATH" bun tests/pi-status.mjs | jq -er .address)
    panes+=("$pane")
  done
  for pane in "${panes[@]: -2}"; do
    hc wait "$pane" --timeout 25 --json >/dev/null || true
    if ! hc get "$pane" --json | jq -e '.state=="finished" and .exit_code==0' >/dev/null; then
      hc read "$pane" --lines 25 | tail -20; exit 1
    fi
  done
  jq -es 'length==2 and all(.requests==14)' "$d/$host"/*.result >/dev/null
  jq -c . "$d/$host"/*.result
done
