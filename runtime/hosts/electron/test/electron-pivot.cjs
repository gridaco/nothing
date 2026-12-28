// Run after just host-build with pnpm exec electron hosts/electron/test/electron-pivot.cjs.
const { app } = require('electron');
const assert = require('node:assert/strict');
const { mkdtempSync, readFileSync, rmSync, writeFileSync } = require('node:fs');
const { tmpdir } = require('node:os');
const { join } = require('node:path');
const { setTimeout: delay } = require('node:timers/promises');

const project = mkdtempSync(join(tmpdir(), 'nothing-pivot-'));
const artwork = join(project, 'sign.nothing');
const master = join(project, 'composition.timeline');
const index = 'composition fps 24/1 size 320x240\n[0,36) V1 sign.nothing\n';
const source = `<scene width='320' height='240' frame-rate='24' background='#FFFFFFFF' xmlns:host='urn:nothing:fixture'>
  <!-- Keep the author's placement and attachment metadata. -->
  <shape translate-x='104' translate-y='118' pivot-x='60' rotate='90' host:label='Mounted sign'>
    <rect width='80' height='36' anchor-u='0' anchor-v='.5'/>
    <fill><paint><solid color='#FF0000FF'/></paint></fill>
    <shape u='1' v='.5'><circle r='4'/><fill><paint><solid color='#0000FFFF'/></paint></fill></shape>
  </shape>
</scene>
`;
writeFileSync(artwork, source);
writeFileSync(master, index);
process.argv.splice(2, process.argv.length, project, '--frame=12');
app.setPath('userData', join(project, 'profile'));
for (const flag of ['disable-backgrounding-occluded-windows', 'disable-renderer-backgrounding'])
  app.commandLine.appendSwitch(flag);
app.once('quit', () => rmSync(project, { recursive: true, force: true }));

const pointerLog = [];
function tracePointerReplies(contents) {
  const register = contents.ipc.handle.bind(contents.ipc);
  contents.ipc.handle = (channel, handler) => {
    if (channel !== 'nothing.viewer.editor') return register(channel, handler);
    register(channel, async (event, command) => {
      const reply = await handler(event, command);
      if (command.op === 'viewportInput') {
        pointerLog.push([command.phase, command.pointer, command.point, reply.result?.state?.viewportGesture?.kind]);
        if (pointerLog.length > 12) pointerLog.shift();
      }
      return reply;
    });
  };
}

