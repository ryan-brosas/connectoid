import { fauxProvider, fauxAssistantMessage, fauxToolCall } from '@earendil-works/pi-ai';
import assert from 'node:assert/strict';
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { resolve, join } from 'node:path';
import { createAgentSession, DefaultResourceLoader, SessionManager } from '@earendil-works/pi-coding-agent';

const dir = mkdtempSync(join(tmpdir(), 'connectoid-pi-'));
const cwd = process.cwd();
const agentDir = join(dir, 'agent');
process.env.PI_CODING_AGENT_DIR = agentDir;
let session;
try {
  const fixture = fauxProvider({provider:'offline-connectoid', tokensPerSecond: 100000});
  const model = fixture.getModel();
  fixture.setResponses([
    fauxAssistantMessage([fauxToolCall('fabric_exec', {code:'return await extensions.connectoid_status({})', resultFormat:'json'})], {stopReason:'toolUse'}),
    context => {
      const reply = context.messages.at(-1);
      assert.equal(reply.toolName,'fabric_exec');
      assert.equal(reply.isError,false);
      assert.match(reply.content[0].text, new RegExp(manager.getSessionId()));
      return fauxAssistantMessage('received');
    },
  ]);
  const loader = new DefaultResourceLoader({cwd, agentDir, noExtensions: true, noSkills: true,
    extensionFactories: [pi => pi.registerProvider(model.provider, {api:model.api, baseUrl:'http://offline.invalid', apiKey:'fixture', models:[model], streamSimple:fixture.provider.streamSimple})],
    noPromptTemplates: true, noThemes: true, noContextFiles: true,
    additionalExtensionPaths: [resolve('pi/index.ts'), resolve(process.env.FABRIC_EXTENSION || '../pi-fabric/dist/extension-bootstrap.js')]});
  await loader.reload();
  assert.deepEqual(loader.getExtensions().errors, []);
  const { STATUS_ID: id, STATUS_PAIR: pair, STATUS_CASE: host } = process.env;
  const manager = SessionManager.inMemory(cwd, id ? {id} : undefined);
  ({session} = await createAgentSession({cwd, agentDir, sessionManager: manager, resourceLoader: loader}));
  const notifications = [];
  await session.bindExtensions({uiContext: {...session.extensionRunner.getUIContext(), notify: msg => notifications.push(msg)}, onError: e => console.error(e.error)});
  assert(session.extensionRunner.getToolDefinition('connectoid_status'));
  const times = [];
  let command;
  if (pair) {
    writeFileSync(join(pair,`${id}.ready`),'');
    for (let i=0; i<200 && !existsSync(join(pair,`${process.env.STATUS_OTHER}.ready`)); i++) await Bun.sleep(25);
    assert(existsSync(join(pair,`${process.env.STATUS_OTHER}.ready`)), 'the other Pi never started');
  }
  for (let i=0; i<(pair ? 6 : 1); i++) {
    notifications.length = 0;
    const start = performance.now();
    await session.prompt('/connectoid status');
    const current = JSON.parse(notifications.findLast(x => x.startsWith('{"session"')));
    if (i) times.push(Math.round(performance.now()-start));
    if (command) assert.deepEqual(current, command);
    command = current;
  }
  assert.equal(command.session.id, manager.getSessionId());
  if (pair) assert.equal(command.session.id,id);
  assert.equal(command.session.cwd, cwd);
  const fabric = session.agent.state.tools.find(t => t.name === 'fabric_exec');
  assert(fabric, 'Fabric was not activated');
  await session.setModel(model);
  await session.prompt('Is my VPS ready?');
  assert.equal(session.messages.at(-1).content[0].text,'received');
  const result = session.messages.find(m => m.role === 'toolResult' && m.toolName === 'fabric_exec');
  assert(result, session.messages.at(-1)?.errorMessage ?? 'tool result missing');
  const text = result.content[0].text;
  assert(text.includes(command.session.id), text.slice(0,600));
  const value = JSON.parse(text);
  assert.deepEqual(value.details ?? value, command);
  if (pair) {
    assert.equal(command.binding,'labelled');
    assert.equal(command.session.pane,process.env.HC_TERMINAL_ID);
    if (host === 'empty') assert.deepEqual(command.machines,[]);
    else assert(command.machines.some(m => m.name==='vps' && m.state==='connected'));
    const requests = readFileSync(join(pair,`${id}.calls`),'utf8').trim().split('\n');
    assert.deepEqual(requests, Array(7).fill(['ls --json',`get ${command.session.pane} --json`]).flat());
    writeFileSync(join(pair,`${id}.result`),JSON.stringify({host, times, requests:requests.length}));
  }
  console.log('Pi command and fabric_exec agree');
} finally {
  try { await session?.dispose(); }
  finally { rmSync(dir, {recursive:true, force:true}); }
}
