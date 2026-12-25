import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { createAgentSession, DefaultResourceLoader, SessionManager } from '@earendil-works/pi-coding-agent';
import { fauxProvider, fauxAssistantMessage, fauxToolCall } from '@earendil-works/pi-ai';

const { FIXTURE, SOURCE: cwd, PI_CODING_AGENT_DIR: agentDir } = process.env;
const missingAgy = process.env.MODE === 'agy-missing';
const switchAgy = process.env.MODE === 'agy-switch';
const fixture = fauxProvider({provider:missingAgy || switchAgy ? 'antigravity' : 'offline-pair', tokensPerSecond:100000});
const model = fixture.getModel();
const open = async id => {
  const loader = new DefaultResourceLoader({cwd, agentDir, noExtensions:true, noSkills:true,
    noThemes:true, noContextFiles:true, noPromptTemplates:true, additionalExtensionPaths:[resolve('pi/index.ts')],
    extensionFactories:[pi=>pi.registerProvider(model.provider,{api:model.api,baseUrl:'http://offline.invalid',apiKey:'fixture',models:[model],streamSimple:fixture.provider.streamSimple})]});
  await loader.reload();
  assert.deepEqual(loader.getExtensions().errors,[]);
  const sessionManager = SessionManager.open(join(FIXTURE,`${id}.jsonl`));
  return (await createAgentSession({cwd,agentDir,sessionManager,resourceLoader:loader})).session;
};
const a = await open('A');
const b = await open('B');
async function exercise() {
  let approved = false, prompts = 0;
  const notes = [];
  await b.bindExtensions({onError:e=>console.error(e.error),uiContext:{...b.extensionRunner.getUIContext(), notify:m=>notes.push(m), confirm: async (_title,msg)=> {
    prompts++;
    if (switchAgy) assert.match(msg,/Verify Antigravity model fixture-agy/);
    if (process.env.MODE === 'pair') assert.match(msg,/Install and verify Fabric [a-f0-9]{64} on fixture only/);
    assert.match(msg,/B \(t2\)/); assert.match(msg,/fixture:/); return approved;
  }}});
  await a.bindExtensions({});
  const request = `/connectoid move fixture ${FIXTURE}/vps/work`;
  if (missingAgy) {
    await b.setModel(model);
    assert.equal(b.model.provider,'antigravity');
    await b.prompt(request);
    assert.equal(JSON.parse(notes.at(-1)).state,'missing_agy');
    fixture.setResponses([
      fauxAssistantMessage([fauxToolCall('connectoid_move', {machine:'fixture', parent:join(FIXTURE,'vps/work')})], {stopReason:'toolUse'}),
      context => {
        const result = context.messages.at(-1);
        assert.equal(result.toolName,'connectoid_move');
        assert.equal(JSON.parse(result.content[0].text).state,'missing_agy');
        return fauxAssistantMessage('Still local');
      },
    ]);
    await b.prompt('Move B to fixture.');
    assert.equal(b.messages.at(-1).content[0].text,'Still local');
    assert.equal(prompts,0);
    return;
  }
  if (switchAgy) await b.setModel({...model,id:'fixture-agy'});
  await b.prompt(request);
  assert.equal(JSON.parse(notes.at(-1)).state,'declined');
  assert(!existsSync(join(FIXTURE,'closed')));
  assert(!existsSync(join(FIXTURE,'updates')));
  assert.equal(prompts,1);
  approved=true;
  if (process.env.MODE === 'switch') {
    fixture.setResponses([
      fauxAssistantMessage([fauxToolCall('connectoid_move', {machine:'fixture', parent:join(FIXTURE,'vps/work')})], {stopReason:'toolUse'}),
      context => {
        const result = context.messages.at(-1);
        assert.equal(result.toolName,'connectoid_move');
        assert.equal(JSON.parse(result.content[0].text).state,'submitted');
        return fauxAssistantMessage('Queued B');
      },
    ]);
    await b.setModel(model);
    await b.prompt('Move B to fixture.');
    assert.equal(b.messages.at(-1).content[0].text,'Queued B');
  } else {
    await b.prompt(request);
    assert.equal(JSON.parse(notes.at(-1)).state,'submitted');
  }
  assert.equal(prompts,2, 'exactly one confirmation per move request');
  if (process.env.MODE === 'pair') assert.equal(readFileSync(join(FIXTURE,'vps/delivered'),'utf8'),'B');
  else {
    assert.equal(JSON.parse(readFileSync(join(process.env.HOME,'.local/state/connectoid/B.json'))),'queued');
    if (switchAgy) await b.setModel(model);
    else await b.reload();
    assert.equal(JSON.parse(readFileSync(join(process.env.HOME,'.local/state/connectoid/B.json'))),'cancelled');
  }
  fixture.setResponses([context=>{
    assert.match(JSON.stringify(context.messages),/A-only marker/);
    const history = JSON.stringify(context.messages);
    assert.match(history,/Local A question/);
    const crossed = history.match(/B-only marker|Read edit in/g) ?? [];
    assert.equal(crossed.length,0);
    if (process.env.MODE === 'pair') {
      const misdirected = crossed.length + Number(readFileSync(join(FIXTURE,'crossed-b'),'utf8'));
      assert.equal(misdirected,0);
      console.log(`Misdirected prompts: ${misdirected}`);
    }
    return fauxAssistantMessage('A answers locally');
  }]);
  await a.setModel(model);
  await a.prompt('Local A question');
  assert.equal(a.messages.at(-1).content[0].text,'A answers locally');
  if (process.env.MODE === 'pair') {
    assert.doesNotMatch(readFileSync(join(FIXTURE,'B.jsonl'),'utf8'), /Local A question/);
    console.log('A answered locally after B received the Fabric read. Both providers scripted.');
  }
}
try { await exercise(); } finally { await a.dispose(); await b.dispose(); }
