// Run from the repository root with pnpm exec electron hosts/electron/test/electron-properties.cjs.
// Real input in the harness: a layer is selected in the picture and its values are read in
// the inspector. A colour is typed, a number is dragged, and the picture, the
// history and the saved file follow each one.
const { app } = require('electron');
const assert = require('node:assert/strict');
const { mkdtempSync, cpSync, readFileSync, rmSync } = require('node:fs');
const { tmpdir } = require('node:os');
const { join, resolve } = require('node:path');
const { setTimeout: delay } = require('node:timers/promises');
const temp = mkdtempSync(join(tmpdir(), 'n4-properties-'));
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
  const listed = async () => {
    for (let i = 0; i < 200; i++) {
      const now = await ask({ op: 'properties', revision: (await state()).revision });
      if (now) return now.layers;
      await delay(20);
    }
    throw Error('the editor did not list the properties');
  };
  const valueOf = async name => (await listed())[0]?.properties.find(property => property.name === name);
  // The colour the preview shows at a point of the picture.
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
  const key = (keyCode, modifiers = []) => {
    for (const type of ['keyDown', 'keyUp']) wc.sendInputEvent({ type, keyCode, modifiers });
  };
  const pane = role('properties-pane');
  // A field of the inspector, by the property it sets and its place in the row.
  const field = (name, index = 0) => `${pane}.querySelectorAll('[data-property=${name}] :is(input[type=text], textarea, select)')[${index}]`;
  // A field below the fold of the inspector is scrolled to first, as a person would.
  const middle = code => js(`(() => { const e = ${code}; e.scrollIntoView({ block: 'nearest' }); const b = e.getBoundingClientRect();
    return { x: Math.round(b.x + b.width / 2), y: Math.round(b.y + b.height / 2) }; })()`);
  const shown = (name, index = 0) => js(`${field(name, index)}?.value`);
  const status = () => js(`document.querySelector('[role=status]').textContent`);
  const changed = async (from, message) => {
    for (let i = 0; i < 300; i++) { const now = await state(); if (now.revision !== from) return now; await delay(40); }
    throw Error(`${message}: ${JSON.stringify({
      status: await status(), focused: await js('document.hasFocus()'),
    })}`);
  };
  /** Click a field, replace what it holds, and press Return. */
  const type = async (name, text, index = 0, done = () => key('Return')) => {
    await click(await middle(field(name, index)));
    await waitFor(`document.activeElement === ${field(name, index)}`, `the ${name} field did not take the click`);
    await js(`${field(name, index)}.select()`);
    await wc.insertText(text);
    done();
    await waitFor(`document.activeElement !== ${field(name, index)}`, `the ${name} field kept the keyboard`);
  };

  // With nothing selected the inspector says so.
  assert.equal(await js(`${pane}.hidden`), false, 'the inspector is not shown');
  await waitFor(`${pane}.dataset.layers === '0'`, 'the inspector did not list an empty selection');
  assert.match(await js(`${pane}.textContent`), /Select a layer/);

  // Press on the rule under the title. The inspector lists what a rectangle has.
  const rule = [70, 375];
  await shows(rule, [0xef, 0x71, 0x3d], 'the rule is not where the test presses');
  await click(at(rule));
  await waitFor(`${pane}.dataset.layers === '1' && ${field('fill')}`, 'the inspector did not list the rectangle');
  assert.equal(await js(`${pane}.querySelector('.n4-properties-title').textContent`), 'Index rule');
  assert.equal(await js(`${pane}.querySelector('.n4-properties-kind').textContent`), 'Rect');
  assert.deepEqual(await js(`[...${pane}.querySelectorAll('[data-property]')].map(row => row.dataset.property)`),
    ['name', 'position', 'pivot', 'rotation', 'skew', 'scale', 'blend', 'fill']);
  // Under a heading for each group, in the engine's order.
  assert.deepEqual(await js(`[...${pane}.querySelectorAll('.n4-properties-heading')].map(heading => heading.textContent)`),
    ['Layer', 'Transform', 'Compositing', 'Fill']);
  assert.deepEqual(await js(`[...${pane}.querySelectorAll('[data-group=transform] [data-property]')].map(row => row.dataset.property)`),
    ['position', 'pivot', 'rotation', 'skew', 'scale']);
  assert.equal(await shown('fill'), '#ef713d');
  // A value the file leaves out is drawn as the default it is.
  assert.equal(await js(`${pane}.querySelector('[data-property=rotation]').dataset.state`), 'default');
  assert.equal(await js(`${pane}.querySelector('[data-property=fill]').dataset.state`), 'written');

  // Type a colour. The picture takes it.
  let before = (await state()).revision;
  await type('fill', '#3366cc');
  await changed(before, 'the colour was not set');
  await shows(rule, [0x33, 0x66, 0xcc], 'the picture did not take the colour');
  await waitFor(`${pane}.querySelector('.n4-property-well').value === '#3366cc'`, 'the colour well did not follow');

  // A wrong value is refused with the reason, and the field shows the value the layer has.
  before = (await state()).revision;
  await type('skew', '120');
  await waitFor(`document.querySelector('[role=status]').textContent.includes('skew is from')`, async () => 'no reason was given: ' + await status());
  await waitFor(`${field('skew')}.value === '0'`, 'the refused value stayed in the field');
  await type('rotation', 'a quarter');
  assert.equal(await shown('rotation'), '0');
  assert.equal((await state()).revision, before, 'a refused value changed the film');

  // Backspace in a field edits its text and leaves the layer in the film.
  await click(await middle(field('name')));
  await waitFor(`document.activeElement === ${field('name')}`, 'the name field did not take the click');
  key('Backspace');
  await delay(200);
  key('Escape');
  await waitFor(`document.activeElement !== ${field('name')}`, 'Escape did not leave the field');
  assert.equal(await shown('name'), 'Index rule');
  assert.equal((await state()).selections.length, 1, 'Backspace in a field removed the layer');
  assert.equal((await state()).revision, before);

  // Press on the edition text. Copy stays in the canvas while other properties remain here.
  await click(at([120, 410]));
  await waitFor(`${pane}.querySelector('.n4-properties-title').textContent === 'Edition' && ${field('rotation')}`, 'the inspector did not list the text');
  assert.equal(await js(`${pane}.querySelector('[data-property=copy]') === null`), true);
  assert.equal((await valueOf('copy')).value, 'UNDERSEA SURVEY\nTRANSECT NO. 04');
  assert.deepEqual([await shown('position', 0), await shown('position', 1)], ['38', '397']);

  // Drag the rotation sideways. The number goes with the pointer, and the whole drag is one step.
  const turn = await middle(field('rotation'));
  before = (await state()).revision;
  mouse('mouseMove', turn, false);
  await delay(120);
  mouse('mouseDown', turn);
  for (const travel of [8, 16, 24]) {
    mouse('mouseMove', { x: turn.x + travel, y: turn.y });
    await delay(50);
  }
  assert.equal(await shown('rotation'), '24', 'the number did not go with the pointer');
  mouse('mouseUp', { x: turn.x + 24, y: turn.y });
  await waitFor(`!${pane}.hasAttribute('data-scrubbing')`, 'the drag did not end');
  await waitFor(`!${role('undo')}.disabled`, 'the drag left nothing to undo');
  for (let i = 0; i < 200 && (await valueOf('rotation'))?.value !== 24; i++) await delay(40);
  assert.equal((await valueOf('rotation')).value, 24);
  assert.equal(await js(`document.activeElement === ${field('rotation')}`), false, 'a drag left the field focused');
  const turned = (await state()).revision;
  await js(role('undo') + '.click()');
  await changed(turned, 'undo did nothing');
  assert.equal((await valueOf('rotation')).state, 'default', 'one undo did not take the whole drag back');
  await waitFor(`${field('rotation')}.value === '0'`, 'the field did not follow the undo');

  // Escape during a drag puts the number back and leaves no step.
  const steps = (await state()).canUndo;
  mouse('mouseMove', turn, false);
  await delay(120);
  mouse('mouseDown', turn);
  mouse('mouseMove', { x: turn.x + 40, y: turn.y });
  await delay(250);
  key('Escape');
  await waitFor(`!${pane}.hasAttribute('data-scrubbing')`, 'Escape did not end the drag');
  mouse('mouseUp', { x: turn.x + 40, y: turn.y });
  for (let i = 0; i < 200 && (await valueOf('rotation'))?.state !== 'default'; i++) await delay(40);
  assert.equal((await valueOf('rotation')).state, 'default', 'Escape left the turn');
  assert.equal(await shown('rotation'), '0');
  assert.equal((await state()).canUndo, steps);

  // One number of a pair, typed. The other stays.
  before = (await state()).revision;
  await type('position', '60', 0);
  await changed(before, 'the position was not set');
  assert.deepEqual((await valueOf('position')).value, [60, 397]);

  // A choice from its list.
  before = (await state()).revision;
  await js(`(() => { const select = ${field('blend')}; select.value = 'multiply'; select.dispatchEvent(new Event('change', { bubbles: true })); })()`);
  await changed(before, 'the blend was not set');
  assert.equal((await valueOf('blend')).value, 'multiply');

  // The file takes each value where it is written, and nothing else in it changes.
  await waitFor(role('save') + ".dataset.saving === 'saved'", 'the harness does not say the film is saved');
  assert.equal((await state()).dirty, false, 'an edit is not in its file');
  const saved = readFileSync(artwork, 'utf8');
  const expected = original
    .replace('height="5" fill="#ef713d"', 'height="5" fill="#3366cc"')
    .replace('name="Edition" position="38 397"', 'name="Edition" position="60 397"')
    .replace('fill="#264c52"><copy>UNDERSEA SURVEY&#10;TRANSECT NO. 04</copy>', 'fill="#264c52" blend="multiply"><copy>UNDERSEA SURVEY&#10;TRANSECT NO. 04</copy>');
  assert.notEqual(expected, original);
  assert.equal(saved, expected);

  // Undo the blend and position, the selection of Edition, then the colour.
  const undoValue = async () => {
    const revision = (await state()).revision;
    await waitFor('!' + role('undo') + '.disabled', 'undo not ready');
    await js(role('undo') + '.click()');
    await changed(revision, 'undo did nothing');
  };
  await undoValue();
  await undoValue();
  const beforeSelectionUndo = (await state()).revision;
  await js(role('undo') + '.click()');
  await waitFor(`${pane}.querySelector('.n4-properties-title')?.textContent === 'Index rule'`, 'undo did not return to the rule');
  assert.equal((await state()).revision, beforeSelectionUndo, 'undoing the selection changed the film');
  await undoValue();
  assert.equal(readFileSync(artwork, 'utf8'), original, 'undo did not restore the artwork');
  await shows(rule, [0xef, 0x71, 0x3d], 'the picture did not go back');

  console.log('A layer is selected and its values are read in the inspector. A colour and a number are typed, ' +
    'a turn is dragged as one step, a wrong value is refused, and the saved file changes by those values only.');
  app.exit(0);
}
app.once('browser-window-created', (_, win) => win.webContents.once('did-finish-load', () => run(win).catch(e => { console.error(e); app.exit(1); })));
require('../dist/main.cjs');
