// Run after just host-build with pnpm exec electron hosts/electron/test/electron-keys.cjs.
const { app } = require('electron');
const assert = require('node:assert/strict');
const { mkdtempSync, readFileSync, rmSync, writeFileSync } = require('node:fs');
const { tmpdir } = require('node:os');
const { join } = require('node:path');
const { setTimeout: delay } = require('node:timers/promises');

const project = mkdtempSync(join(tmpdir(), 'n4-ncf-keys-'));
const artwork = join(project, 'card.nothing');
const index = 'composition fps 24/1 size 320x180\n[0,60) V1 card.nothing\n';
const untouched = `    <animate attributeName='opacity' fill='freeze'>
      <key time='0.250s' value='1' ease='hold'/>
      <key time='1/3s' value='1'/>
    </animate>`;
const original = `<scene width='320' height='180' frame-rate='24' background='#FFFFFFFF' xmlns:host='urn:n4:fixture'>
  <!-- Keep the existing track and exact seconds spellings. -->
  <shape host:label='Keyed card'>
    <rect anchor-u='0' anchor-v='0' offset-x='28.000' offset-y='32' width='64' height='50'/>
    <fill><paint><solid color='#FF0000FF'/></paint></fill>
${untouched}
  </shape>
</scene>
`;
writeFileSync(join(project, 'composition.timeline'), index);
writeFileSync(artwork, original);
process.argv.splice(2, process.argv.length, project, '--frame=12');
app.setPath('userData', join(project, 'profile'));
for (const flag of ['disable-backgrounding-occluded-windows', 'disable-renderer-backgrounding'])
  app.commandLine.appendSwitch(flag);
app.once('quit', () => rmSync(project, { recursive: true, force: true }));

