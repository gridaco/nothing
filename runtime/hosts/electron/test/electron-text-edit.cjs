// Run after just host-build with pnpm exec electron hosts/electron/test/electron-text-edit.cjs.
const { app } = require('electron');
const assert = require('node:assert/strict');
const { copyFileSync, mkdtempSync, readFileSync, rmSync, writeFileSync } = require('node:fs');
const { tmpdir } = require('node:os');
const { join, resolve } = require('node:path');
const { setTimeout: delay } = require('node:timers/promises');

const project = mkdtempSync(join(tmpdir(), 'nothing-ncf-text-'));
const artwork = join(project, 'title.nothing');
const index = 'composition fps 24/1 size 640x360\n[0,60) V1 title.nothing\n';
const initialCopy = 'AB CD EF GH';
const original = `<scene width='640' height='360' background='#F7F4EEFF' xmlns:host='urn:nothing:fixture'>
  <!-- Text edits keep the rest of the authored scene as written. -->
  <shape host:label='Wrapped title' translate-x='14'>
    <text x='92' y='109' font-family='Nothing Grid Sans' font-size='50' inline-size='143' line-height='65'>${initialCopy}</text>
    <fill><paint><solid color='#16130FFF'/></paint></fill>
  </shape>
</scene>
`;
copyFileSync(resolve(__dirname, '../../../fixtures/fonts/NothingGridSans.ttf'), join(project, 'grid.ttf'));
writeFileSync(join(project, 'ncf-fonts.json'), JSON.stringify([
  { family: 'Nothing Grid Sans', weight: 400, path: 'grid.ttf' },
]));
writeFileSync(join(project, 'composition.timeline'), index);
writeFileSync(artwork, original);
process.argv.splice(2, process.argv.length, project);
app.setPath('userData', join(project, 'profile'));
for (const flag of ['disable-backgrounding-occluded-windows', 'disable-renderer-backgrounding'])
  app.commandLine.appendSwitch(flag);
app.once('quit', () => rmSync(project, { recursive: true, force: true }));

