// Run from spikes/host with pnpm exec electron test/electron-slide.cjs.
// Real pointer input drags an overlay clip in the harness timeline. The native editor saves it.
const { app } = require('electron');
const assert = require('node:assert/strict');
const { cpSync, mkdtempSync, readFileSync, rmSync } = require('node:fs');
const { tmpdir } = require('node:os');
const { join, resolve } = require('node:path');
const { setTimeout: delay } = require('node:timers/promises');

const temp = mkdtempSync(join(tmpdir(), 'n4-electron-slide-'));
const project = join(temp, 'film');
const master = join(project, 'composition.n4');
cpSync(resolve(__dirname, '../../examples/signal-atlas'), project, { recursive: true });
app.setPath('userData', join(temp, 'profile'));
app.once('quit', () => rmSync(temp, { recursive: true, force: true }));
const original = readFileSync(master, 'utf8');
const rows = '[0,56) V2 transmission\n[0,128) A1 score\n';
assert.ok(original.includes(rows));

async function slide(win) {
  app.focus({ steal: true });
  win.show();
  win.focus();
  const wc = win.webContents;
  const role = name => `document.querySelector('[data-role=${name}]')`;
  async function waitFor(check, message) {
    const deadline = Date.now() + 15000;
    while (Date.now() < deadline) {
      if (await check()) return;
      await delay(30);
    }
    throw Error(message);
  }
  const page = expression => () => wc.executeJavaScript(expression);
  await waitFor(page(role('preview') + '?.dataset.frame !== undefined'), 'Native picture did not arrive');
  await waitFor(page(role('undo') + '.disabled'), 'The editor controls did not settle');

  // The canvas holds the plot: a 26 px ruler, then the 56 px V1 and V2 lanes, fitted to 192 frames.
  const plot = await wc.executeJavaScript(`(() => {
    const bounds = ${role('timeline')}.getBoundingClientRect();
    return { x: bounds.x, y: bounds.y, width: bounds.width };
  })()`);
  const perFrame = plot.width / 192;
  const y = Math.round(plot.y + 26 + 56 + 28);
  const x = Math.round(plot.x + 20 * perFrame);
  const end = x + Math.round(8 * perFrame);
  const held = { modifiers: ['leftButtonDown'] };
  // A poster pixel ten frames into the clip, wherever the clip is drawn.
  const poster = start => wc.executeJavaScript(`(() => {
    const canvas = ${role('timeline')};
    const scale = canvas.width / canvas.getBoundingClientRect().width;
    const px = Math.round(${start + 10.5} * ${perFrame} * scale), py = Math.round((26 + 56 + 3 + 16) * scale);
    return [...canvas.getContext('2d').getImageData(px, py, 1, 1).data];
  })()`);
  await waitFor(page(role('timeline') + ".dataset.thumbnailsReady === 'true'"), 'The filmstrips did not load');
  const resting = await poster(0);
  for (const fill of [[0x30, 0x30, 0x35, 255], [0x45, 0x45, 0x4c, 255]])
    assert.notDeepEqual(resting, fill, 'The probe sits on the bare clip, not on its filmstrip');
  wc.sendInputEvent({ type: 'mouseDown', button: 'left', clickCount: 1, x, y });
  for (const step of [x + 6, Math.round((x + end) / 2)]) {
    wc.sendInputEvent({ type: 'mouseMove', x: step, y, ...held });
    await delay(120);
  }
  // The clip must reach the pointer without waiting for the engine to install the step.
  // Frame 60 lies beyond the clip's first span [0,56) and inside its last one [8,64).
  const reached = wc.executeJavaScript(`new Promise(resolve => {
    const canvas = ${role('timeline')};
    const scale = canvas.width / canvas.getBoundingClientRect().width;
    const px = Math.round(60.5 * ${perFrame} * scale), py = Math.round((26 + 56 + 3 + 32 + 9) * scale);
    const began = performance.now();
    (function probe() {
      const [red] = canvas.getContext('2d').getImageData(px, py, 1, 1).data;
      if (red > 30) resolve(performance.now() - began);
      else if (performance.now() - began > 2000) resolve(Infinity);
      else requestAnimationFrame(probe);
    })();
  })`);
  wc.sendInputEvent({ type: 'mouseMove', x: end, y, ...held });
  const followed = await reached;
  console.log(`The clip reached the pointer ${followed.toFixed(0)} ms after the move.`);
  assert.ok(followed < 60, 'The clip waited for the engine before following the pointer');
  await delay(250);
  // The engine has installed the step by now. The clip still carries its filmstrip.
  assert.deepEqual(await poster(8), resting, 'The sliding clip lost its filmstrip');
  assert.equal(readFileSync(master, 'utf8'), original, 'A drag wrote the master before Save');
  wc.sendInputEvent({ type: 'mouseUp', button: 'left', clickCount: 1, x: end, y });
  await waitFor(page('!' + role('undo') + '.disabled && !' + role('save') + '.disabled'), 'The drag left no undo step');
  await delay(300);
  const status = await wc.executeJavaScript(`(() => {
    const node = document.querySelector('[role=status]');
    return { level: node?.dataset.level, text: node?.textContent };
  })()`);
  assert.notEqual(status.level, 'error', 'The drag reported: ' + status.text);

  await wc.executeJavaScript(role('save') + '.click()');
  const moved = original.replace(rows, '[0,128) A1 score\n[8,64) V2 transmission\n');
  await waitFor(() => readFileSync(master, 'utf8') === moved, 'Save did not write the moved row:\n' + readFileSync(master, 'utf8'));

  // One undo returns the whole drag.
  await wc.executeJavaScript(role('undo') + '.click()');
  await waitFor(page(role('undo') + '.disabled && !' + role('redo') + '.disabled'), 'One undo did not return the drag');
  await waitFor(page('!' + role('save') + '.disabled'), 'The undone edit is not ready to save');
  await wc.executeJavaScript(role('save') + '.click()');
  await waitFor(() => readFileSync(master, 'utf8') === original, 'Undo and Save did not restore the master');
  await reorder({ wc, role, page, waitFor, plot, perFrame, held });
  await trim({ wc, role, page, waitFor, plot, perFrame, held });
}

