// Run after just host-build with pnpm exec electron hosts/electron/test/electron-assistant.cjs.
const { app } = require('electron');
const assert = require('node:assert/strict');
const { spawnSync } = require('node:child_process');
const { once } = require('node:events');
const { cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, realpathSync, rmSync, writeFileSync } = require('node:fs');
const { tmpdir } = require('node:os');
const { join, resolve } = require('node:path');
const { setTimeout: delay } = require('node:timers/promises');
const { pathToFileURL } = require('node:url');

const [scenario, root] = process.argv.slice(2);
const chatDraft = 'An unsent draft in Assistant.';
const externalPrompt = 'Review these external references.';
const fileName = 'Review notes (#1).txt';
const folderName = 'Reference folder';
const removeName = 'Remove before sending.txt';
const draftRaceProfile = 'draft-races-profile';
const goneChat = { id: 'gone-chat', agent: 'codex', sessionId: 'gone-session-id', draft: 'Saved draft for unavailable chat', title: 'Gone chat', viewedAt: 0 };
const temporaryChat = { id: 'temporary-chat', agent: 'codex', sessionId: 'temporary-session-id', draft: '', title: 'Temporary chat', viewedAt: 0 };

function externalReferences(temp) {
  return [
    { kind: 'file', name: fileName, path: join(temp, fileName) },
    { kind: 'folder', name: folderName, path: join(temp, folderName) },
  ];
}

function verifyResourceLinks(blocks, references) {
  assert.deepEqual(blocks.map(({ type, name, uri }) => ({ type, name, uri })), references.map(({ kind, name, path }) => ({
    type: 'resource_link',
    name,
    uri: pathToFileURL(kind === 'folder' ? `${path}/` : path).href.replaceAll('(', '%28').replaceAll(')', '%29'),
  })));
}

function runScenarios() {
  const temp = realpathSync(mkdtempSync(join(tmpdir(), 'n4-assistant-')));
  const fakeAdapter = readFileSync(join(__dirname, 'fake-acp.cjs'), 'utf8');
  const launchLog = join(temp, 'launches.txt');
  const claudeCLI = join(temp, 'claude');
  try {
    writeFileSync(join(temp, fileName), 'External reference for the Assistant test.');
    writeFileSync(join(temp, removeName), 'This file should stay out of the prompt.');
    mkdirSync(join(temp, folderName));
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
    for (const test of ['codex', 'codex-restart', 'codex-draft-races', 'codex-queue', 'claude']) {
      if (test !== 'codex-restart') {
        cpSync(resolve(__dirname, '../../../examples/signal-atlas'), join(temp, `${test}-film`), { recursive: true });
      }
      const child = spawnSync(process.execPath, [__filename, test, temp], { encoding: 'utf8', timeout: 60_000 });
      if (child.error) throw child.error;
      assert.equal(child.status, 0, `${test} failed\n${child.stdout}\n${child.stderr}`);
      process.stdout.write(child.stdout);
      if (test === 'codex') {
        const { file, state } = savedRegistry(temp);
        assert.equal(state.chats.length, 1, 'The first project should save its sole chat');
        assert.equal(state.chats[0].draft, chatDraft);
        assert.deepEqual(state.chats[0].draftAttachments, externalReferences(temp));
        assert.equal(state.primaryId, state.chats[0].id);
        assert.ok(state.chats[0].sessionId, 'The registry should keep the ACP session ID');
        writeFileSync(file, JSON.stringify({ ...state, chats: [...state.chats, goneChat, temporaryChat] }));
      }
    }
  } finally {
    rmSync(temp, { recursive: true, force: true });
  }
  app.exit(0);
}

function readJournal(temp, agent) {
  const log = readFileSync(join(temp, 'requests.jsonl'), 'utf8');
  return log.slice(0, log.lastIndexOf('\n')).split('\n').filter(Boolean)
    .map(line => JSON.parse(line)).filter(entry => entry.agent === agent);
}

function savedRegistry(temp, profile = 'profile') {
  const folder = join(temp, profile, 'assistant-chats');
  const files = readdirSync(folder).filter(file => file.endsWith('.json'));
  assert.equal(files.length, 1, 'Only the first project should have written a registry');
  const file = join(folder, files[0]);
  const state = JSON.parse(readFileSync(file, 'utf8'));
  assert.equal(state.version, 2);
  assert.ok(Object.keys(state).every(key => ['version', 'chats', 'primaryId'].includes(key)),
    'The saved project should only contain chat list state');
  for (const chat of state.chats) {
    assert.ok(Object.keys(chat).every(key =>
      ['id', 'agent', 'sessionId', 'draft', 'draftAttachments', 'title', 'viewedAt', 'archived', 'unavailable'].includes(key)),
    'The saved chat should only contain list metadata, adapter, session ID and draft');
  }
  return { file, state };
}

function checkSession(journal, agent, film, mode) {
  const sessions = journal.filter(entry => entry.method === 'session/new');
  assert.deepEqual(sessions.map(({ agent, cwd, params }) => ({ agent, cwd, params })), [
    { agent, cwd: film, params: { cwd: film, mcpServers: [] } },
  ]);
  const index = journal.indexOf(sessions[0]);
  assert.equal(journal[index + 1]?.method, 'session/set_config_option');
  const { sessionId } = journal[index + 1].params;
  assert.ok(sessionId.startsWith(`${agent}-test-session-`));
  assert.deepEqual(journal[index + 1].params, { sessionId, configId: 'mode', value: mode });
  assert.equal(journal[index + 2]?.method, 'session/prompt');
  return sessionId;
}

