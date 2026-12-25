import assert from 'node:assert/strict';
import { join } from 'node:path';
import { writeFileSync } from 'node:fs';
import { createAgentSessionFromServices, createAgentSessionServices, SessionManager } from '@earendil-works/pi-coding-agent';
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
} else if (['agy-ok','agy-fallback'].includes(process.env.MODE)) {
  assert.deepEqual(entries.map(e=>e.type),['message','model_change','message']);
  assert.deepEqual(entries.map(e=>e.message?.content),['B-only marker',undefined,'completed before close']);
  assert.equal(entries[2].parentId,entries[1].id);
} else if (sourceCheck) {
  assert.deepEqual(entries.map(e=>e.message?.content),['B-only marker']);
} else {
  assert.deepEqual(entries.map(e=>e.message?.content),['B-only marker','completed before close']);
}
const fixture = fauxProvider({provider:'offline-receiver', tokensPerSecond:100000});
const model = fixture.getModel();
if (process.env.MODE === 'agy-ok') Object.assign(model, {provider:'antigravity', id:'fixture-agy', api:'agy-bridge', baseUrl:'agy-bridge://antigravity'});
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
const services = await createAgentSessionServices({cwd,agentDir,resourceLoaderOptions:{
  noExtensions:process.env.MODE !== 'pair',noSkills:true,noPromptTemplates:true,noThemes:true,noContextFiles:true,
  additionalExtensionPaths:sourceCheck ? [entry] : [entry,receipt],
  extensionFactories:[pi=>pi.registerProvider(model.provider,{api:model.api,baseUrl:model.baseUrl,apiKey:'fixture',models:[model],streamSimple:fixture.provider.streamSimple})],
}});
assert.deepEqual(services.resourceLoader.getExtensions().errors,[]);
const {session} = await createAgentSessionFromServices({services,sessionManager:manager});
try {
 await session.bindExtensions({onError:e=>console.error(e.error)});
 if (process.env.MODE === 'agy-ok') {
   assert.equal(session.model?.provider,'antigravity');
   assert.equal(session.model?.id,'fixture-agy');
 } else if (process.env.MODE === 'agy-fallback') {
   assert.equal(session.model?.provider,'offline-receiver');
 } else await session.setModel(model);
 await session.prompt('Read edit in the resumed workspace.');
 assert(delivered, 'Fabric read did not reach the waiting consumer');
 assert.equal(session.messages.at(-1).content[0].text,'read the workspace');
 writeFileSync(join(process.env.HOME,'delivered'),'B');
} finally { await session.dispose(); }