// Drag the end of the opening overlay sixteen frames earlier. The reordered master has it at [0,56).
async function trim({ wc, role, page, waitFor, plot, perFrame, held }) {
  const y = Math.round(plot.y + 26 + 56 + 28);
  const saved = readFileSync(master, 'utf8');
  assert.ok(saved.includes('[0,56) V2 transmission'));
  const x = Math.round(plot.x + 56 * perFrame) - 3;
  const end = x - Math.round(16 * perFrame);
  assert.equal(await wc.executeJavaScript(`(() => {
    const canvas = ${role('timeline')};
    canvas.dispatchEvent(new PointerEvent('pointermove', { clientX: ${x}, clientY: ${y}, bubbles: true }));
    return canvas.style.cursor;
  })()`), 'ew-resize', 'The end of the overlay does not show a resize cursor');
  wc.sendInputEvent({ type: 'mouseDown', button: 'left', clickCount: 1, x, y });
  wc.sendInputEvent({ type: 'mouseMove', x: x - 6, y, ...held });
  await delay(120);
  // Frame 50 lies in the part of the clip that is cut away.
  const cut = wc.executeJavaScript(`new Promise(resolve => {
    const canvas = ${role('timeline')};
    const scale = canvas.width / canvas.getBoundingClientRect().width;
    const px = Math.round(50.5 * ${perFrame} * scale), py = Math.round((26 + 56 + 3 + 41) * scale);
    const began = performance.now();
    (function probe() {
      if (canvas.getContext('2d').getImageData(px, py, 1, 1).data[0] <= 30) resolve(performance.now() - began);
      else if (performance.now() - began > 2000) resolve(Infinity);
      else requestAnimationFrame(probe);
    })();
  })`);
  wc.sendInputEvent({ type: 'mouseMove', x: end, y, ...held });
  const followed = await cut;
  console.log(`The trimmed edge reached the pointer ${followed.toFixed(0)} ms after the move.`);
  assert.ok(followed < 60, 'The edge waited for the engine before following the pointer');
  // The playhead and the picture park on the last frame the overlay keeps.
  await waitFor(page(role('timeline') + ".getAttribute('aria-valuenow') === '39'"), 'The playhead did not ride the edge');
  await waitFor(page(role('preview') + ".dataset.frame === '39'"), 'The picture did not park on the edge frame');
  wc.sendInputEvent({ type: 'mouseUp', button: 'left', clickCount: 1, x: end, y });
  await waitFor(page('!' + role('save') + '.disabled'), 'The trim left nothing to save');
  await wc.executeJavaScript(role('save') + '.click()');
  const trimmed = saved.replace('[0,56) V2 transmission', '[0,40) V2 transmission');
  await waitFor(() => readFileSync(master, 'utf8') === trimmed, 'Save did not write the trimmed row:\n' + readFileSync(master, 'utf8'));
}

