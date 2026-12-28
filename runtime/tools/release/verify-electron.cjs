const { app, dialog } = require('electron');
const assert = require('node:assert/strict');
const { once } = require('node:events');
const { existsSync, mkdirSync, readFileSync, writeFileSync } = require('node:fs');
const { basename, extname, join } = require('node:path');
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
const timeout = setTimeout(() => fail(new Error('Nothing desktop export smoke timed out')), 80_000);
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
  const indexPath = join(project, 'composition.timeline');
  const originalIndex = readFileSync(indexPath);
  const assets = join(project, 'assets');
  const existingPath = join(assets, basename(destination));
  const extension = extname(destination);
  const importedFile = basename(destination, extension) + '-2' + extension;
  const importedPath = join(assets, importedFile);
  const originalAsset = mode === 'replace' ? readFileSync(destination) : undefined;
  if (originalAsset) {
    mkdirSync(assets, { recursive: true });
    writeFileSync(existingPath, originalAsset, { flag: 'wx' });
  }
  if (mode === 'replace') {
    // Use the Media panel's bridge directly so the sampler runs even when a poster is out of view.
    const source = await run(`(async () => {
      const bridge = window.nothingViewer;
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
    const parked = await verifyScrubbing(win, run, preview);
    await run(`${play}.click()`);
    await waitFor(run, `Number(${preview}.dataset.frame) > ${parked} + 4`, 'movie playback');
    await waitFor(run, `${play}.dataset.playing !== 'true'`, 'movie to finish');
    console.log('The Nothing desktop harness opened and played a film with the relocated release worker.');
  }

  const opened = new Promise(resolve => app.once('browser-window-created', (_, child) => {
    child.webContents.setBackgroundThrottling(false);
    child.webContents.once('did-finish-load', () => resolve(child));
  }));
  await run(`${exportButton}.click()`);
  const child = await opened;
  const dialogRun = expression => child.webContents.executeJavaScript(expression);
  const addToMedia = "document.querySelector('[data-role=add-export-to-media]')";
  await waitFor(dialogRun, "!!document.querySelector('[data-role=start-export]:enabled')", 'export controls');
  assert(await dialogRun(`${addToMedia}.hidden`), 'Add to Media should require a completed export');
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
  const closed = once(child, 'closed');
  if (mode === 'replace') {
    assert.equal(result.level, 'success', result.message);
    assert.equal(result.percent, '100%');
    const finishedExport = readFileSync(destination);
    assert(!finishedExport.equals(originalAsset), 'The export should differ from the same-name asset');
    assert(!existsSync(importedPath), 'Export should wait for the user to add the movie');
    await waitFor(dialogRun, `!${addToMedia}.hidden && !${addToMedia}.disabled`, 'Add to Media action');
    await dialogRun(`${addToMedia}.click()`);
    await closed;
    const importedSource = JSON.stringify('assets/' + importedFile);
    await waitFor(run, `[...document.querySelectorAll('.nothing-media-item')].some(item => item.dataset.source === ${importedSource})`,
      'export in the media pane');
    assert(readFileSync(existingPath).equals(originalAsset), 'Import should preserve the same-name asset');
    assert(readFileSync(importedPath).equals(finishedExport), 'The numbered asset should hold the finished export');
    console.log('The Nothing desktop app replaced the selected MP4 and added it to Media alongside the same-name asset.');
  } else {
    assert.equal(result.message, 'Export cancelled');
    assert(result.progress.some(value => value > 0 && value < 100), JSON.stringify(result));
    assert(await dialogRun(`${addToMedia}.hidden`), 'A cancelled export should offer no media action');
    assert(!existsSync(existingPath) && !existsSync(importedPath), 'A cancelled export should leave the media folder untouched');
    console.log(`The Nothing desktop app showed partial export progress (${result.progress.join('%, ')}%) and cancelled.`);
    await dialogRun("document.querySelector('[data-role=close-export]').click()");
    await closed;
  }
  assert(readFileSync(indexPath).equals(originalIndex), 'Export and import should preserve the timeline index');
  win.close();
}

async function verifyScrubbing(win, run, preview) {
  const timeline = "document.querySelector('[data-role=timeline]')";
  const cursor = `${timeline}.getAttribute('aria-valuenow')`;
  const red = `(() => {
    const canvas = ${preview};
    const pixel = canvas.getContext('2d').getImageData(canvas.width >> 1, canvas.height >> 1, 1, 1).data;
    return pixel[3] === 255 ? pixel[0] : NaN;
  })()`;
  assert(await run(`${red} < 12`), 'Expected dark pixels at the first movie frame');
  await waitFor(run, `${timeline}?.hasAttribute('aria-valuenow')`, 'timeline to mount');
  const { left, top, width } = await run(`${timeline}.getBoundingClientRect().toJSON()`);
  const { debugger: debuggerApi } = win.webContents;
  win.show();
  win.focus();
  debuggerApi.attach();
  try {
    await debuggerApi.sendCommand('Emulation.setFocusEmulationEnabled', { enabled: true });
    const pointer = (type, fraction, buttons) => debuggerApi.sendCommand('Input.dispatchMouseEvent', {
      type, buttons, pointerType: 'pen', x: Math.round(left + width * fraction), y: Math.round(top + 10),
      ...(type === 'mouseMoved' ? {} : { button: 'left', clickCount: 1 }),
    });
    async function scrub(from, to, witness, direction) {
      const previous = await run(cursor);
      await pointer('mousePressed', from, 1);
      await waitFor(run, `${cursor} !== ${JSON.stringify(previous)}`, 'ruler press');
      await pointer('mouseMoved', to, 1);
      await pointer('mouseReleased', to, 0);
      await waitFor(run, `${preview}.dataset.frame === ${cursor} && ${witness}`, direction + ' scrub');
      return run(`Number(${cursor})`);
    }
    const forward = await scrub(0.2, 0.7, `Number(${cursor}) >= 24 && ${red} > 240`, 'forward');
    const backward = await scrub(0.85, 0.15, `Number(${cursor}) < 24 && ${red} < 12`, 'backward');
    console.log(`The Nothing desktop app displayed frame 0 and scrubbed to white frame ${forward} and dark frame ${backward}.`);
    return backward;
  } finally {
    debuggerApi.detach();
  }
}

async function waitFor(run, expression, description) {
  const deadline = Date.now() + 20_000;
  while (Date.now() < deadline) {
    if (await run(expression)) return;
    await sleep(40);
  }
  throw new Error('Timed out waiting for the Nothing desktop app ' + description);
}

app.once('browser-window-created', (_, win) => {
  win.webContents.setBackgroundThrottling(false);
  win.webContents.once('did-finish-load', () => verify(win).catch(fail));
});

process.argv = [process.argv[0], process.argv[1], project];
require('../../hosts/electron/dist/main.cjs');
