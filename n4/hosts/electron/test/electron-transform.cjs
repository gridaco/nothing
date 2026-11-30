// Run from the repository root with pnpm exec electron hosts/electron/test/electron-transform.cjs.
// Real input in the harness: a layer is dragged, turned and scaled by its handles. The
// outline goes with the pointer at once, the picture follows, and a save writes the values.
// Tiny layers still move, live additive selection can be cancelled, and preview
// keyboard input reaches the same editor session as the pointer.
const { app } = require('electron');
const assert = require('node:assert/strict');
const { mkdtempSync, cpSync, readFileSync, writeFileSync, rmSync } = require('node:fs');
const { tmpdir } = require('node:os');
const { join, resolve } = require('node:path');
const { setTimeout: delay } = require('node:timers/promises');
const temp = mkdtempSync(join(tmpdir(), 'n4-transform-'));
const film = join(temp, 'film');
cpSync(resolve(__dirname, '../../../examples/signal-atlas'), film, { recursive: true });
const artwork = join(film, 'survey.xml');
const original = readFileSync(artwork, 'utf8').replace('</sequence>',
  '  <rect name="Tiny" x="200" y="110" width="4" height="4" fill="#ef713d"/>\n</sequence>');
writeFileSync(artwork, original);
process.argv = [process.argv[0], process.argv[1], film, '--frame=42'];
app.setPath('userData', join(temp, 'profile'));
// Another window in front must not pause the animation frames this test waits on.
for (const flag of ['disable-backgrounding-occluded-windows', 'disable-renderer-backgrounding']) app.commandLine.appendSwitch(flag);
app.once('quit', () => rmSync(temp, { recursive: true, force: true }));

let holdMove;
function interceptMoves(contents) {
  const register = contents.ipc.handle.bind(contents.ipc);
  contents.ipc.handle = (channel, handler) => {
    if (channel !== 'n4.viewer.editor') return register(channel, handler);
    register(channel, async (event, request) => {
      if (holdMove && request?.op === 'viewportInput' && request.phase === 'move') {
        const held = holdMove;
        holdMove = undefined;
        await held;
      }
      return handler(event, request);
    });
  };
}