// Drag the middle shot to the front. The first shot must make room before the engine answers.
async function reorder({ wc, role, page, waitFor, plot, perFrame, held }) {
  const y = Math.round(plot.y + 26 + 28);
  // A pixel of the V1 lane's label strip or poster at a film frame.
  const sample = (frame, row) => `(() => {
    const canvas = ${role('timeline')};
    const scale = canvas.width / canvas.getBoundingClientRect().width;
    return [...canvas.getContext('2d').getImageData(
      Math.round(${frame + 0.5} * ${perFrame} * scale), Math.round((26 + 3 + ${row}) * scale), 1, 1).data];
  })()`;
  const poster = frame => wc.executeJavaScript(sample(frame, 16));
  await waitFor(page(role('timeline') + ".dataset.thumbnailsReady === 'true'"), 'The filmstrips did not reload');
  // Local frame 60 of the first shot stays visible beside the lifted one.
  const resting = await poster(60);
  const x = Math.round(plot.x + 96 * perFrame);
  const end = x - Math.round(40 * perFrame);
  wc.sendInputEvent({ type: 'mouseDown', button: 'left', clickCount: 1, x, y });
  wc.sendInputEvent({ type: 'mouseMove', x: x - 6, y, ...held });
  await delay(120);
  // Frame 10 holds the first shot until it makes room, then shows the bare lane.
  const cleared = wc.executeJavaScript(`new Promise(resolve => {
    const began = performance.now();
    (function probe() {
      if (${sample(10, 41)}[0] <= 30) resolve(performance.now() - began);
      else if (performance.now() - began > 2000) resolve(Infinity);
      else requestAnimationFrame(probe);
    })();
  })`);
  wc.sendInputEvent({ type: 'mouseMove', x: end, y, ...held });
  const made = await cleared;
  console.log(`The first shot made room ${made.toFixed(0)} ms after the move.`);
  assert.ok(made < 60, 'The other shots waited for the engine before making room');
  await delay(300);
  // The engine has reordered by now. The shot that made room still carries its filmstrip.
  // The same tile lands on another sub-pixel phase 64 frames on, so allow for resampling.
  const carried = await poster(124);
  assert.ok(carried.every((value, channel) => Math.abs(value - resting[channel]) <= 24),
    `A shot lost its filmstrip when it made room: ${carried} against ${resting}`);
  for (const fill of [[0x30, 0x30, 0x35, 255], [0x45, 0x45, 0x4c, 255]])
    assert.notDeepEqual(carried, fill, 'The shot that made room shows a bare clip');
  assert.equal(readFileSync(master, 'utf8'), original, 'A drag wrote the master before Save');
  wc.sendInputEvent({ type: 'mouseUp', button: 'left', clickCount: 1, x: end, y });
  await waitFor(page('!' + role('save') + '.disabled'), 'The reorder left nothing to save');
  await wc.executeJavaScript(role('save') + '.click()');
  const shots = '[0,64) V1 survey\n[0,56) V2 transmission\n[0,128) A1 score\n[64,128) V1 analysis\n';
  assert.ok(original.includes(shots));
  const moved = original.replace(shots,
    '[0,64) V1 analysis\n[0,56) V2 transmission\n[0,128) A1 score\n[64,128) V1 survey\n');
  await waitFor(() => readFileSync(master, 'utf8') === moved, 'Save did not write the reordered shots:\n' + readFileSync(master, 'utf8'));
  const status = await wc.executeJavaScript(`(() => {
    const node = document.querySelector('[role=status]');
    return { level: node?.dataset.level, text: node?.textContent };
  })()`);
  assert.notEqual(status.level, 'error', 'The reorder reported: ' + status.text);
}

app.once('browser-window-created', (_, win) => {
  win.webContents.once('did-finish-load', () => {
    slide(win).then(() => {
      console.log('Sliding an overlay, reordering a shot and trimming an end each save as one edit.');
      win.close();
    }).catch(error => { console.error(error); app.exit(1); });
  });
});
process.argv.splice(2, process.argv.length, project);
require('../harness/dist/main.cjs');
