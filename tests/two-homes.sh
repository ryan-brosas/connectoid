#!/usr/bin/env bash
# Only replace hc transport. Never contact the live Core or read the user's Pi store.
set -euo pipefail
rx=$(realpath "${REFLEX_ROOT:-$(dirname "$0")/../../reflex}/scripts/reflex.sh")
test "$(git -C "$(dirname "$rx")" rev-parse --short=8 HEAD)" = 0c7840be
d=$(mktemp -d)
trap 'rm -rf -- "$d"' EXIT
export HOME=$d/source VPS=$d/target
mkdir -p "$HOME/.reflex" "$VPS/app" "$HOME/app"
printf 'test\n' > "$HOME/.reflex/id"
printf '%s\n' '#!/bin/sh' 'set -eu' '[ "$#" = 10 ] && [ "$1 $2 $3 $4 $5 $6 $7 $8 $9" = "exec --on fixture -i --timeout 600 -- sh -c" ] || exit 84' 'export HOME=$VPS' 'cd "$HOME"' 'exec /bin/sh -c "${10}"' > "$d/hc"
chmod 700 "$d/hc"
ref() { env -i PATH="$d:/usr/bin:/bin" TMPDIR="$d" HOME="$HOME" VPS="$VPS" "$rx" "$@"; }
cd "$HOME/app"
git init -qb fixture
printf 'base\n' > edit
printf 'ignored\n' > .gitignore
git add edit .gitignore
printf 'changed\n' > edit
printf 'new\n' > untracked
touch ignored
printf 'remote\n' > "$VPS/app/edit"
ref sync fixture "$PWD" --from . >/dev/null
cmp edit "$VPS/app/edit"
cmp untracked "$VPS/app/untracked"
test ! -e "$VPS/app/ignored"
mkdir "$VPS/app/blocked"
touch "$VPS/app/blocked/keep"
printf 'required\n' > blocked
ref sync fixture "$PWD" --from . >/dev/null
test -f "$VPS/app/blocked/keep"
test ! -f "$VPS/app/blocked"
echo 'Reference failures reproduced: overwrite and missing file after exit 0'
store() { printf '%s/.pi/agent/sessions/--%s--' "$1" "$(printf '%s/app' "${1#/}" | tr / -)"; }
s=$(store "$HOME")
t=$(store "$VPS")
mkdir -p "$s"
for id in A B; do
  jq -nc --arg id "$id" --arg cwd "$PWD" '{type:"session",version:3,id:$id,cwd:$cwd}' > "$s/time_$id.jsonl"
done
printf '{"type":"custom","data":"las' >> "$s/time_B.jsonl"
copy_b() { ref session fixture pi B "$PWD" --from . >/dev/null; }
copy_b
test ! -e "$t/time_A.jsonl"
jq -se --arg cwd "$VPS/app" 'length==1 and .[0].id=="B" and .[0].cwd==$cwd' "$t/time_B.jsonl" >/dev/null
printf 't"}\n' >> "$s/time_B.jsonl"
copy_b
copy_b
jq -se 'length==2 and .[1].data=="last"' "$t/time_B.jsonl" >/dev/null
echo 'Reference transcript: B only, mapped header, final entry once'
