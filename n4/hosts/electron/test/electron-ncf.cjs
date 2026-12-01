// Run with pnpm exec electron hosts/electron/test/electron-ncf.cjs.
const { app } = require('electron');
const assert = require('node:assert/strict');
const { mkdtempSync, readFileSync, rmSync, writeFileSync } = require('node:fs');
const { tmpdir } = require('node:os');
const { join } = require('node:path');
const { setTimeout: delay } = require('node:timers/promises');

const root = mkdtempSync(join(tmpdir(), 'n4-ncf-electron-'));
const master = join(root, 'composition.timeline');
const artwork = join(root, 'card.nothing');
const index = 'composition fps 24/1 size 320x180\n[0,72) V1 plate.nothing\n[0,24) V2 card.nothing\n[36,60) V2 card.nothing in 4\n';
const scene = `<scene width='320' height='180' xmlns:host='urn:n4:fixture'>
  <shape host:label='Badge'><rect x='36' y='30' width='96' height='60'/>
    <fill><paint><solid color='#FF0000FF'/></paint></fill>
  </shape>
</scene>\n`;
writeFileSync(master, index);
writeFileSync(artwork, scene);
writeFileSync(join(root, 'plate.nothing'), '<scene width="320" height="180" background="#FFFFFFFF"/>\n');
app.setPath('userData', join(root, 'profile'));
app.commandLine.appendSwitch('disable-backgrounding-occluded-windows');
app.commandLine.appendSwitch('disable-renderer-backgrounding');
app.once('quit', () => rmSync(root, { recursive: true, force: true }));
process.argv.splice(2, process.argv.length, root, '--editing=tracks');

async function verify(win) {
  const wc = win.webContents;
  wc.setBackgroundThrottling(false);
  app.focus({ steal: true });
  win.show();
  win.focus();
  const js = expression => wc.executeJavaScript(expression);
  const preview = `document.querySelector('[data-role=preview]')`;
  const timeline = `document.querySelector('[data-role=timeline]')`;
  const width = `document.querySelector('[data-property=width] input')`;
  async function waitFor(check, message) {
    const deadline = Date.now() + 12000;
    while (Date.now() < deadline) {
      if (await check()) return;
      await delay(30);
    }
    throw Error(message);
  }
  await waitFor(() => js(`${preview}?.dataset.frame === '0'`), 'NCF preview did not arrive');
  const point = await js(`(() => {
    const canvas = ${preview}, box = canvas.getBoundingClientRect();
    return { x: Math.round(box.left + 70 * box.width / canvas.width),
      y: Math.round(box.top + 54 * box.height / canvas.height) };
  })()`);
  for (const type of ['mouseDown', 'mouseUp']) {
    wc.sendInputEvent({ type, button: 'left', clickCount: 1, ...point });
  }
  await waitFor(() => js(`${width}?.value === '96'`), 'The canvas did not select the NCF rectangle');
  assert.equal(await js(`(() => {
    const field = ${width}; field.focus(); field.select(); return document.activeElement === field;
  })()`), true, 'The property field did not accept focus');
  await wc.insertText('120');
  wc.sendInputEvent({ type: 'keyDown', keyCode: 'Enter' });
  wc.sendInputEvent({ type: 'keyUp', keyCode: 'Enter' });
  const edited = scene.replace("width='96'", "width='120'");
  await waitFor(async () => {
    const state = await js(`window.n4Viewer.editor({op:'getState'}).then(reply => reply.result)`);
    assert.equal(state?.unsaved, undefined, 'The inspector could not save the NCF property');
    return readFileSync(artwork, 'utf8') === edited;
  }, 'The inspector did not save the NCF property').catch(async error => {
    const details = await js(`window.n4Viewer.editor({op:'getState'}).then(reply => ({
      result: reply.result,
      field: ${width}?.value,
      status: document.querySelector('[role=status]')?.textContent,
    }))`);
    throw Error(`${error.message}\n${JSON.stringify(details)}\n${readFileSync(artwork, 'utf8')}`);
  });
  assert.equal(readFileSync(master, 'utf8'), index);

  const plot = await js(`${timeline}.getBoundingClientRect().toJSON()`);
  const at = frame => Math.round(plot.x + frame * plot.width / 72) - 3;
  const y = Math.round(plot.y + 26 + 28);
  wc.sendInputEvent({ type: 'mouseDown', button: 'left', clickCount: 1, x: at(60), y });
  for (const x of [at(60) - 6, at(58), at(56)]) {
    wc.sendInputEvent({ type: 'mouseMove', x, y, modifiers: ['leftButtonDown'] });
    await delay(100);
  }
  wc.sendInputEvent({ type: 'mouseUp', button: 'left', clickCount: 1, x: at(56), y });
  await waitFor(() => readFileSync(master, 'utf8') === index.replace('[36,60)', '[36,56)'), 'The harness did not trim the second occurrence');
  assert.equal(readFileSync(artwork, 'utf8'), edited);
  await js(`document.querySelector('[data-role=undo]').click()`);
  await waitFor(() => readFileSync(master, 'utf8') === index, 'Undo did not restore the trim');
  assert.equal(readFileSync(artwork, 'utf8'), edited);
  await waitFor(() => js(`${timeline}.dataset.thumbnailsReady === 'true'`), 'Filmstrips did not settle after undo');
}

app.once('browser-window-created', (_, win) => {
  win.webContents.once('did-finish-load', () => {
    verify(win).then(() => {
      console.log('Electron selected and edited an NCF rectangle and trimmed one timeline occurrence.');
      win.close();
    }).catch(error => { console.error(error); app.exit(1); });
  });
});
require('../dist/main.cjs');