async function run(win) {
  const wc = win.webContents;
  wc.setBackgroundThrottling(false);
  app.focus({ steal: true }); win.show(); win.focus();
  const js = code => wc.executeJavaScript(code);
  const role = name => `document.querySelector('[data-role=${name}]')`;
  async function waitFor(code, message) {
    for (let i = 0; i < 400; i++) { if (await js(code)) return; await delay(40); }
    throw Error(message);
  }
  await waitFor(role('preview') + '?.dataset.frame !== undefined', 'no picture');
  await waitFor(role('timeline') + ".dataset.thumbnailsReady === 'true'", 'no filmstrips');
  await delay(300);
  // A question asked while a step of a drag is on its way is refused as stale. Ask again.
  const state = async () => {
    for (let i = 0; i < 200; i++) {
      const now = await js(`window.n4Viewer.editor({op:'getState'}).then(reply => reply.result ?? null, () => null)`);
      if (now) return now;
      await delay(20);
    }
    throw Error('the editor did not answer');
  };
  const where = () => js(`(() => { const c = ${role('preview')}; const b = c.getBoundingClientRect();
    return { x: b.x, y: b.y, s: b.width / c.width }; })()`);
  const picture = await where();
  // A point of the picture as the pointer sees it, and back.
  const at = ([x, y]) => ({ x: Math.round(picture.x + x * picture.s), y: Math.round(picture.y + y * picture.s) });
  function gripAt(quad, index) {
    const point = quad[index], other = quad[(index + 2) % 4];
    const ray = point.map((value, axis) => value - other[axis]);
    const outside = 3 / (Math.hypot(...ray) * picture.s);
    // Inside its box a thin selection gives the body priority over a corner.
    return at(point.map((value, axis) => value + ray[axis] * outside));
  }
  const mouse = (type, point, held = true, modifiers = []) => wc.sendInputEvent({
    type, ...point, modifiers: type === 'mouseMove' && held ? ['leftButtonDown', ...modifiers] : modifiers,
    ...(type === 'mouseMove' ? {} : { button: 'left', clickCount: 1 }),
  });
  const selected = (...layers) => `window.n4Viewer.editor({op:'getState'}).then(reply => {
    const actual = reply.result?.selections.map(target => target.layers?.join('.')).sort();
    return JSON.stringify(actual) === ${JSON.stringify(JSON.stringify(layers.map(String).sort()))};
  }, () => false)`;
  const pending = `window.n4Viewer.editor({op:'getState'}).then(reply => reply.result?.viewportGesture?.kind === 'pending', () => false)`;
  const revised = revision => `window.n4Viewer.editor({op:'getState'}).then(reply => reply.result?.revision > ${revision}, () => false)`;
  const key = keyCode => { for (const type of ['keyDown', 'keyUp']) wc.sendInputEvent({ type, keyCode }); };
  const cursor = () => js(role('preview-pane') + '.style.cursor');
  const settled = async message => {
    await waitFor(`${role('preview-hud')}.style.transform === ''`, message);
    for (let i = 0; i < 200; i++) { const now = await state(); if (!now.viewportGesture && !now.transform) return now; await delay(40); }
    throw Error(message);
  };
  const save = async () => {
    await waitFor(role('save') + ".dataset.saving === 'saved'", 'the harness does not say the film is saved');
    assert.equal((await state()).dirty, false, 'an edit is not in its file');
    return readFileSync(artwork, 'utf8');
  };
  // Every transform the outline's canvas is given, so a lead the engine caught up with at once is still seen.
  await js(`(() => { const h = ${role('preview-hud')}; window.__led = [];
    new MutationObserver(() => window.__led.push(h.style.transform)).observe(h, { attributes: true, attributeFilter: ['style'] }); })()`);
  await js(`(() => {
    const pane = ${role('preview-pane')};
    window.__previewInput = [];
    const trace = event => {
      const {type, pointerId, buttons, clientX, clientY, timeStamp} = event;
      const captured = pointerId === undefined ? undefined : pane.hasPointerCapture(pointerId);
      window.__previewInput.push({type, pointerId, buttons, clientX, clientY, timeStamp, captured});
      if (window.__previewInput.length > 15) window.__previewInput.shift();
    };
    for (const type of ['pointerdown', 'pointermove', 'pointerup', 'pointercancel', 'gotpointercapture', 'lostpointercapture'])
      pane.addEventListener(type, trace);
    for (const type of ['blur', 'focus']) window.addEventListener(type, trace);
  })()`);
  const led = async () => (await js('window.__led.splice(0)'))
    .map(value => value.match(/^matrix\(([^)]*)\)/)?.[1].split(', ').map(Number)).filter(Boolean);
  const line = (text, name) => text.split('\n').find(row => row.includes(`name="${name}"`));
  const number = (row, name) => row.match(new RegExp(` ${name}="([^"]*)"`))?.[1];

  // Press on the edition text to select it. A move begins after the drag threshold.
  const from = at([120, 410]), by = { x: 60, y: 24 };
  mouse('mouseMove', from, false);
  await delay(150);
  mouse('mouseDown', from);
  await waitFor(pending, 'the press did not wait for a tap or drag');
  await waitFor(selected(4), 'the press did not select the edition text');
  const meterQuad = (await state()).hud.compositionQuad;
  const meterCenter = (meterQuad[2][0] + meterQuad[3][0]) / 2;
  const meterEdge = Math.max(...meterQuad.map(point => point[1]));
  await waitFor(`(() => {
    const canvas = ${role('preview-hud')};
    const preview = ${role('preview')};
    const bounds = canvas.getBoundingClientRect(), picture = preview.getBoundingClientRect();
    const s = picture.width / preview.width, d = canvas.width / bounds.width;
    const x = Math.round((picture.x - bounds.x + s * ${meterCenter} - 8) * d);
    const y = Math.round((picture.y - bounds.y + s * ${meterEdge} + 6) * d);
    const pixels = canvas.getContext('2d').getImageData(x, y, Math.round(16 * d), Math.round(18 * d)).data;
    for (let i = 0; i < pixels.length; i += 4) {
      if (pixels[i] === 37 && pixels[i + 1] === 99 && pixels[i + 2] === 235 && pixels[i + 3] === 255) return true;
    }
    return false;
  })()`, 'the selection did not show its size meter');
  const crossed = 8;
  mouse('mouseMove', { x: from.x + crossed, y: from.y });
  let held;
  for (let i = 0; i < 100 && !(held = (await state()).transform); i++) await delay(40);
  if (held?.kind !== 'move') {
    const { revision, frame, scope, viewportGesture, selections, handle, transform } = await state();
    const display = await js(`({focused:document.hasFocus(), frame:${role('preview')}.dataset.frame,
      input:window.__previewInput})`);
    assert.fail('Crossing the threshold did not hold the text: ' +
      JSON.stringify({ revision, frame, scope, viewportGesture, selections, handle, transform, display }));
  }
  assert.deepEqual(held.layer.layers, [4]);
  await waitFor(`${role('preview-hud')}.style.transform === ''`, 'the first drag step did not settle');
  const firstStep = await state();
  const to = { x: from.x + by.x, y: from.y + by.y };
  await led();
  mouse('mouseMove', to);
  await waitFor(revised(firstStep.revision), 'the second drag step did not arrive');
  const finalStep = (await state()).transform;
  mouse('mouseUp', to);
  const moved = await settled('the drag did not end');
  if (!firstStep.transform.hasSnapGuides) {
    const leads = await led();
    assert.ok(leads.some(([a, b, c, d, e, f]) => a === 1 && b === 0 && c === 0 && d === 1 &&
      Math.abs(e - (by.x - crossed)) < 0.01 && Math.abs(f - by.y) < 0.01), 'the outline did not go with the pointer: ' + JSON.stringify(leads));
  }
  assert.equal(moved.canUndo, true);
  const pointerDelta = [by.x / picture.s, by.y / picture.s];
  const delta = finalStep.previewMatrix.map(row => row[2]);
  for (let axis = 0; axis < 2; axis++) {
    const tolerance = finalStep.hasSnapGuides ? 6 / picture.s : 0.001;
    assert.ok(Math.abs(delta[axis] - pointerDelta[axis]) <= tolerance, `motion ${delta} for pointer ${pointerDelta}`);
  }
  let text = await save();
  const [x, y] = number(line(text, 'Edition'), 'position').split(' ').map(Number);
  assert.ok(Math.abs(x - (38 + delta[0])) < 0.011 && Math.abs(y - (397 + delta[1])) < 0.011, `position ${x} ${y}`);
  // Nothing else in the file changed.
  assert.equal(text.replace(` position="${x} ${y}"`, ' position="38 397"'), original);

  // The pointer shows what it would hold: the layer, a corner, or a turn just outside a corner.
  const quad = (await state()).hud.compositionQuad;
  const corner = quad[2], middle = [(quad[0][0] + quad[2][0]) / 2, (quad[0][1] + quad[2][1]) / 2];
  mouse('mouseMove', at(middle), false);
  await waitFor(`${role('preview-pane')}.style.cursor === 'move'`, 'no move cursor over the layer: ' + await cursor());
  mouse('mouseMove', gripAt(quad, 2), false);
  await waitFor(`(() => {
    const cursor = ${role('preview-pane')}.style.cursor;
    return cursor.startsWith('url(') && cursor.endsWith(', nwse-resize');
  })()`, 'no resize cursor on the corner')
    .catch(async error => {
      const now = await state();
      const { x, y } = gripAt(quad, 2);
      const queried = [(x - picture.x) / picture.s, (y - picture.y) / picture.s];
      const raw = await js(`window.n4Viewer.editor({op:'handleAt', revision:${now.revision}, frame:${now.frame},
        point:${JSON.stringify(queried)}, pixel:${1 / picture.s}})`);
      throw new Error(`${error.message}: ${JSON.stringify({cursor:await cursor(), actualView:await where(),
        picture, corner, handle:now.handle, pointer:await js('window.__previewInput.slice(-3)'), raw})}`);
    });
  const outside = { x: at(corner).x + 12, y: at(corner).y + 12 };
  mouse('mouseMove', outside, false);
  await waitFor(`(() => {
    const cursor = ${role('preview-pane')}.style.cursor;
    return cursor.startsWith('url(') && cursor.endsWith(', grab');
  })()`, 'no turn cursor outside the corner: ' + await cursor());

  // Turn it from there. Steps come faster than the engine answers, and the outline leads each one.
  mouse('mouseDown', outside);
  for (let i = 0; i < 100 && !(held = (await state()).transform); i++) await delay(40);
  assert.equal(held?.kind, 'rotate');
  await led();
  const began = Date.now();
  const before = (await state()).revision;
  const steps = 30;
  const firstCursor = await cursor();
  // Hold the first rotate step before the sidecar can accept it.
  const blocked = Promise.withResolvers();
  holdMove = blocked.promise;
  try {
    mouse('mouseMove', { x: outside.x - 2, y: outside.y + 3 });
    await waitFor(`(() => {
      const cursor = ${role('preview-pane')}.style.cursor;
      return cursor.startsWith('url(') && cursor.endsWith(', grab') && cursor !== ${JSON.stringify(firstCursor)};
    })()`, 'the held turn cursor did not follow the pointer');
    assert.equal((await state()).revision, before, 'the cursor waited until the engine advanced the turn');
  } finally {
    holdMove = undefined;
    blocked.resolve();
  }
  for (let i = 2; i <= steps; i++) {
    mouse('mouseMove', { x: outside.x - i * 2, y: outside.y + i * 3 });
    await delay(16);
  }
  const last = { x: outside.x - steps * 2, y: outside.y + steps * 3 };
  mouse('mouseUp', last);
  const turned = await settled('the turn did not end');
  assert.ok((await led()).some(([, b, c]) => Math.abs(b) > 1e-3 && Math.abs(c) > 1e-3),
    'the outline did not follow the unsnapped turn ahead of the picture');
  const took = Date.now() - began, installed = turned.revision - before;
  text = await save();
  const rotation = Number(number(line(text, 'Edition'), 'rotation'));
  assert.ok(rotation > 5 && rotation < 90, `rotation ${rotation}`);
  // The outline the engine drew is the turned box: its corners are no longer level.
  const tilted = turned.hud.compositionQuad;
  assert.ok(Math.abs(tilted[1][1] - tilted[0][1]) > 5, JSON.stringify(tilted));

  // Pull a corner out, away from the opposite one. A text has no size of its own yet, so
  // its scale grows. The turn left the lower corner under the edge of the pane, so take the upper one.
  const pulled = gripAt(tilted, 0);
  const away = { x: pulled.x - 25, y: pulled.y - 43 };
  mouse('mouseMove', pulled, false);
  await delay(200);
  mouse('mouseDown', pulled);
  for (let i = 0; i < 100 && !(held = (await state()).transform); i++) await delay(40);
  assert.equal(held?.kind, 'scale');
  mouse('mouseMove', away);
  await delay(100);
  mouse('mouseUp', away);
  await settled('the scale did not end');
  text = await save();
  const scale = number(line(text, 'Edition'), 'scale').split(' ').map(Number);
  assert.ok(scale.every(factor => factor > 1), `scale ${scale}`);

  // Escape puts a held layer back.
  const grab = at([(tilted[0][0] + tilted[2][0]) / 2, (tilted[0][1] + tilted[2][1]) / 2]);
  mouse('mouseMove', grab, false);
  await delay(150);
  mouse('mouseDown', grab);
  await waitFor(pending, 'the body press did not wait for a tap or drag');
  mouse('mouseMove', { x: grab.x + 80, y: grab.y });
  for (let i = 0; i < 100 && !(held = (await state()).transform); i++) await delay(40);
  assert.equal(held?.kind, 'move');
  key('Escape');
  const back = await settled('Escape did not end the drag');
  assert.equal(back.dirty, false, 'Escape left a change');
  mouse('mouseUp', { x: grab.x + 80, y: grab.y });

  // Three gestures are three steps back.
  for (let i = 0; i < 3; i++) {
    await waitFor('!' + role('undo') + '.disabled', 'undo not ready');
    const revision = (await state()).revision;
    await js(role('undo') + '.click()');
    for (let n = 0; n < 200 && (await state()).revision === revision; n++) await delay(40);
  }
  assert.equal((await state()).canUndo, false);
  assert.equal(await save(), original);

  // At fitted zoom a tiny selected rectangle has a move body and its tap makes no edit.
  const tiny = at([202, 112]);
  mouse('mouseDown', tiny);
  mouse('mouseUp', tiny);
  await waitFor(selected(7), 'the tiny rectangle was not selected');
  const tapped = await settled('the tiny tap did not settle');
  assert.equal(tapped.canUndo, false, 'a tap left an edit');
  mouse('mouseMove', tiny, false);
  await waitFor(`${role('preview-pane')}.style.cursor === 'move'`, 'the tiny selection lost its move body');
  const tinyTo = { x: tiny.x + 23, y: tiny.y + 13 };
  mouse('mouseDown', tiny);
  mouse('mouseMove', tinyTo);
  mouse('mouseUp', tinyTo);
  await waitFor(`window.n4Viewer.editor({op:'getState'}).then(reply => reply.result?.revision > ${tapped.revision}, () => false)`,
    'the tiny move did not edit the layer');
  await settled('the tiny move did not end');
  const tinyPosition = number(line(await save(), 'Tiny'), 'position').split(' ').map(Number);
  assert.ok(Math.abs(tinyPosition[0] - 23 / picture.s) < 6 / picture.s + 0.011 &&
    Math.abs(tinyPosition[1] - 13 / picture.s) < 6 / picture.s + 0.011);
  const movedTiny = at([202 + tinyPosition[0], 112 + tinyPosition[1]]);

  // Shift adds a second layer, and a second Shift-tap on the same layer toggles it out.
  for (const type of ['mouseDown', 'mouseUp']) mouse(type, from, false, ['shift']);
  await waitFor(selected(4, 7), 'Shift-tap did not add the edition text');
  await settled('the Shift-tap did not settle');
  for (const type of ['mouseDown', 'mouseUp']) mouse(type, from, false, ['shift']);
  await waitFor(selected(7), 'Shift-tap did not remove the edition text');
  await settled('the second Shift-tap did not settle');

  // A marquee previews the additional layer before release and Escape restores the starting selection.
  const bandStart = at([30, 389]), bandEnd = at([300, 460]);
  mouse('mouseDown', bandStart, false, ['shift']);
  mouse('mouseMove', bandEnd, true, ['shift']);
  await waitFor(selected(4, 7), 'the additive marquee did not update during the drag');
  key('Escape');
  await waitFor(selected(7), 'Escape did not restore the selection before the marquee');
  mouse('mouseUp', bandEnd);
  await settled('the marquee cancel did not settle');

  // A plain tap selects the plate group. Command goes directly to the child.
  const plate = at([600, 300]);
  const tap = (point, modifiers = []) => {
    for (const type of ['mouseDown', 'mouseUp']) mouse(type, point, false, modifiers);
  };
  tap(plate);
  await waitFor(selected(0), 'the plate tap did not select its group');
  await settled('the group tap did not settle');
  tap(plate, [process.platform === 'darwin' ? 'meta' : 'control']);
  await waitFor(`window.n4Viewer.editor({op:'getState'}).then(reply => {
    const path = reply.result?.selection?.layers;
    return path?.length === 2 && path[0] === 0;
  }, () => false)`, 'the modified tap did not select the leaf inside the group');
  const leaf = (await settled('the modified tap did not settle')).selection.layers.join('.');

  // The second tap arrives while the first can still be waiting for the sidecar.
  tap(movedTiny);
  await waitFor(selected(7), 'the tiny rectangle was not selected again');
  await settled('the tiny tap did not settle');
  tap(plate);
  tap(plate);
  await waitFor(selected(leaf), 'the rapid double-tap did not drill into the group');
  await settled('the double-tap did not settle');

  // Option can change a resize's anchor while the pointer is held still.
  tap(from);
  await waitFor(selected(4), 'the edition text was not selected for a centered resize');
  const centered = await settled('the edition tap did not settle');
  const midpoint = ({hud: {compositionQuad: [a, , b]}}) => a.map((value, axis) => (value + b[axis]) / 2);
  const nearPoint = (a, b) => a.every((value, axis) => Math.abs(value - b[axis]) < 0.03);
  const edge = gripAt(centered.hud.compositionQuad, 2);
  const beyond = { x: edge.x + 37, y: edge.y + 11 };
  mouse('mouseDown', edge);
  mouse('mouseMove', beyond);
  await waitFor(revised(centered.revision), 'the ordinary resize did not arrive');
  const ordinary = await state();
  assert.equal(ordinary.transform?.kind, 'scale');
  assert.ok(!nearPoint(midpoint(ordinary), midpoint(centered)), 'the ordinary resize held the center');
  wc.sendInputEvent({ type: 'keyDown', keyCode: 'Alt', modifiers: ['alt'] });
  await waitFor(revised(ordinary.revision), 'Option did not update the resize at the resting pointer');
  assert.ok(nearPoint(midpoint(await state()), midpoint(centered)), 'the Option resize did not hold the center');
  mouse('mouseUp', beyond, false, ['alt']);
  const resized = await settled('the centered resize did not end');
  wc.sendInputEvent({ type: 'keyUp', keyCode: 'Alt' });
  assert.ok(nearPoint(midpoint(resized), midpoint(centered)), 'releasing the mouse lost the centered resize');

  // Preview arrows use exact picture pixels at the displayed frame.
  assert.equal(await js('document.activeElement.dataset.role'), 'preview-pane');
  key('Right');
  await waitFor(revised(resized.revision), 'a focused preview arrow did not nudge the layer');
  const nudged = await state();
  const [cx, cy] = midpoint(resized);
  assert.ok(nearPoint(midpoint(nudged), [cx + 1, cy]), 'the right arrow did not nudge one picture pixel');
  for (const type of ['keyDown', 'keyUp']) wc.sendInputEvent({ type, keyCode: 'Up', modifiers: ['shift'] });
  await waitFor(revised(nudged.revision), 'the coarse nudge did not reach the viewer');
  const coarse = await state();
  assert.ok(nearPoint(midpoint(coarse), [cx + 1, cy - 10]), 'the Shift arrow did not nudge ten picture pixels');
  const paneOutline = () => js(`getComputedStyle(${role('preview-pane')}).outlineStyle`);
  assert.equal(await js('document.activeElement.dataset.role'), 'preview-pane');
  assert.equal(await paneOutline(), 'none', 'nudging after a pointer edit showed a border around the preview');

  // Option at rest measures to the hovered layer, and releasing it clears the guide.
  mouse('mouseMove', movedTiny, false);
  await waitFor(`window.n4Viewer.editor({op:'getState'}).then(reply =>
    reply.result?.hover?.layers.join('.') === '7', () => false)`, 'the measurement target was not hovered');
  const hasMeasurement = `(() => {
    const canvas = ${role('preview-hud')};
    const pixels = canvas.getContext('2d').getImageData(0, 0, canvas.width, canvas.height).data;
    for (let i = 0; i < pixels.length; i += 4)
      if (pixels[i] === 239 && pixels[i + 1] === 68 && pixels[i + 2] === 68 && pixels[i + 3] === 255) return true;
    return false;
  })()`;
  assert.equal(await js(hasMeasurement), false, 'the measurement appeared before Option');
  wc.sendInputEvent({ type: 'keyDown', keyCode: 'Alt', modifiers: ['alt'] });
  await waitFor(hasMeasurement, 'Option at the resting pointer did not show a measurement');
  wc.sendInputEvent({ type: 'keyUp', keyCode: 'Alt' });
  await waitFor('!' + hasMeasurement, 'releasing Option did not clear the measurement');

  // Tab still indicates keyboard focus, even after the pointer has focused the pane.
  // An inactive test window tracks activeElement but Chromium skips focus events.
  const emulateFocus = !(await js('document.hasFocus()'));
  if (emulateFocus) wc.debugger.attach();
  try {
    if (emulateFocus) await wc.debugger.sendCommand('Emulation.setFocusEmulationEnabled', { enabled: true });
    await js(`${role('zoom')}.focus()`);
    key('Tab');
    await waitFor(`document.activeElement === ${role('preview-pane')}`, 'Tab did not focus the preview');
    assert.equal(await paneOutline(), 'solid', 'Tab focus on the preview has no indicator');
    tap(from);
    await settled('the pointer did not settle on the keyboard-focused preview');
    assert.equal(await js('document.activeElement.dataset.role'), 'preview-pane');
    assert.equal(await paneOutline(), 'none', 'a pointer press left the keyboard focus ring around the preview');
  } finally {
    if (emulateFocus) wc.debugger.detach();
  }

  console.log(`A layer is moved, turned and scaled by its handles and the file takes each value. ` +
    `During ${steps} pointer steps in ${took} ms, the outline led the picture and the engine drew ${installed} steps. ` +
    'A tiny layer moves, Shift toggles membership, and the live marquee cancels to its starting selection. ' +
    'A modified tap and a rapid double-tap both reach the leaf inside a group. ' +
    'Option switches the resize anchor and shows spacing without pointer motion. Focused arrows nudge in picture pixels.');
  app.exit(0);
}
app.once('browser-window-created', (_, win) => {
  interceptMoves(win.webContents);
  win.webContents.once('did-finish-load', () => run(win).catch(e => { console.error(e); app.exit(1); }));
});
require('../dist/main.cjs');
