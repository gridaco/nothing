// Run after just host-build with pnpm exec electron hosts/electron/test/electron-assistant.cjs.
const { app } = require('electron');
const assert = require('node:assert/strict');
const { once } = require('node:events');
const { cpSync, existsSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } = require('node:fs');
const { tmpdir } = require('node:os');
const { join, resolve } = require('node:path');
const { setTimeout: delay } = require('node:timers/promises');

const temp = realpathSync(mkdtempSync(join(tmpdir(), 'n4-assistant-')));
const film = join(temp, 'film');
cpSync(resolve(__dirname, '../../../examples/signal-atlas'), film, { recursive: true });
const launchLog = join(temp, 'launches.txt');
const fakeAdapter = readFileSync(join(__dirname, 'fake-acp.cjs'), 'utf8');
const claudeCLI = join(temp, 'claude');
for (const [adapterEnv, cliEnv, name] of [
  ['N4_CODEX_ACP', 'CODEX_PATH', 'codex-acp'],
  ['N4_CLAUDE_ACP', 'CLAUDE_CODE_EXECUTABLE', 'claude-agent-acp'],
]) {
  const adapter = join(temp, `${name}.cjs`);
  const logLaunch = `require('node:fs').appendFileSync(${JSON.stringify(launchLog)}, ${JSON.stringify(name + '\n')});`;
  writeFileSync(adapter, fakeAdapter.replace('\n', `\n${logLaunch}\n`), { mode: 0o755 });
  process.env[adapterEnv] = adapter;
  process.env[cliEnv] = cliEnv === 'CLAUDE_CODE_EXECUTABLE' ? claudeCLI : adapter;
}
process.argv = [process.argv[0], process.argv[1], film, '--frame=42'];
app.setPath('userData', join(temp, 'profile'));
for (const flag of ['disable-backgrounding-occluded-windows', 'disable-renderer-backgrounding']) app.commandLine.appendSwitch(flag);
app.once('quit', () => rmSync(temp, { recursive: true, force: true }));

