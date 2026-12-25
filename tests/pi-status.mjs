import { fauxProvider, fauxAssistantMessage, fauxToolCall } from '@earendil-works/pi-ai';
import assert from 'node:assert/strict';
import { mkdtempSync, rmSync } from 'node:fs';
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
    fauxAssistantMessage('received'),
  ]);
  const loader = new DefaultResourceLoader({cwd, agentDir, noExtensions: true, noSkills: true,
    extensionFactories: [pi => pi.registerProvider(model.provider, {api:model.api, baseUrl:'http://offline.invalid', apiKey:'fixture', models:[model], streamSimple:fixture.provider.streamSimple})],
    noPromptTemplates: true, noThemes: true, noContextFiles: true,
    additionalExtensionPaths: [resolve('pi/index.ts'), resolve(process.env.FABRIC_EXTENSION || '../pi-fabric/dist/extension-bootstrap.js')]});
  await loader.reload();
  assert.deepEqual(loader.getExtensions().errors, []);
  const manager = SessionManager.inMemory(cwd);
  ({session} = await createAgentSession({cwd, agentDir, sessionManager: manager, resourceLoader: loader}));
  const notifications = [];
  await session.bindExtensions({uiContext: {...session.extensionRunner.getUIContext(), notify: msg => notifications.push(msg)}, onError: e => console.error(e.error)});
  assert(session.extensionRunner.getToolDefinition('connectoid_status'));
  await session.prompt('/connectoid status');
  const command = JSON.parse(notifications.find(x => x.startsWith('{"session"')));
  assert.equal(command.session.id, manager.getSessionId());
  assert.equal(command.session.cwd, cwd);
  const fabric = session.agent.state.tools.find(t => t.name === 'fabric_exec');
  assert(fabric, 'Fabric was not activated');
  await session.setModel(model);
  await session.prompt('Read the status of this Pi session.');
  const result = session.messages.find(m => m.role === 'toolResult' && m.toolName === 'fabric_exec');
  assert(result, session.messages.at(-1)?.errorMessage ?? 'tool result missing');
  const text = result.content[0].text;
  assert(text.includes(command.session.id), text.slice(0,600));
  const value = JSON.parse(text);
  assert.deepEqual(value.details ?? value, command);
  console.log('Pi command and fabric_exec agree:', command);
} finally {
  await session?.dispose();
  rmSync(dir, {recursive:true, force:true});
}
