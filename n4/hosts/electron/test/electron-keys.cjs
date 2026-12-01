// Run from the repository root with pnpm exec electron hosts/electron/test/electron-keys.cjs.
// Real input in the harness: a layer is given keys from the inspector, moved at another frame,
// and its move is eased, dragged later on the timeline, played, and changed by a handle.
const { app } = require('electron');
const assert = require('node:assert/strict');
const { mkdtempSync, cpSync, readFileSync, rmSync } = require('node:fs');
const { tmpdir } = require('node:os');
const { join, resolve } = require('node:path');
const { setTimeout: delay } = require('node:timers/promises');
const temp = mkdtempSync(join(tmpdir(), 'n4-keys-'));
const film = join(temp, 'film');
cpSync(resolve(__dirname, '../../../examples/signal-atlas'), film, { recursive: true });
const artwork = join(film, 'survey.xml');
const original = readFileSync(artwork, 'utf8');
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
    throw Error(typeof message === 'function' ? await message() : message);
  }
  await waitFor(role('preview') + '?.dataset.frame !== undefined', 'no picture');
  await waitFor(role('timeline') + ".dataset.thumbnailsReady === 'true'", 'no filmstrips');
  await delay(300);
  // An inactive window can hit fields but Chromium still suppresses text input.
  if (!await js('document.hasFocus()')) {
    wc.debugger.attach();
    await wc.debugger.sendCommand('Emulation.setFocusEmulationEnabled', { enabled: true });
  }
  const ask = command => js(`window.n4Viewer.editor(${JSON.stringify(command)}).then(reply => reply.result ?? null, () => null)`);
  // A question asked while an edit is on its way is refused as stale. Ask again.
  const state = async () => {
    for (let i = 0; i < 200; i++) {
      const now = await ask({ op: 'getState' });
      if (now) return now;
      await delay(20);
    }
    throw Error('the editor did not answer');
  };
  const position = async frame => {
    for (let i = 0; i < 200; i++) {
      const now = await ask({ op: 'properties', revision: (await state()).revision, frame });
      if (now) return now.layers[0]?.properties.find(property => property.name === 'position');
      await delay(20);
    }
    throw Error('the editor did not list the properties');
  };
  const frames = async () => ((await position(42))?.keys ?? []).map(key => key.frame);
  /** Wait until the layer's position has keys on exactly these frames. */
  const keyed = async (wanted, message) => {
    for (let i = 0; i < 200; i++) { if (String(await frames()) === String(wanted)) return; await delay(40); }
    throw Error(message + ': ' + await frames());
  };
  const pixel = ([x, y]) => js(`[...${role('preview')}.getContext('2d').getImageData(${x}, ${y}, 1, 1).data.slice(0, 3)]`);
  const shows = async (point, colour, message) => {
    for (let i = 0; i < 200; i++) { if (String(await pixel(point)) === String(colour)) return; await delay(40); }
    throw Error(message + ': ' + await pixel(point));
  };
  const picture = await js(`(() => { const c = ${role('preview')}; const b = c.getBoundingClientRect();
    return { x: b.x, y: b.y, s: b.width / c.width }; })()`);
  const at = ([x, y]) => ({ x: Math.round(picture.x + x * picture.s), y: Math.round(picture.y + y * picture.s) });
  const mouse = (type, point, held = true) => wc.sendInputEvent({
    type, ...point, ...(type === 'mouseMove' ? (held ? { modifiers: ['leftButtonDown'] } : {}) : { button: 'left', clickCount: 1 }),
  });
  const click = async point => {
    mouse('mouseMove', point, false);
    await delay(120);
    mouse('mouseDown', point);
    await delay(60);
    mouse('mouseUp', point);
  };
  const key = keyCode => { for (const type of ['keyDown', 'keyUp']) wc.sendInputEvent({ type, keyCode }); };
  const pane = role('properties-pane');
  const row = `${pane}.querySelector('[data-property=position]')`;
  const button = `${row}.querySelector('[data-role=key]')`;
  const easing = `${row}.querySelector('[data-role=easing]')`;
  const field = index => `${row}.querySelectorAll('input[type=text]')[${index}]`;
  const middle = code => js(`(() => { const e = ${code}; e.scrollIntoView({ block: 'nearest' }); const b = e.getBoundingClientRect();
    return { x: Math.round(b.x + b.width / 2), y: Math.round(b.y + b.height / 2) }; })()`);
  const shown = index => js(`${field(index)}?.value`);
  const changed = async (from, message) => {
    for (let i = 0; i < 300; i++) { const now = await state(); if (now.revision !== from) return now; await delay(40); }
    throw Error(message);
  };
  // The plot is the canvas: a ruler 26 px tall over the lanes, fitted to the 192 frames of the film.
  const plot = await js(`(() => { const b = ${role('timeline')}.getBoundingClientRect(); return { x: b.x, y: b.y, width: b.width, bottom: b.bottom }; })()`);
  const perFrame = plot.width / 192;
  const overFrame = frame => Math.round(plot.x + (frame + 0.5) * perFrame);
  const playhead = () => js(role('timeline') + ".getAttribute('aria-valuenow')");
  /** Click the ruler over a frame, which parks the playhead there. */
  const seek = async frame => {
    await click({ x: overFrame(frame), y: Math.round(plot.y + 12) });
    await waitFor(`${role('timeline')}.getAttribute('aria-valuenow') === '${frame}'`, async () => `the playhead is at ${await playhead()}, not ${frame}`);
    await waitFor(`${role('preview')}.dataset.frame === '${frame}'`, 'the picture did not follow the playhead');
  };
  // The row the timeline draws the keys of a property on, under the clip of the selected layer.
  const track = `[...document.querySelectorAll('[data-role=timeline-row][data-kind=property]')].find(row => row.textContent === 'Position')`;
  const marks = () => js(`${track}?.dataset.keys ?? null`);

  // Press on the rule under the title. Its position has one value, and a key button that is not on.
  const rule = [70, 375];
  const orange = [0xef, 0x71, 0x3d];
  await shows(rule, orange, 'the rule is not where the test presses');
  await click(at(rule));
  await waitFor(`${pane}.dataset.layers === '1' && ${button}`, 'the inspector did not list the rectangle');
  assert.equal(await js(`${button}.dataset.key`), 'none');
  assert.equal(await js(`${row}.dataset.state`), 'default');
  assert.equal(await marks(), null, 'a value with no keys has a row on the timeline');

  // The key button gives it a key at the playhead, where it stands.
  let before = (await state()).revision;
  await click(await middle(button));
  await changed(before, 'the key button did nothing');
  await keyed([42], 'the position took no key at the playhead');
  await waitFor(`${button}.dataset.key === 'on' && ${row}.dataset.state === 'keyed'`, 'the key button did not light');
  assert.equal(await js(`${button}.getAttribute('aria-pressed')`), 'true');
  await waitFor(`${track}?.dataset.keys === '42'`, async () => 'the timeline did not draw the key: ' + await marks());

  // Twelve frames on, the playhead is on no key. A typed number sets one there.
  await seek(54);
  await waitFor(`${button}.dataset.key === 'off'`, 'the key button stayed lit off the key');
  assert.deepEqual([await shown(0), await shown(1)], ['0', '0']);
  before = (await state()).revision;
  await click(await middle(field(0)));
  await waitFor(`document.activeElement === ${field(0)}`, 'the field did not take the click');
  await js(`${field(0)}.select()`);
  await wc.insertText('100');
  key('Return');
  await changed(before, 'the typed position was not set');
  await keyed([42, 54], 'the typed position set no key');
  await waitFor(`${button}.dataset.key === 'on'`, 'the key button did not light on the new key');
  await waitFor(`${track}?.dataset.keys === '42 54'`, 'the timeline did not draw the second key');
  // The picture shows the rule where the key puts it.
  await shows([170, 375], orange, 'the rule did not move at the second key');
  assert.notDeepEqual(await pixel(rule), orange, 'the rule is still where it was');

  // Half way between the keys the inspector shows the value there, and the stretch has an easing.
  await seek(48);
  await waitFor(`${field(0)}.value === '50'`, async () => 'the number did not follow the playhead: ' + await shown(0));
  assert.equal(await js(`${button}.dataset.key`), 'off');
  await waitFor(`${easing} && !${easing}.hidden`, 'the stretch between two keys shows no easing');
  assert.equal(await js(`${easing}.value`), 'linear');
  assert.deepEqual(await js(`[...${easing}.options].map(option => option.value)`), ['linear', 'hold', 'ease-in', 'ease-out', 'ease-in-out']);
  await shows([120, 375], orange, 'the rule is not half way');
  // Held, the value stays until the next key.
  before = (await state()).revision;
  await js(`(() => { const select = ${easing}; select.value = 'hold'; select.dispatchEvent(new Event('change', { bubbles: true })); })()`);
  await changed(before, 'the easing was not set');
  await waitFor(`${field(0)}.value === '0'`, async () => 'a held value moved: ' + await shown(0));
  await shows(rule, orange, 'the picture did not hold the rule');
  assert.equal((await position(42)).keys[0].easing, 'hold');
  before = (await state()).revision;
  await js(`(() => { const select = ${easing}; select.value = 'linear'; select.dispatchEvent(new Event('change', { bubbles: true })); })()`);
  await changed(before, 'the easing was not set back');
  await waitFor(`${field(0)}.value === '50'`, 'the value did not ease again');

  // Drag the second key six frames later on the timeline. Its mark goes with the pointer.
  const lane = await js(`(() => { const b = ${track}.getBoundingClientRect(); return { top: b.top, y: Math.round(b.y + b.height / 2), bottom: b.bottom }; })()`);
  assert.ok(lane.top >= plot.y && lane.bottom <= plot.bottom, 'the row of keys is out of view');
  const from = { x: Math.round(plot.x + 54 * perFrame), y: lane.y };
  const to = { x: Math.round(plot.x + 60 * perFrame), y: lane.y };
  before = (await state()).revision;
  mouse('mouseMove', from, false);
  await delay(120);
  mouse('mouseDown', from);
  await waitFor(`${role('timeline')}.getAttribute('aria-valuenow') === '54'`, 'a press on a key did not park the playhead on it');
  for (const x of [from.x + 6, Math.round((from.x + to.x) / 2), to.x]) {
    mouse('mouseMove', { x, y: lane.y });
    await delay(60);
  }
  assert.equal(await marks(), '42 60', 'the mark did not go with the pointer');
  assert.deepEqual(await frames(), [42, 54], 'the key moved before it was let go');
  mouse('mouseUp', to);
  await changed(before, 'the key was not moved');
  await keyed([42, 60], 'the key did not land where it was let go');
  assert.equal(await marks(), '42 60');

  // Delete takes away the key that was held, and leaves the layer.
  before = (await state()).revision;
  key('Delete');
  await changed(before, 'Delete did nothing');
  await keyed([42], 'Delete did not take the key away');
  assert.equal((await state()).selections.length, 1, 'Delete took the layer');
  before = (await state()).revision;
  await js(role('undo') + '.click()');
  await changed(before, 'undo did nothing');
  await keyed([42, 60], 'undo did not bring the key back');

  // Played, the number in the inspector goes with the picture.
  await seek(44);
  const start = Number(await shown(0));
  await js(role('play') + '.click()');
  await waitFor(`${role('play')}.dataset.playing === 'true'`, 'the film did not play');
  await waitFor(`Number(${field(0)}.value) > ${start}`, async () => 'the number did not move while the film played: ' + await shown(0));
  await js(role('play') + '.click()');
  await waitFor(`${role('play')}.dataset.playing !== 'true'`, 'the film did not stop');

  // A keyed layer has handles. The edition text is given a key, and a drag in the picture changes it.
  // The rule is too thin to hold by its middle: a press on it holds a side.
  await seek(42);
  const text = [120, 410];
  await click(at(text));
  await waitFor(`${pane}.querySelector('.n4-properties-title').textContent === 'Edition' && ${button}`, 'the inspector did not list the text');
  assert.equal(await js(`${button}.dataset.key`), 'none');
  before = (await state()).revision;
  await click(await middle(button));
  await changed(before, 'the key button did nothing on the text');
  await keyed([42], 'the text took no key');
  assert.deepEqual((await position(42)).keys[0].value, [38, 397]);
  const hold = at(text), drop = at([text[0] + 20, text[1] + 30]);
  before = (await state()).revision;
  mouse('mouseMove', hold, false);
  await delay(120);
  mouse('mouseDown', hold);
  for (const t of [0.3, 0.6, 1]) {
    mouse('mouseMove', { x: Math.round(hold.x + (drop.x - hold.x) * t), y: Math.round(hold.y + (drop.y - hold.y) * t) });
    await delay(80);
  }
  const previewed = (await state()).transform;
  assert.equal(previewed?.kind, 'move');
  const delta = previewed.previewMatrix.map(row => row[2]);
  const pointerDelta = [(drop.x - hold.x) / picture.s, (drop.y - hold.y) / picture.s];
  const tolerance = previewed.hasSnapGuides ? 6 / picture.s + 0.02 : 0.02;
  assert.ok(delta.every((value, axis) => Math.abs(value - pointerDelta[axis]) <= tolerance),
    `the drag pose ${delta} did not follow pointer travel ${pointerDelta}`);
  mouse('mouseUp', drop);
  await changed(before, 'the drag did nothing');
  for (let i = 0; i < 200 && (await position(42)).keys[0].value[1] === 397; i++) await delay(40);
  const moved = (await position(42)).keys;
  assert.deepEqual(moved.map(key => key.frame), [42], 'a drag in the picture added or lost a key');
  const [x, y] = moved[0].value;
  assert.ok(Math.abs(x - (38 + delta[0])) < 0.02 && Math.abs(y - (397 + delta[1])) < 0.02,
    `the released key is at ${x}, ${y} after previewing ${delta}`);
  assert.equal((await position(42)).state, 'keyed');

  // The file takes the keys under each layer, and nothing else in it changes.
  await waitFor(role('save') + ".dataset.saving === 'saved'", 'the harness does not say the film is saved');
  assert.equal((await state()).dirty, false, 'an edit is not in its file');
  const tracks = (indent, keys) => ['x', 'y'].map((axis, at) =>
    `${indent}<animate attributeName="translate-${axis}">\n` +
    keys.map(([frame, value]) => `${indent}  <key frame="${frame}" value="${value[at]}"/>\n`).join('') +
    `${indent}</animate>\n`).join('');
  const rect = '  <rect name="Index rule" x="39" y="373" width="62" height="5" fill="#ef713d"/>\n';
  const edition = 'fill="#264c52"><copy>UNDERSEA SURVEY&#10;TRANSECT NO. 04</copy></text>';
  // A key of a position is written as how far it is from the position the layer states.
  const off = (value, base) => Math.round((value - base) * 10000) / 10000;
  const expected = original
    .replace(rect, rect.replace('/>\n', '>\n') + tracks('    ', [[42, [0, 0]], [60, [100, 0]]]) + '  </rect>\n')
    .replace(edition, 'fill="#264c52">\n' + tracks('    ', [[42, [off(x, 38), off(y, 397)]]]) +
      '    <copy>UNDERSEA SURVEY&#10;TRANSECT NO. 04</copy></text>');
  assert.notEqual(expected, original);
  assert.equal(readFileSync(artwork, 'utf8'), expected);

  console.log('A position is keyed from the inspector, keyed again twelve frames on, eased and held, its key is dragged ' +
    'later on the timeline, deleted and brought back, the film plays the move, a keyed text is moved by its handles, and the saved ' +
    'file changes by those keys only.');
  app.exit(0);
}
app.once('browser-window-created', (_, win) => win.webContents.once('did-finish-load', () => run(win).catch(e => { console.error(e); app.exit(1); })));
require('../dist/main.cjs');