async function run(win) {
  const viewer = win.webContents;
  viewer.setBackgroundThrottling(false);
  app.focus({ steal: true }); win.show(); win.focus();
  const role = name => `document.querySelector('[data-role=${name}]')`;
  const assistantText = `Array.from(document.querySelectorAll('[data-role=assistant-message][data-message-role=assistant]')).map(node => node.innerText).join(' ')`;
  async function waitFor(check, message) {
    for (let i = 0; i < 300; i++) {
      const value = await check();
      if (value) return value;
      await delay(40);
    }
    throw Error(message);
  }

  await waitFor(() => viewer.executeJavaScript(`${role('preview')}?.dataset.frame !== undefined`), 'No picture');
  const launcher = role('assistant-toggle');
  await waitFor(() => viewer.executeJavaScript(`${launcher} && !${launcher}.hidden && !${launcher}.disabled`), 'Assistant is unavailable');
  const launcherImage = `${launcher}.querySelector('img')`;
  await waitFor(() => viewer.executeJavaScript(`${launcherImage}?.naturalWidth > 0 &&
    ${launcherImage}.src.endsWith('/openai.svg') && ${launcher}.getAttribute('aria-label') === 'Open Codex Assistant'`),
  'The launcher should show the OpenAI symbol by default');
  async function openAssistant() {
    await viewer.executeJavaScript(`${launcher}.click()`);
    return waitFor(() => win.getChildWindows().find(child =>
      child.isVisible() && child.webContents.getURL().endsWith('/assistant.html')), 'Assistant window did not open');
  }
  let assistant = await openAssistant();
  assert.equal(assistant.getParentWindow(), win, 'The assistant must float over its editor');
  assert.equal(assistant.isModal(), false, 'The editor must stay interactive');
  assert.equal(assistant.isAlwaysOnTop(), false, 'The assistant must stay within the app window stack');
  assert.equal(await viewer.executeJavaScript(`!!${role('assistant-pane')}`), false, 'The viewer should have no inline chat');

  win.focus();
  await waitFor(() => win.isFocused(), 'The editor could not take focus while the assistant was open');
  await viewer.executeJavaScript(`${launcher}.click()`);
  await waitFor(() => assistant.isFocused(), 'The launcher did not focus the existing assistant window');
  assert.deepEqual(win.getChildWindows().map(child => child.id), [assistant.id], 'The launcher created another assistant window');

  let wc = assistant.webContents;
  wc.setBackgroundThrottling(false);
  const js = code => wc.executeJavaScript(code);
  const waitForChat = (condition, message) => waitFor(() => js(condition), message);
  async function reopenAssistant() {
    const previousId = assistant.id;
    const closed = once(assistant, 'closed');
    assistant.close();
    await closed;
    assert.equal(win.isDestroyed(), false, 'Closing Assistant should leave the editor open');
    assistant = await openAssistant();
    assert.notEqual(assistant.id, previousId, 'Reopening Assistant should start a fresh chat');
    wc = assistant.webContents;
    wc.setBackgroundThrottling(false);
  }
  async function send(prompt) {
    await waitForChat(`${role('assistant-input')} && !${role('assistant-input')}.disabled`, 'Composer is unavailable');
    await js(`${role('assistant-input')}.focus()`);
    await wc.insertText(prompt);
    await waitForChat(`${role('assistant-send')} && !${role('assistant-send')}.disabled`, 'Cannot send prompt');
    await js(`${role('assistant-send')}.click()`);
  }

  const agents = role('assistant-agent');
  const claudeOption = `${agents}?.querySelector('option[value=claude]')`;
  await waitForChat(`${agents}?.value === 'codex' && ${claudeOption}?.disabled`,
    'The availability scan should select Codex and disable Claude Code when its CLI is missing');
  assert.equal(await js(`!!${agents}.closest('footer')`), true, 'The agent picker belongs in the composer');
  assert.equal(await js(`${agents}.parentElement.querySelector('img').src.endsWith('/openai.svg')`), true,
    'The composer should show the OpenAI symbol for Codex');
  assert.equal(await js(`${claudeOption}.textContent.includes('unavailable')`), true, 'The missing Claude Code CLI should be marked unavailable');
  assert.equal(await js(`!!${role('assistant-refresh-agents')} || !!${role('assistant-new-chat')}`), false,
    'The chat should have no Refresh agents or New chat buttons');
  assert.equal(existsSync(launchLog), false, 'The initial scan should not launch an adapter');

  writeFileSync(claudeCLI, '#!/bin/sh\nexit 0\n', { mode: 0o755 });
  await reopenAssistant();
  await waitForChat(`${claudeOption}?.disabled === false`, 'Claude Code should become selectable when its CLI is installed');
  assert.equal(await js(`${agents}.value`), 'codex', 'Reopening should preserve the selected ready agent');
  assert.equal(existsSync(launchLog), false, 'Scanning on reopen should not launch an adapter');

  const modelPicker = role('assistant-model');
  const modelOptions = "document.querySelector('#assistant-models:popover-open')";
  await js(`${modelPicker}.click()`);
  await waitForChat(`${modelOptions}?.querySelector('[aria-pressed=true]')?.textContent.includes('Default test model')`,
    'The picker should open before the first message and show the agent-selected default');
  assert.equal(await js(`${modelPicker}.textContent`), 'Default test model');
  assert.equal(await js(`(() => {
    const popup = ${modelOptions}.getBoundingClientRect(), button = ${modelPicker}.getBoundingClientRect();
    return popup.left >= 0 && popup.right <= innerWidth && popup.bottom <= button.top;
  })()`), true, 'The model picker must fit above the composer control');
  await js(`${modelOptions}.hidePopover()`);

  const firstPrompt = 'What is in this project?';
  await send(firstPrompt);
  await waitForChat(`(${assistantText}).includes('Before permission.')`, 'Text did not stream before approval');
  assert.equal(await js(`!!${agents}`), false, 'The agent picker should disappear after the first message');
  const allow = `${role('assistant-permission')}?.querySelector('[data-option-id=allow]')`;
  await waitForChat(`!!${allow}`, 'Approval was not exposed');
  assert.equal(await js(role('assistant-permission') + ".textContent.includes('Read a file outside the film')"), true);
  await js(`${allow}.focus()`);
  for (const type of ['keyDown', 'keyUp']) wc.sendInputEvent({ type, keyCode: 'Space' });
  await waitForChat(`(${assistantText}).includes('Permission received.')`, 'Approval did not resume the turn');
  const tools = "document.querySelector('[data-slot=tool-group]')";
  await waitForChat(`${tools}?.textContent.includes('2 tool calls')`, 'Adjacent tool calls did not group');
  assert.equal(await js(`${tools}.textContent.includes('2 done')`), true, 'Tool status updates should reach the group');
  assert.equal(await js(`${tools}.textContent.includes('List film files')`), false, 'Tool details should start collapsed');
  await js(`${tools}.querySelector('button').click()`);
  assert.equal(await js(`${tools}.textContent.includes('List film files')`), true, 'Opening the group should reveal tool titles');

  await waitForChat(`!${modelPicker}.disabled`, 'The model picker did not become available');
  await js(`${modelPicker}.click()`);
  await js(`Array.from(${modelOptions}.querySelectorAll('button')).find(button => button.textContent.includes('Fast test model')).click()`);
  await waitForChat(`${modelPicker}.textContent === 'Fast test model' && !${modelPicker}.disabled`, 'The agent did not confirm the model change');

  const cancelPrompt = 'Wait for cancellation.';
  await send(cancelPrompt);
  await waitForChat(`(${assistantText}).includes('Waiting for Stop.')`, 'The second turn did not start');
  const reasoningTrigger = "document.querySelector('[data-slot=reasoning-panel] button')";
  await waitForChat(`${reasoningTrigger}?.getAttribute('aria-expanded') === 'true' && ${reasoningTrigger}.textContent.includes('Thinking…')`,
    'Streaming reasoning should open automatically');
  await js(`${role('assistant-stop')}.click()`);
  await waitForChat(`!${modelPicker}.disabled`, 'The turn did not stop');
  await waitForChat(`${reasoningTrigger}?.getAttribute('aria-expanded') === 'false'`, 'Reasoning should collapse when the turn stops');
  await js(`${reasoningTrigger}.click()`);
  assert.equal(await js(`document.querySelector('[data-slot=reasoning-panel]').innerText.includes('Checking what to read next.')`), true,
    'Opening the disclosure should reveal the streamed reasoning');

  await reopenAssistant();
  await waitForChat(`${agents}?.value === 'codex' && !${agents}.disabled`, 'The agent picker should return in a fresh chat');
  assert.equal(await js(assistantText), '', 'The fresh chat should have an empty transcript');
  await js(`(() => {
    const select = ${role('assistant-agent')};
    select.value = 'claude';
    select.dispatchEvent(new Event('change', { bubbles: true }));
  })()`);
  await waitForChat(`${agents}.value === 'claude' && !${agents}.disabled`, 'Claude Code was not selected');
  await waitFor(() => viewer.executeJavaScript(`${launcherImage}?.naturalWidth > 0 &&
    ${launcherImage}.src.endsWith('/claude.svg') && ${launcher}.getAttribute('aria-label') === 'Open Claude Code Assistant'`),
  'The launcher did not update to the Claude symbol');
  assert.equal(await js(`${agents}.parentElement.querySelector('img').src.endsWith('/claude.svg')`), true,
    'The composer should show the Claude symbol for Claude Code');
  assert.equal(readFileSync(join(app.getPath('userData'), 'assistant-agent'), 'utf8').trim(), 'claude',
    'N4 should persist the last picked agent in the app profile');
  const claudePrompt = 'Tell me about this folder.';
  await send(claudePrompt);
  await waitForChat(`(${assistantText}).includes('Claude Code response.')`, 'Claude Code did not answer');
  assert.equal(await js(`${modelPicker}.textContent`), 'Default model', 'An agent without model choices should keep its default');

  assert.deepEqual(readFileSync(launchLog, 'utf8').trim().split('\n'), ['codex-acp', 'claude-agent-acp']);
  const journal = readFileSync(join(temp, 'requests.jsonl'), 'utf8').trim().split('\n').map(line => JSON.parse(line));
  const sessions = journal.filter(entry => entry.method === 'session/new');
  assert.deepEqual(sessions.map(({ agent, cwd, params }) => ({ agent, cwd, params })), [
    { agent: 'codex-acp', cwd: film, params: { cwd: film, mcpServers: [] } },
    { agent: 'claude-agent-acp', cwd: film, params: { cwd: film, mcpServers: [] } },
  ]);
  for (const [agent, value] of [['codex-acp', 'agent'], ['claude-agent-acp', 'auto']]) {
    const entries = journal.filter(entry => entry.agent === agent);
    const index = entries.findIndex(entry => entry.method === 'session/new');
    assert.equal(entries[index + 1]?.method, 'session/set_config_option');
    assert.deepEqual(entries[index + 1].params, { sessionId: `${agent}-test-session`, configId: 'mode', value });
    assert.equal(entries[index + 2]?.method, 'session/prompt');
  }
  const changes = journal.filter(entry => entry.method === 'session/set_config_option' && entry.params.configId === 'model');
  assert.deepEqual(changes.map(entry => entry.params), [
    { sessionId: 'codex-acp-test-session', configId: 'model', value: 'fast-model' },
  ]);
  const firstTurn = journal.findIndex(entry => entry.params?.prompt?.[0]?.text === firstPrompt);
  const secondTurn = journal.findIndex(entry => entry.params?.prompt?.[0]?.text === cancelPrompt);
  assert.ok(firstTurn < journal.indexOf(changes[0]) && journal.indexOf(changes[0]) < secondTurn);
  const prompts = journal.filter(entry => entry.method === 'session/prompt');
  assert.deepEqual(prompts.map(entry => entry.params), [
    { sessionId: 'codex-acp-test-session', prompt: [{ type: 'text', text: firstPrompt }] },
    { sessionId: 'codex-acp-test-session', prompt: [{ type: 'text', text: cancelPrompt }] },
    { sessionId: 'claude-agent-acp-test-session', prompt: [{ type: 'text', text: claudePrompt }] },
  ]);
  assert.deepEqual(journal.find(entry => entry.id === 'test-permission')?.result?.outcome,
    { outcome: 'selected', optionId: 'allow' });
  assert.deepEqual(journal.find(entry => entry.method === 'session/cancel')?.params,
    { sessionId: 'codex-acp-test-session' });
  await reopenAssistant();
  await waitForChat(`${agents}?.value === 'claude'`, 'A fresh chat should default to the last picked agent');
  const reopenedClosed = once(assistant, 'closed');
  win.close();
  await reopenedClosed;
  console.log('Electron assistant discovered agents, preserved and changed ACP models, grouped tool calls, streamed reasoning, selected auto review, handled an approval, and cancelled a turn.');
}

app.once('browser-window-created', (_, win) => win.webContents.once('did-finish-load', () => {
  run(win).catch(error => {
    console.error(error);
    app.once('before-quit', event => { event.preventDefault(); app.exit(1); });
    win.close();
  });
}));
require('../dist/main.cjs');
