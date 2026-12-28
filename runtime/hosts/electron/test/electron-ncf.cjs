// Run with pnpm exec electron hosts/electron/test/electron-ncf.cjs.
const { app, Menu } = require('electron');
const assert = require('node:assert/strict');
const { mkdtempSync, readFileSync, rmSync, writeFileSync } = require('node:fs');
const { tmpdir } = require('node:os');
const { join } = require('node:path');
const { setTimeout: delay } = require('node:timers/promises');

const root = mkdtempSync(join(tmpdir(), 'nothing-ncf-electron-'));
const master = join(root, 'composition.timeline');
const artwork = join(root, 'card.nothing');
const index = 'composition fps 24/1 size 320x180\n[0,72) V1 plate.nothing\n[0,24) V2 card.nothing\n[36,60) V2 card.nothing in 4\n';
const scene = `<scene width='320' height='180' xmlns:host='urn:nothing:fixture'>
  <shape host:label='Badge'><rect anchor-u='0' anchor-v='0' offset-x='36' offset-y='30' width='96' height='60'/>
    <fill><paint><solid color='#FF0000FF'/></paint></fill>
  </shape>
</scene>\n`;
writeFileSync(master, index);
writeFileSync(artwork, scene);
writeFileSync(join(root, 'plate.nothing'), '<scene width="320" height="180" background="#FFFFFFFF"/>\n');
app.setPath('userData', join(root, 'profile'));
app.commandLine.appendSwitch('disable-backgrounding-occluded-windows');
app.commandLine.appendSwitch('disable-renderer-backgrounding');
app.once('quit', () => rmSync(root, { recursive: true, force: true }));
process.argv.splice(2, process.argv.length, root);

let blockedPicture;
const viewportReplies = [];

function interceptPreview(contents) {
  const register = contents.ipc.handle.bind(contents.ipc);
  contents.ipc.handle = (channel, handler) => {
    if (channel === 'nothing.viewer.editor') return register(channel, async (event, command) => {
      const result = await handler(event, command);
      if (command.op === 'viewportInput') viewportReplies.push({ input: command.phase,
        pointer: command.pointer, reply: result.result?.state?.viewportGesture?.kind, error: result.error });
      return result;
    });
    if (channel !== 'nothing.viewer.editorPreview') return register(channel, handler);
    return register(channel, async (event, ...args) => {
      const picture = await handler(event, ...args);
      if (blockedPicture && picture) {
        const { reached, gate } = blockedPicture;
        blockedPicture = undefined;
        reached(picture.sequence);
        await gate;
      }
      return picture;
    });
  };
}

