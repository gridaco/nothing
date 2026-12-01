// Run after building the native host and Electron bundle.
const { app } = require('electron');
const assert = require('node:assert/strict');
const { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } = require('node:fs');
const { tmpdir } = require('node:os');
const { join } = require('node:path');
const { setTimeout: delay } = require('node:timers/promises');

const temp = mkdtempSync(join(tmpdir(), 'n4-markers-'));
const film = join(temp, 'film');
const master = join(film, 'composition.timeline');
const nested = join(film, 'act', 'composition.timeline');
mkdirSync(join(film, 'act'), { recursive: true });
writeFileSync(master, 'composition fps 24/1 size 64x36\n[0,8) V1 act in 4\n[8,16) V1 act\n');
writeFileSync(nested, 'composition fps 24/1 size 64x36\nmarker logo at 6f "Logo lands"\n[0,16) V1 plate\n');
writeFileSync(join(film, 'act', 'plate.xml'), '<sequence background="#234567"/>');
process.argv = [process.argv[0], process.argv[1], film, '--frame=4'];
app.setPath('userData', join(temp, 'profile'));
app.commandLine.appendSwitch('disable-backgrounding-occluded-windows');
app.commandLine.appendSwitch('disable-renderer-backgrounding');
app.once('quit', () => rmSync(temp, { recursive: true, force: true }));

let pendingMarker, pendingSeek, pendingPlayback;
const presentations = [];

async function holdReply(gate, reply) {
  gate.reply = reply;
  await gate.release.promise;
  return reply;
}

function interceptReplies(contents) {
  const register = contents.ipc.handle.bind(contents.ipc);
  contents.ipc.handle = (channel, handler) => register(channel, async (event, ...args) => {
    const reply = await handler(event, ...args);
    if (channel === 'n4.viewer.editor' && args[0].op === 'addMarker' && pendingMarker) {
      const gate = pendingMarker;
      pendingMarker = undefined;
      return holdReply(gate, reply);
    }
    if (channel === 'n4.viewer.seek' && args[0] === 0 && !args[2] && pendingSeek) {
      const gate = pendingSeek;
      pendingSeek = undefined;
      return holdReply(gate, reply);
    }
    if (channel === 'n4.viewer.next' && reply.picture && pendingPlayback) {
      const gate = pendingPlayback;
      pendingPlayback = undefined;
      return holdReply(gate, reply);
    }
    if (channel === 'n4.viewer.presented') presentations.push(args);
    return reply;
  });
}

