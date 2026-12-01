// Run from the repository root with pnpm exec electron hosts/electron/test/electron-remove.cjs.
// Real input in the harness: Delete removes the selected clip and closes the film up behind a
// shot, Shift-Delete leaves a gap, and Backspace removes a picture that was dropped on the viewer.
const { app } = require('electron');
const assert = require('node:assert/strict');
const { mkdtempSync, cpSync, readFileSync, rmSync, existsSync } = require('node:fs');
const { tmpdir } = require('node:os');
const { join, resolve } = require('node:path');
const { setTimeout: delay } = require('node:timers/promises');
const temp = mkdtempSync(join(tmpdir(), 'n4-remove-'));
const film = join(temp, 'film');
cpSync(resolve(__dirname, '../../../examples/signal-atlas'), film, { recursive: true });
const index = join(film, 'composition.timeline');
const original = readFileSync(index, 'utf8');
process.argv = [process.argv[0], process.argv[1], film, '--frame=40'];
app.setPath('userData', join(temp, 'profile'));
// Another window in front must not pause the animation frames this test waits on.
for (const flag of ['disable-backgrounding-occluded-windows', 'disable-renderer-backgrounding']) app.commandLine.appendSwitch(flag);
app.once('quit', () => rmSync(temp, { recursive: true, force: true }));