async function verify(win) {
  const wc = win.webContents;
  wc.setBackgroundThrottling(false);
  app.focus({ steal: true });
  win.show();
  win.focus();
  wc.debugger.attach();
  await wc.debugger.sendCommand('Emulation.setFocusEmulationEnabled', { enabled: true });
  const js = expression => wc.executeJavaScript(expression);
  await js(`(() => {
    window.gestureEvents = [];
    for (const event of ['pointerdown','pointerup','pointermove','lostpointercapture','pointercancel','blur'])
      window.addEventListener(event, e => {
        window.gestureEvents.push([e.type,e.pointerId,e.buttons,e.clientX,e.clientY,e.target?.dataset?.role]);
        window.gestureEvents = window.gestureEvents.slice(-20);
      }, true);
  })()`);
  const preview = `document.querySelector('[data-role=preview]')`;
  const timeline = `document.querySelector('[data-role=timeline]')`;
  const zoomTo = value => js(`(() => {
    const zoom = document.querySelector('[data-role=zoom]');
    zoom.value = ${JSON.stringify(value)};
    zoom.dispatchEvent(new Event('change', { bubbles: true }));
  })()`);
  const width = `document.querySelector('[data-property=width] input')`;
  const state = () => js(`window.nothingViewer.editor({op:'getState'}).then(reply => reply.result)`);
  async function waitFor(check, message) {
    const deadline = Date.now() + 12000;
    while (Date.now() < deadline) {
      const value = await check();
      if (value) return value;
      await delay(30);
    }
    throw Error(message);
  }
  await waitFor(() => js(`${preview}?.dataset.frame === '0'`), 'NCF preview did not arrive');
  const undo = async () => {
    const item = Menu.getApplicationMenu().getMenuItemById('undo');
    try {
      await waitFor(() => item.enabled, 'Undo should be enabled in the Edit menu');
    } catch (error) {
      const editor = await state();
      throw new Error(error.message + ' ' + JSON.stringify({
        focused: win.isFocused(), documentFocused: await js('document.hasFocus()'),
        canUndo: editor.canUndo, revision: editor.revision, transform: editor.transform?.gesture,
        conflict: editor.conflict, textEdit: editor.textEdit?.session,
      }), {cause: error});
    }
    item.click({}, win, wc);
  };
  const point = await js(`(() => {
    const canvas = ${preview}, box = canvas.getBoundingClientRect();
    return { x: Math.round(box.left + 70 * box.width / 320),
      y: Math.round(box.top + 54 * box.height / 180) };
  })()`);
  for (const type of ['mouseDown', 'mouseUp']) {
    wc.sendInputEvent({ type, button: 'left', clickCount: 1, ...point });
  }
  await waitFor(() => js(`${width}?.value === '96'`), 'The canvas did not select the NCF rectangle');
  assert.equal(await js(`(() => {
    const field = ${width}; field.focus(); field.select(); return document.activeElement === field;
  })()`), true, 'The property field did not accept focus');
  await wc.insertText('120');
  await waitFor(() => js(`${width}?.value === '120'`), 'The Width field did not receive the typed number');
  await js(`${width}.blur()`);
  const edited = scene.replace("width='96'", "width='120'");
  await waitFor(async () => {
    const state = await js(`window.nothingViewer.editor({op:'getState'}).then(reply => reply.result)`);
    assert.equal(state?.unsaved, undefined, 'The inspector could not save the NCF property');
    return readFileSync(artwork, 'utf8') === edited;
  }, 'The inspector did not save the NCF property').catch(async error => {
    const details = await js(`window.nothingViewer.editor({op:'getState'}).then(reply => ({
      result: reply.result,
      field: ${width}?.value,
      status: document.querySelector('#viewer-notifications')?.textContent,
    }))`);
    throw Error(`${error.message}\n${JSON.stringify(details)}\n${readFileSync(artwork, 'utf8')}`);
  });
  assert.equal(readFileSync(master, 'utf8'), index);

  // The file can be saved before the accepted picture reaches the window.
  // Pointer input addresses the picture that has actually been presented.
  const inspectorRevision = (await state()).revision;
  await waitFor(() => js(`Number(${preview}.dataset.revision) === ${inspectorRevision} &&
    ${preview}.getContext('2d').getImageData(Math.floor(145 * ${preview}.width / 320), Math.floor(54 * ${preview}.height / 180), 1, 1).data[1] === 0`),
  'The inspector edit did not reach the canvas');
  const origin = await js(`(() => {
    const canvas = ${preview}, box = canvas.getBoundingClientRect();
    return { x: Math.round(box.left + 70 * box.width / 320),
      y: Math.round(box.top + 54 * box.height / 180) };
  })()`);
  // The normal pointer router owns the drag and keeps its picture private until release.
  const destinationAtZoom = () => js(`(() => {
    const canvas = ${preview}, box = canvas.getBoundingClientRect();
    return { x: Math.round(box.left + 246 * box.width / 320),
      y: Math.round(box.top + 54 * box.height / 180) };
  })()`);
  const destination = await destinationAtZoom();
  wc.sendInputEvent({ type: 'mouseDown', button: 'left', clickCount: 1, ...origin });
  await waitFor(async () => (await state()).viewportGesture, 'The move press did not reach the kernel');
  wc.sendInputEvent({ type: 'mouseMove', modifiers: ['leftButtonDown'], ...destination });
  await waitFor(() => js(`Number(${preview}?.dataset.previewSequence) > 0`),
    'The drag did not present a tentative NCF picture').catch(async error => {
    const displayed = await js(`({ ...${preview}.dataset })`);
    throw Error(`${error.message} (origin ${JSON.stringify(origin)}, destination ${JSON.stringify(destination)})
` +
      JSON.stringify({ displayed, state: await state(), viewportReplies: viewportReplies.slice(-20),
        events: await js('window.gestureEvents') }));
  });
  const colors = `[70,245].map(x => [...${preview}.getContext('2d').getImageData(Math.floor(x * ${preview}.width / 320), Math.floor(54 * ${preview}.height / 180), 1, 1).data])`;
  const pose = await js(`({ ...${preview}.dataset })`);
  await zoomTo('0.5');
  await waitFor(() => js(`${preview}.width === 160 && ${preview}.height === 90 &&
    +${preview}.dataset.pictureTargetGeneration > ${pose.pictureTargetGeneration} &&
    ${preview}.dataset.previewSequence === '${pose.previewSequence}'`),
    'Zooming a held drag did not re-rasterize its current tentative pose');
  assert.deepEqual(await js(colors), [[255,255,255,255],[255,0,0,255]]);
  assert.equal(readFileSync(artwork, 'utf8'), edited, 'The drag wrote before release');
  wc.sendInputEvent({ type: 'mouseUp', button: 'left', clickCount: 1, ...await destinationAtZoom() });
  await waitFor(() => /translate-x=/.test(readFileSync(artwork, 'utf8')), 'The drag did not save the NCF pose');
  await waitFor(() => js(`!${preview}?.dataset.previewSequence`), 'The tentative picture stayed active');
  assert.deepEqual(await js(colors), [[255,255,255,255],[255,0,0,255]]);
  const fittedGeneration = await js(`+${preview}.dataset.pictureTargetGeneration`);
  await zoomTo('fit');
  await waitFor(() => js(`+${preview}.dataset.pictureTargetGeneration > ${fittedGeneration}`), 'Fit did not restore the preview after commit');
  const moved = readFileSync(artwork, 'utf8');
  assert.match(moved, /host:label='Badge'/);
  assert.equal(readFileSync(master, 'utf8'), index);
  await undo();
  await waitFor(() => readFileSync(artwork, 'utf8') === edited, 'Undo did not restore the pre-drag NCF source');

  // Exercise a real grip over several native replies. The first response can
  // publish a newly bound gesture even if later pose responses are discarded.
  const beforeResize = await state();
  await waitFor(() => js(`Number(${preview}.dataset.revision) === ${beforeResize.revision}`),
    'The restored picture did not land');
  const picture = await js(`(() => {
    const canvas = ${preview}, box = canvas.getBoundingClientRect();
    return { x: box.x, y: box.y, scale: box.width / 320 };
  })()`);
  const atPicture = ([x, y]) => ({
    x: Math.round(picture.x + x * picture.scale),
    y: Math.round(picture.y + y * picture.scale),
  });
  const mouse = (type, point) => wc.sendInputEvent({
    type, ...point,
    ...(type === 'mouseMove' ? { modifiers: ['leftButtonDown'] } : { button: 'left', clickCount: 1 }),
  });
  const press = atPicture([156, 90]);
  // Small boxes prioritize moving over resizing on the inside of a grip.
  press.x += 2;
  press.y += 2;
  const dragTo = ([x, y]) => ({
    x: press.x + Math.round((x - 156) * picture.scale),
    y: press.y + Math.round((y - 90) * picture.scale),
  });
  const blueInk = async (x, y) => {
    const { x: cx, y: cy } = atPicture([x, y]);
    const dipWidth = 26, dipHeight = 7;
    const image = await wc.capturePage({ x: cx - 13, y: cy - 3, width: dipWidth, height: dipHeight });
    const bitmap = image.toBitmap();
    const scale = Math.sqrt(bitmap.length / (4 * dipWidth * dipHeight));
    const columns = Math.round(dipWidth * scale);
    const rows = Math.round(dipHeight * scale);
    assert.equal(columns * rows * 4, bitmap.length, 'Unexpected capture layout');
    const widths = [];
    const centers = [];
    for (let row = 0; row < rows; row++) {
      const ink = [];
      for (let column = 0; column < columns; column++) {
        const offset = 4 * (row * columns + column);
        const [b, g, r] = bitmap.subarray(offset, offset + 3);
        if (b > r + 80 && b > g + 55) ink.push(column);
      }
      widths.push(ink.length);
      if (ink.length) centers.push(ink.reduce((sum, value) => sum + value, 0) / ink.length);
    }
    const median = values => values.sort((a, b) => a - b)[values.length >> 1];
    const thickness = median(widths);
    return thickness ? { thickness, offset: median(centers) / scale - dipWidth / 2 } : undefined;
  };
  const originalInk = await waitFor(() => blueInk(156, 63), 'The baseline grip outline is absent');
  const sampleColors = x => js(`[${x},280].map(x => [...${preview}.getContext('2d').getImageData(Math.floor(x * ${preview}.width / 320), Math.floor(58 * ${preview}.height / 180), 1, 1).data])`);
  const red = [255, 0, 0, 255], white = [255, 255, 255, 255];
  let prior = 0;
  async function resized(inside) {
    const current = await waitFor(async () => {
      const current = await state();
      return current.transform?.kind === 'scale' && current.transform.sequence > prior && current;
    }, 'The resize step did not reach the kernel');
    const { gesture, sequence } = current.transform;
    await waitFor(() => js(`Number(${preview}.dataset.previewGesture) === ${gesture} &&
      Number(${preview}.dataset.previewSequence) >= ${sequence}`),
    'A changed resize pose did not present while the mouse was held');
    prior = sequence;
    assert.deepEqual(await sampleColors(inside), [red, white]);
    assert.equal(current.revision, beforeResize.revision, 'Resize published before release');
    assert.equal(readFileSync(artwork, 'utf8'), edited, 'Resize wrote before release');
  }
  mouse('mouseDown', press);
  await waitFor(async () => (await state()).viewportGesture, 'The resize press did not reach the kernel');
  mouse('mouseMove', dragTo([184, 105]));
  await resized(172);
  mouse('mouseMove', dragTo([223, 126]));
  await resized(211);

  // Hold a completed picture at IPC. The HUD must draw the new geometry
  // independently, at its usual stroke width and without stretching its cache.
  const gated = Promise.withResolvers();
  const gate = Promise.withResolvers();
  blockedPicture = { reached: gated.resolve, gate: gate.promise };
  const destinationGrip = dragTo([268, 156]);
  try {
    mouse('mouseMove', destinationGrip);
    const sequence = await waitFor(() => Promise.race([gated.promise, delay(25, false)]),
      'No resize preview reached the IPC gate');
    assert.ok(sequence > prior);
    const ink = await waitFor(() => blueInk(268, 63), 'The outline waited for the picture before moving');
    assert.ok(Math.abs(ink.offset) <= 6, 'The resized outline missed the held grip');
    assert.ok(ink.thickness <= originalInk.thickness + 1,
      `The resized outline stretched from ${originalInk.thickness} to ${ink.thickness} device pixels`);
    assert.equal(await js("document.querySelector('[data-role=preview-hud]').style.transform"), '',
      'The HUD projected a cached bitmap during an object resize');
    assert.equal(await js(`Number(${preview}.dataset.previewSequence)`), prior,
      'The picture withheld at IPC nevertheless reached the canvas');
    assert.deepEqual(await sampleColors(254), [white, white]);
  } finally {
    blockedPicture = undefined;
    gate.resolve();
  }
  await resized(254);
  const lastResize = await sampleColors(254);
  mouse('mouseUp', destinationGrip);
  await waitFor(() => js(`Number(${preview}.dataset.revision) === ${beforeResize.revision + 1} &&
    !${preview}.dataset.previewSequence`), 'Resize did not commit one revision at release');
  assert.deepEqual(await sampleColors(254), lastResize, 'Release changed the last acknowledged pose');
  await waitFor(() => /scale-x=/.test(readFileSync(artwork, 'utf8')), 'Resize did not save the NCF scale');
  assert.equal(readFileSync(artwork, 'utf8').replace(/ (?:translate|scale)-[xy]=(['"])[^'"]*\1/g, ''), edited,
    'Resize altered bytes outside the NCF pose');
  assert.equal(readFileSync(master, 'utf8'), index);
  await undo();
  await waitFor(() => readFileSync(artwork, 'utf8') === edited, 'One undo did not restore the pre-resize source');
  await waitFor(() => js(`Number(${preview}.dataset.revision) === ${beforeResize.revision + 2}`),
    'The pre-resize picture did not return');
  assert.deepEqual(await sampleColors(172), [white, white], 'Undo left enlarged pixels');

  await js(`${timeline}.dispatchEvent(new WheelEvent('wheel', {
    bubbles: true, cancelable: true, ctrlKey: true, deltaY: 640,
  }))`);
  await waitFor(() => js(`${timeline}.dataset.thumbnailsReady === 'true'`),
    'The timeline did not settle before the trim');
  const plot = await js(`${timeline}.getBoundingClientRect().toJSON()`);
  const frameX = frame => 8 + frame * (plot.width - 8) / 72;
  const at = frame => Math.round(plot.x + frameX(frame)) - 3;
  const laneBounds = await js(`(() => {
    const lane = [...document.querySelectorAll('[data-role=timeline-row]')]
      .find(button => button.textContent === 'Video 2');
    return lane.getBoundingClientRect().toJSON();
  })()`);
  const y = Math.round(laneBounds.top + laneBounds.height / 2);
  // Read the actual canvas pixels. Both arms point into the clip, and only
  // the edge in the hand should have a yellow spine.
  const trimInk = (frame, sign) => js(`(() => {
    const canvas = ${timeline}, ctx = canvas.getContext('2d');
    const scaleX = canvas.width / ${plot.width}, scaleY = canvas.height / ${plot.height};
    const trackTop = ${laneBounds.top - plot.top}, trackBottom = ${laneBounds.bottom - plot.top};
    const x = ${frameX(frame)};
    const yellow = (start, end, top, bottom) => {
      const a = Math.floor(Math.min(start, end) * scaleX);
      const b = Math.ceil(Math.max(start, end) * scaleX);
      const c = Math.floor(top * scaleY);
      const d = Math.ceil(bottom * scaleY);
      const { data } = ctx.getImageData(a, c, b - a, d - c);
      for (let offset = 0; offset < data.length; offset += 4)
        if (data[offset] === 255 && data[offset + 1] === 212 && data[offset + 2] === 0 && data[offset + 3] === 255) return true;
      return false;
    };
    const inner = x + ${sign} * 8, arm = x + ${sign} * 13;
    return {
      spine: yellow(x - 6, x + 6, ${y - plot.top} - 4, ${y - plot.top} + 4),
      upper: yellow(inner, arm, trackTop + 10, trackTop + 15),
      lower: yellow(inner, arm, trackBottom - 8, trackBottom - 3),
    };
  })()`);
  const present = { spine: true, upper: true, lower: true };
  const absent = { spine: false, upper: false, lower: false };
  const edge = { x: at(60), y }, shortened = { x: at(56), y };
  const parked = await js(`${timeline}.getAttribute('aria-valuenow')`);
  mouse('mouseDown', edge);
  mouse('mouseMove', { x: edge.x - 8, y });
  await waitFor(async () => {
    const move = (await state()).placementMove;
    return move?.kind === 'trim' && move.edge === 'end' && move.from === 60;
  }, 'The second occurrence did not claim the trim press');
  mouse('mouseMove', shortened);
  await waitFor(async () => {
    const current = await state();
    return current.placementMove?.kind === 'trim' && current.frame === 55;
  }, 'The trim did not reach the new endpoint while held');
  assert.equal(await js(`${timeline}.getAttribute('aria-valuenow')`), parked);
  await waitFor(async () => (await trimInk(56, -1)).spine, 'The held end did not draw its trim bracket');
  assert.deepEqual(await trimInk(56, -1), present);
  assert.deepEqual(await trimInk(36, 1), absent);
  mouse('mouseUp', shortened);
  await waitFor(() => readFileSync(master, 'utf8') === index.replace('[36,60)', '[36,56)'),
    'The harness did not save the second occurrence trim');
  await waitFor(() => js(`${preview}.dataset.frame === ${JSON.stringify(parked)}`), 'Trim release did not restore the parked picture');
  await waitFor(async () => !(await trimInk(56, -1)).spine, 'Releasing the end kept the trim bracket visible');
  assert.deepEqual(await trimInk(56, -1), absent);
  assert.equal(await js(`${timeline}.getAttribute('aria-valuenow')`), parked);
  assert.equal(readFileSync(artwork, 'utf8'), edited);
  await undo();
  await waitFor(() => readFileSync(master, 'utf8') === index, 'Undo did not restore the trim');
  assert.equal(readFileSync(artwork, 'utf8'), edited);
  await waitFor(() => js(`${timeline}.dataset.thumbnailsReady === 'true'`), 'Filmstrips did not settle after undo');

  const front = { x: at(36) + 6, y }, headTrimmed = { x: at(41) + 6, y };
  mouse('mouseDown', front);
  mouse('mouseMove', headTrimmed);
  await waitFor(async () => {
    const current = await state();
    return current.placementMove?.edge === 'start' && current.frame === 41;
  }, 'The front trim did not preview its new first frame');
  await waitFor(async () => (await trimInk(41, 1)).spine, 'The held start did not draw its trim bracket');
  assert.deepEqual(await trimInk(41, 1), present);
  assert.deepEqual(await trimInk(60, -1), absent);
  for (const type of ['keyDown', 'keyUp']) wc.sendInputEvent({ type, keyCode: 'Escape' });
  mouse('mouseUp', headTrimmed);
  await waitFor(async () => !(await state()).placementMove, 'Escape did not cancel the front trim');
  await waitFor(async () => !(await trimInk(41, 1)).spine, 'Canceling the front trim kept its bracket visible');
  assert.deepEqual(await trimInk(41, 1), absent);
  assert.equal(readFileSync(master, 'utf8'), index);
}

app.once('browser-window-created', (_, win) => {
  interceptPreview(win.webContents);
  win.webContents.once('did-finish-load', () => {
    verify(win).then(() => {
      console.log('Electron verified NCF editing, live resize and independent HUD motion, and timeline trim brackets.');
      win.close();
    }).catch(error => { console.error(error); app.exit(1); });
  });
});
require('../dist/main.cjs');
