// Run from the repository root with pnpm exec electron hosts/electron/test/electron-transform.cjs.
// Real input in the harness: a layer is dragged, turned and scaled by its handles. The
// outline goes with the pointer at once, the picture follows, and a save writes the values.
// Tiny layers still move and live additive selection can be cancelled.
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
  const mouse = (type, point, held = true, modifiers = []) => wc.sendInputEvent({
    type, ...point, modifiers: type === 'mouseMove' && held ? ['leftButtonDown', ...modifiers] : modifiers,
    ...(type === 'mouseMove' ? {} : { button: 'left', clickCount: 1 }),
  });
  const selected = (...layers) => `window.n4Viewer.editor({op:'getState'}).then(reply => {
    const actual = reply.result?.selections.map(target => target.layers?.join('.')).sort();
    return JSON.stringify(actual) === ${JSON.stringify(JSON.stringify(layers.map(String).sort()))};
  }, () => false)`;
  const pending = `window.n4Viewer.editor({op:'getState'}).then(reply => reply.result?.viewportGesture?.kind === 'pending', () => false)`;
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
  const to = { x: from.x + by.x, y: from.y + by.y };
  await led();
  mouse('mouseMove', to);
  await delay(60);
  mouse('mouseUp', to);
  const moved = await settled('the drag did not end');
  // The outline was moved on the page by the pointer's own step, before the engine drew it there.
  const leads = await led();
  assert.ok(leads.some(([a, b, c, d, e, f]) => a === 1 && b === 0 && c === 0 && d === 1 &&
    Math.abs(e - (by.x - crossed)) < 0.01 && Math.abs(f - by.y) < 0.01), 'the outline did not go with the pointer: ' + JSON.stringify(leads));
  assert.equal(moved.canUndo, true);
  const delta = [by.x / picture.s, by.y / picture.s];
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
  mouse('mouseMove', at(corner), false);
  await waitFor(`${role('preview-pane')}.style.cursor === 'nwse-resize'`, 'no resize cursor on the corner: ' + await cursor());
  const outside = { x: at(corner).x + 12, y: at(corner).y + 12 };
  mouse('mouseMove', outside, false);
  await waitFor(`${role('preview-pane')}.style.cursor.startsWith('url(')`, 'no turn cursor outside the corner: ' + await cursor());

  // Turn it from there. Steps come faster than the engine answers, and the outline leads each one.
  mouse('mouseDown', outside);
  for (let i = 0; i < 100 && !(held = (await state()).transform); i++) await delay(40);
  assert.equal(held?.kind, 'rotate');
  const began = Date.now();
  const before = (await state()).revision;
  const steps = 30;
  for (let i = 1; i <= steps; i++) {
    mouse('mouseMove', { x: outside.x - i * 2, y: outside.y + i * 3 });
    await delay(16);
  }
  const last = { x: outside.x - steps * 2, y: outside.y + steps * 3 };
  mouse('mouseUp', last);
  const turned = await settled('the turn did not end');
  const took = Date.now() - began, installed = turned.revision - before;
  text = await save();
  const rotation = Number(number(line(text, 'Edition'), 'rotation'));
  assert.ok(rotation > 5 && rotation < 90, `rotation ${rotation}`);
  // The outline the engine drew is the turned box: its corners are no longer level.
  const tilted = turned.hud.compositionQuad;
  assert.ok(Math.abs(tilted[1][1] - tilted[0][1]) > 5, JSON.stringify(tilted));

  // Pull a corner out, away from the opposite one. A text has no size of its own yet, so
  // its scale grows. The turn left the lower corner under the edge of the pane, so take the upper one.
  const pulled = at(tilted[0]);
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
  const movedTiny = { x: tiny.x + 23, y: tiny.y + 13 };
  mouse('mouseDown', tiny);
  mouse('mouseMove', movedTiny);
  mouse('mouseUp', movedTiny);
  await waitFor(`window.n4Viewer.editor({op:'getState'}).then(reply => reply.result?.revision > ${tapped.revision}, () => false)`,
    'the tiny move did not edit the layer');
  await settled('the tiny move did not end');
  const tinyPosition = number(line(await save(), 'Tiny'), 'position').split(' ').map(Number);
  assert.ok(Math.abs(tinyPosition[0] - 23 / picture.s) < 0.011 && Math.abs(tinyPosition[1] - 13 / picture.s) < 0.011);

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

  console.log(`A layer is moved, turned and scaled by its handles and the file takes each value. ` +
    `${steps} pointer steps in ${took} ms: the outline led every one and the engine drew ${installed} of them. ` +
    'A tiny layer moves, Shift toggles membership, and the live marquee cancels to its starting selection. ' +
    'A modified tap and a rapid double-tap both reach the leaf inside a group.');
  app.exit(0);
}
app.once('browser-window-created', (_, win) => win.webContents.once('did-finish-load', () => run(win).catch(e => { console.error(e); app.exit(1); })));
require('../dist/main.cjs');