async function run(win) {
  const wc = win.webContents;
  wc.setBackgroundThrottling(false);
  app.focus({ steal: true }); win.show(); win.focus();
  const js = code => wc.executeJavaScript(code).catch(error => { throw Error(`${error.message}\n  in: ${code.slice(0, 300)}`); });
  const role = name => `document.querySelector('[data-role=${name}]')`;
  async function waitFor(code, message) {
    for (let i = 0; i < 400; i++) { if (await js(code)) return; await delay(40); }
    throw Error(message);
  }
  await waitFor(role('preview') + '?.dataset.frame !== undefined', 'no picture');
  await waitFor(role('timeline') + ".dataset.thumbnailsReady === 'true'", 'no filmstrips');
  const state = async () => {
    for (let i = 0; i < 200; i++) {
      const now = await js(`window.n4Viewer.editor({op:'getState'}).then(reply => reply.result ?? null, () => null)`);
      if (now) return now;
      await delay(20);
    }
    throw Error('the editor did not answer');
  };
  const inspect = () => js(`window.n4Viewer.editor({op:'inspect'}).then(reply => reply.result)`);
  const rows = async () => (await inspect()).placements.map(row => `[${row.project}) ${row.track} ${row.name}`);
  const mouse = (type, point, held = true) => wc.sendInputEvent({
    type, ...point, ...(type === 'mouseMove' ? { modifiers: held ? ['leftButtonDown'] : [] } : { button: 'left', clickCount: 1 }),
  });
  const key = (keyCode, modifiers = []) => { for (const type of ['keyDown', 'keyUp']) wc.sendInputEvent({ type, keyCode, modifiers }); };
  // The canvas holds the plot: a 26 px ruler, the V2 lane, the V1 lane and the A1 lane, 56 px each, fitted to 192 frames.
  const plot = await js(`(() => { const b = ${role('timeline')}.getBoundingClientRect(); return { x: b.x, y: b.y, width: b.width }; })()`);
  const perFrame = plot.width / 192;
  const lane = { V2: plot.y + 26 + 28, V1: plot.y + 26 + 56 + 28, A1: plot.y + 26 + 112 + 28 };
  const onTrack = (track, frame) => ({ x: Math.round(plot.x + (frame + 0.5) * perFrame), y: Math.round(lane[track]) });
  /** Click a clip and wait until the editor has it selected. */
  async function select(track, frame, occurrence) {
    const point = onTrack(track, frame);
    mouse('mouseMove', point, false);
    mouse('mouseDown', point);
    mouse('mouseUp', point);
    for (let i = 0; i < 200; i++) {
      if ((await state()).selection?.occurrence === occurrence) return;
      await delay(40);
    }
    throw Error(`a click did not select ${occurrence}`);
  }
  /** Run an edit and wait for the revision it makes. */
  async function edited(act, message) {
    const before = (await state()).revision;
    await act();
    for (let i = 0; i < 200; i++) {
      const now = await state();
      if (now.revision !== before) return now;
      await delay(40);
    }
    throw Error(message);
  }
  const undo = () => edited(async () => {
    await waitFor('!' + role('undo') + '.disabled', 'undo not ready');
    await js(role('undo') + '.click()');
  }, 'undo did nothing');
  const whole = await rows();

  // An overlay goes alone. Nothing is selected afterwards and nothing else moved.
  await select('V2', 20, 'V2:transmission@0');
  let now = await edited(() => key('Delete'), 'Delete did not remove the overlay');
  assert.equal(now.selection, null);
  assert.deepEqual(await rows(), whole.filter(row => row !== '[0,56) V2 transmission'));
  now = await undo();
  assert.deepEqual(now.selection, { kind: 'placement', occurrence: 'V2:transmission@0' });
  assert.deepEqual(await rows(), whole);

  // Delete on a shot closes the film up behind it. The second sound moves onto a free track beside the first.
  await select('V1', 96, 'V1:analysis@64');
  await edited(() => key('Delete'), 'Delete did not remove the shot');
  let film_ = await inspect();
  assert.equal(film_.duration, 128);
  let after = film_.placements.map(row => `[${row.project}) ${row.track} ${row.name}`);
  for (const expected of ['[0,64) V1 survey', '[64,128) V1 survey', '[64,128) V2 transmission', '[0,128) A1 pings.wav', '[64,128) A2 pings.wav'])
    assert.ok(after.includes(expected), `${expected} is not in the film: ${after.join(', ')}`);
  assert.ok(!after.some(row => row.includes('analysis')), 'the shot is still there');
  await undo();
  assert.deepEqual(await rows(), whole);

  // Shift-Delete leaves the gap, and the film keeps its length.
  await select('V1', 96, 'V1:analysis@64');
  await edited(() => key('Delete', ['shift']), 'Shift-Delete did not remove the shot');
  film_ = await inspect();
  assert.equal(film_.duration, 192);
  assert.deepEqual(film_.placements.map(row => `[${row.project}) ${row.track} ${row.name}`), whole.filter(row => row !== '[64,128) V1 analysis'));
  await undo();
  assert.deepEqual(await rows(), whole);

  // Drop the image on the picture. It is selected as a layer, and Backspace takes it away, clip and all.
  const beforeDrop = (await state()).selections;
  const entry = `document.querySelector('.n4-media-item[data-source="assets/relief.png"]')`;
  await waitFor(`!!${entry}`, 'the media pane did not list the image');
  const from = await js(`(() => { const e = ${entry}; e.scrollIntoView({ block: 'nearest' }); const b = e.getBoundingClientRect();
    return { x: Math.round(b.x + b.width / 2), y: Math.round(b.y + b.height / 2) }; })()`);
  const where = await js(`(() => { const c = ${role('preview')}; const b = c.getBoundingClientRect();
    return { x: b.x, y: b.y, s: b.width / c.width }; })()`);
  const target = { x: Math.round(where.x + 480 * where.s), y: Math.round(where.y + 270 * where.s) };
  now = await edited(async () => {
    mouse('mouseMove', from, false);
    mouse('mouseDown', from);
    mouse('mouseMove', { x: from.x + 20, y: from.y + 10 });
    mouse('mouseMove', target);
    await waitFor(`${role('media-ghost')}.hidden === false`, 'no outline over the picture');
    mouse('mouseUp', target);
  }, 'the drop did nothing');
  assert.equal(now.selection?.kind, 'layer');
  assert.ok((await rows()).some(row => row.endsWith(' relief')), 'the image was not placed');
  now = await edited(() => key('Backspace'), 'Backspace did not remove the dropped picture');
  assert.equal(now.selection, null);
  assert.deepEqual(await rows(), whole);
  // The rows are as the film was opened. The artwork the drop created was written with the
  // drop, and stays in the folder to be placed again.
  assert.equal(now.dirty, false);
  assert.equal(existsSync(join(film, 'relief.xml')), true);

  // With nothing selected the keys do nothing.
  const quiet = now.revision;
  key('Delete');
  key('Backspace');
  await delay(300);
  assert.equal((await state()).revision, quiet, 'a key removed something with nothing selected');
  // Each step is one undo: the removal, then the drop.
  now = await undo();
  assert.ok((await rows()).some(row => row.endsWith(' relief')), 'undo did not bring the picture back');
  assert.equal(now.selection?.kind, 'layer', 'undo did not select the recovered layer');
  now = await undo();
  assert.deepEqual(now.selections, beforeDrop, 'undo did not restore the selection before the drop');
  assert.equal(readFileSync(index, 'utf8'), original);

  console.log('Delete removed an overlay and closed the film up behind a shot, Shift-Delete left a gap, ' +
    'and Backspace removed a picture dropped on the viewer with its clip.');
  app.exit(0);
}
app.once('browser-window-created', (_, win) => win.webContents.once('did-finish-load', () => run(win).catch(e => { console.error(e); app.exit(1); })));
require('../dist/main.cjs');