async function verify(win) {
  const wc = win.webContents;
  wc.setBackgroundThrottling(false);
  // Test input is injected into Chromium. A desktop mouse move can otherwise
  // enter the visible window between two trusted events and release capture.
  win.setIgnoreMouseEvents(true);
  win.show();
  app.focus({ steal: true });
  win.focus();
  wc.debugger.attach();
  await wc.debugger.sendCommand('Emulation.setFocusEmulationEnabled', { enabled: true });
  const js = code => wc.executeJavaScript(code);
  await js(`(() => {
    window.pivotTestEvents = [];
    for (const type of ['pointerdown', 'pointermove', 'pointerup', 'pointercancel', 'lostpointercapture', 'blur'])
      window.addEventListener(type, event => {
        window.pivotTestEvents.push({
          type, id: event.pointerId, time: event.timeStamp, buttons: event.buttons,
          x: event.clientX, y: event.clientY, role: event.target?.dataset?.role,
        });
        window.pivotTestEvents = window.pivotTestEvents.slice(-18);
      }, true);
  })()`);
  const role = name => `document.querySelector('[data-role=${name}]')`;
  const preview = role('preview');
  const hud = role('preview-hud');
  const editPivot = role('edit-pivot');
  const centerPivot = role('center-pivot');
  const resizeToggle = role('resize-from-toggle');
  const resizeFrom = role('resize-from');
  const state = async () => {
    const reply = await js("window.nothingViewer.editor({op:'getState'})");
    assert.equal(reply.error, undefined);
    return reply.result;
  };
  const bytes = () => readFileSync(artwork, 'utf8');
  const picture = () => js(`${preview}.toDataURL()`);
  const parked = () => js(`${preview}?.dataset.frame === '12' && !${preview}.dataset.previewGesture`);
  const key = (keyCode, modifiers = []) => {
    for (const type of ['keyDown', 'keyUp']) wc.sendInputEvent({ type, keyCode, modifiers });
  };
  const mouse = (type, point, buttons = type === 'mouseReleased' ? 0 : 1) => wc.debugger.sendCommand('Input.dispatchMouseEvent', {
    type, ...point, buttons, pointerType: 'pen',
    ...(type === 'mouseMoved' ? {} : { button: 'left', clickCount: 1 }),
  });
  async function waitFor(check, description) {
    const deadline = Date.now() + 10_000;
    while (Date.now() < deadline) {
      const value = await check();
      if (value) return value;
      await delay(25);
    }
    throw Error(description + '\n' + JSON.stringify({ state: await state(), pointerLog, events: await js('window.pivotTestEvents') }));
  }
  const accepted = revision => waitFor(async () => {
    const current = await state();
    return current.revision === revision && !current.dirty && await js(
      `${preview}.dataset.revision === '${revision}' && !${preview}.dataset.previewGesture`,
    );
  }, `Revision ${revision} was not saved and presented`);

  await waitFor(parked, 'No parked picture');
  key('0', ['shift']);
  const mapping = await waitFor(() => js(`(() => {
    const canvas = ${preview}, box = canvas.getBoundingClientRect();
    return Number(${role('zoom')}.dataset.level) === 1 && canvas.width === 320 &&
      { x: box.x, y: box.y, scale: box.width / canvas.width };
  })()`), 'The viewer did not reach true-size zoom');
  const at = (x, y) => ({
    x: Math.round(mapping.x + x * mapping.scale),
    y: Math.round(mapping.y + y * mapping.scale),
  });
  const coordinates = value => value.point.map(Math.round);
  const hudAt = (x, y) => js(`(() => {
    const canvas = ${hud}, box = canvas.getBoundingClientRect();
    if (!box.width || !box.height || getComputedStyle(canvas).visibility !== 'visible') return false;
    const dx = Math.round((${at(x, y).x} - box.left) * canvas.width / box.width);
    const dy = Math.round((${at(x, y).y} - box.top) * canvas.height / box.height);
    const pixels = canvas.getContext('2d').getImageData(dx - 1, dy - 1, 3, 3).data;
    return pixels.some((value, i) => i % 4 === 3 && value > 0);
  })()`);
  const original = at(164, 118);
  const relocated = at(164, 82);
  await mouse('mousePressed', original);
  await mouse('mouseReleased', original);
  const selected = await waitFor(async () => {
    const current = await state();
    return !current.viewportGesture && current.pointControls?.pivot && current;
  }, 'No resolved pivot after pointer selection');
  let revision = selected.revision;
  const originalPicture = await picture();
  assert.deepEqual(coordinates(selected.pointControls.pivot), [164, 118]);
  assert.deepEqual(coordinates(selected.pointControls.geometryAnchor), [164, 58]);
  await waitFor(() => hudAt(164, 118), 'No idle pivot crosshair inside the selected sign');
  assert.equal(await hudAt(164, 98), false, 'The ordinary HUD showed an extra geometry marker');

  async function drag(from, to, kind) {
    const saved = bytes();
    await mouse('mouseMoved', from, 0);
    await mouse('mousePressed', from);
    await waitFor(async () => (await state()).viewportGesture, 'Nothing took the press');
    await mouse('mouseMoved', to);
    const held = await waitFor(async () => {
      const current = await state();
      return current.transform?.kind === kind && current.transform.sequence > 0 && current;
    }, `No live ${kind} gesture`);
    assert.equal(bytes(), saved, 'The held gesture wrote the scene');
    return held.transform;
  }
  async function cancel(to, saved, displayed) {
    key('Escape');
    await mouse('mouseReleased', to);
    await waitFor(async () => {
      const current = await state();
      return !current.viewportGesture && !current.transform &&
        await js(`!${preview}.dataset.previewGesture`);
    }, 'Escape did not cancel the gesture');
    assert.equal((await state()).revision, revision);
    assert.equal(bytes(), saved);
    assert.equal(await picture(), displayed);
  }
  const moved = at(174, 126);
  const meta = process.platform === 'darwin' ? 'meta' : 'control';
  await drag(original, moved, 'move');
  await mouse('mouseReleased', moved);
  await accepted(++revision);
  assert.notEqual(await picture(), originalPicture);
  key('Z', [meta]);
  await accepted(++revision);
  assert.equal(bytes(), source);
  assert.equal(await picture(), originalPicture);

  await waitFor(() => js(`${editPivot} && !${editPivot}.disabled`), 'No Edit pivot control');
  await js(`${editPivot}.click()`);
  await waitFor(async () => (await state()).pointTool === 'pivot' &&
    await js(`${editPivot}.getAttribute('aria-pressed') === 'true' && !${editPivot}.disabled`),
    'Edit pivot did not activate in the viewer');
  const held = await drag(original, relocated, 'editPivot');
  assert.equal(Math.round(held.previewValues[0].values['pivot-x']), 24);
  await waitFor(async () => await hudAt(164, 82) && !await hudAt(164, 118),
    'The native HUD did not replace the press-time pivot during the drag');
  await mouse('mouseReleased', relocated);
  await accepted(++revision);
  assert.equal(await picture(), originalPicture, 'Changing the pivot moved rendered artwork');
  assert.deepEqual(coordinates((await state()).pointControls.pivot), [164, 82]);
  const pivotEdit = bytes();
  const [, savedPivot] = /pivot-x=['"]([^'"]+)['"]/.exec(pivotEdit);
  assert.equal(Math.round(Number(savedPivot)), 24);
  assert.match(pivotEdit, /host:label='Mounted sign'/);
  assert.equal(readFileSync(master, 'utf8'), index);

  key('Z', [meta]);
  await accepted(++revision);
  assert.equal(bytes(), source, 'One undo did not restore all source fields');
  key('Z', [meta, 'shift']);
  await accepted(++revision);
  assert.equal(bytes(), pivotEdit, 'Redo did not restore the compound edit');

  const chooseRegistration = value => js(`(() => {
    const select = ${resizeFrom};
    select.focus();
    select.value = '${value}';
    select.dispatchEvent(new Event('change', { bubbles: true }));
  })()`);
  await waitFor(() => js(`${resizeToggle}?.getAttribute('aria-disabled') === 'false'`), 'No Resize from control');
  await js(`${resizeToggle}.click()`);
  await waitFor(async () => (await state()).pointTool === 'geometryAnchor' &&
    await js(`${resizeFrom}.closest('details').open`), 'Resize from did not activate geometry controls');
  await chooseRegistration('center');
  await accepted(++revision);
  assert.equal(await picture(), originalPicture, 'Changing registration moved the current contour or its attachment');
  assert.deepEqual(coordinates((await state()).pointControls.geometryAnchor), [164, 98]);
  assert.deepEqual(coordinates((await state()).pointControls.pivot), [164, 82]);
  await waitFor(() => hudAt(164, 98), 'Resize from did not reveal the geometry anchor');
  await chooseRegistration('left');
  await accepted(++revision);
  assert.equal(await picture(), originalPicture);
  const width = "document.querySelector('[data-property=width] input')";
  await waitFor(() => js(`${width}?.value === '80'`), 'No Width value');
  await js(`${width}.focus(); ${width}.select();`);
  await wc.insertText('100');
  await waitFor(() => js(`${width}.value === '100'`), 'Width did not receive the typed number');
  await js(`${width}.blur()`);
  await accepted(++revision);
  const pixels = await js(`(() => {
    const context = ${preview}.getContext('2d');
    return [[158,57], [158,58], [158,151], [164,157]].map(([x, y]) =>
      [...context.getImageData(x, y, 1, 1).data]);
  })()`);
  assert.deepEqual(pixels, [
    [255, 255, 255, 255], [255, 0, 0, 255], [255, 0, 0, 255], [0, 0, 255, 255],
  ], 'Width moved the registered edge or failed to move the right-edge attachment');
  assert.deepEqual(coordinates((await state()).pointControls.pivot), [164, 82]);
  await js(`${resizeToggle}.click()`);
  await waitFor(async () => !(await state()).pointTool, 'Resize from stayed active after closing its control');

  // The projected corner is near (182, 158), and the pivot is (164, 82).
  // Rotate a quarter-turn. The handle's reach is in CSS pixels, even at
  // true-size zoom where the same drawing can occupy half as much space.
  const offset = 10 / mapping.scale;
  const turnEnd = at(88 - offset, 100 + offset);
  const turn = await drag(at(182 + offset, 158 + offset), turnEnd, 'rotate');
  assert.deepEqual(turn.center.map(Math.round), [164, 82]);
  await waitFor(() => hudAt(164, 82), 'The rotation lost its pivot marker');
  await mouse('mouseReleased', turnEnd);
  await accepted(++revision);
  assert.deepEqual(coordinates((await state()).pointControls.pivot), [164, 82]);
  assert.notEqual(await picture(), originalPicture);

  const turnedPicture = await picture();
  await waitFor(() => js(`${centerPivot} && !${centerPivot}.disabled`), 'No Center pivot action');
  await js(`${centerPivot}.click()`);
  await accepted(++revision);
  assert.equal(await picture(), turnedPicture, 'Center pivot shifted the rotated sign');
  const centered = coordinates((await state()).pointControls.pivot);
  assert.ok(Math.abs(centered[0] - 136) <= 3 && centered[1] === 82,
    `Center pivot missed the center of the rotated sign: ${centered}`);
  const finalPicture = await picture();
  const finalSource = bytes();
  await js(`${editPivot}.click()`);
  await waitFor(async () => (await state()).pointTool === 'pivot' &&
    await js(`${editPivot}.getAttribute('aria-pressed') === 'true' && !${editPivot}.disabled`),
    'Edit pivot did not reactivate in the viewer');
  const cancelledAt = at(centered[0], centered[1] + 36);
  await drag(at(...centered), cancelledAt, 'editPivot');
  await cancel(cancelledAt, finalSource, finalPicture);
  await waitFor(() => hudAt(...centered), 'The pivot HUD did not return after Escape');

  const previousSession = (await state()).sessionId;
  const loaded = new Promise(resolve => wc.once('did-finish-load', resolve));
  wc.reload();
  await loaded;
  await waitFor(parked, 'The reopened project did not paint frame 12');
  assert.notEqual((await state()).sessionId, previousSession);
  assert.equal(await picture(), finalPicture);
  assert.equal(bytes(), finalSource);
  console.log('Electron verified pivot HUD, Move through the crosshair, pivot editing, Resize from, undo/redo and reopening.');
}

app.once('browser-window-created', (_, win) => {
  tracePointerReplies(win.webContents);
  win.webContents.once('did-finish-load', () => verify(win).then(
    () => app.exit(0),
    error => { console.error(error); app.exit(1); },
  ));
});
require('../dist/main.cjs');
