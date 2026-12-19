// Run after bundling the harness, with NOTHING_HOST_BIN or N4_HOST_BIN set.
const { app, dialog } = require('electron');
const assert = require('node:assert/strict');
const childProcess = require('node:child_process');
const { copyFileSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } = require('node:fs');
const { tmpdir } = require('node:os');
const { basename, join, resolve } = require('node:path');
const { setTimeout: delay } = require('node:timers/promises');

const executable = process.env.NOTHING_HOST_BIN ?? process.env.N4_HOST_BIN;
assert(executable, 'Set NOTHING_HOST_BIN to the native sidecar');
const missingPipe = childProcess.spawnSync(executable, ['--home-preview'], {
  encoding: 'utf8', timeout: 5000,
});
assert.equal(missingPipe.status, 1, missingPipe.error?.message ?? missingPipe.stderr);
const workerName = basename(executable).replace(/\.exe$/i, '').toLowerCase();
const requiresFramePipe = 'expects an inherited binary pipe on descriptor 3';
// A caller-supplied wrapper can forward either worker's diagnostic.
const expectedNames = workerName === 'nothing-host' || workerName === 'n4-host'
  ? [workerName] : ['nothing-host', 'n4-host'];
const diagnosticLines = missingPipe.stderr.split(/\r?\n/);
assert(expectedNames.some(name => diagnosticLines.includes(`Error: ${name} ${requiresFramePipe}`)), missingPipe.stderr);

const root = mkdtempSync(join(tmpdir(), 'nothing-electron-frame-pipe-'));
const project = join(root, 'Smoke Film');
const media = process.argv.includes('--media');
const capture = resolve(__dirname, '../../../fixtures/video/screen-capture');
const captures = media ? require(join(capture, 'capture.json')).pictures : [];
mkdirSync(project);
if (media) {
  copyFileSync(join(capture, 'recording.mp4'), join(project, 'recording.mp4'));
  childProcess.execFileSync('ffmpeg', ['-v', 'error', '-f', 'lavfi', '-i', 'sine=frequency=440:sample_rate=48000:duration=4',
    '-ac', '2', '-c:a', 'pcm_s16le', join(project, 'tone.wav')], {timeout: 15_000});
  writeFileSync(join(project, 'composition.timeline'), 'composition fps 24/1 size 640x360\n[0,96) V1 recording.mp4\n[0,96) A1 tone.wav\n');
} else {
  writeFileSync(join(project, 'composition.timeline'), 'composition fps 24/1 size 320x180\n[0,24) V1 red.nothing\n[24,72) V1 white.nothing\n');
  writeFileSync(join(project, 'red.nothing'), '<scene background="#FF0000FF"/>');
  writeFileSync(join(project, 'white.nothing'), '<scene background="#FFFFFFFF"/>');
}

const editorExits = [];
const spawn = childProcess.spawn;
childProcess.spawn = function (program, args, options) {
  const child = spawn.call(this, program, args, options);
  if (resolve(program) === resolve(executable) && args?.includes('--editor')) {
    const primary = resolve(args.at(-1)) === resolve(project);
    editorExits.push(new Promise(done => child.once('close', (code, signal) => done({primary, code, signal}))));
  }
  return child;
};

