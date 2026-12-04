// Run with pnpm exec electron hosts/electron/test/electron-skim.cjs.
const { app, screen } = require('electron');
const assert = require('node:assert/strict');
const { mkdirSync, mkdtempSync, rmSync, writeFileSync } = require('node:fs');
const { tmpdir } = require('node:os');
const { join } = require('node:path');
const { setTimeout: delay } = require('node:timers/promises');

const temp = mkdtempSync(join(tmpdir(), 'n4-skim-electron-'));
const root = join(temp, 'project');
mkdirSync(root);
const density = Number(process.env.N4_TEST_DENSITY || 1);
writeFileSync(join(root, 'composition.timeline'), [
  'composition fps 24/1 size 1920x1080',
  '[0,24) V1 red.nothing',
  '[24,72) V1 white.nothing',
  '',
].join('\n'));
writeFileSync(join(root, 'red.nothing'), '<scene background="#FF0000FF"/>');
writeFileSync(join(root, 'white.nothing'), '<scene background="#FFFFFFFF"/>');
app.setPath('userData', join(temp, 'profile'));
app.commandLine.appendSwitch('disable-backgrounding-occluded-windows');
app.commandLine.appendSwitch('disable-renderer-backgrounding');
app.once('quit', () => rmSync(temp, { recursive: true, force: true }));
process.argv.splice(2, process.argv.length, root, '--editing=tracks');

const timeout = setTimeout(() => {
  console.error('Electron timeline hover timed out');
  app.exit(1);
}, 45_000);