async function run(win) {
  const wc = win.webContents;
  wc.setBackgroundThrottling(false);
  app.focus({ steal: true });
  win.show();
  win.focus();
  const js = code => wc.executeJavaScript(code);
  const state = () => js('window.n4Viewer.editor({op:"getState"}).then(reply => reply.result ?? null)');
  async function waitFor(test, description) {
    for (let i = 0; i < 240; ++i) {
      if (await test()) return;
      await delay(40);
    }
    throw new Error(description);
  }
  const marker = '[data-role=timeline-marker]';
  const dialog = '[data-role=marker-details][data-slot=dialog-content]';
  const added = `${marker}[data-marker-id=marker-1]`;
  async function history(action) {
    const button = `document.querySelector('[data-role=${action}]')`;
    await waitFor(() => js(`!${button}.disabled`), `${action} did not become available`);
    await js(`${button}.click()`);
  }
  async function drag(selector, frames, modifiers = []) {
    await waitFor(() => js(`(() => {
      const grip = document.querySelector(${JSON.stringify(selector)});
      const box = grip?.getBoundingClientRect();
      if (!box?.width) return false;
      const hit = document.elementFromPoint(box.x + box.width / 2, box.y + box.height / 2);
      return !!hit && grip.contains(hit);
    })()`), 'marker grip is not ready for pointer input');
    const grab = await js(`(() => {
      const point = document.querySelector(${JSON.stringify(selector)}).getBoundingClientRect();
      const plot = document.querySelector('.n4-timeline-plot').getBoundingClientRect();
      return {x: Math.round(point.x + point.width / 2), y: Math.round(point.y + point.height / 2),
        distance: Math.round(plot.width / 16 * ${frames})};
    })()`);
    const end = grab.x + grab.distance;
    wc.sendInputEvent({type: 'mouseDown', button: 'left', clickCount: 1, x: grab.x, y: grab.y, modifiers});
    for (const x of [Math.round((grab.x + end) / 2), end]) {
      wc.sendInputEvent({type: 'mouseMove', x, y: grab.y, modifiers: [...modifiers, 'leftButtonDown']});
      await delay(50);
    }
    wc.sendInputEvent({type: 'mouseUp', button: 'left', clickCount: 1, x: end, y: grab.y, modifiers});
  }
  await waitFor(() => js(`document.querySelectorAll('${marker}[data-projected=true]').length === 2`), 'missing projected child cues');
  const parked = (await state()).frame;
  await js('document.querySelector("[data-role=add-marker]").click()');
  await waitFor(() => js(`document.querySelector('${added}[data-kind=point]') !== null`), 'quick add did not place a point');
  assert.equal(await js(`!!document.querySelector('${dialog}')`), false);
  assert.ok(readFileSync(master, 'utf8').split('\n').includes(`marker marker-1 at ${parked}f`),
    'quick add saved a blank marker at the playhead');
  assert.equal((await state()).selection?.id, 'marker-1');

  const point = await js(`(() => {
    const box = document.querySelector('${added}').getBoundingClientRect();
    return {x: Math.round(box.x + box.width / 2), y: Math.round(box.y + box.height / 2)};
  })()`);
  for (const clickCount of [1, 2]) {
    for (const type of ['mouseDown', 'mouseUp']) wc.sendInputEvent({type, button: 'left', clickCount, ...point});
  }
  await waitFor(() => js(`!!document.querySelector('${dialog}')`), 'missing marker editor');
  await waitFor(() => js(`document.activeElement?.getAttribute('data-slot') === 'textarea'`), 'note did not receive focus');
  wc.sendInputEvent({type: 'keyDown', keyCode: 'Escape'});
  wc.sendInputEvent({type: 'keyUp', keyCode: 'Escape'});
  await waitFor(() => js(`!document.querySelector('${dialog}') && document.activeElement?.matches('${added}')`),
    'Escape did not close the dialog and restore focus');
  wc.sendInputEvent({type: 'keyDown', keyCode: 'F2'});
  wc.sendInputEvent({type: 'keyUp', keyCode: 'F2'});
  await waitFor(() => js(`!!document.querySelector('${dialog}')`), 'F2 did not reopen marker details');
  assert.equal(await js(`document.querySelector('${dialog} details').open`), false,
    'opening marker details keeps timing fields collapsed by default');
  await js(`(() => {
    const form = document.querySelector('${dialog} form');
    form.elements.end.closest('details').open = true;
    form.elements.end.value = '${parked + 3}f';
    form.elements.label.value = 'Review the cut';
    form.requestSubmit();
  })()`);
  await waitFor(() => js(`document.querySelector('${added}[data-kind=range]') !== null`), 'editing the point did not create a range');
  assert.ok(readFileSync(master, 'utf8').includes(`marker marker-1 range [${parked}f,${parked + 3}f) "Review the cut"`));

  await history('undo');
  await waitFor(() => js(`document.querySelector('${added}[data-kind=point]') !== null`), 'undo did not restore the blank point');
  await history('redo');
  await waitFor(() => js(`document.querySelector('${added}[data-kind=range]') !== null`), 'redo did not restore the range');

  await history('undo');
  await waitFor(() => js(`document.querySelector('${added}[data-kind=point]') !== null`), 'the point to drag was not restored');
  await drag(added, 4, ['alt']);
  const savedSpan = end => readFileSync(master, 'utf8').split('\n').includes(`marker marker-1 range [${parked}f,${end}f)`);
  await waitFor(() => savedSpan(parked + 4), 'Alt-drag did not extend the marker into a range');
  assert.equal(await js(`!!document.querySelector('${dialog}')`), false);
  const endHandle = `${added} [data-marker-edge=end]`;
  await waitFor(() => js(`document.querySelector('${endHandle}')?.getBoundingClientRect().width > 0`), 'missing range end handle');
  await drag(endHandle, -2);
  await waitFor(() => savedSpan(parked + 2), 'dragging the end did not shorten the range');
  await history('undo');
  await waitFor(() => savedSpan(parked + 4), 'resizing the range did not undo in one step');
  await history('undo');
  await waitFor(() => js(`document.querySelector('${added}[data-kind=point]') !== null`), 'Alt-drag did not undo in one step');

  const projected = `${marker}[data-marker-id=logo][data-projected=true]`;
  await js(`document.querySelector('${projected}').dispatchEvent(new MouseEvent('dblclick', {bubbles:true}))`);
  await waitFor(async () => (await state())?.scope === 'V1:act@0', 'projected marker did not open its owning timeline');
  const local = `${marker}[data-marker-id=logo][data-projected=false]`;
  await waitFor(() => js(`document.querySelector('${local}') !== null`), 'child ruler cue missing');
  await js(`document.querySelector('${local}').dispatchEvent(new MouseEvent('dblclick', {bubbles:true}))`);
  await waitFor(() => js(`!!document.querySelector('${dialog}')`), 'missing nested marker editor');
  await js(`(() => {
    const form = document.querySelector('${dialog} form');
    form.elements.label.value = 'Updated logo cue';
    form.requestSubmit();
  })()`);
  await waitFor(() => readFileSync(nested, 'utf8').includes('"Updated logo cue"'), 'changed child cue was not saved');
  await js('document.querySelector("[data-timeline-action=up]").click()');
  await waitFor(() => js(`[...document.querySelectorAll('${projected}')].filter(el => el.getAttribute('aria-label') === 'Updated logo cue').length === 2`),
    'parent projections did not refresh');

  const frame = (await state()).frame;
  const clipStart = frame < 8 ? 0 : 8;
  const position = await js(`(() => {
    const plot = document.querySelector('.n4-timeline-plot').getBoundingClientRect();
    return {x: Math.round(plot.x + plot.width * ${(clipStart + 4) / 16}), y: Math.round(plot.y + 54)};
  })()`);
  wc.sendInputEvent({type: 'mouseDown', button: 'left', clickCount: 1, ...position});
  wc.sendInputEvent({type: 'mouseUp', button: 'left', clickCount: 1, ...position});
  await waitFor(async () => (await state())?.selection?.occurrence === `V1:act@${clipStart}`, 'the clip was not selected');
  wc.sendInputEvent({type: 'keyDown', keyCode: 'M'});
  wc.sendInputEvent({type: 'keyUp', keyCode: 'M'});
  const sourceFrame = frame - clipStart + (clipStart === 0 ? 4 : 0);
  await waitFor(() => readFileSync(master, 'utf8').split('\n').includes(`  marker marker-2 at ${sourceFrame}f`),
    'M did not mark the selected clip at the corresponding source time');
  assert.equal(await js(`!!document.querySelector('${dialog}')`), false);

  const timeline = "document.querySelector('[data-role=timeline]')";
  const preview = "document.querySelector('[data-role=preview]')";
  const play = "document.querySelector('[data-role=play]')";
  const timelineKey = key => js(
    `${timeline}.dispatchEvent(new KeyboardEvent('keydown', {key:${JSON.stringify(key)}, bubbles:true}))`);
  const pictureFrame = () => js(`Number(${preview}.dataset.frame)`);
  const playhead = () => js(`Number(${timeline}.getAttribute('aria-valuenow'))`);
  await timelineKey('End');
  await waitFor(async () => (await pictureFrame()) === 15, 'the last frame did not park');

  const markerGate = pendingMarker = { release: Promise.withResolvers() };
  const seekGate = pendingSeek = { release: Promise.withResolvers() };
  await js('document.querySelector("[data-role=add-marker]").click()');
  await waitFor(() => markerGate.reply, 'marker commit did not reach the native reply');
  assert.equal(markerGate.reply.result.state.frame, 15, 'expected the marker state to predate the seek');
  const recent = `${marker}[data-marker-id=${markerGate.reply.result.state.selection.id}]`;
  await timelineKey('Home');
  await waitFor(() => seekGate.reply, 'the seek did not reach the native reply');
  assert.equal(await playhead(), 0, 'the playhead did not follow the pending seek');
  markerGate.release.resolve();
  await waitFor(() => js(`!!document.querySelector('${recent}')`), 'the marker reply did not update the timeline');
  assert.equal(await playhead(), 0, 'the marker reply rewound the newer playhead');
  seekGate.release.resolve();
  await waitFor(async () => (await pictureFrame()) === 0, 'the requested frame did not display');
  assert.equal(await playhead(), 0, 'the playhead and accepted picture disagreed after the seek');

  const playbackGate = pendingPlayback = { release: Promise.withResolvers() };
  const playing = () => js(`${play}.dataset.playing === 'true'`);
  const recentVisible = () => js(`!!document.querySelector('${recent}')`);
  await js(`${play}.click()`);
  await waitFor(() => playbackGate.reply, 'playback did not produce a native picture');
  assert.equal(await playing(), true, 'playback did not stay active with a picture in flight');
  await timelineKey('Delete');
  await waitFor(async () => !(await recentVisible()), 'Delete did not remove the selected marker');
  assert.equal(await playing(), true, 'deleting the marker paused playback');
  await history('undo');
  await waitFor(recentVisible, 'undo did not restore the deleted marker');
  assert.equal(await playing(), true, 'undoing the marker deletion paused playback');
  await history('redo');
  await waitFor(async () => !(await recentVisible()), 'redo did not remove the marker again');
  assert.equal(await playing(), true, 'redoing the marker deletion paused playback');
  const { frame: playbackFrame, generation: playbackGeneration } = playbackGate.reply.picture;
  playbackGate.release.resolve();
  await waitFor(() => presentations.some(([frame, generation]) => frame === playbackFrame &&
    generation === playbackGeneration), 'the in-flight playback picture was not acknowledged in its original generation');

  console.log('Created and edited point, range and nested markers. Marker commits preserve a newer seek and active playback.');
  app.exit(0);
}

app.once('browser-window-created', (_, win) => {
  interceptReplies(win.webContents);
  win.webContents.once('did-finish-load', () => run(win).catch(error => { console.error(error); app.exit(1); }));
});
require('../dist/main.cjs');
