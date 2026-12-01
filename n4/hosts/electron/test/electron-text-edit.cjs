// Run from the repository root after just fixtures-ready and just host-build.
const { app } = require('electron');
const assert = require('node:assert/strict');
const { mkdtempSync, cpSync, readFileSync, rmSync, writeFileSync } = require('node:fs');
const { tmpdir } = require('node:os');
const { join, resolve } = require('node:path');
const { setTimeout: delay } = require('node:timers/promises');

const project = mkdtempSync(join(tmpdir(), 'n4-text-edit-'));
const xml = join(project, 'title.xml');
const initialCopy = 'AB CD EF';
const original = '<sequence background="#f7f4ee">\n' +
  `  <text name="Title" position="120 110" font="N4Ime.ttf" size="64" width="196" fill="#16130f"><copy>${initialCopy}</copy></text>\n` +
  '  <text name="Structured title" position="120 235" font="N4Ime.ttf" size="64" width="400" fill="#16130f"><copy><span id="word">AB</span></copy></text>\n' +
  '</sequence>\n';
cpSync(resolve(__dirname, '../../../fixtures/fonts/N4Ime.generated.ttf'), join(project, 'N4Ime.ttf'));
writeFileSync(join(project, 'composition.timeline'), 'composition fps 30/1 size 640x360\n[0,60) V1 title\n');
writeFileSync(xml, original);
process.argv = [process.argv[0], process.argv[1], project];
app.setPath('userData', join(project, 'profile'));
for (const flag of ['disable-backgrounding-occluded-windows', 'disable-renderer-backgrounding']) app.commandLine.appendSwitch(flag);
app.once('quit', () => rmSync(project, { recursive: true, force: true }));