async function verify(win) {
  const wc = win.webContents;
  wc.setBackgroundThrottling(false);
  app.focus({ steal: true });
  win.show();
  win.focus();
  wc.debugger.attach();
  await wc.debugger.sendCommand('Emulation.setFocusEmulationEnabled', { enabled: true });
  const js = expression => wc.executeJavaScript(expression);
  const preview = "document.querySelector('[data-role=preview]')";
  const timeline = "document.querySelector('[data-role=timeline]')";
  const zoom = "document.querySelector('[data-role=zoom]')";
  const play = "document.querySelector('[data-role=play]')";
  const fitted = `(() => {
    const canvas = ${preview}, box = canvas.getBoundingClientRect();
    return canvas.width < 1920 && canvas.height < 1080 &&
      Math.abs(canvas.width - box.width * devicePixelRatio) <= 1 &&
      Math.abs(canvas.height - box.height * devicePixelRatio) <= 1;
  })()`;
  async function waitFor(expression, message) {
    const deadline = Date.now() + 12000;
    do {
      if (await js(expression)) return;
      await delay(30);
    } while (Date.now() < deadline);
    const state = await js(`({
      frame: ${preview}?.dataset.frame,
      playhead: ${timeline}?.getAttribute('aria-valuenow'),
      skimmer: document.querySelector('[data-role=skimmer]')?.hidden === false,
      focused: document.hasFocus(),
      status: document.querySelector('#viewer-notifications')?.textContent,
    })`);
    throw Error(message + ' ' + JSON.stringify(state));
  }
  await waitFor(`${preview}?.dataset.frame === '0'`, 'The parked picture did not arrive');
  assert.equal(await js('devicePixelRatio'), density);
  assert.equal(await js(fitted), true, 'The first picture did not use device-pixel fitted sampling ' +
    JSON.stringify(await js(`(() => {
      const c = ${preview}, box = c.getBoundingClientRect();
      return { raster: [c.width, c.height], css: [box.width, box.height], generation: c.dataset.pictureTargetGeneration };
    })()`)));
  const revision = await js(`${preview}.dataset.revision`);
  const pixel = `[...${preview}.getContext('2d').getImageData(${preview}.width >> 1, ${preview}.height >> 1, 1, 1).data]`;
  assert.deepEqual(await js(pixel), [255,0,0,255]);
  const firstGeneration = await js(`+${preview}.dataset.pictureTargetGeneration`);
  const [width, height] = win.getContentSize();
  win.setContentSize(width - 103, height - 91);
  await waitFor(`+${preview}.dataset.pictureTargetGeneration > ${firstGeneration} && ${fitted}`,
    'Resizing did not replace the parked raster');
  assert.equal(await js(`${preview}.dataset.frame`), '0');
  assert.equal(await js(`${timeline}.getAttribute('aria-valuenow')`), '0');
  await waitFor(`${timeline}.dataset.thumbnailsReady === 'true'`, 'Timeline thumbnails did not settle');
  await js(`(() => {
    const box = ${timeline}.getBoundingClientRect();
    ${timeline}.dispatchEvent(new PointerEvent('pointermove', {
      bubbles: true, pointerType: 'mouse', clientX: box.left + box.width * .6, clientY: box.top + 18,
    }));
  })()`);
  await waitFor(`Number(${preview}.dataset.frame) >= 24`, 'Timeline hover did not present the second shot');
  assert.deepEqual(await js(pixel), [255,255,255,255]);
  assert.equal(await js(`${timeline}.getAttribute('aria-valuenow')`), '0');
  assert.equal(await js(`${preview}.dataset.revision`), revision);
  const hovered = await js(`({ ...${preview}.dataset })`);
  win.setContentSize(width, height);
  await waitFor(`+${preview}.dataset.pictureTargetGeneration > ${hovered.pictureTargetGeneration} &&
    ${preview}.dataset.frame === '${hovered.frame}' && ${fitted}`, 'Resizing did not preserve the skimmed frame');
  await js(`${timeline}.dispatchEvent(new PointerEvent('pointerleave', { bubbles: true }))`);
  await waitFor(`${preview}.dataset.frame === '0'`, 'Leaving the timeline did not restore frame 0');
  assert.deepEqual(await js(pixel), [255,0,0,255]);

  async function selectZoom(value) {
    await waitFor(`!!${zoom}`, 'The zoom menu did not mount');
    await js(`(() => {
      const input = ${zoom};
      input.value = ${JSON.stringify(value)};
      input.dispatchEvent(new Event('change', { bubbles: true }));
    })()`);
  }
  await selectZoom('1');
  await waitFor(`${preview}.width === 1920 && ${preview}.height === 1080`, 'True size did not restore the native raster');
  const nativeGeneration = await js(`+${preview}.dataset.pictureTargetGeneration`);
  await selectZoom('2');
  await waitFor(`${zoom}.value === '2'`, 'The preview did not magnify');
  assert.equal(await js(`+${preview}.dataset.pictureTargetGeneration`), nativeGeneration);
  assert.equal(await js(`${preview}.width`), 1920);
  await selectZoom('fit');
  await waitFor(fitted, 'Fit did not restore the pane-sized raster');
  await js(`${play}.click()`);
  await waitFor(`${play}.dataset.playing === 'true' && +${preview}.dataset.frame >= 2`, 'Playback did not start');
  const playingGeneration = await js(`+${preview}.dataset.pictureTargetGeneration`);
  win.setContentSize(width - 103, height - 91);
  await waitFor(`${play}.dataset.playing === 'true' && +${preview}.dataset.pictureTargetGeneration > ${playingGeneration} && ${fitted}`,
    'Playback did not continue through a fitted target change');
  await js(`${play}.click()`);
  await waitFor(`${play}.dataset.playing === 'false'`, 'Playback did not pause');
  const cursor = await js(`${timeline}.getAttribute('aria-valuenow')`);
  writeFileSync(join(root, 'red.nothing'), '<scene background="#00FF00FF"/>');
  await waitFor(`+${preview}.dataset.revision > ${revision} && ${fitted}`, 'The reloaded picture did not retain fitted sampling');
  assert.equal(await js(`${timeline}.getAttribute('aria-valuenow')`), cursor);
}

app.once('browser-window-created', (_, win) => {
  const setDensity = () => {
    const display = screen.getDisplayMatching(win.getBounds());
    win.webContents.setZoomFactor(density / display.scaleFactor);
  };
  win.webContents.on('did-start-navigation', setDensity);
  win.webContents.once('dom-ready', setDensity);
  win.webContents.once('did-finish-load', () => verify(win).then(() => {
    clearTimeout(timeout);
    console.log(`Electron used fitted sampling at ${density}x for first open, resize, skim, playback and reload, with native sampling at true size and above`);
    win.close();
  }, error => {
    console.error(error);
    app.exit(1);
  }));
});
require('../dist/main.cjs');