async function verify(win) {
  const wc = win.webContents;
  wc.setBackgroundThrottling(false);
  win.show();
  app.focus({ steal: true });
  win.focus();
  wc.debugger.attach();
  await wc.debugger.sendCommand('Emulation.setFocusEmulationEnabled', { enabled: true });
  const js = expression => wc.executeJavaScript(expression);
  const role = name => `document.querySelector('[data-role=${name}]')`;
  const preview = role('preview');
  const chrome = role('text-edit-chrome');
  const input = role('text-edit-input');
  const outline = role('text-edit-outline');
  const state = () => js("window.nothingViewer.editor({op:'getState'}).then(reply => reply.result)");
  const meta = process.platform === 'darwin' ? 'meta' : 'control';
  const key = (keyCode, modifiers = []) => {
    for (const type of ['keyDown', 'keyUp']) wc.sendInputEvent({ type, keyCode, modifiers });
  };
  const tap = async point => {
    wc.sendInputEvent({ type: 'mouseDown', button: 'left', clickCount: 1, ...point });
    await delay(12);
    wc.sendInputEvent({ type: 'mouseUp', button: 'left', clickCount: 1, ...point });
  };
  const composition = text => wc.debugger.sendCommand('Input.imeSetComposition', {
    text, selectionStart: text.length, selectionEnd: text.length,
  });
  const bytes = () => readFileSync(artwork, 'utf8');
  const picture = () => js(`${preview}.toDataURL()`);
  const inspect = async (predicate, description) =>
    wait(async () => {
      const current = await state();
      return predicate(current) && current;
    }, description);

  async function wait(check, description) {
    const deadline = Date.now() + 5000;
    while (Date.now() < deadline) {
      const value = await check();
      if (value) return value;
      await delay(15);
    }
    throw Error(description + '\n' + JSON.stringify({
      state: await state(),
      focus: await js('document.activeElement?.dataset.role'),
      status: await js("document.querySelector('#viewer-notifications')?.textContent"),
    }));
  }

  await wait(() => js(`${preview}?.dataset.frame === '0'`), 'The NCF preview did not arrive');
  const before = (await state()).revision;
  const accepted = await picture();
  const point = await js(`(() => {
    const canvas = ${preview};
    const { x, y, width, height } = canvas.getBoundingClientRect();
    const left = Math.floor(106 * canvas.width / 640), top = Math.floor(78 * canvas.height / 360);
    const rows = canvas.getContext('2d').getImageData(left, top,
      Math.ceil(143 * canvas.width / 640) - left, Math.ceil(109 * canvas.height / 360) - top);
    for (let v = 1; v < rows.height - 1; v++) {
      for (let u = 1; u < rows.width - 1; u++) {
        const inside = [-1, 0, 1].every(dy => [-1, 0, 1].every(dx =>
          rows.data[((v + dy) * rows.width + u + dx) * 4] < 45));
        if (inside)
          return { x: Math.round(x + (left + u + .5) * width / canvas.width),
            y: Math.round(y + (top + v + .5) * height / canvas.height) };
      }
    }
    return null;
  })()`);
  assert.ok(point, 'The title fixture has no visible first glyph');
  await tap(point);
  await inspect(current => current.selection?.kind === 'layer' && !current.viewportGesture,
    'The first tap did not select the title');
  await tap(point);
  const opened = await inspect(current => current.textEdit?.selectedText === initialCopy,
    'Double-click did not enter the canvas editor with all copy selected');
  assert.equal(opened.revision, before);
  const layout = opened.textEdit;
  assert.ok(layout.selection.length >= 2, 'The title did not wrap across multiple selected lines');
  assert.equal(layout.bounds[0][0], 106, 'The text HUD did not follow the shape transform');
  await wait(() => js(`document.activeElement === ${input} && ${chrome}.dataset.sequence === '${layout.sequence}'`),
    'The native input and matching text HUD did not appear');
  assert.ok(await js(`${outline}.getAttribute('d')?.length > 10`));
  assert.equal(await js(`${role('preview-hud')}.dataset.frame`), undefined,
    'The transform HUD stayed visible during a text edit');

  // Chromium sends actual composition events to the focused textarea.
  await composition('A');
  const composing = await inspect(current => current.textEdit?.composing && current.textEdit.preedit.length,
    'The IME preedit did not produce temporary text chrome');
  assert.equal(composing.textEdit.text, initialCopy);
  assert.equal(composing.revision, before);
  await wait(() => js(`${preview}.dataset.previewSequence === '${composing.textEdit.sequence}' &&
    ${chrome}.dataset.sequence === '${composing.textEdit.sequence}'`), 'The preedit picture and HUD did not agree');
  assert.notEqual(await picture(), accepted, 'The preedit never changed the presented picture');
  assert.equal(bytes(), original, 'The preedit wrote to the scene');

  await composition('');
  await inspect(current => current.textEdit?.selectedText === initialCopy && !current.textEdit.composing,
    'Canceling IME preedit did not restore the selection');
  await composition('A and B');
  await inspect(current => current.textEdit?.composing, 'The replacement IME composition did not start');
  await wc.debugger.sendCommand('Input.insertText', { text: 'A & B' });
  const typed = await inspect(current => current.textEdit?.text === 'A & B',
    'Accepting the IME conversion did not replace the selected copy');
  assert.equal(typed.revision, before);
  assert.equal(typed.textEdit.composing, false);
  assert.ok(typed.textEdit.bounds[2][1] < layout.bounds[2][1], 'The shorter draft did not reflow');
  await wait(() => js(`${preview}.dataset.previewSequence === '${typed.textEdit.sequence}' &&
    ${chrome}.dataset.sequence === '${typed.textEdit.sequence}'`), 'The typed picture and HUD did not agree');
  const tentative = await picture();
  assert.notEqual(tentative, accepted);
  assert.equal(bytes(), original, 'Typed copy reached disk before commit');

  key('Z', [meta]);
  await inspect(current => current.revision === before && current.textEdit?.text === initialCopy,
    'Undo should stay in the active canvas text edit');
  key('Z', [meta, 'shift']);
  await inspect(current => current.revision === before && current.textEdit?.text === 'A & B',
    'Redo should stay in the active canvas text edit');

  key('Return', [meta]);
  const committed = await inspect(current => !current.textEdit && current.revision === before + 1 && !current.dirty,
    'Command-Enter did not commit one revision');
  const edited = original.replace(initialCopy, 'A &amp; B');
  await wait(() => bytes() === edited, 'The saved NCF did not preserve the surrounding XML');
  await wait(() => js(`! ${input} && ${preview}.dataset.revision === '${committed.revision}' &&
    !${preview}.dataset.previewSequence`), 'The committed picture did not replace the draft');
  assert.equal(await picture(), tentative, 'The accepted picture changed on release');

  key('Z', [meta]);
  const undone = await inspect(current => current.revision === committed.revision + 1 && !current.dirty,
    'One undo did not restore the original scene');
  await wait(() => bytes() === original, 'Undo did not restore the exact source bytes');
  await wait(() => js(`${preview}.dataset.revision === '${undone.revision}'`), 'The undo picture did not arrive');
  assert.equal(await picture(), accepted);
  assert.deepEqual(undone.selections, opened.selections);
  assert.equal(readFileSync(join(project, 'composition.timeline'), 'utf8'), index);

  assert.equal(await js(`(() => { const pane = ${role('preview-pane')}; pane.focus();
    return document.activeElement === pane; })()`), true, 'The selected picture did not accept focus');
  key('Return');
  const reopened = await inspect(current => current.textEdit?.selectedText === initialCopy, 'Enter did not reopen plain text editing');
  await wc.insertText('CANCEL');
  await inspect(current => current.textEdit?.text === 'CANCEL', 'The second draft did not arrive');
  const reply = await js(`window.nothingViewer.editor({op:'finishTextEdit', revision:${undone.revision},
    session:${reopened.textEdit.session}, commit:false})`);
  assert.equal(reply.error, undefined);
  assert.equal(reply.result?.state.revision, undone.revision);
  assert.equal(reply.result?.state.textEdit, undefined);
  assert.equal(bytes(), original, 'Canceling the canvas session wrote to the scene');

  console.log('Electron edited wrapped NCF copy with matching private pictures and text HUD, saved one revision, and undid it exactly.');
  app.exit(0);
}

app.once('browser-window-created', (_, win) =>
  win.webContents.once('did-finish-load', () => verify(win).catch(error => {
    console.error(error);
    app.exit(1);
  })));
require('../dist/main.cjs');
