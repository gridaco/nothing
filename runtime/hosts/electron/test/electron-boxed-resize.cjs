// Visible Electron probe for a keyed geometry resize. Run after just host-build.
const { app } = require('electron');
const assert = require('node:assert/strict');
const { mkdtempSync, readFileSync, rmSync, writeFileSync } = require('node:fs');
const { tmpdir } = require('node:os');
const { join } = require('node:path');
const { setTimeout: delay } = require('node:timers/promises');

const project = mkdtempSync(join(tmpdir(), 'nothing-geometry-resize-'));
const index = 'composition fps 24/1 size 320x240\n[0,36) V1 card.nothing\n';
const source = `<scene width='320' height='240' frame-rate='24' background='#FFFFFFFF' xmlns:host='urn:nothing:fixture'>
  <!-- Preserve host metadata and the authored time units. -->
  <shape translate-x='160' translate-y='116' rotate='90' host:label='Notice sign'>
    <rect width='40' height='40' anchor-u='.5' anchor-v='.5'>
      <animate attributeName='width' fill='freeze'>
        <key frame='0' value='40' ease='linear'/>
        <key time='1s' value='80'/>
      </animate>
    </rect>
    <fill><paint><solid color='#FF0000FF'/></paint></fill>
  </shape>
</scene>
`;
const artwork = join(project, 'card.nothing');
writeFileSync(artwork, source);
writeFileSync(join(project, 'composition.timeline'), index);
process.argv.splice(2, process.argv.length, project, '--frame=12');
app.setPath('userData', join(project, 'profile'));
for (const flag of ['disable-backgrounding-occluded-windows', 'disable-renderer-backgrounding'])
  app.commandLine.appendSwitch(flag);
app.once('quit', () => rmSync(project, { recursive: true, force: true }));

let holdPicture;
function interceptPicture(contents) {
  const register = contents.ipc.handle.bind(contents.ipc);
  contents.ipc.handle = (channel, handler) => {
    if (channel !== 'nothing.viewer.editorPreview') return register(channel, handler);
    register(channel, async (event, ...args) => {
      const picture = await handler(event, ...args);
      if (holdPicture && picture) {
        const { reached, gate } = holdPicture;
        holdPicture = undefined;
        reached();
        await gate;
      }
      return picture;
    });
  };
}