async function run(win, film, temp) {
  const viewer = win.webContents;
  viewer.setBackgroundThrottling(false);
  app.focus({ steal: true }); win.show(); win.focus();
  const role = name => `document.querySelector('[data-role=${name}]')`;
  const viewerJs = code => viewer.executeJavaScript(code);
  const launchLog = join(temp, 'launches.txt');
  const assistantText = `Array.from(document.querySelectorAll('[data-role=assistant-message][data-message-role=assistant]')).map(node => node.innerText).join(' ')`;
  async function waitFor(check, message) {
    for (let i = 0; i < 300; i++) {
      const value = await check();
      if (value) return value;
      await delay(40);
    }
    throw Error(message);
  }
  const waitForEditor = (condition, message) => waitFor(() => viewerJs(condition), message);

  const comment = role('editor-comment');
  const commentAction = role('editor-comment-action');
  const commentInput = role('editor-comment-input');
  const commentMarker = role('editor-comment-marker');
  const commentOverlay = role('editor-comment-overlay');
  const commentRegion = role('editor-comment-region');
  const commentSend = role('editor-comment-send');
  const commentStatus = role('editor-comment-status');
  const commentVisible = `!!${comment}?.getClientRects().length`;
  const markerVisible = `!!${commentMarker}?.getClientRects().length`;
  const regionVisible = `!!${commentRegion}?.getClientRects().length`;
  const overlayOpen = `${commentOverlay}?.matches(':popover-open')`;
  const preview = role('preview');
  const previewPane = role('preview-pane');
  const commentTool = `${previewPane}.hasAttribute('data-comment-tool')`;
  const zoom = role('zoom');
  const clipFirstLine = 'Check the second occurrence of the survey.';
  const clipSecondLine = 'Compare it with the first occurrence.';
  const notes = {
    layer: 'Explain this status light.',
    clip: `${clipFirstLine}\n${clipSecondLine}`,
    media: 'Describe this sound source.',
    region: 'What is inside this rectangle?',
    stale: 'Keep this note if the target changes.',
  };
  const pictureBounds = () => viewerJs(`${preview}.getBoundingClientRect().toJSON()`);
  const picturePoint = (box, x, y) => ({ x: Math.round(box.x + x * box.width / 960), y: Math.round(box.y + y * box.height / 540) });
  const editorState = () => viewerJs("window.n4Viewer.editor({op:'getState'}).then(reply => reply.result)");
  // Send real renderer input even while the floating Assistant owns native macOS focus.
  const editorInput = viewer.debugger;
  const mouse = (type, point, button = 'left') => editorInput.sendCommand('Input.dispatchMouseEvent', {
    type, ...point, button, buttons: type === 'mouseReleased' ? 0 : button === 'left' ? 1 : button === 'right' ? 2 : 0,
    clickCount: type === 'mouseMoved' ? 0 : 1,
  });
  async function click(point, button) {
    for (const type of ['mousePressed', 'mouseReleased']) await mouse(type, point, button);
  }
  async function key(name, { shift = false } = {}) {
    const namedKeyCode = { Escape: 27, Enter: 13 }[name];
    const key = namedKeyCode ? name : name.toLowerCase();
    const code = namedKeyCode ? name : `Key${name}`;
    const windowsVirtualKeyCode = namedKeyCode ?? name.charCodeAt(0);
    const modifiers = shift ? 8 : 0;
    const params = { key, code, windowsVirtualKeyCode, modifiers };
    const press = name === 'Enter' ? { type: 'keyDown', text: '\r', unmodifiedText: '\r' } : { type: 'rawKeyDown' };
    await editorInput.sendCommand('Input.dispatchKeyEvent', { ...params, ...press });
    await editorInput.sendCommand('Input.dispatchKeyEvent', { ...params, type: 'keyUp' });
  }

  async function openComment(point) {
    await click(point, 'right');
    await waitForEditor(`!!${commentAction}?.getClientRects().length`, 'The comment action did not open');
    await viewerJs(`${commentAction}.click()`);
    await waitFor(async () => {
      const { visible, warning } = await viewerJs(`({
        visible: ${commentVisible}, warning: ${role('status-bar')}.textContent.trim(),
      })`);
      if (!visible && warning.startsWith('The editor could not capture')) throw Error(warning);
      return visible;
    }, 'The comment composer did not open');
  }

  async function writeComment(text) {
    await waitForEditor(commentVisible, 'The comment composer is unavailable');
    await viewerJs(`${commentInput}.focus()`);
    await editorInput.sendCommand('Input.insertText', { text });
    await waitForEditor(`${commentInput}?.value === ${JSON.stringify(text)} && !${commentSend}.disabled`, 'The comment text is not ready');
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
  const assistant = await openAssistant();
  assert.equal(assistant.getParentWindow(), win, 'The assistant must float over its editor');
  assert.equal(assistant.isModal(), false, 'The editor must stay interactive');
  assert.equal(assistant.isAlwaysOnTop(), false, 'The assistant must stay within the app window stack');
  assert.equal(await viewer.executeJavaScript(`!!${role('assistant-pane')}`), false, 'The viewer should have no inline chat');

  win.focus();
  await waitFor(() => win.isFocused(), 'The editor could not take focus while the assistant was open');
  await viewer.executeJavaScript(`${launcher}.click()`);
  await waitFor(() => assistant.isFocused(), 'The launcher did not focus the existing assistant window');
  assert.deepEqual(win.getChildWindows().map(child => child.id), [assistant.id], 'The launcher created another assistant window');

  const wc = assistant.webContents;
  const js = code => wc.executeJavaScript(code);
  const waitForChat = (condition, message) => waitFor(() => js(condition), message);
  const dropzone = `document.querySelector('.assistant-dropzone[data-active="true"]')`;
  const draftFileChips = '.assistant-composer .assistant-file-reference';
  const references = externalReferences(temp);
  function hasChips(selector, names) {
    return `(() => {
      const chips = Array.from(document.querySelectorAll(${JSON.stringify(selector)}));
      const names = ${JSON.stringify(names)};
      return chips.length === names.length && names.every(name => chips.some(chip => chip.textContent.includes(name)));
    })()`;
  }
  function showsExternalMessage(prompt) {
    return `Array.from(document.querySelectorAll('[data-message-role=user]')).some(message =>
      message.textContent.includes(${JSON.stringify(prompt)}) &&
      ${JSON.stringify(references.map(file => file.name))}.every(name =>
        Array.from(message.querySelectorAll('.assistant-file-reference')).some(chip => chip.textContent.includes(name))))`;
  }
  async function dragFiles(selector, files, finish = 'drop') {
    if (!wc.debugger.isAttached()) wc.debugger.attach('1.3');
    const point = await js(`(() => {
      const box = document.querySelector(${JSON.stringify(selector)}).getBoundingClientRect();
      return { x: Math.floor(box.left + box.width / 2), y: Math.floor(box.top + box.height / 2) };
    })()`);
    const data = { items: [], files, dragOperationsMask: 1 };
    const drag = (type, target = point) => wc.debugger.sendCommand('Input.dispatchDragEvent', { type, ...target, data });
    await drag('dragEnter');
    await drag('dragOver');
    await waitForChat(`!!${dropzone}?.getClientRects().length`, `Dragging files over ${selector} should highlight the window`);
    if (finish === 'dragCancel') {
      // CDP ends the source on dragCancel. Expose a strip outside the full-window target to exercise dragleave.
      const shellStyle = `document.querySelector('.assistant-shell').style`;
      await js(`${shellStyle}.marginLeft = '8px'`);
      try {
        await drag('dragOver', { x: 2, y: point.y });
        await drag('dragCancel');
      } finally {
        await js(`${shellStyle}.removeProperty('margin-left')`);
      }
    } else {
      await drag('drop');
    }
    await waitForChat(`!${dropzone}`, `${finish} should clear the window highlight`);
  }
  async function hideAssistant({ focusEditor = true } = {}) {
    assistant.close();
    assert.equal(assistant.isDestroyed(), false, 'Closing Assistant should keep its chat alive');
    await waitFor(() => !assistant.isVisible(), 'Closing Assistant should hide it');
    assert.equal(win.isDestroyed(), false, 'Closing Assistant should leave the editor open');
    if (focusEditor) {
      win.focus();
      await waitFor(() => win.isFocused(), 'The editor did not regain focus after hiding Assistant');
    }
  }
  async function reopenAssistant() {
    assert.equal((await openAssistant()).id, assistant.id, 'Reopening Assistant should reuse the same chat window');
    await waitFor(() => assistant.isFocused(), 'Reopening Assistant should focus it');
  }
  async function closeProject({ quit = false } = {}) {
    if (editorInput.isAttached()) editorInput.detach();
    if (wc.debugger.isAttached()) wc.debugger.detach();
    if (quit) assert.equal(assistant.isVisible(), true, 'Test app quit with Assistant visible');
    else await hideAssistant({ focusEditor: false });
    const closed = once(assistant, 'closed');
    if (quit) app.quit();
    else win.close();
    await closed;
    assert.equal(assistant.isDestroyed(), true, 'Leaving the project should destroy its Assistant');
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
  const modelPicker = role('assistant-model');
  const attachments = '[data-role=assistant-editor-context]';
  const queueItems = `Array.from(document.querySelectorAll('[data-role=assistant-queue-item]'))`;
  const queuedRow = text => `${queueItems}.find(row => row.innerText.includes(${JSON.stringify(text)}))`;
  const queueControl = (text, action) => `${queuedRow(text)}?.querySelector('[data-role=assistant-queue-${action}]')`;
  async function sendComment(total, title, withEnter = false) {
    if (withEnter) await key('Enter');
    else await viewerJs(`${commentSend}.click()`);
    await waitForEditor(`!(${commentVisible}) && !(${markerVisible}) && !(${regionVisible})`,
      'The accepted editor comment did not clear its draft and overlay');
    await waitForChat(`document.querySelectorAll('${attachments}').length === ${total} && !${modelPicker}.disabled`,
      'The editor comment did not appear in Assistant');
    assert.match(await js(`Array.from(document.querySelectorAll('${attachments}')).at(-1).textContent`), title);
  }

  if (scenario === 'codex-restart') {
    await waitForChat(`!${agents} && (${assistantText}).includes('Permission received.') &&
      (${assistantText}).includes('Replayed from the fake agent.') &&
      ${role('assistant-input')}.value === ${JSON.stringify(chatDraft)} &&
      ${modelPicker}.textContent === 'Fast test model'`, 'Restart did not replay the transcript and model or restore the local draft');
    assert.equal(await js(`document.querySelectorAll('${attachments}').length`), 4,
      'Restart should restore editor context attachments');
    await waitForChat(showsExternalMessage(externalPrompt), 'Restart should replay sent file and folder references from ACP');
    await waitForChat(hasChips(draftFileChips, [fileName, folderName]), 'Restart should restore draft references');

    editorInput.attach('1.3');
    const restartComment = 'Locate this layer in the restored chat.';
    await openComment(picturePoint(await pictureBounds(), 600, 300));
    await writeComment(restartComment);
    await sendComment(5, /Synthetic bathymetry/i);
    assert.equal(await js(`${role('assistant-input')}.value`), chatDraft, 'A comment after restart displaced the restored draft');
    assert.equal(await js(hasChips(draftFileChips, [fileName, folderName])), true,
      'Editor comments should leave staged external references for the chat draft');
    await waitForChat(`!${role('assistant-send')}.disabled`, 'Cannot send the restored draft');
    await js(`${role('assistant-send')}.click()`);
    await waitForChat(`(${assistantText}).includes('Resumed Codex response.') && !${modelPicker}.disabled`,
      'The restarted chat did not continue the Codex session');
    assert.equal(await js(showsExternalMessage(chatDraft)), true, 'Sending the restored draft should show its references');
    assert.equal(await js(`(${assistantText}).split('Permission received.').length - 1`), 1,
      'The replayed response should not duplicate the restored transcript');
    assert.equal(await js(`Array.from(document.querySelectorAll('[data-message-role=user]'))
      .filter(node => node.innerText === 'What is in this project?').length`), 1,
      'The replayed prompt should not duplicate the restored transcript');
    assert.equal(await js(`${modelPicker}.textContent`), 'Fast test model', 'Resuming should preserve the selected model');

    const journal = readJournal(temp, 'codex-acp');
    const firstSession = checkSession(journal, 'codex-acp', film, 'agent');
    const loads = journal.filter(entry => entry.method === 'session/load');
    assert.deepEqual(loads.map(({ cwd, params }) => ({ cwd, params })), [{
      cwd: film, params: { cwd: film, sessionId: firstSession, mcpServers: [] },
    }], 'The restarted process should resume the same ACP session');
    const resumed = journal.slice(journal.indexOf(loads[0]) + 1)
      .filter(entry => entry.method === 'session/prompt').map(entry => entry.params);
    assert.deepEqual(resumed.map(({ sessionId, prompt }) => [sessionId, prompt[0].text]), [
      [firstSession, restartComment],
      [firstSession, chatDraft],
    ], 'Editor comments and typed messages should share the restored ACP session');
    assert.equal(resumed[0].prompt.some(part => part.type === 'resource_link'), false,
      'An editor comment should leave the typed draft references unsent');
    assert.equal(JSON.parse(resumed[0].prompt[1].resource.text).targets[0].occurrence, 'V1:survey@0');
    verifyResourceLinks(resumed[1].prompt.slice(1), references);

    const list = role('assistant-chat-list');
    const row = title => `Array.from(document.querySelectorAll('[data-role=assistant-chat-row]'))
      .find(item => item.querySelector('[data-role=assistant-open-chat]')?.textContent.includes(${JSON.stringify(title)}))`;
    const rowControl = (title, control) => `(${row(title)})?.querySelector('[data-role=${control}]')`;
    async function back() {
      await js(`${role('assistant-chat-back')}.click()`);
      await waitForChat(`!!${list}`, 'Back should show the chat list');
    }
    async function viewChat(title) {
      const button = rowControl(title, 'assistant-open-chat');
      await waitForChat(`!!${button}`, `The chat list should show ${title}`);
      await js(`${button}.click()`);
      await waitForChat(`!${list}`, `Opening ${title} should hide the chat list`);
    }
    async function sendWhileListing(text) {
      await openComment(picturePoint(await pictureBounds(), 600, 300));
      await writeComment(text);
      await viewerJs(`${commentSend}.click()`);
      await waitForEditor(`!(${commentVisible})`, 'The primary chat did not accept an editor comment');
      assert.equal(await js(`!!${list}`), true, 'An editor comment should leave the chat list visible');
      const sent = await waitFor(() => readJournal(temp, 'codex-acp').find(entry =>
        entry.method === 'session/prompt' && entry.params.prompt[0].text === text),
      'The editor comment did not reach the agent');
      assert.equal(sent.params.sessionId, firstSession, 'The most recently viewed chat should receive the editor comment');
    }

    const firstTitle = 'What is in this project?';
    const secondTitle = 'A second project chat.';
    const secondDraft = 'A separate draft for the second chat.';
    await back();
    await js(`${role('assistant-new-chat')}.click()`);
    await waitForChat(`${agents}?.value === 'codex' && !${list}`, 'New Chat should open a fresh chat with the agent picker');
    assert.equal(await js(assistantText), '', 'A new chat should start with an empty transcript');
    await send(secondTitle);
    await waitForChat(`(${assistantText}).includes('New Codex response.') && !${modelPicker}.disabled`, 'The second chat did not start');
    await js(`${role('assistant-input')}.focus()`);
    await wc.insertText(secondDraft);
    await back();
    await waitForChat(`(${row(secondTitle)})?.dataset.primary === 'true'`, 'A new viewed chat should become primary');
    await viewChat(firstTitle);
    await waitForChat(`(${assistantText}).includes('Resumed Codex response.') && !${modelPicker}.disabled`, 'The first chat did not reopen');
    assert.equal(await js(`${role('assistant-input')}.value`), '', 'The second chat draft should stay separate');
    await back();
    await waitForChat(`(${row(firstTitle)})?.dataset.primary === 'true'`, 'Viewing a previous chat should make it primary');
    await sendWhileListing('A comment while the chat list is visible.');
    await hideAssistant();
    await sendWhileListing('A comment while the Assistant window is hidden.');
    assert.equal(assistant.isVisible(), false, 'A routed comment should leave Assistant hidden');
    await reopenAssistant();
    await viewChat(firstTitle);
    await waitForChat(`!!document.querySelector('[data-message-role=user]') &&
      Array.from(document.querySelectorAll('[data-message-role=user]')).some(node => node.innerText.includes('while the Assistant window is hidden.'))`,
    'The primary chat should show the comment sent while hidden');

    await back();
    await js(`${rowControl(secondTitle, 'assistant-archive-chat')}.click()`);
    await waitForChat(`!!${rowControl(secondTitle, 'assistant-restore-chat')}`, 'Archiving should move the chat to the archived list');
    await js(`${list}.querySelector('details summary').click()`);
    await waitForChat(`!!${rowControl(secondTitle, 'assistant-restore-chat')}?.getClientRects().length &&
      !${rowControl(secondTitle, 'assistant-restore-chat')}.disabled`,
      'The archived list should expose Restore');
    await js(`${rowControl(secondTitle, 'assistant-restore-chat')}.click()`);
    await waitForChat(`!!${rowControl(secondTitle, 'assistant-archive-chat')} && !${rowControl(secondTitle, 'assistant-archive-chat')}.disabled`,
      'An archived chat should be restorable');
    await viewChat(secondTitle);
    await waitForChat(`${role('assistant-input')}.value === ${JSON.stringify(secondDraft)}`, 'Restore should preserve the chat-specific draft');
    await back();
    const sessions = readJournal(temp, 'codex-acp');
    assert.equal(sessions.filter(entry => entry.method === 'session/new').length, 2, 'New Chat should start a distinct ACP session');
    const second = sessions.find(entry => entry.method === 'session/prompt' && entry.params.prompt[0].text === secondTitle).params.sessionId;
    assert.notEqual(second, firstSession);
    await js(`${rowControl(secondTitle, 'assistant-delete-chat')}.click()`);
    await waitForChat(`!!${role('assistant-confirm-delete')}`, 'Deleting a saved chat should ask for confirmation');
    await js(`${role('assistant-confirm-delete')}.click()`);
    await waitForChat(`!(${row(secondTitle)})`, 'Deleting a saved chat should remove its list entry');
    const deletes = readJournal(temp, 'codex-acp').filter(entry => entry.method === 'session/delete');
    assert.deepEqual(deletes.map(entry => entry.params), [{ sessionId: second }]);
    await waitForChat(`(${row(firstTitle)})?.dataset.primary === 'true'`, 'Deleting the primary chat should fall back to the previous viewed chat');

    await viewChat(temporaryChat.title);
    await waitForChat(`document.body.innerText.includes('Temporary agent failure')`, 'Temporary load errors should be visible');
    assert.equal(await js(`!!${role('assistant-chat-unavailable')}`), false, 'A temporary agent failure should not mark the chat unavailable');
    await back();
    await viewChat(firstTitle);
    await waitForChat(`!!${role('assistant-input')}`, 'The healthy chat should reopen before checking the missing one');
    await back();
    await viewChat(goneChat.title);
    await waitForChat(`!!${role('assistant-chat-unavailable')}`, 'A confirmed missing session should show the unavailable chat state');
    assert.ok(await waitFor(() => savedRegistry(temp).state.chats.find(chat => chat.id === goneChat.id)?.unavailable,
      'The missing status should be remembered in the chat list'));
    assert.ok(!savedRegistry(temp).state.chats.find(chat => chat.id === temporaryChat.id)?.unavailable,
      'Temporary connection errors should not persist as unavailable chats');
    await back();
    await waitForChat(`(${row(firstTitle)})?.dataset.primary === 'true'`, 'A missing primary chat should fall back to the previous viewed chat');
    await sendWhileListing('A comment after the most recently opened chat was unavailable.');
    await viewChat(goneChat.title);
    await waitForChat(`!!${role('assistant-chat-unavailable')}`, 'The unavailable chat should remain viewable');
    await back();
    await waitForChat(`(${row(firstTitle)})?.dataset.primary === 'true'`, 'Viewing a known unavailable chat should preserve the primary chat');
    await closeProject();
    console.log('Electron Assistant replayed ACP history after restart, managed separate chats, and routed comments to the viewed chat while listing or hidden.');
    return;
  }

  if (scenario === 'codex-draft-races') {
    const chat = role('assistant-chat');
    const list = role('assistant-chat-list');
    const chatId = id => `${chat}?.dataset.chatId === ${JSON.stringify(id)}`;
    async function back() {
      await js(`${role('assistant-chat-back')}.click()`);
      await waitForChat(`!!${list}`, 'Back should show the chat list');
    }
    async function selectChat(id) {
      const button = `document.querySelector('[data-chat-id="${id}"] [data-role=assistant-open-chat]')`;
      await waitForChat(`!!${button}`, 'The chat should appear in the list');
      await js(`${button}.click()`);
      await waitForChat(`!${list}`, 'Opening the chat should hide the list');
    }

    await waitForChat(`${agents}?.value === 'codex'`, 'The race test needs an empty Codex chat');
    const firstId = await js(`${chat}.dataset.chatId`);
    await dragFiles('.assistant-header', [references[0].path]);
    await waitForChat(hasChips(draftFileChips, [fileName]), 'The first chat should stage the file');
    const barrier = join(temp, 'pause-new-session');
    const firstPrompt = 'Open this file after connecting.';
    writeFileSync(barrier, '');
    try {
      await send(firstPrompt);
      await waitFor(() => readJournal(temp, 'codex-acp').some(entry =>
        entry.cwd === film && entry.method === 'session/new'), 'The first message did not begin connecting');
      await back();
      await selectChat(firstId);
    } finally {
      rmSync(barrier, { force: true });
    }
    await waitForChat(`(${assistantText}).includes('Received external references.') && !${modelPicker}.disabled`,
      'The first message did not finish after reopening its connecting chat');
    assert.equal(await js(`${role('assistant-input')}.value`), '', 'Reopening a connecting chat must not restore submitted text');
    assert.equal(await js(hasChips(draftFileChips, [])), true, 'Reopening a connecting chat must not restore submitted files');

    await back();
    await js(`${role('assistant-new-chat')}.click()`);
    await waitForChat(`${agents}?.value === 'codex' && !!${chat}`, 'A second chat is needed for the drop race');
    const secondId = await js(`${chat}.dataset.chatId`);
    assert.notEqual(secondId, firstId);
    await back();
    await selectChat(firstId);
    await waitForChat(chatId(firstId), 'The original chat should reopen before dropping');

    const fs = require('node:fs/promises');
    const stat = fs.stat;
    const dropped = references[1];
    const release = Promise.withResolvers();
    let resolvingDrop = false;
    fs.stat = async (path, ...options) => {
      if (path === dropped.path) {
        resolvingDrop = true;
        await release.promise;
      }
      return stat(path, ...options);
    };
    try {
      await dragFiles('.assistant-header', [dropped.path]);
      await waitFor(() => resolvingDrop, 'The dropped folder did not begin resolving');
      await back();
      await selectChat(secondId);
      await waitForChat(chatId(secondId), 'The second chat should open before the drop resolves');
    } finally {
      fs.stat = stat;
      release.resolve();
    }
    const saved = await waitFor(() => savedRegistry(temp, draftRaceProfile).state.chats.find(item =>
      item.id === firstId && item.draftAttachments?.length), 'A slow drop must persist for its original chat without reopening it');
    assert.deepEqual(saved.draftAttachments, [dropped]);
    assert.equal(await js(`${chatId(secondId)} && ${hasChips(draftFileChips, [])}`), true,
      'Resolving a slow drop must leave the second chat and its draft alone');
    await closeProject();
    console.log('Electron Assistant preserved drafts when reopening a connecting chat or navigating during a drop.');
    return;
  }

  if (scenario === 'codex-queue') {
    const input = role('assistant-input');
    const stop = role('assistant-stop');
    const submit = role('assistant-send');
    const stopOnly = `!!${stop} && !${submit}`;
    const sendOnly = `!!${submit} && !${stop}`;
    const chat = role('assistant-chat');
    const list = role('assistant-chat-list');
    const start = 'Keep this turn running for the queue test.';
    const first = 'Send the queued file first.';
    const second = 'Send this after the file.';
    const removed = 'Remove this queued message.';
    const injected = 'Adjust the active turn.';
    const missed = 'Send when a steer misses.';
    const userCount = text => `Array.from(document.querySelectorAll('[data-message-role=user]'))
      .filter(message => message.innerText.includes(${JSON.stringify(text)})).length`;
    const requests = () => readJournal(temp, 'codex-acp').filter(entry => entry.cwd === film);
    const prompts = () => requests().filter(entry => entry.method === 'session/prompt');
    async function queueMessage(text, click = false) {
      await js(`${input}.focus()`);
      await wc.insertText(text);
      await waitForChat(`${input}.value === ${JSON.stringify(text)} && ${sendOnly} && !${submit}.disabled`,
        'A draft should replace Stop with an enabled Send button');
      if (click) await js(`${submit}.click()`);
      else for (const type of ['keyDown', 'keyUp']) wc.sendInputEvent({ type, keyCode: 'Enter' });
      await waitForChat(`!!${queuedRow(text)} && !${input}.value && ${stopOnly}`,
        `Queuing ${text} should clear the draft and restore Stop`);
    }
    async function steer(text, checkAppearance = false) {
      const button = queueControl(text, 'steer');
      await waitForChat(`!!${button} && !${button}.disabled`, `The active agent should offer steering for ${text}`);
      if (checkAppearance) {
        assert.equal(await js(`${button}.textContent.trim()`), 'Steer');
        assert.ok(await js(`!!${button}.querySelector('svg')`), 'Steer should show an icon beside its label');
        wc.sendInputEvent({ type: 'mouseMove', x: 4, y: 4 });
        await waitForChat(`!${button}.matches(':hover')`, 'The pointer should start away from Steer');
        const idleBackground = await js(`getComputedStyle(${button}).backgroundColor`);
        const point = await js(`(() => {
          const button = ${button};
          button.scrollIntoView({ block: 'nearest' });
          const bounds = button.getBoundingClientRect();
          return { x: Math.round(bounds.left + bounds.width / 2), y: Math.round(bounds.top + bounds.height / 2) };
        })()`);
        wc.sendInputEvent({ type: 'mouseMove', ...point });
        await waitForChat(`${button}.matches(':hover') && getComputedStyle(${button}).backgroundColor !== ${JSON.stringify(idleBackground)}`,
          'Steer should have a distinct hover background');
      }
      await js(`${button}.click()`);
    }

    await waitForChat(`${agents}?.value === 'codex'`, 'The queue test needs an empty Codex chat');
    await waitForChat(`${sendOnly} && ${submit}.disabled`, 'An idle empty composer should show only disabled Send');
    const chatId = await js(`${chat}.dataset.chatId`);
    await send(start);
    await waitForChat(`(${assistantText}).includes('The queue test turn is running.') && ${stopOnly}`,
      'A running turn with an empty composer should show only Stop');
    await js(`${input}.focus()`);
    await wc.insertText('Temporary draft');
    await waitForChat(`${sendOnly} && !${submit}.disabled`, 'Typing during a reply should show only Send');
    await js(`${input}.select()`);
    for (const type of ['keyDown', 'keyUp']) wc.sendInputEvent({ type, keyCode: 'Backspace' });
    await waitForChat(`!${input}.value && ${stopOnly}`, 'Clearing the draft should restore Stop');
    await dragFiles('.assistant-header', [references[0].path]);
    await waitForChat(`${hasChips(draftFileChips, [fileName])} && !${input}.value && ${sendOnly} && !${submit}.disabled`,
      'A file-only draft should show only Send');
    await queueMessage(first, true);
    assert.equal(await js(`${queuedRow(first)}.textContent.includes(${JSON.stringify(fileName)})`), true,
      'A staged queue row should show its attachment');
    await queueMessage(removed);
    await queueMessage(second);
    await queueMessage(injected);
    assert.deepEqual(prompts().map(entry => entry.params.prompt[0].text), [start], 'Nothing queued should be sent during the active turn');

    await js(`${role('assistant-chat-back')}.click()`);
    await waitForChat(`!!${list}`, 'Back should show the chat list');
    await js(`${role('assistant-new-chat')}.click()`);
    await waitForChat(`${chat}?.dataset.chatId && ${chat}.dataset.chatId !== ${JSON.stringify(chatId)}`, 'A second chat did not open');
    assert.equal(await js(`${queueItems}.length`), 0, 'Another chat should have a separate queue');
    await js(`${role('assistant-chat-back')}.click()`);
    const original = `document.querySelector('[data-chat-id="${chatId}"] [data-role=assistant-open-chat]')`;
    await waitForChat(`!!${original}`, 'The original chat should be listed');
    await js(`${original}.click()`);
    await waitForChat(`${chat}?.dataset.chatId === ${JSON.stringify(chatId)} && ${queueItems}.length === 4`, 'Switching chats lost the original queue');
    await js(`${queueControl(removed, 'remove')}.click()`);
    await waitForChat(`!${queuedRow(removed)}`, 'The removed message should leave the queue');

    await js(`window.n4Assistant.steerQueued(${JSON.stringify(chatId)}, ${queuedRow(injected)}.dataset.queueId, 'previous-turn')`);
    assert.ok(await js(`!!${queuedRow(injected)}`), 'A steer for a previous turn should stay queued');
    assert.ok(!requests().some(entry => entry.method === '_session/steering'),
      'A stale Steer click must not target the active turn');
    await steer(injected, true);
    await waitForChat(`${userCount(injected)} === 1 && !${queuedRow(injected)} && !!${stop} &&
      (${assistantText}).includes('The active reply continued after steering.')`,
    'Steering should insert the user message once and keep the active reply streaming');
    await queueMessage(missed);
    await steer(missed);
    await waitForChat(`${queueItems}.length === 0 && !${stop} && ${userCount(missed)} === 1 &&
      ${userCount(first)} === 1 && ${userCount(second)} === 1`, 'After a missed steer the pending messages should send once each');

    const ordinary = prompts();
    assert.deepEqual(ordinary.map(entry => entry.params.prompt[0].text), [start, first, second, missed]);
    verifyResourceLinks(ordinary[1].params.prompt.slice(1), references.slice(0, 1));
    const sessionId = ordinary[0].params.sessionId;
    assert.ok(ordinary.every(entry => entry.params.sessionId === sessionId));
    assert.deepEqual(requests().filter(entry => entry.method === '_session/steering').map(entry => entry.params),
      [injected, missed].map(text => ({ sessionId, prompt: [{ type: 'text', text }],
        _meta: { steering: { idleBehavior: 'promptRequired' } } })));
    assert.equal(await js(userCount(injected)), 1, 'A successful steer should not be submitted again as a new turn');
    await closeProject();
    console.log('Electron Assistant queued across chat switches, retained file references, and handled injected and missed steers.');
    return;
  }

  if (scenario === 'claude') {
    await waitForChat(`${agents}?.value === 'codex' && ${claudeOption}?.disabled === false`,
      'The new project should offer Claude Code when its CLI is installed');
    assert.equal(await js(assistantText), '', 'A separate project should start with its own empty transcript');
    await js(`(() => {
      const select = ${agents};
      select.value = 'claude';
      select.dispatchEvent(new Event('change', { bubbles: true }));
    })()`);
    await waitForChat(`${agents}.value === 'claude' && !${agents}.disabled`, 'Claude Code was not selected');
    await waitForEditor(`${launcherImage}?.naturalWidth > 0 && ${launcherImage}.src.endsWith('/claude.svg') &&
      ${launcher}.getAttribute('aria-label') === 'Open Claude Code Assistant'`, 'The launcher did not update to the Claude symbol');
    assert.equal(await js(`${agents}.parentElement.querySelector('img').src.endsWith('/claude.svg')`), true,
      'The composer should show the Claude symbol for Claude Code');
    assert.equal(readFileSync(join(app.getPath('userData'), 'assistant-agent'), 'utf8').trim(), 'claude',
      'N4 should persist the last picked agent in the app profile');

    const prompt = 'Tell me about this folder.';
    await send(prompt);
    await waitForChat(`(${assistantText}).includes('Claude Code response.')`, 'Claude Code did not answer');
    assert.equal(await js(`${modelPicker}.textContent`), 'Default model', 'An agent without model choices should keep its default');
    editorInput.attach('1.3');
    const fallbackNote = 'Describe this layer when only text is supported.';
    await openComment(picturePoint(await pictureBounds(), 600, 300));
    await writeComment(fallbackNote);
    await sendComment(1, /Synthetic bathymetry/i);

    assert.deepEqual(readFileSync(launchLog, 'utf8').trim().split('\n').filter(name => name === 'claude-agent-acp'), ['claude-agent-acp']);
    const journal = readJournal(temp, 'claude-agent-acp');
    const sessionId = checkSession(journal, 'claude-agent-acp', film, 'auto');
    const [plain, fallback] = journal.filter(entry => entry.method === 'session/prompt').map(entry => entry.params);
    assert.deepEqual(plain, { sessionId, prompt: [{ type: 'text', text: prompt }] });
    assert.equal(fallback?.sessionId, sessionId);
    assert.deepEqual(fallback.prompt.map(part => part.type), ['text', 'text']);
    assert.equal(fallback.prompt[0].text, fallbackNote);
    assert.match(fallback.prompt[1].text, /^N4 editor context/);
    const fallbackContext = JSON.parse(fallback.prompt[1].text.split('\n')[1]);
    assert.equal(fallbackContext.projectFrame, 42);
    assert.equal(fallbackContext.targets[0].occurrence, 'V1:survey@0');
    await closeProject({ quit: true });
    console.log('A separate project initialized its own Claude Code chat and sent text-only editor context.');
    return;
  }

  await waitForChat(`${agents}?.value === 'codex' && ${claudeOption}?.disabled`,
    'The availability scan should select Codex and disable Claude Code when its CLI is missing');
  assert.equal(await js(`!!${agents}.closest('footer')`), true, 'The agent picker belongs in the composer');
  assert.equal(await js(`${agents}.parentElement.querySelector('img').src.endsWith('/openai.svg')`), true,
    'The composer should show the OpenAI symbol for Codex');
  assert.equal(await js(`${claudeOption}.textContent.includes('unavailable')`), true, 'The missing Claude Code CLI should be marked unavailable');
  assert.equal(await js(`!!${role('assistant-refresh-agents')}`), false, 'Agent availability should refresh when Assistant reopens');
  assert.equal(existsSync(launchLog), false, 'The initial scan should not launch an adapter');

  writeFileSync(join(temp, 'claude'), '#!/bin/sh\nexit 0\n', { mode: 0o755 });
  await hideAssistant();
  await reopenAssistant();
  await waitForChat(`${claudeOption}?.disabled === false`, 'Claude Code should become selectable after its CLI is installed');
  assert.equal(await js(`${agents}.value`), 'codex', 'Reopening should preserve the selected ready agent');
  assert.equal(existsSync(launchLog), false, 'Scanning on reopen should not launch an adapter');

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
  await hideAssistant();
  editorInput.attach('1.3');
  const fitted = await pictureBounds();
  await click(picturePoint(fitted, 600, 300));
  const original = await waitFor(async () => {
    const state = await editorState();
    const plateShown = await viewerJs(`document.querySelector('.n4-properties-title')?.textContent === 'Survey plate'`);
    return state.selection?.occurrence === 'V1:survey@0' && !state.viewportGesture && plateShown && state;
  }, 'The editor did not finish selecting the plate before commenting on another layer');
  const light = picturePoint(fitted, 46, 39);
  await openComment(light);
  await waitForEditor(`${overlayOpen} && ${commentOverlay}.contains(${comment}) &&
    ${commentOverlay}.contains(${commentMarker}) && ${markerVisible} && !(${regionVisible})`,
    'The point marker and composer should share the comment overlay');
  const pointMarker = await viewerJs(`${commentMarker}.getBoundingClientRect().toJSON()`);
  assert.ok(Math.abs(pointMarker.left - light.x) <= 2 && Math.abs(pointMarker.bottom - light.y) <= 2,
    'The point marker should anchor to the clicked location');
  await writeComment(notes.layer);
  await viewerJs(`${commentSend}.click()`);
  await waitForEditor(`!(${commentVisible}) && !(${markerVisible})`, 'Queuing the editor comment should clear the draft and overlay');

  await reopenAssistant();
  assert.equal(await js(`(${assistantText}).includes('Waiting for Stop.')`), true,
    'The streaming turn should remain in the transcript after reopening');
  await waitForChat(`!!${queuedRow(notes.layer)}`, 'A busy hidden chat should queue the editor comment');
  await js(`${role('assistant-stop')}.click()`);
  const resume = role('assistant-queue-resume');
  await waitForChat(`!${role('assistant-stop')} && !!${resume} && !${resume}.disabled`, 'Stop should pause the queued comment');
  await waitForChat(`${reasoningTrigger}?.getAttribute('aria-expanded') === 'false'`, 'Reasoning should collapse when the turn stops');
  await js(`${reasoningTrigger}.click()`);
  assert.equal(await js(`document.querySelector('[data-slot=reasoning-panel]').innerText.includes('Checking what to read next.')`), true,
    'Opening the disclosure should reveal the streamed reasoning');

  assert.equal(readJournal(temp, 'codex-acp').some(entry => entry.params?.prompt?.[0]?.text === notes.layer), false,
    'The editor comment should wait for Resume after Stop');
  await js(`${resume}.click()`);
  await waitForChat(`document.querySelectorAll('${attachments}').length === 1 && !${modelPicker}.disabled`,
    'The resumed editor comment did not appear in Assistant');
  assert.match(await js(`document.querySelector('${attachments}').textContent`), /Status light.*Frame 42/i);

  await dragFiles('.assistant-header', [join(temp, removeName)], 'dragCancel');
  assert.equal(await js(hasChips(draftFileChips, [])), true, 'Cancelling a drag should leave the draft empty');
  await dragFiles('.assistant-header', [references[0].path]);
  await waitForChat(hasChips(draftFileChips, [fileName]), 'Dropping on the header should stage the file');
  await dragFiles('.assistant-transcript', references.map(file => file.path));
  await waitForChat(hasChips(draftFileChips, [fileName, folderName]),
    'Dropping over the transcript should add the folder without duplicating the file');
  await dragFiles('[data-role=assistant-input]', [join(temp, removeName)]);
  await waitForChat(hasChips(draftFileChips, [fileName, folderName, removeName]), 'Dropping over the composer should stage the file');
  const removeButton = `document.querySelector(${JSON.stringify(`${draftFileChips} button[aria-label="Remove ${removeName}"]`)})`;
  await js(`${removeButton}.click()`);
  await waitForChat(hasChips(draftFileChips, [fileName, folderName]), 'Removing a draft reference should leave the other references staged');
  assert.equal(readJournal(temp, 'codex-acp').some(entry => entry.params?.prompt?.some(part => part.type === 'resource_link')), false,
    'Dropping external references should wait for Send');
  await send(externalPrompt);
  await waitForChat(`(${assistantText}).includes('Received external references.') && !${modelPicker}.disabled`,
    'The agent did not receive the external references');
  assert.equal(await js(showsExternalMessage(externalPrompt)), true, 'Sent references should appear in the user message');
  assert.equal(await js(hasChips(draftFileChips, [])), true, 'Sending should clear the staged references');

  await js(`${role('assistant-input')}.focus()`);
  await wc.insertText(chatDraft);
  await waitForChat(`${role('assistant-input')}.value === ${JSON.stringify(chatDraft)}`, 'The Assistant draft was not entered');
  await hideAssistant();
  const timeline = await viewerJs(`${role('timeline')}.getBoundingClientRect().toJSON()`);
  const clipFrame = 151;
  await openComment({ x: Math.round(timeline.x + (clipFrame + 0.5) * timeline.width / 192), y: Math.round(timeline.y + 26 + 56 + 28) });
  await writeComment(clipFirstLine);
  await key('Enter', { shift: true });
  await waitForEditor(`${commentVisible} && ${commentInput}.value === ${JSON.stringify(clipFirstLine + '\n')}`,
    'Shift+Enter should insert a newline and leave the comment composer open');
  await editorInput.sendCommand('Input.insertText', { text: clipSecondLine });
  await sendComment(2, /survey/i, true);
  assert.equal(assistant.isVisible(), false, 'An editor comment should leave the hidden Assistant hidden');
  await reopenAssistant();
  assert.equal(await js(`${role('assistant-input')}.value`), chatDraft, 'An editor comment displaced the chat draft');
  assert.equal(await js(`${modelPicker}.textContent`), 'Fast test model', 'Reopening should preserve the chosen model');
  assert.equal(await js(`(${assistantText}).includes('Permission received.')`), true, 'Reopening should preserve earlier responses');

  const soundItem = `document.querySelector('.n4-media-item[data-source="assets/pings.wav"]')`;
  const sound = await viewerJs(`(() => {
    const item = ${soundItem};
    item.scrollIntoView({block:'nearest'});
    const bounds = item.getBoundingClientRect();
    return {x: Math.round(bounds.x + bounds.width / 2), y: Math.round(bounds.y + bounds.height / 2)};
  })()`);
  await click(sound);
  await waitForEditor(`document.activeElement === ${soundItem} && ${soundItem}.getAttribute('aria-selected') === 'true'`,
    'Clicking a media item did not select and focus it');
  await key('C');
  await waitForEditor(`${commentTool} && ${role('media-pane')}.hasAttribute('data-comment-tool')`, 'C did not arm the comment tool');
  assert.match(await viewerJs(`getComputedStyle(${soundItem}).cursor`), /^url\(/, 'The comment tool should use its cursor over the media picker');
  assert.equal(await viewerJs(commentVisible), false, 'C should wait for a pointer target');
  await click(sound);
  await writeComment(notes.media);
  await sendComment(3, /pings/i);
  assert.equal(await viewerJs(commentTool), true, 'Sending a comment should leave the tool active');
  await key('V');
  await waitForEditor(`!(${commentTool})`, 'V did not restore the selection tool');
  assert.doesNotMatch(await viewerJs(`getComputedStyle(${soundItem}).cursor`), /^url\(/, 'V should restore the media picker cursor');
  await key('C');
  await waitForEditor(commentTool, 'C did not rearm the comment tool');
  await key('C');
  await waitForEditor(`!(${commentTool})`, 'C did not turn the comment tool off');

  await viewerJs(`(() => { const select = ${zoom}; select.focus(); select.value = '4'; select.dispatchEvent(new Event('change')); })()`);
  await waitForEditor(`${zoom}.dataset.level === '4'`, 'The editor did not zoom');
  const zoomed = await pictureBounds();
  const pane = await viewerJs(`${previewPane}.getBoundingClientRect().toJSON()`);
  const from = { x: Math.round(pane.x + pane.width * 0.65), y: Math.round(pane.y + pane.height * 0.68) };
  const to = { x: Math.round(pane.x + pane.width * 0.35), y: Math.round(pane.y + pane.height * 0.32) };
  await editorInput.sendCommand('Input.dispatchMouseEvent', { type: 'mouseWheel', ...from, deltaX: 0, deltaY: 60 });
  await waitFor(async () => Math.abs((await pictureBounds()).y - zoomed.y) > 10, 'The editor did not pan the zoomed view');
  const panned = await pictureBounds();
  const expectedRegion = [(to.x - panned.x) * 960 / panned.width, (to.y - panned.y) * 540 / panned.height,
    (from.x - to.x) * 960 / panned.width, (from.y - to.y) * 540 / panned.height];
  await mouse('mouseMoved', from, 'none');
  await key('C');
  await waitForEditor(commentTool, 'C did not arm the preview comment tool');
  await mouse('mousePressed', from);
  await mouse('mouseMoved', to);
  await waitForEditor(`${overlayOpen} && ${commentOverlay}.contains(${commentRegion}) && ${regionVisible} &&
    getComputedStyle(${commentRegion}).borderTopStyle === 'dashed'`, 'The dashed comment outline did not follow the drag');
  assert.equal((await editorState()).viewportGesture, original.viewportGesture,
    'A comment drag should leave the editor gesture state alone');
  await mouse('mouseReleased', to);
  await writeComment(notes.region);
  const outline = await viewerJs(`${commentRegion}.getBoundingClientRect().toJSON()`);
  assert.equal(await viewerJs(`${overlayOpen} && ${regionVisible} && ${markerVisible} && ${commentOverlay}.contains(${comment})`), true,
    'The region outline should stay in the comment overlay while drafting');
  const expectedOutline = [to.x, to.y, from.x - to.x, from.y - to.y];
  const outlineTolerance = 1 + 2 * Math.max(panned.width / 960, panned.height / 540);
  assert.ok([outline.x, outline.y, outline.width, outline.height]
    .every((value, index) => Math.abs(value - expectedOutline[index]) <= outlineTolerance),
    `Expected the visible outline at ${expectedOutline}, got ${JSON.stringify(outline)}`);
  const regionMarker = await viewerJs(`${commentMarker}.getBoundingClientRect().toJSON()`);
  assert.ok(Math.abs(regionMarker.left - outline.right) <= 2 && Math.abs(regionMarker.bottom - outline.bottom) <= 2,
    'The region marker should anchor to the corner of its outline');
  await editorInput.sendCommand('Input.dispatchMouseEvent', {
    type: 'mouseWheel', x: Math.round(pane.x + 20), y: Math.round(pane.y + 20), deltaX: 0, deltaY: -36,
  });
  await waitFor(async () => {
    const picture = await pictureBounds();
    const moved = await viewerJs(`${commentRegion}.getBoundingClientRect().toJSON()`);
    const panY = picture.y - panned.y;
    return Math.abs(panY) > 10 && Math.abs(moved.y - outline.y - panY) <= 2;
  }, 'The retained comment outline should follow the preview pan');
  await sendComment(4, /region/i);
  await key('Escape');
  await waitForEditor(`!(${commentTool})`, 'Escape did not turn the comment tool off');
  assert.equal((await editorState()).revision, original.revision, 'Comment capture changed the project revision');
  assert.deepEqual((await editorState()).selections, original.selections, 'Comment capture changed the editor selection');

  await viewerJs(`(() => { const select = ${zoom}; select.value = 'fit'; select.dispatchEvent(new Event('change')); })()`);
  await waitForEditor(`${zoom}.value === 'fit'`, 'The editor did not fit the preview');
  await key('C');
  await waitForEditor(commentTool, 'C did not arm the preview comment tool');
  await click(picturePoint(await pictureBounds(), 46, 39));
  await writeComment(notes.stale);
  assert.equal(await viewerJs(markerVisible), true, 'The comment tool click should leave a point marker while drafting');
  const transmission = join(film, 'transmission.xml');
  writeFileSync(transmission, readFileSync(transmission, 'utf8').replace(/  <rect name="Status light"[\s\S]+?<\/rect>\n/, ''));
  await waitFor(async () => (await editorState()).revision !== original.revision, 'The film did not reload the changed layer target');
  await viewerJs(`${commentSend}.click()`);
  await waitForEditor(`/(changed|again|capture)/i.test(${commentStatus}?.textContent ?? '')`, 'The stale draft was not flagged after a reload');
  assert.equal(await viewerJs(`${commentInput}.value`), notes.stale, 'Reload discarded the editor draft text');
  await key('Escape');
  await waitForEditor(`!(${commentVisible}) && !(${markerVisible}) && !(${regionVisible}) && !(${commentTool})`,
    'Escape should clear the draft overlay and restore the selection tool');

  await js(`${role('assistant-chat-back')}.click()`);
  await waitForChat(`!!${role('assistant-chat-list')}`, 'Back should show the chat list');
  await dragFiles('[data-role=assistant-chat-list]', references.map(file => file.path));
  await waitForChat(`!${role('assistant-chat-list')} && ${hasChips(draftFileChips, [fileName, folderName])}`,
    'Dropping over the chat list should reopen the primary chat and stage the references');
  assert.equal(await js(`${role('assistant-input')}.value`), chatDraft, 'Dropping over the list should preserve the draft text');

  assert.deepEqual(readFileSync(launchLog, 'utf8').trim().split('\n'), ['codex-acp']);
  const journal = readJournal(temp, 'codex-acp');
  const initialSession = checkSession(journal, 'codex-acp', film, 'agent');
  const changes = journal.filter(entry => entry.method === 'session/set_config_option' && entry.params.configId === 'model');
  assert.deepEqual(changes.map(entry => entry.params), [
    { sessionId: initialSession, configId: 'model', value: 'fast-model' },
  ]);
  const firstTurn = journal.findIndex(entry => entry.params?.prompt?.[0]?.text === firstPrompt);
  const secondTurn = journal.findIndex(entry => entry.params?.prompt?.[0]?.text === cancelPrompt);
  assert.ok(firstTurn < journal.indexOf(changes[0]) && journal.indexOf(changes[0]) < secondTurn);
  const prompts = journal.filter(entry => entry.method === 'session/prompt');
  const plainPrompts = prompts.filter(entry => entry.params.prompt.length === 1);
  assert.deepEqual(plainPrompts.map(entry => entry.params), [
    { sessionId: initialSession, prompt: [{ type: 'text', text: firstPrompt }] },
    { sessionId: initialSession, prompt: [{ type: 'text', text: cancelPrompt }] },
  ]);
  const external = prompts.find(entry => entry.params.prompt[0].text === externalPrompt).params;
  assert.equal(external.sessionId, initialSession);
  verifyResourceLinks(external.prompt.slice(1), references);
  const contextualPrompts = prompts.filter(entry => entry.params.prompt.length > 1 && entry.params !== external).map(entry => entry.params);
  assert.deepEqual(contextualPrompts.map(entry => entry.prompt[0]),
    [notes.layer, notes.clip, notes.media, notes.region].map(text => ({ type: 'text', text })));
  const [layer, clip, media, region] = contextualPrompts.map(({ sessionId, prompt }) => {
    assert.equal(sessionId, initialSession);
    assert.equal(prompt[1].type, 'resource');
    assert.equal(prompt[1].resource.mimeType, 'application/json');
    const context = JSON.parse(prompt[1].resource.text);
    assert.equal(context.version, 1);
    assert.equal(context.sessionId, original.sessionId);
    assert.equal(context.revision, original.revision);
    assert.equal(context.scope, 'root');
    assert.deepEqual(context.fps, [24, 1]);
    return context;
  });
  assert.equal(layer.projectFrame, 42);
  assert.deepEqual(layer.pictureSize, [960, 540]);
  assert.ok(layer.point?.every((value, i) => Math.abs(value - [46, 39][i]) <= 2), `Unexpected click location ${layer.point}`);
  assert.equal(layer.targets[0].kind, 'layer');
  assert.equal(layer.targets[0].occurrence, 'V2:transmission@0');
  assert.equal(layer.targets[0].name, 'Status light');
  assert.deepEqual(layer.targets[0].layers, [0]);
  assert.equal(clip.projectFrame, 42);
  assert.equal(clip.timelineFrame, clipFrame);
  assert.equal(clip.targets[0].kind, 'placement');
  assert.equal(clip.targets[0].occurrence, 'V1:survey@128');
  assert.equal(clip.targets[0].track, 'V1');
  assert.deepEqual(clip.targets[0].project, [128, 192]);
  assert.equal(media.targets[0].kind, 'media');
  assert.equal(media.targets[0].source, 'assets/pings.wav');
  assert.deepEqual(region.pictureSize, [960, 540]);
  assert.ok(region.region?.every((value, i) => Math.abs(value - expectedRegion[i]) <= 2),
    `Expected picture rectangle ${expectedRegion}, got ${region.region}`);
  for (const i of [0, 3]) {
    const block = contextualPrompts[i].prompt[2];
    assert.equal(block.type, 'image');
    assert.equal(block.mimeType, 'image/png');
    const image = Buffer.from(block.data, 'base64');
    assert.equal(image.subarray(0, 8).toString('hex'), '89504e470d0a1a0a');
    const size = [image.readUInt32BE(16), image.readUInt32BE(20)];
    if (i === 0) assert.deepEqual(size, [640, 360], 'The attachment should downsample the full frame');
    else assert.deepEqual(size, region.region.slice(2), 'The region attachment should crop to the requested rectangle');
  }
  assert.deepEqual(journal.find(entry => entry.id === 'test-permission')?.result?.outcome,
    { outcome: 'selected', optionId: 'allow' });
  assert.deepEqual(journal.find(entry => entry.method === 'session/cancel')?.params, { sessionId: initialSession });
  await closeProject();
  console.log('Electron Assistant accepted file and folder drops across the window and preserved the Codex chat, draft, model, and hidden comment delivery.');
}

function fail(error) {
  console.error(error);
  app.exit(1);
}

function runScenario() {
  const film = join(root, scenario === 'codex-restart' ? 'codex-film' : `${scenario}-film`);
  process.argv = [process.argv[0], process.argv[1], film, '--frame=42'];
  app.setPath('userData', join(root, scenario === 'codex-draft-races' ? draftRaceProfile : 'profile'));
  app.once('browser-window-created', (_, win) => win.webContents.once('did-finish-load', () => {
    run(win, film, root).catch(fail);
  }));
  require('../dist/main.cjs');
}

if (scenario) runScenario();
else app.whenReady().then(runScenarios).catch(fail);
