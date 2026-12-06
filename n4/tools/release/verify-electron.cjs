const { app, dialog } = require('electron');
const assert = require('node:assert/strict');
const { once } = require('node:events');
const { join } = require('node:path');
const { setTimeout: sleep } = require('node:timers/promises');

const [project, destination, mode] = process.argv.slice(2);
assert(project && destination && ['replace', 'cancel'].includes(mode));
app.setPath('userData', join(process.cwd(), 'harness-profile-' + mode));
if (process.platform === 'win32') app.disableHardwareAcceleration();
app.commandLine.appendSwitch('disable-renderer-backgrounding');
app.commandLine.appendSwitch('disable-backgrounding-occluded-windows');
dialog.showErrorBox = (title, detail) => fail(new Error(title + ': ' + detail));
let saveRequests = 0;
dialog.showSaveDialog = async (owner, options) => {
  assert.equal(owner.getTitle(), 'Export Video');
  assert(options.properties.includes('showOverwriteConfirmation'));
  saveRequests++;
  return { canceled: false, filePath: destination };
};
const timeout = setTimeout(() => fail(new Error('N4 Electron export smoke timed out')), 80_000);
app.once('quit', () => clearTimeout(timeout));

function fail(error) {
  console.error(error);
  app.exit(1);
}

async function verify(win) {
  const run = expression => win.webContents.executeJavaScript(expression);
  const preview = "document.querySelector('[data-role=preview]')";
  const play = "document.querySelector('[data-role=play]')";
  const exportButton = "document.querySelector('[data-role=export]')";
  await waitFor(run, `${preview}?.dataset.frame === '0' && ${exportButton} && !${exportButton}.disabled`, 'first movie frame');
  if (mode === 'replace') {
    // Use the Media panel's bridge directly so the sampler runs even when a poster is out of view.
    const source = await run(`(async () => {
      const bridge = window.n4Viewer;
      const catalog = await bridge.editor({ op: 'listMedia' });
      const movie = catalog.result?.items.find(item => item.source === 'colors.mov' && item.kind === 'movie');
      if (!movie) throw new Error('Expected colors.mov in the media catalog');
      const picture = await bridge.mediaPicture(movie.source, 0, 64);
      if (!picture || picture.renderFailure) {
        throw new Error(picture?.renderFailure?.message ?? 'Source sampler returned no movie picture');
      }
      return { width: picture.width, frame: picture.frame, frames: picture.frames, red: picture.rgba[0] };
    })()`);
    assert.equal(source.width, 64);
    assert.equal(source.frame, 0);
    assert.equal(source.frames, 48);
    assert(source.red < 12, JSON.stringify(source));
    await run(`${play}.click()`);
    await waitFor(run, `Number(${preview}.dataset.frame) >= 4`, 'movie playback');
    await waitFor(run, `${play}.dataset.playing !== 'true'`, 'movie to finish');
    console.log('N4 Electron harness opened and played a film with the relocated release worker.');
  }

  const opened = new Promise(resolve => app.once('browser-window-created', (_, child) => {
    child.webContents.setBackgroundThrottling(false);
    child.webContents.once('did-finish-load', () => resolve(child));
  }));
  await run(`${exportButton}.click()`);
  const child = await opened;
  const dialogRun = expression => child.webContents.executeJavaScript(expression);
  await waitFor(dialogRun, "!!document.querySelector('[data-role=start-export]:enabled')", 'export controls');
  const result = await dialogRun(`new Promise(resolve => {
    const start = document.querySelector('[data-role=start-export]');
    const cancel = document.querySelector('[data-role=cancel-export]');
    const meter = document.querySelector('#export-meter');
    const percent = document.querySelector('[data-role=export-percent]');
    const status = document.querySelector('[role=status]');
    const progress = new Set();
    const observer = new MutationObserver(() => {
      const value = Number.parseInt(percent.textContent, 10);
      if (!meter.hidden && !cancel.hidden && !cancel.disabled && Number.isFinite(value)) {
        progress.add(value);
        if (${mode === 'cancel'} && value > 0 && value < 100) cancel.click();
      }
      const message = status.textContent;
      const level = status.dataset.level;
      if (level === 'success' || level === 'error' || message === 'Export cancelled') {
        observer.disconnect();
        resolve({ message, level, progress: [...progress], percent: percent.textContent });
      }
    });
    observer.observe(document.body, { subtree: true, childList: true, attributes: true });
    start.click();
  })`);
  assert.equal(saveRequests, 1);
  if (mode === 'replace') {
    assert.equal(result.level, 'success', result.message);
    assert.equal(result.percent, '100%');
    console.log('N4 Electron exported to 100% and replaced the selected MP4.');
  } else {
    assert.equal(result.message, 'Export cancelled');
    assert(result.progress.some(value => value > 0 && value < 100), JSON.stringify(result));
    console.log(`N4 Electron showed partial export progress (${result.progress.join('%, ')}%) and cancelled.`);
  }
  const closed = once(child, 'closed');
  await dialogRun("document.querySelector('[data-role=close-export]').click()");
  await closed;
  win.close();
}

async function waitFor(run, expression, description) {
  const deadline = Date.now() + 20_000;
  while (Date.now() < deadline) {
    if (await run(expression)) return;
    await sleep(40);
  }
  throw new Error('Timed out waiting for N4 Electron ' + description);
}

app.once('browser-window-created', (_, win) => {
  win.webContents.setBackgroundThrottling(false);
  win.webContents.once('did-finish-load', () => verify(win).catch(fail));
});

process.argv = [process.argv[0], process.argv[1], project];
require('../../hosts/electron/dist/main.cjs');
