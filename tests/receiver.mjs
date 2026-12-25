import assert from 'node:assert/strict';
import { join } from 'node:path';
import { writeFileSync } from 'node:fs';
import { createAgentSession, DefaultResourceLoader, SessionManager } from '@earendil-works/pi-coding-agent';
import { fauxProvider, fauxAssistantMessage, fauxToolCall } from '@earendil-works/pi-ai';

const [file, receipt] = process.argv.slice(2);
const cwd = process.cwd();
const agentDir = join(process.env.HOME,'.pi','agent');
const manager = SessionManager.open(file);
assert.equal(manager.getSessionId(), 'B');
assert.equal(manager.getCwd(), cwd);
const entries = manager.getEntries();
assert.deepEqual(entries.map(e=>e.message?.content),['B-only marker','completed before close']);
const fixture = fauxProvider({provider:'offline-receiver', tokensPerSecond:100000});
const model = fixture.getModel();
let delivered = false;
fixture.setResponses([
  fauxAssistantMessage([fauxToolCall('fabric_exec',{code:`return await pi.read('edit')`})],{stopReason:'toolUse'}),
  context => {
    const result = context.messages.at(-1);
    assert.equal(result.role, 'toolResult');
    assert.match(result.content[0].text, /uncommitted-B/);
    delivered = true;
    return fauxAssistantMessage('read the workspace');
  },
]);
const loader = new DefaultResourceLoader({cwd,agentDir,noExtensions:true,noSkills:true,noPromptTemplates:true,noThemes:true,noContextFiles:true,
 additionalExtensionPaths:[join(process.env.PI_FABRIC_ROOT,'dist/extension-bootstrap.js'),receipt],
 extensionFactories:[pi=>pi.registerProvider(model.provider,{api:model.api,baseUrl:'http://offline.invalid',apiKey:'fixture',models:[model],streamSimple:fixture.provider.streamSimple})]});
await loader.reload();
assert.deepEqual(loader.getExtensions().errors,[]);
const {session} = await createAgentSession({cwd,agentDir,sessionManager:manager,resourceLoader:loader});
try {
 await session.bindExtensions({onError:e=>console.error(e.error)});
 await session.setModel(model);
 await session.prompt('Read edit in the resumed workspace.');
 assert(delivered, 'Fabric read did not reach the waiting consumer');
 writeFileSync(join(process.env.HOME,'delivered'),'B');
} finally { await session.dispose(); }