async function verify(win) {
  const wc = win.webContents;
  wc.setBackgroundThrottling(false);
  win.show();
  app.focus({ steal: true });
  win.focus();
  wc.debugger.attach();
  await wc.debugger.sendCommand('Emulation.setFocusEmulationEnabled', { enabled: true });
  const js = expression => wc.executeJavaScript(expression);
  const role = name => `document.querySelector('[data-role=${name}]')`;
  const undo = () => {
    const modifiers = [process.platform === 'darwin' ? 'meta' : 'control'];
    for (const type of ['keyDown', 'keyUp']) wc.sendInputEvent({ type, keyCode: 'Z', modifiers });
  };
  const preview = role('preview');
  const toggle = "document.querySelector('[data-property=offset-x] [data-role=key]')";
  const field = "document.querySelector('[data-property=offset-x] input')";
  const request = command => js(`window.n4Viewer.editor(${JSON.stringify(command)})`);
  const state = async () => (await request({ op: 'getState' })).result;
  const bytes = () => readFileSync(artwork, 'utf8');
  const pixel = x => js(`[...${preview}.getContext('2d').getImageData(Math.floor(${x} * ${preview}.width / 320), Math.floor(55 * ${preview}.height / 180), 1, 1).data]`);
  const red = [255, 0, 0, 255], white = [255, 255, 255, 255];

  async function wait(check, description) {
    const deadline = Date.now() + 5000;
    while (Date.now() < deadline) {
      const value = await check();
      if (value) return value;
      await delay(20);
    }
    throw Error(description + '\n' + JSON.stringify({
      state: await state(),
      key: await js(`${toggle}?.dataset.key`),
      status: await js("document.querySelector('#viewer-notifications')?.textContent"),
    }));
  }
  async function currentProperty(revision, frame = 12) {
    const reply = await request({ op: 'properties', revision, frame });
    assert.equal(reply.error, undefined);
    return reply.result.layers[0].properties.find(property => property.name === 'offset-x');
  }
  async function written(revision, keyState, description) {
    return wait(async () => {
      const current = await state();
      return current.revision === revision && !current.dirty &&
        await js(`${preview}.dataset.revision === '${revision}' && ${toggle}?.dataset.key === '${keyState}'`) && current;
    }, description);
  }

  await wait(() => js(`${preview}?.dataset.frame === '12'`), 'The parked NCF preview did not arrive');
  const before = (await state()).revision;
  const point = await js(`(() => {
    const c = ${preview}, box = c.getBoundingClientRect(), scale = box.width / c.width;
    return { x: Math.round(box.x + 55 * scale), y: Math.round(box.y + 55 * scale) };
  })()`);
  for (const type of ['mouseDown', 'mouseUp']) wc.sendInputEvent({ type, button: 'left', clickCount: 1, ...point });
  await written(before, 'none', 'The static rectangle did not expose the inspector key toggle');
  assert.deepEqual(await pixel(55), red);
  assert.deepEqual(await pixel(140), white);

  await js(`${toggle}.click()`);
  await written(before + 1, 'on', 'The inspector diamond did not create an NCF track');
  const seeded = bytes();
  const keys = (await currentProperty(before + 1)).keys;
  assert.deepEqual(keys.map(key => [key.frame, key.value]), [[12, 28], [13, 28]]);
  assert.ok(seeded.includes(untouched));
  assert.match(seeded, /<key\s+[^>]*frame=['"]12['"][^>]*>/);
  assert.match(seeded, /<key\s+[^>]*frame=['"]13['"][^>]*>/);
  assert.deepEqual(await pixel(55), red, 'Enabling animation changed the parked picture');

  const tracks = role('timeline-tracks');
  const canvas = role('timeline');
  const keyedRow = "document.querySelector('[data-role=timeline-tracks] [data-role=timeline-row][data-keys=\"12 13\"]')";
  await wait(() => js(`!!${keyedRow}`), 'The host track list did not gain the keyed property row');
  assert.equal(await js(`${keyedRow}.textContent`), 'Offset x');
  assert.equal(await js(`${canvas}.closest('[data-role=timeline-root]').querySelector('[data-role=timeline-row]')`), null);
  const keyAtRowCenter = () => js(`(() => {
    const canvas = ${canvas}, row = ${keyedRow};
    if (!row) return false;
    const plot = canvas.getBoundingClientRect(), label = row.getBoundingClientRect();
    const mid = label.top + label.height / 2 - plot.top;
    const ctx = canvas.getContext('2d');
    const pixel = x => String(ctx.getImageData(Math.floor(x * canvas.width / plot.width),
      Math.floor(mid * canvas.height / plot.height), 1, 1).data);
    const x = 12 * plot.width / 60;
    return pixel(x) !== pixel(x - 8);
  })()`);
  await wait(keyAtRowCenter, 'The key diamond did not line up with its host row');
  async function scroll(target, deltaY) {
    await js(`${target}.dispatchEvent(new WheelEvent('wheel', {bubbles: true, cancelable: true, deltaY: ${deltaY}}))`);
  }
  await js("document.body.style.setProperty('--timeline-height', '160px')");
  await wait(() => js(`${canvas}.getBoundingClientRect().height <= 161`), 'The timeline did not resize');
  await scroll(canvas, -200);
  const rowTop = () => js(`${keyedRow}.getBoundingClientRect().top - ${canvas}.getBoundingClientRect().top`);
  const beforeScroll = await rowTop();
  await scroll(tracks, 200);
  assert.ok(await rowTop() < beforeScroll, 'Wheel input over the host rows did not scroll the timeline');
  await wait(keyAtRowCenter, 'The key diamond lost alignment when scrolling the host rows');
  await scroll(canvas, -200);
  assert.equal(await rowTop(), beforeScroll, 'Plot scrolling did not move the host rows back');
  await js("document.body.style.removeProperty('--timeline-height')");
  await wait(() => js(`${canvas}.getBoundingClientRect().height > 161`), 'The timeline did not restore its height');

  assert.equal(await js(`(() => { const input = ${field}; input.focus(); input.select();
    return document.activeElement === input; })()`), true);
  await wc.insertText('116');
  await js(`${field}.blur()`);
  await written(before + 2, 'on', 'Typing in the keyed inspector field did not edit the active key');
  const adjusted = bytes();
  assert.ok(adjusted.includes(untouched));
  assert.deepEqual((await currentProperty(before + 2)).keys.map(key => [key.frame, key.value]),
    [[12, 116], [13, 28]]);
  assert.equal((await currentProperty(before + 2, 13)).value, 28);
  assert.deepEqual(await pixel(55), white);
  assert.deepEqual(await pixel(140), red, 'The edited key did not reach the native picture');

  await js(`${toggle}.click()`);
  await written(before + 3, 'none', 'Clicking the filled diamond did not remove its key');
  assert.doesNotMatch(bytes(), /attributeName=['"]offset-x['"]/);
  assert.equal((await currentProperty(before + 3)).value, 28,
    'Removing one of two keys did not retain the other value');
  assert.deepEqual(await pixel(55), red);
  undo();
  await written(before + 4, 'on', 'Undo did not restore the removed key and track');
  assert.equal(bytes(), adjusted);

  await js(`${toggle}.dispatchEvent(new MouseEvent('click', { bubbles: true, altKey: true }))`);
  await written(before + 5, 'none', 'Option-click did not make the sampled property static');
  const flattened = bytes();
  assert.ok(flattened.includes(untouched));
  assert.doesNotMatch(flattened, /attributeName=['"]offset-x['"]/);
  assert.equal((await currentProperty(before + 5, 13)).value, 116);
  assert.deepEqual(await pixel(140), red);

  for (const [revision, keyState, expected] of [
    [before + 6, 'on', adjusted],
    [before + 7, 'on', seeded],
    [before + 8, 'none', original],
  ]) {
    undo();
    await written(revision, keyState, 'Undo did not restore the prior key state');
    assert.equal(bytes(), expected);
  }
  assert.deepEqual(await pixel(55), red);
  assert.deepEqual(await pixel(140), white);
  assert.equal(readFileSync(join(project, 'composition.timeline'), 'utf8'), index);
  console.log('Electron keyed a parked NCF property, edited its key, removed the track, and undid every source change.');
  app.exit(0);
}

app.once('browser-window-created', (_, win) =>
  win.webContents.once('did-finish-load', () => verify(win).catch(error => {
    console.error(error);
    app.exit(1);
  })));
require('../dist/main.cjs');
