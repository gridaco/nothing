// Run after just host-build with pnpm exec electron hosts/electron/test/electron-keys.cjs.
const { app } = require('electron');
const assert = require('node:assert/strict');
const { mkdtempSync, readFileSync, rmSync, writeFileSync } = require('node:fs');
const { tmpdir } = require('node:os');
const { join } = require('node:path');
const { setTimeout: delay } = require('node:timers/promises');

const project = mkdtempSync(join(tmpdir(), 'nothing-ncf-keys-'));
const artwork = join(project, 'card.nothing');
const index = 'composition fps 24/1 size 320x180\n[0,60) V1 card.nothing\n' +
  '[60,66) V1 card.nothing in 2\n[66,80) V1 card.nothing\n';
const untouched = `    <animate attributeName='opacity' fill='freeze'>
      <key time='0s' value='1' ease='hold'/>
      <key time='0.250s' value='1' ease='hold'/>
      <key time='1/3s' value='1'/>
    </animate>`;
const original = `<scene width='320' height='180' frame-rate='24' background='#FFFFFFFF' xmlns:host='urn:nothing:fixture'>
  <!-- Keep the existing track and exact seconds spellings. -->
  <shape host:label='Keyed card'>
    <rect anchor-u='0' anchor-v='0' offset-x='28.000' offset-y='32' width='64' height='50'/>
    <fill><paint><solid color='#FF0000FF'/></paint></fill>
${untouched}
  </shape>
  <shape host:label='Hover target'>
    <rect anchor-u='0' anchor-v='0' offset-x='235' offset-y='100' width='35' height='36'/>
    <fill><paint><solid color='#0000FFFF'/></paint></fill>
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
  const js = expression => wc.executeJavaScript(expression).catch(cause => {
    throw new Error(`Could not evaluate ${expression}`, { cause });
  });
  const role = name => `document.querySelector('[data-role=${name}]')`;
  const undo = () => {
    const modifiers = [process.platform === 'darwin' ? 'meta' : 'control'];
    for (const type of ['keyDown', 'keyUp']) wc.sendInputEvent({ type, keyCode: 'Z', modifiers });
  };
  const preview = role('preview');
  const canvas = role('timeline');
  const frameX = '((width, frame, span = 60) => 8 + (width - 8) * frame / span)';
  const back = role('timeline-back');
  const forward = role('timeline-forward');
  const scopeName = role('timeline-scope-name');
  const toggle = "document.querySelector('[data-property=offset-x] [data-role=key]')";
  const field = "document.querySelector('[data-property=offset-x] input')";
  const request = command => js(`window.nothingViewer.editor(${JSON.stringify(command)})`);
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
  assert.deepEqual(await js(`[${back}.disabled, ${forward}.disabled]`), [true, true]);
  const clipEdges = await js(`(async () => {
    const canvas = ${canvas}, plot = canvas.getBoundingClientRect();
    const lane = document.querySelector('[data-role=timeline-row][data-kind=lane]').getBoundingClientRect();
    const ctx = canvas.getContext('2d');
    const y = Math.floor((lane.top - plot.top + 10.5) * canvas.height / plot.height);
    const pixel = x => String(ctx.getImageData(Math.floor(x * canvas.width / plot.width), y, 1, 1).data);
    const paint = () => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
    const zoom = factor => canvas.dispatchEvent(new WheelEvent('wheel', {
      bubbles: true, ctrlKey: true, deltaY: 160 * Math.log(factor),
      clientX: plot.left + ${frameX}(plot.width, 30, 80), clientY: plot.top + 10,
    }));
    await paint();
    const rounded = pixel(8) !== pixel(16);
    zoom(.25);
    await paint();
    const left = pixel(0) === pixel(12);
    const right = pixel(plot.width - 0.75) === pixel(plot.width - 12);
    zoom(4);
    await paint();
    return { rounded, left, right };
  })()`);
  assert.deepEqual(clipEdges, { rounded: true, left: true, right: true },
    'Actual clip ends should be rounded and clips that continue offscreen should fill both viewport edges');
  const clipPoint = await js(`(() => {
    const box = ${canvas}.getBoundingClientRect();
    return { x: Math.round(box.x + ${frameX}(box.width, 12.25, 80)), y: Math.round(box.y + 40) };
  })()`);
  for (const clickCount of [1, 2]) {
    for (const type of ['mouseDown', 'mouseUp']) wc.sendInputEvent({ type, button: 'left', clickCount, ...clipPoint });
  }
  const authoredKeys = "document.querySelector('[data-role=timeline-row][data-kind=property][data-keys=\"0 6 8\"]')";
  const layerRows = 'document.querySelectorAll("[data-role=timeline-row][data-kind=layer]")';
  await wait(() => js(`!!${authoredKeys}`), 'The scene did not reveal its authored Opacity keys on entry');
  assert.equal(await js(`${authoredKeys}.textContent`), 'Opacity');
  assert.deepEqual((await state()).selections, []);
  await js('new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))');
  assert.equal(await js(`(() => {
    const canvas = ${canvas}, plot = canvas.getBoundingClientRect();
    const row = ${authoredKeys}.getBoundingClientRect();
    const ctx = canvas.getContext('2d');
    const y = Math.floor((row.top + row.height / 2 - plot.top) * canvas.height / plot.height);
    const pixel = x => String(ctx.getImageData(Math.floor(x * canvas.width / plot.width), y, 1, 1).data);
    return pixel(5) === pixel(11) && pixel(5) !== pixel(1) && pixel(11) !== pixel(16);
  })()`), true, 'Both sides of the frame-zero diamond should be visible');
  assert.equal(await js(`(() => {
    const canvas = ${canvas}, plot = canvas.getBoundingClientRect();
    const row = ${layerRows}[0].getBoundingClientRect();
    const ctx = canvas.getContext('2d');
    const x = Math.floor(canvas.width / 2);
    const mid = row.top + row.height / 2 - plot.top;
    const pixel = y => String(ctx.getImageData(x, Math.floor(y * canvas.height / plot.height), 1, 1).data);
    return pixel(mid) === pixel(mid - 5);
  })()`), true, 'A scene layer row should have a plain background across its active range');
  assert.equal(await js(`(() => {
    const canvas = ${canvas}, plot = canvas.getBoundingClientRect();
    const row = ${authoredKeys}.getBoundingClientRect();
    const ctx = canvas.getContext('2d');
    const mid = row.top + row.height / 2 - plot.top;
    const pixel = (frame, y) => String(ctx.getImageData(
      Math.floor(${frameX}(plot.width, frame) * canvas.width / plot.width),
      Math.floor(y * canvas.height / plot.height), 1, 1).data);
    return pixel(3, mid) !== pixel(3, mid - 3) && pixel(10, mid) === pixel(10, mid - 3);
  })()`), true, 'The property row should show a connector between its diamonds and a plain background beyond them');
  const diamondColors = () => js(`(() => {
    const canvas = ${canvas}, plot = canvas.getBoundingClientRect();
    const row = ${authoredKeys}.getBoundingClientRect();
    const y = Math.floor((row.top + row.height / 2 - plot.top) * canvas.height / plot.height);
    const ctx = canvas.getContext('2d');
    return [6, 8].map(frame => String(ctx.getImageData(Math.round(${frameX}(plot.width, frame) * canvas.width / plot.width), y, 1, 1).data));
  })()`);
  const beforeMarquee = await diamondColors();
  const [start, end] = await js(`(() => {
    const plot = ${canvas}.getBoundingClientRect(), row = ${authoredKeys}.getBoundingClientRect();
    const mid = row.top + row.height / 2;
    return [
      { x: Math.round(plot.x + ${frameX}(plot.width, 3)), y: Math.round(mid) },
      { x: Math.round(plot.x + ${frameX}(plot.width, 11)), y: Math.round(mid + 8) },
    ];
  })()`);
  const selectedDiamonds = async () => (await diamondColors()).every((color, index) => color !== beforeMarquee[index]);
  wc.sendInputEvent({ type: 'mouseDown', button: 'left', clickCount: 1, ...start });
  wc.sendInputEvent({ type: 'mouseMove', modifiers: ['leftButtonDown'], ...end });
  await wait(selectedDiamonds, 'Both diamonds should be highlighted during the drag');
  wc.sendInputEvent({ type: 'mouseUp', button: 'left', clickCount: 1, ...end });
  await wait(() => js(`${canvas}.closest('[data-role=timeline-root]').querySelector('[data-role=marquee]').style.display === 'none'`), 'The marquee did not finish');
  assert(await selectedDiamonds(), 'Both diamonds should stay selected after release');
  assert.equal((await state()).frame, 12);
  assert.deepEqual((await state()).selections, []);
  for (const type of ['keyDown', 'keyUp']) wc.sendInputEvent({ type, keyCode: 'Escape' });
  await wait(async () => JSON.stringify(await diamondColors()) === JSON.stringify(beforeMarquee), 'Escape did not clear the selected diamonds');
  await wait(() => js(`${scopeName}.textContent === 'card.nothing' && !${back}.disabled && ${forward}.disabled`),
    'The timeline navigation did not show the entered scene');
  assert(await js(`${role('timeline-navigation')}.getBoundingClientRect().bottom <= ${canvas}.getBoundingClientRect().top`));
  await js(`${layerRows}[0].click()`);
  const selected = await wait(async () => {
    const current = await state();
    return current.selection?.layers?.[0] === 0 && current;
  }, 'The first layer was not selected from the hierarchy');
  const hud = role('preview-hud');
  const outlines = () => js(`(() => {
    const picture = ${preview}.getBoundingClientRect();
    const canvas = ${hud}, view = canvas.getBoundingClientRect();
    const ctx = canvas.getContext('2d');
    const outlined = (x, y) => {
      const px = Math.round((picture.left + x * picture.width / 320 - view.left) * canvas.width / view.width);
      const py = Math.round((picture.top + y * picture.height / 180 - view.top) * canvas.height / view.height);
      const {data} = ctx.getImageData(px - 3, py - 3, 7, 7);
      return data.some((channel, index) => index % 4 === 3 && channel > 0);
    };
    return [outlined(28, 55), outlined(235, 118)];
  })()`);
  await wait(async () => (await outlines())[0], 'The selected layer has no HUD outline');
  const rowPoint = await js(`(() => {
    const row = ${layerRows}[1].getBoundingClientRect();
    return { x: Math.round(row.left + row.width / 2), y: Math.round(row.top + row.height / 2) };
  })()`);
  wc.sendInputEvent({ type: 'mouseMove', ...rowPoint });
  await wait(async () => {
    const current = await state();
    return current.hover?.layers?.[0] === 1 && (await outlines()).every(Boolean);
  }, 'Hovering the second row did not draw both HUD outlines');
  // A preview-leave event behind a row enter must never take ownership of the row hover.
  await js(`${preview}.parentElement.dispatchEvent(new PointerEvent('pointerleave', {pointerType: 'mouse'}))`);
  await js('new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))');
  const withHover = await state();
  assert.deepEqual(withHover.hover?.layers, [1]);
  assert.deepEqual(withHover.selections, selected.selections);
  assert.deepEqual([withHover.frame, withHover.revision, withHover.canUndo], [12, selected.revision, selected.canUndo]);
  wc.sendInputEvent({ type: 'mouseMove', x: rowPoint.x, y: rowPoint.y - 66 });
  await wait(async () => {
    const [selectedOutline, hoverOutline] = await outlines();
    return (await state()).hover === null && selectedOutline && !hoverOutline;
  }, 'Leaving the row did not clear just the hover outline');
  wc.sendInputEvent({ type: 'mouseMove', ...rowPoint });
  await wait(async () => (await state()).hover?.layers?.[0] === 1, 'The layer did not highlight again before leaving the scope');
  await js(`${back}.click()`);
  await wait(async () => {
    const current = await state();
    return current.scope === 'root' && current.hover === null && await js(`${back}.disabled && !${forward}.disabled`);
  }, 'The back arrow did not go to the enclosing timeline and clear the layer hover');
  await js(`${forward}.click()`);
  await wait(() => js(`!!${authoredKeys} && ${scopeName}.textContent === 'card.nothing'`),
    'The forward arrow did not reopen the scene');
  await js(`${canvas}.focus()`);
  for (const type of ['keyDown', 'keyUp']) wc.sendInputEvent({ type, keyCode: 'Escape' });
  await wait(async () => (await state()).scope === 'root' && await js(`!${forward}.disabled`),
    'Escape did not return to the enclosing timeline and leave the scene available');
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
    const x = ${frameX}(plot.width, 12, 80);
    return pixel(x) !== pixel(x - 8);
  })()`);
  await wait(keyAtRowCenter, 'The key diamond did not line up with its host row');
  async function scroll(target, deltaY) {
    await js(`${target}.dispatchEvent(new WheelEvent('wheel', {bubbles: true, cancelable: true, deltaY: ${deltaY}}))`);
  }
  await js("document.body.style.setProperty('--timeline-height', '160px')");
  await wait(() => js(`(() => {
    const canvas = ${canvas};
    const height = canvas.getBoundingClientRect().height;
    return height <= 161 && Math.abs(canvas.height / devicePixelRatio - height) < 1;
  })()`), 'The timeline did not resize and repaint');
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

  const trimmedKeys = '[data-role=timeline-row][data-kind=property][data-keys="58 64 66"]';
  const rootPoint = await js(`(() => {
    const plot = ${canvas}.getBoundingClientRect();
    return { x: Math.round(plot.left + ${frameX}(plot.width, 62.25, 80)), y: Math.round(plot.top + 40) };
  })()`);
  for (const clickCount of [1, 2]) {
    for (const type of ['mouseDown', 'mouseUp']) wc.sendInputEvent({ type, button: 'left', clickCount, ...rootPoint });
  }
  const keyed = `document.querySelector('${trimmedKeys}')`;
  await wait(() => js(`!!${keyed} && ${preview}.dataset.frame === '62'`), 'The trimmed scene did not show all source keys');
  await js('new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))');
  const feedback = await js(`(() => {
    const canvas = ${canvas}, plot = canvas.getBoundingClientRect(), row = ${keyed}.getBoundingClientRect();
    const ctx = canvas.getContext('2d');
    const mid = row.top + row.height / 2 - plot.top;
    const pixelAt = (x, y) => [...ctx.getImageData(
      Math.round(x * canvas.width / plot.width),
      Math.floor(y * canvas.height / plot.height), 1, 1).data];
    const pixel = (frame, y) => pixelAt(${frameX}(plot.width, frame, 9), y);
    const contrast = (a, b) => a.reduce((sum, channel, i) => sum + Math.abs(channel - b[i]), 0);
    const plain = mid - 6;
    const brightness = pixel => pixel[0] + pixel[1] + pixel[2];
    const stripe = Array.from({length: 6}, (_, offset) => brightness(pixelAt(24 + offset, plain)));
    const top = 1, bottom = plot.height - 2;
    const [inX, outX] = [2, 8].map(frame => ${frameX}(plot.width, frame, 9));
    return {
      diamond: contrast(pixel(0, mid), pixel(0, plain)),
      activeDiamond: contrast(pixel(6, mid), pixel(6, plain)),
      unusedLine: contrast(pixel(1, mid), pixel(1, plain)),
      activeLine: contrast(pixel(3, mid), pixel(3, plain)),
      afterKeys: contrast(pixel(8.6, mid), pixel(8.6, plain)),
      leadingGap: contrast(pixelAt(2, plain), pixelAt(14, plain)),
      leadingDiamond: contrast(pixelAt(5, mid), pixelAt(11, mid)),
      stripes: Math.max(...stripe) - Math.min(...stripe),
      inRule: contrast(pixelAt(inX, bottom), pixelAt(inX + 2, bottom)),
      outRule: contrast(pixelAt(outX, bottom), pixelAt(outX - 2, bottom)),
      ruleHeights: [inX, outX].map(x => contrast(pixelAt(x, top), pixelAt(x, bottom))),
    };
  })()`);
  assert.ok(feedback.diamond > 0 && feedback.diamond < feedback.activeDiamond, JSON.stringify(feedback));
  assert.ok(feedback.unusedLine > 0 && feedback.unusedLine < feedback.activeLine, JSON.stringify(feedback));
  assert.equal(feedback.afterKeys, 0);
  assert.equal(feedback.leadingGap, 0, 'The leading gap should use the same shading as the unused source');
  assert.equal(feedback.leadingDiamond, 0, 'Both halves of the frame-zero diamond should dim evenly');
  assert.ok(feedback.stripes > 0, 'The unused source should have visible stripes');
  assert.ok(feedback.inRule > 0 && feedback.outRule > 0, 'Both trim rules should be visible');
  assert.deepEqual(feedback.ruleHeights, [0, 0], 'The trim rules should extend from the ruler to the bottom of the plot');

  const nearby = await js(`(() => {
    const plot = ${canvas}.getBoundingClientRect();
    return {x: Math.round(plot.left + ${frameX}(plot.width, 6, 9) - 10), y: Math.round(plot.top + 10)};
  })()`);
  wc.sendInputEvent({ type: 'mouseMove', ...nearby });
  const skimmer = role('skimmer');
  await wait(() => js(`${skimmer}.hasAttribute('data-snapped') && ${preview}.dataset.frame === '64'`),
    'The ruler skim did not snap to the visible keyframe diamond');
  const modifier = process.platform === 'darwin' ? 'Meta' : 'Control';
  const modifiers = modifier === 'Meta' ? 4 : 2;
  await wc.debugger.sendCommand('Input.dispatchKeyEvent', { type: 'rawKeyDown', key: modifier, code: modifier + 'Left', modifiers });
  await wait(() => js(`!${skimmer}.hasAttribute('data-snapped') && ${preview}.dataset.frame === '63'`),
    'The modifier did not release the keyframe snap without moving the pointer');
  await wc.debugger.sendCommand('Input.dispatchKeyEvent', { type: 'keyUp', key: modifier, code: modifier + 'Left' });
  await wait(() => js(`${skimmer}.hasAttribute('data-snapped') && ${preview}.dataset.frame === '64'`),
    'Releasing the modifier did not restore the keyframe snap');

  const unusedPoint = await js(`(() => {
    const plot = ${canvas}.getBoundingClientRect(), row = ${keyed}.getBoundingClientRect();
    return { x: Math.round(plot.left + ${frameX}(plot.width, 8.15, 9)), y: Math.round(row.top + row.height / 2) };
  })()`);
  wc.sendInputEvent({ type: 'mouseMove', ...unusedPoint });
  await wait(() => js(`${preview}.dataset.sourceFrame === '8' && !${skimmer}.hidden`), 'Skimming did not show the unused source picture');
  for (const type of ['mouseDown', 'mouseUp']) wc.sendInputEvent({ type, button: 'left', ...unusedPoint });
  await js(`${canvas}.parentElement.dispatchEvent(new PointerEvent('pointerleave'))`);
  await wait(() => js(`${preview}.dataset.sourceFrame === '8' && ${skimmer}.hidden &&
    ${canvas}.getAttribute('aria-valuenow') === '66' && ${role('timecode')}.value === '0:00.333'`),
    'The playhead did not remain parked on the unused source after the skim cleared');
  assert.equal((await state()).frame, 62);
  assert.deepEqual((await state()).selections, []);
  const play = role('play');
  await js(`${play}.click()`);
  await wait(() => js(`${play}.dataset.playing === 'false' && ${preview}.dataset.frame === '65'`),
    'Nested playback did not stop on the last frame of the use');
  assert.equal(await js(`${role('timecode')}.value`), '0:00.333');
  assert.equal((await state()).frame, 65);
  await js(`${role('timeline-properties-toggle')}.click()`);
  await wait(() => js(`${role('timeline-duration')}?.value === '0:00.375'`), 'The timer did not report the full source duration');
  await js(`document.querySelector('[data-timeline-action=fit]').click();
    document.querySelector('[aria-label="Close timeline properties"]').click()`);
  await wait(() => js(`!${role('timeline-properties')}`), 'The timeline properties popover did not close');
  const sourceColors = await js(`(async () => {
    const canvas = ${canvas}, plot = canvas.getBoundingClientRect();
    const pan = plot.width / 4;
    canvas.dispatchEvent(new WheelEvent('wheel', {bubbles: true, deltaX: pan}));
    await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
    const ctx = canvas.getContext('2d');
    const brightness = x => [...ctx.getImageData(Math.round(x * canvas.width / plot.width), canvas.height - 3, 1, 1).data]
      .slice(0, 3).reduce((sum, value) => sum + value, 0);
    const at = frame => ${frameX}(plot.width, frame, 9) - pan;
    const stripe = Array.from({length: 6}, (_, offset) => brightness(at(8.5) + offset));
    return { stripe: Math.min(...stripe), tail: [brightness(at(9.5)), brightness(at(9.6))] };
  })()`);
  assert.ok(sourceColors.tail[0] < sourceColors.stripe && sourceColors.tail[0] === sourceColors.tail[1],
    'The empty tail should be uniformly darker than the striped unused source: ' + JSON.stringify(sourceColors));
  console.log('Electron highlighted a hovered hierarchy layer alongside the selected layer and cleared it on leave and scope change.');
  console.log('Electron keyed a parked NCF property, edited its key, removed the track, and undid every source change.');
  console.log('Electron showed dimmed source keys and played only the trimmed scene range.');
  app.exit(0);
}

app.once('browser-window-created', (_, win) =>
  win.webContents.once('did-finish-load', () => verify(win).catch(error => {
    console.error(error);
    app.exit(1);
  })));
require('../dist/main.cjs');
