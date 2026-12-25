import { execFileSync } from 'node:child_process';
import { readFileSync, mkdtempSync, writeFileSync, rmSync } from 'node:fs';
import { resolve, join } from 'node:path';
import { tmpdir } from 'node:os';
import vm from 'node:vm';
import assert from 'node:assert/strict';

const root = resolve(process.env.REFLEX_ROOT ?? '../reflex');
const run = (file, args, env) => execFileSync(file, args, {env, encoding:'utf8'}).trim();
assert.equal(run('git', ['-C',root,'rev-parse','--short=8','HEAD']), '0c7840be');
const hc = await import(join(root,'daemon/src/hc.ts'));
const js = await import(join(root,'daemon/src/js.ts'));
const rail = { module: {exports:{}} };
vm.runInNewContext(readFileSync(join(root,'linux/plugin/reflex.rail/Rail.js'),'utf8').replace(/^\.pragma library\s*/,''), rail);
const dir = mkdtempSync(join(tmpdir(), 'cx-parity-'));
try {
  writeFileSync(join(dir,'hc'), `#!/bin/sh
case "$*" in
  'ls --json') echo '{"machines":[],"terminals":[{"address":"t2","state":"live"}]}' ;;
  'get t2 --json') printf '%s' "$TERMINAL" ;;
  *) exit 87 ;;
esac\n`, {mode:0o700});
  for (const activity of ['idle','working','done','error','blocked','unknown']) {
    const input = JSON.stringify({address:'t2',state:'live',foreground:{cwd:'/app'},cwd:'/old',status:{app:'pi',state:activity},labels:{'reflex.session':'B','reflex.profile':'work'}});
    const agent = hc.agentOf(js.read(input).v);
    const output = JSON.parse(run('target/debug/connectoid', ['status','B','/app'], {PATH:dir, HC_TERMINAL_ID:'t2', TERMINAL:input}));
    assert.equal(output.binding,'labelled');
    assert.equal(output.activity,agent.status);
    assert.equal(output.profile,agent.profile);
    assert.deepEqual(output.session,{id:agent.session,cwd:agent.cwd,pane:agent.pane});
    const ready = rail.module.exports.moveReadiness(agent,{}).state === 'ready';
    assert.equal(output.idle, ready);
  }
  console.log('6 Core snapshots match Linux agentOf and Rail.moveReadiness');
} finally { rmSync(dir,{recursive:true,force:true}); }
