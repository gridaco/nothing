// Run after just host-build with pnpm exec electron hosts/electron/test/electron-keyed-move.cjs.
const { app } = require('electron');
const assert = require('node:assert/strict');
const { mkdtempSync, readFileSync, rmSync, writeFileSync } = require('node:fs');
const { tmpdir } = require('node:os');
const { join } = require('node:path');
const { setTimeout: delay } = require('node:timers/promises');

const project = mkdtempSync(join(tmpdir(), 'nothing-keyed-move-'));
const index = 'composition fps 24/1 size 320x240\n[0,36) V1 card.nothing\n';
const artwork = join(project, 'card.nothing');
const source = `<scene width='320' height='240' frame-rate='24' background='#FFFFFFFF' xmlns:host='urn:nothing:fixture'>
  <!-- Keep the units and unrelated authored bytes. -->
  <shape translate-x='20' translate-y='30' host:label='Keyed card'>
    <rect anchor-u='0' anchor-v='0' offset-x='128' offset-y='6' width='72' height='56'/>
    <fill><paint><solid color='#FF0000FF'/></paint></fill>
    <animate attributeName='translate-x' fill='freeze'>
      <key frame='0' value='20' ease='linear'/>
      <key time='0.500s' value='44' ease='linear'/>
      <key frame='24' value='68'/>
    </animate>
  </shape>
</scene>
`;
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
        const { reached, gate, returned } = holdPicture;
        holdPicture = undefined;
        reached();
        await gate;
        returned();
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
  const request = command => js(`window.nothingViewer.editor(${JSON.stringify(command)})`);
  const state = async () => {
    const reply = await request({ op: 'getState' });
    assert.equal(reply.error, undefined);
    return reply.result;
  };
  const bytes = () => readFileSync(artwork, 'utf8');
  const picture = () => js(`${preview}.toDataURL()`);
  const red = [255, 0, 0, 255], white = [255, 255, 255, 255];
  const quartet = () => js(`(() => {
    const context = ${preview}.getContext('2d');
    return [[176,62], [248,62], [206,39], [206,95]]
      .map(([x,y]) => [...context.getImageData(x,y,1,1).data]);
  })()`);
  const key = (keyCode, modifiers = []) => {
    for (const type of ['keyDown', 'keyUp']) wc.sendInputEvent({ type, keyCode, modifiers });
  };
  const mouse = (type, point) => wc.sendInputEvent({
    type, ...point,
    ...(type === 'mouseMove' ? { modifiers: ['leftButtonDown'] } : { button: 'left', clickCount: 1 }),
  });
  async function waitFor(check, description) {
    const deadline = Date.now() + 10_000;
    while (Date.now() < deadline) {
      const value = await check();
      if (value) return value;
      await delay(25);
    }
    throw Error(description + '\n' + JSON.stringify(await state()));
  }
  const parked = () => js(`${preview}?.dataset.frame === '12' && !${preview}.dataset.previewGesture`);
  const accepted = revision => waitFor(async () => {
    const current = await state();
    return current.revision === revision && !current.dirty &&
      await js(`${preview}.dataset.revision === '${revision}' && !${preview}.dataset.previewGesture`);
  }, `Revision ${revision} was not saved and presented`);

  await waitFor(parked, 'No parked picture');
  // True-size zoom yields integral pointer deltas on both standard and Retina displays.
  key('0', ['shift']);
  const mapping = await waitFor(() => js(`(() => {
    const canvas = ${preview}, box = canvas.getBoundingClientRect();
    return Number(${role('zoom')}.dataset.level) === 1 && canvas.width === 320 &&
      { x: box.x, y: box.y, scale: box.width / canvas.width };
  })()`), 'The viewer did not reach true-size zoom');
  const [dx, dy] = [8, 6].map(delta => delta * mapping.scale);
  assert.ok(Number.isInteger(dx) && Number.isInteger(dy), 'The test requires integral pointer coordinates');
  const at = (x, y) => ({ x: Math.round(mapping.x + x * mapping.scale), y: Math.round(mapping.y + y * mapping.scale) });
  const hudAt = (x, y) => js(`(() => {
    const canvas = ${hud}, box = canvas.getBoundingClientRect();
    if (!box.width || !box.height || getComputedStyle(canvas).visibility !== 'visible') return false;
    const x = Math.round((${at(x, y).x} - box.left) * canvas.width / box.width);
    const y = Math.round((${at(x, y).y} - box.top) * canvas.height / box.height);
    const pixels = canvas.getContext('2d').getImageData(x - 3, y - 3, 7, 7).data;
    for (let i = 0; i < pixels.length; i += 4)
      if (pixels[i] === 37 && pixels[i + 1] === 99 && pixels[i + 2] === 235 && pixels[i + 3]) return true;
    return false;
  })()`);
  const from = at(208, 64), to = { x: from.x + dx, y: from.y + dy };
  mouse('mouseDown', from);
  mouse('mouseUp', from);
  await waitFor(async () => {
    const current = await state();
    return current.selection?.kind === 'layer' && !current.viewportGesture;
  }, 'The pointer did not finish selecting the card');
  await waitFor(() => hudAt(244, 62), 'The selection HUD is absent at the original position');
  assert.equal(await hudAt(252, 68), false);
  assert.deepEqual(await quartet(), [red, white, red, white]);
  const baseline = await picture();
  const before = (await state()).revision;

  async function drag() {
    mouse('mouseDown', from);
    await waitFor(async () => (await state()).viewportGesture, 'The card did not take the press');
    mouse('mouseMove', to);
    return waitFor(async () => {
      const current = await state();
      return current.transform?.kind === 'move' && current.transform.sequence > 0 && current;
    }, 'The keyed card did not take the drag');
  }
  function heldValues(current) {
    assert.equal(current.revision, before);
    assert.deepEqual(current.transform.previewValues[0].values, { 'translate-x': 52, 'translate-y': 36 });
    assert.equal(bytes(), source, 'The held drag wrote source bytes');
  }

  const gated = Promise.withResolvers(), gate = Promise.withResolvers(), returned = Promise.withResolvers();
  holdPicture = { reached: gated.resolve, gate: gate.promise, returned: returned.resolve };
  try {
    heldValues(await drag());
    await waitFor(() => Promise.race([gated.promise.then(() => true), delay(25, false)]),
      'The native Move picture did not reach the IPC gate');
    await waitFor(() => hudAt(252, 68), 'The HUD waited for the blocked picture');
    assert.equal(await picture(), baseline);
    key('Escape');
    mouse('mouseUp', to);
    await waitFor(async () => {
      const current = await state();
      return !current.viewportGesture && !current.transform;
    }, 'Escape did not cancel the move');
    assert.equal((await state()).revision, before);
    assert.equal(bytes(), source);
  } finally {
    gate.resolve();
  }
  await returned.promise;
  await js('new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))');
  await waitFor(() => hudAt(244, 62), 'The HUD did not return to its original position');
  assert.equal(await hudAt(252, 68), false);
  assert.equal(await picture(), baseline, 'A late native picture replaced the cancelled pose');
  assert.ok(await parked());

  const again = await drag();
  heldValues(again);
  const { gesture, sequence } = again.transform;
  await waitFor(() => js(`Number(${preview}.dataset.previewGesture) === ${gesture} &&
    Number(${preview}.dataset.previewSequence) >= ${sequence}`), 'The native Move picture was never presented');
  assert.deepEqual(await quartet(), [white, red, white, red]);
  const moved = await picture();
  mouse('mouseUp', to);
  await accepted(before + 1);
  assert.equal(await picture(), moved, 'Release changed the previewed pixels');
  const edited = bytes();
  const yTrack = /\s*<animate\s+attributeName=(['"])translate-y\1[^>]*>[\s\S]*?<\/animate>/;
  assert.match(edited, yTrack);
  assert.equal(edited.replace(yTrack, ''), source.replace("time='0.500s' value='44'", "time='0.500s' value='52'"));
  for (const [frame, expected] of [[0, 30], [11, 30], [12, 36], [13, 30], [24, 30]]) {
    const reply = await request({ op: 'properties', revision: before + 1, frame });
    assert.equal(reply.error, undefined);
    const y = reply.result.layers[0].properties.find(property => property.name === 'translate-y');
    assert.equal(y.value, expected, `The Y key changed the wrong pose at frame ${frame}`);
  }
  assert.equal(readFileSync(join(project, 'composition.timeline'), 'utf8'), index);

  const meta = process.platform === 'darwin' ? 'meta' : 'control';
  key('Z', [meta]);
  await accepted(before + 2);
  assert.equal(bytes(), source, 'One undo did not restore the source bytes');
  assert.equal(await picture(), baseline);
  key('Z', [meta, 'shift']);
  await accepted(before + 3);
  assert.equal(bytes(), edited, 'One redo did not restore the source bytes');
  assert.equal(await picture(), moved);

  // A full renderer reload opens a fresh sidecar session from disk.
  const previousSession = (await state()).sessionId;
  const loaded = new Promise(resolve => wc.once('did-finish-load', resolve));
  wc.reload();
  await loaded;
  await waitFor(parked, 'The reopened project did not paint frame 12');
  assert.notEqual((await state()).sessionId, previousSession);
  assert.equal(await picture(), moved, 'The reopened source drew a different position');
  assert.equal(bytes(), edited);
  console.log('Electron verified keyed mixed-axis Move, HUD feedback ahead of pixels, cancellation, undo and redo, and reopening the saved pose.');
}

app.once('browser-window-created', (_, win) => {
  interceptPicture(win.webContents);
  win.webContents.once('did-finish-load', () => verify(win).then(
    () => app.exit(0),
    error => { console.error(error); app.exit(1); },
  ));
});
require('../dist/main.cjs');
