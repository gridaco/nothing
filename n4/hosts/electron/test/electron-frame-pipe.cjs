// Run after bundling the harness, with N4_HOST_BIN set to the native sidecar.
const { app, dialog } = require('electron');
const assert = require('node:assert/strict');
const { spawnSync } = require('node:child_process');
const { mkdirSync, mkdtempSync, rmSync, writeFileSync } = require('node:fs');
const { tmpdir } = require('node:os');
const { join } = require('node:path');
const { setTimeout: delay } = require('node:timers/promises');

assert(process.env.N4_HOST_BIN, 'Set N4_HOST_BIN to the native sidecar');
const missingPipe = spawnSync(process.env.N4_HOST_BIN, ['--home-preview'], {
  encoding: 'utf8', timeout: 5000,
});
assert.equal(missingPipe.status, 1, missingPipe.error?.message ?? missingPipe.stderr);
assert.match(missingPipe.stderr, /n4-host expects an inherited binary pipe on descriptor 3/);

const root = mkdtempSync(join(tmpdir(), 'n4-electron-frame-pipe-'));
const project = join(root, 'Smoke Film');
mkdirSync(project);
writeFileSync(join(project, 'composition.timeline'), [
  'composition fps 24/1 size 320x180',
  '[0,24) V1 red.nothing',
  '[24,72) V1 white.nothing',
  '',
].join('\n'));
writeFileSync(join(project, 'red.nothing'), '<scene background="#FF0000FF"/>');
writeFileSync(join(project, 'white.nothing'), '<scene background="#FFFFFFFF"/>');

app.disableHardwareAcceleration();
app.setPath('userData', join(root, 'profile'));
app.commandLine.appendSwitch('disable-renderer-backgrounding');
app.commandLine.appendSwitch('disable-backgrounding-occluded-windows');
app.once('quit', () => rmSync(project, {recursive: true, force: true}));
dialog.showErrorBox = (title, detail) => fail(new Error(`${title}\n${detail}`));
const timeout = setTimeout(() => fail(new Error('Electron did not finish the frame pipe smoke test')), 45_000);

function fail(error) {
  console.error(error);
  app.exit(1);
}

async function verify(win) {
  const wc = win.webContents;
  wc.setBackgroundThrottling(false);
  win.show();
  win.focus();
  wc.debugger.attach();
  await wc.debugger.sendCommand('Emulation.setFocusEmulationEnabled', {enabled: true});

  const state = () => wc.executeJavaScript(`(() => {
    const preview = document.querySelector('[data-role=preview]');
    const timeline = document.querySelector('[data-role=timeline]');
    if (!preview || !timeline) return null;
    return {
      frame: preview.dataset.frame ?? null,
      cursor: timeline.getAttribute('aria-valuenow'),
      pixel: [...preview.getContext('2d').getImageData(preview.width >> 1, preview.height >> 1, 1, 1).data],
      bounds: timeline.getBoundingClientRect().toJSON(),
      notice: document.querySelector('#viewer-notifications')?.textContent,
    };
  })()`);
  async function waitFor(check, description) {
    const deadline = Date.now() + 12_000;
    let current;
    do {
      current = await state();
      if (current && check(current)) return current;
      await delay(30);
    } while (Date.now() < deadline);
    throw new Error(`${description}. Last viewer state: ${JSON.stringify(current)}`);
  }

  const opening = await waitFor(view => view.frame === '0', 'The project did not present frame 0');
  assert.deepEqual(opening.pixel, [255, 0, 0, 255]);
  console.log('Electron opened the project and displayed the expected red pixels at frame 0.');

  const { left, top, width } = opening.bounds;
  const y = Math.round(top + 10);
  const pointer = (type, fraction, buttons) => wc.debugger.sendCommand('Input.dispatchMouseEvent', {
    type, x: Math.round(left + width * fraction), y, buttons, pointerType: 'pen',
    ...(type === 'mouseMoved' ? {} : {button: 'left', clickCount: 1}),
  });
  await pointer('mousePressed', 0.2, 1);
  await waitFor(view => Number(view.cursor) > 0, 'The ruler did not accept the press');
  await pointer('mouseMoved', 0.6, 1);
  await pointer('mouseReleased', 0.6, 0);
  const landed = await waitFor(view => Number(view.cursor) >= 24 && view.frame === view.cursor,
    'Scrubbing did not present the committed frame');
  assert.deepEqual(landed.pixel, [255, 255, 255, 255]);
  console.log(`Electron scrubbed to frame ${landed.frame} and displayed the expected white pixels.`);
}

app.once('browser-window-created', (_, win) => {
  win.webContents.once('did-finish-load', () => verify(win).then(() => {
    clearTimeout(timeout);
    win.close();
  }, fail));
});
process.argv.splice(2, process.argv.length, project);
require('../dist/main.cjs');
