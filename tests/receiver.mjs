import assert from 'node:assert/strict';
import { join } from 'node:path';
import { writeFileSync } from 'node:fs';
import { createAgentSession, DefaultResourceLoader, SessionManager } from '@earendil-works/pi-coding-agent';
import { fauxProvider, fauxAssistantMessage, fauxToolCall } from '@earendil-works/pi-ai';

const [sessionFlag, file, extensionFlag, entry, receiptFlag, receipt] = process.argv.slice(2);
assert.equal(sessionFlag,'--session');
assert.equal(extensionFlag,'-e');
if (receipt) assert.equal(receiptFlag,'-e');
const sourceCheck = !receipt;
const cwd = process.cwd();
const agentDir = join(process.env.HOME,'.pi','agent');
const manager = SessionManager.open(file);
assert.equal(manager.getSessionId(), 'B');
assert.equal(manager.getCwd(), cwd);
const entries = manager.getEntries();
if (process.env.MODE === 'pair') {
  assert.deepEqual(entries.map(e=>e.type),['message','thinking_level_change','message']);
  assert.equal(entries[2].parentId,entries[1].id);
  assert.equal(entries[1].parentId,entries[0].id);
  assert.deepEqual(entries.map(e=>e.message?.content),['B-only marker',undefined,'completed before close']);
} else if (sourceCheck) {
  assert.deepEqual(entries.map(e=>e.message?.content),['B-only marker']);
} else {
  assert.deepEqual(entries.map(e=>e.message?.content),['B-only marker','completed before close']);
}
const fixture = fauxProvider({provider:'offline-receiver', tokensPerSecond:100000});
const model = fixture.getModel();
let delivered = false;
fixture.setResponses([
  fauxAssistantMessage([fauxToolCall('fabric_exec',{code:`return await pi.read('edit')`})],{stopReason:'toolUse'}),
  context => {
    const history = JSON.stringify(context.messages);
    assert.match(history,/B-only marker/);
    if (sourceCheck) assert.doesNotMatch(history,/completed before close/);
    else assert.match(history,/completed before close/);
    assert.match(history,/Read edit in the resumed workspace/);
    const crossed = history.match(/A-only marker|Local A question/g) ?? [];
    assert.equal(crossed.length,0);
    if (process.env.MODE === 'pair') writeFileSync(join(process.env.FIXTURE,'crossed-b'),String(crossed.length));
    const result = context.messages.at(-1);
    assert.equal(result.role, 'toolResult');
    assert.match(result.content[0].text, /uncommitted-B/);
    if (process.env.MODE === 'retry') assert.match(result.content[0].text,/completed edit/);
    delivered = true;
    return fauxAssistantMessage('read the workspace');
  },
]);
const loader = new DefaultResourceLoader({cwd,agentDir,noExtensions:process.env.MODE !== 'pair',noSkills:true,noPromptTemplates:true,noThemes:true,noContextFiles:true,
 additionalExtensionPaths:sourceCheck ? [entry] : [entry,receipt],
 extensionFactories:[pi=>pi.registerProvider(model.provider,{api:model.api,baseUrl:'http://offline.invalid',apiKey:'fixture',models:[model],streamSimple:fixture.provider.streamSimple})]});
await loader.reload();
assert.deepEqual(loader.getExtensions().errors,[]);
const {session} = await createAgentSession({cwd,agentDir,sessionManager:manager,resourceLoader:loader});
try {
 await session.bindExtensions({onError:e=>console.error(e.error)});
 await session.setModel(model);
 await session.prompt('Read edit in the resumed workspace.');
 assert(delivered, 'Fabric read did not reach the waiting consumer');
 assert.equal(session.messages.at(-1).content[0].text,'read the workspace');
 writeFileSync(join(process.env.HOME,'delivered'),'B');
} finally { await session.dispose(); }
