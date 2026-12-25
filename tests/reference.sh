#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
export REFLEX_ROOT=${REFLEX_ROOT:-$root/../reflex}
cd "$REFLEX_ROOT"
test "$(git rev-parse HEAD)" = 0c7840be52b292c2ff365eff6f610111cc900eab
test -z "$(git status --porcelain)"
sh linux/tests/test-move.sh
bun test linux/plugin/reflex.rail/tests/rail.test.mjs -t '^(move|resume):'
(cd daemon && env -u REFLEX_GATE_MODE -u REFLEX_GATE_SHADOW -u REFLEX_GATE_AWAY \
  bun test tests/profiles.test.ts tests/pause-preserve.test.ts tests/laws.test.ts)
cd "$root"
bash tests/two-homes.sh
cargo test --locked --test copy --test transcript --test status --test handoff
bun tests/parity.mjs