async function run(win) {
  const wc = win.webContents;
  const js = expression => wc.executeJavaScript(expression);
  const role = name => `document.querySelector('[data-role=${name}]')`;
  const input = role('text-edit-input');
  const preview = role('preview');
  const chrome = role('text-edit-chrome');
  const outline = role('text-edit-outline');
  const transformHud = role('preview-hud');
  const outlined = ({ bounds }) => `M${bounds.map(point => point.join(',')).join(' L')} Z`;
  wc.setBackgroundThrottling(false);
  app.focus({ steal: true }); win.show(); win.focus();
  wc.debugger.attach();
  if (!await js('document.hasFocus()'))
    await wc.debugger.sendCommand('Emulation.setFocusEmulationEnabled', { enabled: true });

  async function wait(check, message, timeout = 5000) {
    const end = Date.now() + timeout;
    while (Date.now() < end) {
      const value = await check();
      if (value) return value;
      await delay(25);
    }
    throw Error(message + ': ' + JSON.stringify({
      state: await getState(), focus: await js('document.activeElement?.dataset.role'), status: await js("document.querySelector('[role=status]')?.textContent"),
    }));
  }
  const getState = () => js("window.n4Viewer.editor({ op: 'getState' }).then(reply => reply.result ?? null, () => null)");
  const state = predicate => () => getState().then(value => value && predicate(value) && value);
  const key = (keyCode, modifiers = []) => {
    for (const type of ['keyDown', 'keyUp']) wc.sendInputEvent({ type, keyCode, modifiers });
  };
  const command = process.platform === 'darwin' ? 'meta' : 'control';
  const mouse = (type, point) => wc.sendInputEvent({
    type, ...point, button: 'left', clickCount: 1,
  });
  const tap = async point => {
    mouse('mouseDown', point);
    await delay(30);
    mouse('mouseUp', point);
  };
  const candidate = text => wc.debugger.sendCommand('Input.imeSetComposition', {
    text, selectionStart: text.length, selectionEnd: text.length,
  });
  const commit = text => wc.debugger.sendCommand('Input.insertText', { text });

  await wait(() => js(preview + '?.dataset.frame === "0"'), 'the preview did not arrive');
  const before = (await getState()).revision;
  const inPicture = (x, y) => js(`(() => {
    const c = ${preview}, box = c.getBoundingClientRect(), scale = box.width / c.width;
    return { x: Math.round(box.x + ${x} * scale), y: Math.round(box.y + ${y} * scale) };
  })()`);
  const where = await inPicture(145, 146);
  wc.sendInputEvent({ type: 'mouseMove', ...where });
  await tap(where);
  await wait(state(value => value.selection?.kind === 'layer' && !value.viewportGesture),
    'the first tap did not select the title');
  await tap(where);
  await wait(() => js(`document.activeElement === ${input}`), 'the double-click did not focus text input');
  const opened = await wait(state(value => value.textEdit?.selectedText === initialCopy),
    'double-click entry did not select the whole copy');
  assert.equal(opened.canUndo, true, 'the first tap left no selection history');
  await wait(() => js(`${chrome}.dataset.sequence === "${opened.textEdit.sequence}"`),
    'the initial text selection did not reach the HUD');
  assert.equal(await js(`${outline}.getAttribute('d')`), outlined(opened.textEdit), 'the text box outline is missing');
  assert.deepEqual(await js(`(() => {
    const style = getComputedStyle(${outline});
    return [style.fill, style.vectorEffect, style.strokeWidth];
  })()`), ['none', 'non-scaling-stroke', '1px']);
  assert.equal(await js(`${transformHud}.dataset.frame`), undefined, 'the transform HUD stayed visible during text editing');

  // Every event reports a native click count of 1. The viewer counts completed taps itself.
  for (const [ordinal, selected] of ['', 'AB', 'AB CD', initialCopy, ''].entries()) {
    await tap(where);
    await wait(state(value => value.textEdit?.selectedText.trimEnd() === selected),
      `text tap ${ordinal + 1} did not select "${selected}"`);
  }
  const dragEnd = await inPicture(240, 146);
  mouse('mouseDown', where);
  wc.sendInputEvent({ type: 'mouseMove', ...dragEnd, modifiers: ['leftButtonDown'] });
  await wait(state(value => value.textEdit?.selectedText.length > 2), 'the drag did not extend the selection across words');
  mouse('mouseUp', dragEnd);
  await tap(dragEnd);
  await wait(state(value => value.textEdit?.selectedText === ''), 'the drag release counted as a tap');

  key('A', [command]);
  await wait(state(value => value.textEdit?.selectedText === initialCopy), 'Select All did not reach the text edit');

  // Chromium sends its actual composition and input events to the focused textarea.
  // Each interim Hangul syllable replaces the selection only in the displayed draft.
  for (const part of ['ㅎ', '하', '한']) {
    await candidate(part);
    await wait(state(value => value.textEdit?.composing && value.textEdit.preedit.length &&
      value.textEdit.text === initialCopy && value.revision === before), 'Hangul preedit did not reach the HUD');
  }
  const draft = await wait(state(value => value.textEdit?.composing), 'the preedit closed prematurely');
  await wait(() => js(`${preview}.dataset.previewSequence === "${draft.textEdit.sequence}" && ` +
    `${chrome}.dataset.sequence === "${draft.textEdit.sequence}"`), 'the preedit picture and HUD did not agree');
  assert.notEqual(outlined(draft.textEdit), outlined(opened.textEdit), 'the preedit fixture did not reflow');
  assert.equal(await js(`${outline}.getAttribute('d')`), outlined(draft.textEdit), 'the outline did not follow the preedit');
  assert.ok(await js(`(() => {
    const caret = ${chrome}.querySelector('path:last-child');
    const matrix = caret.getScreenCTM();
    const a = caret.getPointAtLength(0).matrixTransform(matrix);
    const b = caret.getPointAtLength(caret.getTotalLength()).matrixTransform(matrix);
    const endpoint = a.y > b.y ? a : b;
    const relay = ${input}.getBoundingClientRect();
    return Math.abs(relay.left - endpoint.x) < 1 && Math.abs(relay.bottom - endpoint.y) < 1;
  })()`), 'the native input relay does not follow the displayed caret');
  assert.equal(readFileSync(xml, 'utf8'), original, 'preedit reached disk');

  await candidate('');
  await wait(state(value => !value.textEdit?.composing && value.textEdit?.selectedText === initialCopy), 'canceling preedit lost the selection');
  await candidate('한글');
  await commit('한글');
  await wait(state(value => !value.textEdit?.composing && value.textEdit?.text === '한글'), 'Hangul committed incorrectly');
  await wc.insertText(' ');
  await wait(state(value => value.textEdit?.text === '한글 '), 'insertion after preedit did not reach the draft');

  // Japanese conversion may commit characters different from the final preedit.
  await candidate('にほん');
  await wait(state(value => value.textEdit?.composing && value.textEdit.preedit.length), 'Japanese preedit did not appear');
  await commit('日本');
  await wait(state(value => !value.textEdit?.composing && value.textEdit?.text === '한글 日本'), 'Japanese committed incorrectly');
  assert.equal(readFileSync(xml, 'utf8'), original, 'IME acceptance persisted the text edit early');
  key('Z', [command]);
  await wait(state(value => value.textEdit?.text === '한글 ' && value.revision === before), 'Undo bypassed text-local history');
  key('Z', [command, 'shift']);
  await wait(state(value => value.textEdit?.text === '한글 日本'), 'Redo bypassed text-local history');

  // Chinese Pinyin input can convert a Latin preedit to Han characters.
  await wc.insertText(' ');
  await candidate('zhongwen');
  await wait(state(value => value.textEdit?.composing && value.textEdit.preedit.length), 'Pinyin preedit did not appear');
  await commit('中文');
  await wait(state(value => !value.textEdit?.composing && value.textEdit?.text === '한글 日本 中文'), 'Chinese committed incorrectly');

  key('Return', [command]);
  const finished = await wait(state(value => !value.textEdit && value.revision > before), 'finishing the canvas edit did not commit');
  assert.equal(finished.revision, before + 1);
  assert.equal(readFileSync(xml, 'utf8'), original.replace(`>${initialCopy}</copy>`, '>한글 日本 中文</copy>'));
  key('Z', [command]);
  const undone = await wait(state(value => value.revision > finished.revision), 'one document undo did not restore the original');
  assert.equal(readFileSync(xml, 'utf8'), original);
  assert.deepEqual(undone.selections, opened.selections, 'Undo did not restore the edited layer selection');

  await wait(() => js(`${preview}.dataset.revision === "${undone.revision}"`), 'undo picture is pending');
  key('Return');
  await wait(state(value => value.textEdit?.selectedText === initialCopy), 'Enter entry did not select the whole copy');
  await wc.insertText('한');
  key('Return');
  await wait(state(value => value.textEdit?.text === '한\n'), 'Enter did not insert a newline in the text');
  assert.equal(readFileSync(xml, 'utf8'), original, 'typing reached disk before Escape');
  key('Escape');
  const escaped = await wait(state(value => !value.textEdit && value.revision === undone.revision + 1), 'Escape did not commit one edit');
  assert.equal(readFileSync(xml, 'utf8'), original.replace(`>${initialCopy}</copy>`, '>한\n</copy>'));
  await wait(() => js(`${input} === null && ${preview}.dataset.revision === "${escaped.revision}"`), 'the Escape commit picture is pending');
  await wait(() => js(`${chrome}.style.display === 'none' && ${transformHud}.dataset.frame === '0'`),
    'the transform HUD did not return after the edit');

  key('Return');
  await wait(state(value => value.textEdit?.selectedText === '한\n'), 'Enter did not select the committed multiline copy');
  await wc.insertText('日本');
  await wait(state(value => value.textEdit?.text === '日本'), 'typing did not replace the initial selection');
  await tap(await inPicture(550, 150));
  const clickedAway = await wait(state(value => !value.textEdit && value.revision === escaped.revision + 1),
    'clicking away did not commit one edit');
  assert.equal(readFileSync(xml, 'utf8'), original.replace(`>${initialCopy}</copy>`, '>日本</copy>'));
  await wait(() => js(`${input} === null && ${preview}.dataset.revision === "${clickedAway.revision}"`),
    'the click-away commit picture is pending');

  const structured = await inPicture(145, 271);
  await tap(structured);
  await wait(() => js(`${role('properties-pane')}.querySelector('[data-property=copy] .n4-property-note')?.textContent.includes('named spans')`),
    'structured copy lost its inspector explanation');
  const status = `${role('status-bar')}.querySelector('[role=status]')`;
  const warning = 'Text with named spans can’t be edited on the canvas yet.';
  await delay(400);
  await tap(structured);
  await tap(structured);
  await wait(() => js(`${status}.textContent === ${JSON.stringify(warning)} && ${status}.dataset.level === 'warning'`),
    'a double click did not report the structured text rejection');
  assert.ok(await js(`(() => {
    const footer = ${role('status-bar')}.getBoundingClientRect();
    const timeline = ${role('timeline-root')}.getBoundingClientRect();
    return footer.top >= timeline.bottom - 1 && Math.abs(footer.bottom - innerHeight) <= 1 &&
      !${role('viewer-toolbar')}.querySelector('[role=status]');
  })()`), 'editor feedback is outside the bottom status bar');
  assert.equal((await getState()).textEdit, undefined, 'the refused double click created a text session');
  assert.equal((await getState()).revision, clickedAway.revision, 'the refused double click changed the film');
  await wait(() => js(`${status}.textContent === ''`), 'the structured text rejection did not clear', 8000);
  key('Return');
  await wait(() => js(`${status}.textContent === ${JSON.stringify(warning)}`),
    'keyboard entry did not report the same structured text rejection');

  await tap(where);
  await wait(state(value => value.selection?.layers?.[0] === 0 && !value.viewportGesture),
    'the plain title was not selected');
  key('Return');
  await wait(() => js(`document.activeElement === ${input}`), 'the plain title did not reopen for editing');
  await wc.insertText('DRAFT');
  await wait(state(value => value.textEdit?.text === 'DRAFT'), 'the replacement draft did not arrive');
  const outside = original.replace(`>${initialCopy}</copy>`, '>OUTSIDE</copy>');
  writeFileSync(xml, outside);
  const detached = await wait(state(value => value.textEdit?.detached && value.textEdit.text === 'DRAFT'),
    'the externally changed title did not retain its draft');
  await wait(() => js(`${preview}.dataset.revision === "${detached.revision}" && document.activeElement === ${input}`),
    'the reload did not leave the detached draft focused');
  key('A', [command]);
  await wait(state(value => value.textEdit?.selectedText === 'DRAFT'), 'the detached draft could not be selected to copy');
  assert.equal(await js(`(() => {
    const clipboardData = new DataTransfer();
    ${input}.dispatchEvent(new ClipboardEvent('copy', { clipboardData, cancelable: true }));
    return clipboardData.getData('text/plain');
  })()`), 'DRAFT');
  key('Escape');
  await wait(state(value => !value.textEdit && value.revision === detached.revision), 'Escape did not close the detached draft');
  assert.equal(readFileSync(xml, 'utf8'), outside);
  console.log('Electron edits and composes text, commits or closes drafts, and reports structured text in the status bar.');
  app.exit(0);
}
app.once('browser-window-created', (_, win) => win.webContents.once('did-finish-load', () =>
  run(win).catch(error => { console.error(error); app.exit(1); })));
require('../dist/main.cjs');
