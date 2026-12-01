// Run from the repository root with pnpm exec electron hosts/electron/test/electron-autosave.cjs.
// Real input in the harness, beside another writer: each edit is in its file with no Save, a
// file rewritten from outside shows at once, a number dragged across that rewrite keeps its
// drag, an undo leaves what came from outside, and the last writer of a value wins.
const { app } = require('electron');
const assert = require('node:assert/strict');
const { mkdtempSync, cpSync, readFileSync, rmSync, writeFileSync } = require('node:fs');
const { tmpdir } = require('node:os');
const { join, resolve } = require('node:path');
const { setTimeout: delay } = require('node:timers/promises');
const temp = mkdtempSync(join(tmpdir(), 'n4-autosave-'));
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
  const js = code => wc.executeJavaScript(code).catch(error => { throw Error(error.message + ' in: ' + code.slice(0, 240)); });
  const role = name => `document.querySelector('[data-role=${name}]')`;
  async function waitFor(code, message) {
    for (let i = 0; i < 400; i++) { if (await js(code)) return; await delay(40); }
    throw Error(typeof message === 'function' ? await message() : message);
  }
  await waitFor(role('preview') + '?.dataset.frame !== undefined', 'no picture');
  await waitFor(role('timeline') + ".dataset.thumbnailsReady === 'true'", 'no filmstrips');
  await delay(300);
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
    throw Error(message);
  };
  /** Click a field, replace what it holds, and press Return. */
  const type = async (name, text, index = 0, done = () => key('Return')) => {
    await click(await middle(field(name, index)));
    await waitFor(`document.activeElement === ${field(name, index)}`, `the ${name} field did not take the click`);
    await js(`${field(name, index)}.select()`);
    await wc.insertText(text);
    await waitFor(`${field(name, index)}.value === ${JSON.stringify(text)}`, `the ${name} field did not receive the text`);
    done();
    await waitFor(`document.activeElement !== ${field(name, index)}`, `the ${name} field kept the keyboard`);
  };

  const onDisk = () => readFileSync(artwork, 'utf8');
  const written = async (wanted, message) => {
    for (let i = 0; i < 200; i++) { if (onDisk() === wanted) return; await delay(40); }
    assert.equal(onDisk(), wanted, message);
  };
  /** Something else rewrites the artwork, as an agent does. */
  const outside = change => {
    const text = onDisk();
    const next = change(text);
    assert.notEqual(next, text, 'the outside change changes nothing');
    writeFileSync(artwork, next);
    return next;
  };
  const saving = () => js(role('save') + '.dataset.saving');

  // The session writes as it goes, and the harness says so in place of a Save to press.
  await waitFor(`${role('save')}.dataset.saving === 'saved'`, 'the harness does not say the film is saved');
  assert.equal(await js(role('save') + '.disabled'), true);
  assert.equal(await js(`${role('save')}.querySelector('[data-role=save-label]').textContent`), 'Saved');
  assert.equal((await state()).autosave, true);

  // A typed value is in its file as soon as it is set.
  await click(at([120, 410]));
  await waitFor(`${pane}.querySelector('.n4-properties-title').textContent === 'Edition' && ${field('position')}`, 'the inspector did not list the text');
  let before = (await state()).revision;
  await type('position', '60', 0);
  await changed(before, 'the position was not set');
  let expected = original.replace('name="Edition" position="38 397"', 'name="Edition" position="60 397"');
  await written(expected, 'the typed position is not in the file');
  assert.equal((await state()).dirty, false);

  // The other writer recolours the rule. The picture shows it with nothing asked of the person.
  const rule = [70, 375];
  await shows(rule, [0xef, 0x71, 0x3d], 'the rule is not where the test looks');
  expected = outside(text => text.replace('height="5" fill="#ef713d"', 'height="5" fill="#3366cc"'));
  await shows(rule, [0x33, 0x66, 0xcc], 'the outside change did not show');
  assert.equal((await state()).conflict, false);
  assert.equal(await status(), '', 'an outside change was reported as a failure');
  // The text is still selected, and the inspector still lists it.
  assert.equal(await js(`${pane}.querySelector('.n4-properties-title').textContent`), 'Edition');

  // Drag the rotation, and let the other writer in while the number is held.
  const turn = await middle(field('rotation'));
  mouse('mouseMove', turn, false);
  await delay(120);
  mouse('mouseDown', turn);
  for (const travel of [6, 12]) {
    mouse('mouseMove', { x: turn.x + travel, y: turn.y });
    await delay(60);
  }
  for (let i = 0; i < 200 && (await valueOf('rotation'))?.value !== 12; i++) await delay(40);
  assert.equal(onDisk(), expected, 'a drag wrote the file before it was let go');
  outside(text => text.replace('height="5" fill="#3366cc"', 'height="5" fill="#22aa55"'));
  await shows(rule, [0x22, 0xaa, 0x55], 'the outside change did not show under the drag');
  // The drag is made again on the new file, and goes on.
  assert.equal(await shown('rotation'), '12', 'the number in the hand changed');
  assert.equal((await valueOf('rotation'))?.value, 12, 'the drag was lost to the outside change');
  mouse('mouseMove', { x: turn.x + 20, y: turn.y });
  await delay(80);
  mouse('mouseUp', { x: turn.x + 20, y: turn.y });
  await waitFor(`!${pane}.hasAttribute('data-scrubbing')`, 'the drag did not end');
  expected = original
    .replace('height="5" fill="#ef713d"', 'height="5" fill="#22aa55"')
    .replace('name="Edition" position="38 397"', 'name="Edition" position="60 397"')
    .replace('fill="#264c52"><copy>UNDERSEA', 'fill="#264c52" rotation="20"><copy>UNDERSEA');
  await written(expected, 'the file does not hold both the drag and the outside change');
  assert.equal(await status(), '', 'the drag across an outside change reported a failure');

  // Undo takes the turn back and leaves the colour the other writer gave.
  before = (await state()).revision;
  await waitFor('!' + role('undo') + '.disabled', 'the turn left nothing to undo');
  await js(role('undo') + '.click()');
  await changed(before, 'undo did nothing');
  expected = expected.replace(' rotation="20"', '');
  await written(expected, 'undo did not leave the outside change');
  await shows(rule, [0x22, 0xaa, 0x55], 'undo took the outside colour away');

  // Both write the same value. The later one stands, whoever it is.
  expected = outside(text => text.replace('position="60 397"', 'position="90 397"'));
  await waitFor(`${field('position', 0)}.value === '90'`, async () => 'the inspector did not take the outside value: ' + await shown('position', 0));
  before = (await state()).revision;
  await type('position', '70', 0);
  await changed(before, 'the position was not set after the outside change');
  expected = expected.replace('position="90 397"', 'position="70 397"');
  await written(expected, 'the last value written is not the one in the file');
  assert.equal(await saving(), 'saved');

  console.log('Each edit was in its file with no Save. A file rewritten from outside showed at once, a number dragged ' +
    'across the rewrite kept its drag, undo left the outside change, and the last writer of a value won.');
  app.exit(0);
}
app.once('browser-window-created', (_, win) => win.webContents.once('did-finish-load', () => run(win).catch(e => { console.error(e); app.exit(1); })));
require('../dist/main.cjs');