async function verify(win) {
  const wc = win.webContents;
  wc.setBackgroundThrottling(false);
  win.show();
  app.focus({ steal: true });
  win.focus();
  wc.debugger.attach();
  await wc.debugger.sendCommand('Emulation.setFocusEmulationEnabled', { enabled: true });
  const js = code => wc.executeJavaScript(code);
  const role = name => `document.querySelector('[data-role=${name}]')`;
  const preview = role('preview');
  const hud = role('preview-hud');
  const mode = role('resize-mode');
  const interval = `document.querySelector('.nothing-resize-interval')`;
  const state = () => js("window.nothingViewer.editor({op:'getState'}).then(reply => reply.result)");
  const pixel = y => js(`[...${preview}.getContext('2d').getImageData(
    Math.floor(160 * ${preview}.width / 320), Math.floor(${y} * ${preview}.height / 240), 1, 1).data]`);
  const red = [255, 0, 0, 255], white = [255, 255, 255, 255];
  const bytes = () => readFileSync(artwork, 'utf8');

  async function waitFor(check, message) {
    const deadline = Date.now() + 10000;
    while (Date.now() < deadline) {
      const value = await check();
      if (value) return value;
      await delay(25);
    }
    throw new Error(message + '\n' + JSON.stringify(await state()));
  }
  const mouse = (type, point) => wc.sendInputEvent({
    type, ...point,
    ...(type === 'mouseMove' ? { modifiers: ['leftButtonDown'] } : { button: 'left', clickCount: 1 }),
  });

  await waitFor(() => js(`${preview}?.dataset.frame === '12'`), 'No parked picture');
  const measure = () => js(`(() => {
    const canvas = ${preview}, box = canvas.getBoundingClientRect();
    return { x: box.x, y: box.y, scale: box.width / 320 };
  })()`);
  let mapping = await measure();
  const at = (x, y) => ({ x: Math.round(mapping.x + x * mapping.scale),
    y: Math.round(mapping.y + y * mapping.scale) });
  await js(`${mode}.dispatchEvent(new WheelEvent('wheel', {bubbles:true,cancelable:true,deltaY:20,ctrlKey:true}))`);
  assert.deepEqual(await measure(), mapping, 'Scrolling on the resize control zoomed the canvas');
  mouse('mouseDown', at(12, 12));
  await waitFor(async () => (await state()).viewportGesture?.kind === 'pending', 'No pending viewport press');
  await waitFor(() => js(`${mode}.disabled`), 'The resize control stayed active during a viewport press');
  mouse('mouseUp', at(12, 12));
  await waitFor(async () => !(await state()).viewportGesture && await js(`!${mode}.disabled`),
    'The resize control stayed disabled after the press');
  const hudAt = (x, y) => js(`(() => {
    const canvas = ${hud}, box = canvas.getBoundingClientRect();
    if (!box.width || !box.height) return false;
    const x = Math.round((${at(x, y).x} - box.left) * canvas.width / box.width);
    const y = Math.round((${at(x, y).y} - box.top) * canvas.height / box.height);
    const data = canvas.getContext('2d').getImageData(x - 5, y - 5, 11, 11).data;
    for (let i = 0; i < data.length; i += 4)
      if (data[i] === 37 && data[i + 1] === 99 && data[i + 2] === 235 && data[i + 3]) return true;
    return false;
  })()`);
  mouse('mouseDown', at(160, 116));
  mouse('mouseUp', at(160, 116));
  await waitFor(async () => {
    const current = await state();
    return current.selection?.kind === 'layer' && !current.viewportGesture;
  }, 'The pointer did not finish selecting the box');
  await waitFor(() => js(`${mode} && !${mode}.disabled`), 'No resize tool for the selected box');
  assert.equal(await js(`${mode}.value`), 'scale');
  await js(`${mode}.value = 'geometryAtPlayhead'; ${mode}.dispatchEvent(new Event('change', {bubbles:true}))`);
  await waitFor(async () => (await state()).resizeMode === 'geometryAtPlayhead', 'The geometry resize mode did not reach the engine');
  await waitFor(() => hudAt(160, 146), 'No selected edge in Geometry Resize mode');
  mapping = await measure();
  const before = (await state()).revision;
  assert.deepEqual(await pixel(167), white);

  const press = at(160, 146);
  press.y += 2;
  mouse('mouseDown', press);
  await waitFor(async () => (await state()).transform?.kind === 'resizeGeometry', 'The box handle did not claim the press');
  await waitFor(() => js(`!${interval}.hidden && ${interval}.value === 'Affected film frames 0–24'`),
    'The resize did not show its affected film frames');
  let lastSequence = 0;
  let destination;
  for (const delta of [14, 30]) {
    const gated = Promise.withResolvers();
    const gate = Promise.withResolvers();
    if (delta === 30) holdPicture = { reached: gated.resolve, gate: gate.promise };
    destination = { x: press.x, y: press.y + Math.round(delta * mapping.scale) };
    mouse('mouseMove', destination);
    const held = await waitFor(async () => {
      const current = await state();
      return current.transform?.sequence > lastSequence && current;
    }, 'No live resize update');
    const { gesture, sequence } = held.transform;
    if (delta === 30) {
      try {
        await waitFor(() => Promise.race([gated.promise.then(() => true), delay(25, false)]),
          'The resized picture did not reach the IPC gate');
        await waitFor(() => hudAt(160, 146 + delta), 'The resize HUD waited for the blocked picture');
        assert.equal(await js(`Number(${preview}.dataset.previewSequence)`), lastSequence);
      } finally {
        gate.resolve();
      }
    }
    lastSequence = sequence;
    await waitFor(() => js(`Number(${preview}.dataset.previewGesture) === ${gesture} &&
      Number(${preview}.dataset.previewSequence) >= ${sequence}`), 'No live native pixels');
    assert.equal(held.revision, before);
    assert.equal(bytes(), source);
    assert.deepEqual(await pixel(76), white, 'The pinned edge moved backward');
    assert.deepEqual(await pixel(92), red, 'The pinned edge moved forward');
    assert.deepEqual(await pixel(141 + delta), red, 'The dragged edge did not advance');
    assert.equal(await js(`${hud}.style.transform`), '', 'The HUD stretched a cached bitmap');
  }
  mouse('mouseUp', destination);
  await waitFor(async () => (await state()).revision === before + 1 && bytes() !== source,
    'The drag did not save one edit at release');
  await waitFor(() => js(`${interval}.hidden`), 'The resize interval stayed visible after release');
  const edited = bytes();
  assert.match(edited, /attributeName=['"]translate-y['"]/);
  assert.match(edited, /time='1s' value='80'/);
  assert.match(edited, /host:label='Notice sign'/);
  assert.doesNotMatch(edited, /scale-[xy]=/);
  assert.equal(readFileSync(join(project, 'composition.timeline'), 'utf8'), index);

  const key = modifiers => {
    for (const type of ['keyDown', 'keyUp']) wc.sendInputEvent({ type, keyCode: 'Z', modifiers });
  };
  const meta = process.platform === 'darwin' ? 'meta' : 'control';
  await waitFor(() => js(`Number(${preview}.dataset.revision) === ${before + 1}`), 'No committed picture');
  key([meta]);
  await waitFor(() => bytes() === source, 'One undo did not restore the source bytes');
  // The autosave write can finish before the viewer has applied the new
  // revision and re-enabled Redo.
  await waitFor(() => js(`Number(${preview}.dataset.revision) === ${before + 2}`), 'No undo picture');
  key([meta, 'shift']);
  await waitFor(() => bytes() === edited, 'One redo did not restore the edit');
  console.log('Electron geometry resize rendered two held poses, pinned the opposite edge, saved a compound key edit, and restored source bytes through undo and redo.');
}

app.once('browser-window-created', (_, win) => {
  interceptPicture(win.webContents);
  win.webContents.once('did-finish-load', () => verify(win).then(
    () => app.exit(0),
    error => { console.error(error); app.exit(1); },
  ));
});
require('../dist/main.cjs');