app.disableHardwareAcceleration();
app.setPath('userData', join(root, 'profile'));
app.commandLine.appendSwitch('disable-renderer-backgrounding');
app.commandLine.appendSwitch('disable-backgrounding-occluded-windows');
app.once('quit', () => rmSync(project, {recursive: true, force: true}));
dialog.showErrorBox = (title, detail) => fail(new Error(`${title}\n${detail}`));
const timeout = setTimeout(() => fail(new Error('Electron did not finish the frame pipe smoke test')), 60_000);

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
    const context = preview.getContext('2d');
    const barcode = Array.from({length: 12}, (_, bit) => {
      const x = Math.floor((37 + bit * 18) * preview.width / 640);
      const y = Math.floor(326 * preview.height / 360);
      return context.getImageData(x, y, 1, 1).data[0] > 127 ? 1 << bit : 0;
    }).reduce((a, b) => a + b, 0);
    return {
      frame: preview.dataset.frame ?? null,
      cursor: timeline.getAttribute('aria-valuenow'),
      pixel: [...context.getImageData(preview.width >> 1, preview.height >> 1, 1, 1).data],
      barcode,
      playing: document.querySelector('[data-role=play]')?.dataset.playing === 'true',
      peaks: [...document.querySelectorAll('[data-role=meter-peak]')].map(peak => peak.textContent),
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
  function checkBarcode(view) {
    const expected = captures.findLast(([ms]) => ms * 24 <= Number(view.frame) * 1000)[1];
    assert.equal(view.barcode, expected, `Decoded barcode for timeline frame ${view.frame}`);
    return expected;
  }
  if (media) {
    console.log(`Electron opened the H.264 project and displayed frame 0 with barcode ${checkBarcode(opening)}.`);
  } else {
    assert.deepEqual(opening.pixel, [255, 0, 0, 255]);
    console.log('Electron opened the project and displayed the expected red pixels at frame 0.');
  }

  const { left, top, width } = opening.bounds;
  const y = Math.round(top + 10);
  const pointer = (type, fraction, buttons) => wc.debugger.sendCommand('Input.dispatchMouseEvent', {
    type, x: Math.round(left + width * fraction), y, buttons, pointerType: 'pen',
    ...(type === 'mouseMoved' ? {} : {button: 'left', clickCount: 1}),
  });
  async function scrub(from, to, check) {
    const before = await state();
    await pointer('mousePressed', from, 1);
    await waitFor(view => view.cursor !== before.cursor, 'The ruler did not accept the press');
    await pointer('mouseMoved', to, 1);
    await pointer('mouseReleased', to, 0);
    return waitFor(view => check(Number(view.cursor)) && view.frame === view.cursor,
      'Scrubbing did not present the committed frame');
  }
  const forward = await scrub(0.2, 0.6, frame => frame >= 24);
  if (!media) {
    assert.deepEqual(forward.pixel, [255, 255, 255, 255]);
    console.log(`Electron scrubbed to frame ${forward.frame} and displayed the expected white pixels.`);
    return;
  }
  console.log(`Electron scrubbed forward to frame ${forward.frame} with barcode ${checkBarcode(forward)}.`);
  const backward = await scrub(0.5, 0.1, frame => frame < 20);
  console.log(`Electron scrubbed backward to frame ${backward.frame} with barcode ${checkBarcode(backward)}.`);

  await wc.executeJavaScript("document.querySelector('[data-role=play]').click()");
  const playing = await waitFor(view => view.playing && Number(view.frame) > Number(backward.frame) + 4 &&
    view.peaks.length === 2 && view.peaks.every(peak => Number.isFinite(Number.parseFloat(peak))),
  'Playback did not advance with a non-silent stereo mix');
  console.log(`Electron played through frame ${playing.frame} with stereo peaks ${playing.peaks.join(', ')}.`);
}

app.once('browser-window-created', (_, win) => {
  win.webContents.once('did-finish-load', () => verify(win).then(() => {
    if (media) {
      assert(editorExits.length, 'No editor worker launch was observed');
      app.once('before-quit', event => {
        event.preventDefault();
        Promise.all(editorExits).then(exits => {
          const primary = exits.filter(exit => exit.primary);
          assert.deepEqual(primary, [{primary: true, code: 0, signal: null}]);
          console.log('The native editor worker exited cleanly and auxiliary workers stopped.');
          clearTimeout(timeout);
          app.quit();
        }).catch(fail);
      });
    } else clearTimeout(timeout);
    win.close();
  }).catch(fail));
});
process.argv.splice(2, process.argv.length, project);
require('../dist/main.cjs');
