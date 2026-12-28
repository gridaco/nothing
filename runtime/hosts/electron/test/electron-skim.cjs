// Run with pnpm exec electron hosts/electron/test/electron-skim.cjs.
const { app, screen } = require('electron');
const assert = require('node:assert/strict');
const { execFileSync } = require('node:child_process');
const { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } = require('node:fs');
const { tmpdir } = require('node:os');
const { join } = require('node:path');
const { setTimeout: delay } = require('node:timers/promises');

const temp = mkdtempSync(join(tmpdir(), 'nothing-skim-electron-'));
const root = join(temp, 'project');
mkdirSync(root);
const density = Number(process.env.NOTHING_TEST_DENSITY || 1);
writeFileSync(join(root, 'composition.timeline'), [
  'composition fps 24/1 size 1920x1080',
  '[0,24) V1 red.nothing',
  '[0,72) A1 tone.wav',
  '[24,72) V1 white.nothing',
  '',
].join('\n'));
writeFileSync(join(root, 'red.nothing'), '<scene background="#FF0000FF"/>');
writeFileSync(join(root, 'white.nothing'), '<scene background="#FFFFFFFF"/>');
execFileSync('ffmpeg', ['-v', 'error', '-f', 'lavfi', '-i', 'sine=frequency=440:sample_rate=48000:duration=3',
  '-af', 'pan=stereo|c0=c0|c1=0.5*c0', '-c:a', 'pcm_s16le', join(root, 'tone.wav')]);
process.env.SDL_AUDIODRIVER ??= 'dummy';
app.setPath('userData', join(temp, 'profile'));
app.commandLine.appendSwitch('disable-backgrounding-occluded-windows');
app.commandLine.appendSwitch('disable-renderer-backgrounding');
app.once('quit', () => rmSync(temp, { recursive: true, force: true }));
process.argv.splice(2, process.argv.length, root);

const timeout = setTimeout(() => {
  console.error('Electron timeline hover timed out');
  app.exit(1);
}, 45_000);

const auditions = [];
let holdPicture;
let holdLoopPlayback;
function observeViewer(contents) {
  const register = contents.ipc.handle.bind(contents.ipc);
  contents.ipc.handle = (channel, handler) => {
    if (channel === 'nothing.viewer.audition') return register(channel, async (event, cue) => {
      const result = await handler(event, cue);
      auditions.push(cue);
      return result;
    });
    if (channel === 'nothing.viewer.setLoopPlayback') return register(channel, async (event, ...args) => {
      const gate = holdLoopPlayback;
      const result = await handler(event, ...args);
      if (gate) {
        gate.reached = true;
        await gate.promise;
      }
      return result;
    });
    if (channel !== 'nothing.viewer.seek') return register(channel, handler);
    register(channel, async (event, ...args) => {
      const gate = holdPicture?.frame === args[0] ? holdPicture : undefined;
      const picture = await handler(event, ...args);
      if (gate) {
        gate.reached = true;
        await gate.promise;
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
  wc.sendInputEvent({ type: 'mouseMove', x: 20, y: 20 });
  const js = expression => wc.executeJavaScript(expression);
  const preview = "document.querySelector('[data-role=preview]')";
  const timeline = "document.querySelector('[data-role=timeline]')";
  const leadingSpace = 8;
  const frameX = `((width, frame) => ${leadingSpace} + (width - ${leadingSpace}) * frame / 72)`;
  const zoom = "document.querySelector('[data-role=zoom]')";
  const play = "document.querySelector('[data-role=play]')";
  const timelineProperties = "document.querySelector('[data-role=timeline-properties-toggle]')";
  const timelineTrack = "document.querySelector('[data-role=timeline-tracks] [data-role=timeline-row][data-kind=lane]')";
  const fit = "document.querySelector('[data-timeline-action=fit]')";
  const loopPlayback = 'document.getElementById("loop-playback")';
  const loopReady = `${loopPlayback}?.matches('input[type=checkbox]:enabled:not([aria-disabled=true])')`;
  const meter = "document.querySelector('[data-role=master-meter]')";
  const meterValues = `[...(${meter}.querySelectorAll('[data-role=meter-peak]'))].map(label => label.textContent)`;
  const meterSilent = `${meterValues}.every(value => value === '−∞')`;
  // FFmpeg's sine has an amplitude of 1/8. The right channel applies a further 6 dB cut.
  const meterTone = `(${meterValues}.join(',') === '-18,-24')`;
  const fitted = `(() => {
    const canvas = ${preview}, box = canvas.getBoundingClientRect();
    return canvas.width < 1920 && canvas.height < 1080 &&
      Math.abs(canvas.width - box.width * devicePixelRatio) <= 1 &&
      Math.abs(canvas.height - box.height * devicePixelRatio) <= 1;
  })()`;
  async function waitFor(condition, message) {
    const check = typeof condition === 'function' ? condition : () => js(condition);
    const deadline = Date.now() + 12000;
    do {
      if (await check()) return;
      await delay(30);
    } while (Date.now() < deadline);
    const state = await js(`({
      frame: ${preview}?.dataset.frame,
      playhead: ${timeline}?.getAttribute('aria-valuenow'),
      skimmer: document.querySelector('[data-role=skimmer]')?.hidden === false,
      focused: document.hasFocus(),
      status: document.querySelector('#viewer-notifications')?.textContent,
    })`);
    throw Error(message + ' ' + JSON.stringify(state));
  }
  async function setTimelinePropertiesOpen(open) {
    await js(`${timelineProperties}.click()`);
    await waitFor(`${timelineProperties}.getAttribute('aria-expanded') === '${open}'`,
      `Timeline properties did not ${open ? 'open' : 'close'}`);
  }
  async function fitTimeline() {
    await setTimelinePropertiesOpen(true);
    await waitFor(`!!${fit}`, 'The host Fit control did not mount');
    await js(`${fit}.click()`);
    await setTimelinePropertiesOpen(false);
  }
  await waitFor(`${preview}?.dataset.frame === '0'`, 'The parked picture did not arrive');
  assert.equal(await js(`${meter}.hidden`), false);
  assert.equal(await js(`(() => {
    const [left, right] = [...${meter}.querySelectorAll('[role=meter]')].map(track => track.getBoundingClientRect());
    return left.width > 0 && right.width > 0 && left.right < right.left;
  })()`), true);
  assert.equal(await js("document.querySelector('[data-role=audio-skimming]') === null"), true);
  assert.equal(await js('devicePixelRatio'), density);
  assert.equal(await js(fitted), true, 'The first picture did not use device-pixel fitted sampling ' +
    JSON.stringify(await js(`(() => {
      const c = ${preview}, box = c.getBoundingClientRect();
      return { raster: [c.width, c.height], css: [box.width, box.height], generation: c.dataset.pictureTargetGeneration };
    })()`)));
  const revision = await js(`${preview}.dataset.revision`);
  const pixel = `[...${preview}.getContext('2d').getImageData(${preview}.width >> 1, ${preview}.height >> 1, 1, 1).data]`;
  assert.deepEqual(await js(pixel), [255,0,0,255]);
  const firstGeneration = await js(`+${preview}.dataset.pictureTargetGeneration`);
  const [width, height] = win.getContentSize();
  win.setContentSize(width - 103, height - 91);
  await waitFor(`+${preview}.dataset.pictureTargetGeneration > ${firstGeneration} && ${fitted}`,
    'Resizing did not replace the parked raster');
  assert.equal(await js(`${preview}.dataset.frame`), '0');
  assert.equal(await js(`${timeline}.getAttribute('aria-valuenow')`), '0');
  await waitFor(`${timeline}.dataset.thumbnailsReady === 'true'`, 'Timeline thumbnails did not settle');
  const ruler = await js(`(async () => {
    const canvas = ${timeline};
    const ctx = canvas.getContext('2d');
    const { width, height, top } = canvas.getBoundingClientRect();
    const row = ${timelineTrack}.getBoundingClientRect();
    const rulerHeight = row.top - top;
    const afterPaint = () => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
    const zoom = key => canvas.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true }));
    const pan = deltaX => canvas.dispatchEvent(new WheelEvent('wheel', { deltaX, bubbles: true, cancelable: true }));
    const zero = Math.round(${leadingSpace} * canvas.width / width);
    const background = ctx.getImageData(zero + Math.ceil(devicePixelRatio), 0, 1, 1).data;
    const scanline = distance => ctx.getImageData(0, Math.floor((rulerHeight - distance) * canvas.height / height),
      canvas.width, 1).data;
    const lastInk = scanline(1.5);
    const tenPixelInk = scanline(9.5);
    const aboveMajor = scanline(10.5);
    const fivePixelInk = scanline(4.5);
    const aboveMinor = scanline(5.5);
    const pixel = (pixels, x) => pixels.subarray(4 * x, 4 * x + 4);
    const matches = (a, b) => a.every((value, i) => Math.abs(value - b[i]) <= 1);
    const major = pixel(lastInk, zero);
    const minor = major.map((value, i) => (value + background[i]) / 2);
    const hasMajor = !matches(major, background) &&
      matches(pixel(tenPixelInk, zero), major) && matches(pixel(aboveMajor, zero), background);
    let hasMinor = false;
    for (let x = 1; x < canvas.width && !hasMinor; x++) {
      hasMinor = matches(pixel(lastInk, x), minor) && matches(pixel(fivePixelInk, x), minor) &&
        matches(pixel(aboveMinor, x), background);
    }
    const hasInk = (left, right) => {
      const scale = canvas.width / width;
      const x = Math.ceil(left * scale);
      const count = Math.floor(right * scale) - x;
      const { data } = ctx.getImageData(x, 0, count, Math.floor(rulerHeight * canvas.height / height));
      return data.some((value, i) => value !== background[i % 4]);
    };

    zoom('='); // Fit 36 of the project's 72 frames, starting at zero.
    const pixelsPerFrame = (width - ${leadingSpace}) / 36;
    const rightPan = 12 * pixelsPerFrame + 16; // Place 0:02 sixteen pixels from the right edge.
    const leftPan = ${leadingSpace} + 24 * pixelsPerFrame + 8; // Move the 0:01 tick eight pixels past the left edge.
    pan(rightPan);
    await afterPaint();
    const right = { label: hasInk(width - 10, width - 5), margin: hasInk(width - 3, width) };
    pan(leftPan - rightPan);
    await afterPaint();
    const left = { label: hasInk(5, 16), margin: hasInk(0, 3) };
    return { rulerHeight, trackHeight: row.height, hasMajor, hasMinor, left, right };
  })()`);
  assert.equal(ruler.rulerHeight, 26);
  assert.equal(ruler.trackHeight, 56);
  assert.equal(ruler.hasMajor, true, 'The ruler should paint 10 CSS pixel major ticks');
  assert.equal(ruler.hasMinor, true, 'The ruler should paint fainter 5 CSS pixel subticks');
  assert.deepEqual({ left: ruler.left, right: ruler.right }, {
    left: { label: true, margin: false }, right: { label: true, margin: false },
  }, 'Ruler labels should scroll through the viewport with a clear margin at both edges');
  await fitTimeline();
  const skimmerColor = `getComputedStyle(document.querySelector('[data-role=skimmer]')).backgroundColor`;
  const snapColor = 'rgb(217, 158, 0)';
  const playhead = `document.querySelector('[data-role=playhead]')`;
  const playheadColors = `[
    getComputedStyle(${playhead}.parentElement).backgroundColor,
    getComputedStyle(${playhead}, '::after').backgroundColor,
  ]`;
  const parkedColors = await js(playheadColors);
  await js(`(() => {
    const box = ${timeline}.getBoundingClientRect();
    ${timeline}.dispatchEvent(new PointerEvent('pointermove', {
      bubbles: true, pointerType: 'mouse', clientX: box.left + 3, clientY: box.top + 18,
    }));
  })()`);
  assert.equal(await js(skimmerColor), snapColor);
  assert.deepEqual(await js(playheadColors), [snapColor, snapColor]);
  await js(`(() => {
    const box = ${timeline}.getBoundingClientRect();
    ${timeline}.dispatchEvent(new PointerEvent('pointermove', {
      bubbles: true, pointerType: 'mouse', clientX: box.left + ${frameX}(box.width, 43.2), clientY: box.top + 18,
    }));
  })()`);
  await waitFor(`Number(${preview}.dataset.frame) >= 24`, 'Timeline hover did not present the second shot');
  assert.deepEqual(await js(pixel), [255,255,255,255]);
  assert.equal(await js(`${timeline}.getAttribute('aria-valuenow')`), '0');
  assert.equal(await js(`${preview}.dataset.revision`), revision);
  assert.equal(await js(skimmerColor), 'rgb(255, 0, 0)');
  assert.deepEqual(await js(playheadColors), parkedColors);
  const cutColors = await js(`(() => {
    const box = ${timeline}.getBoundingClientRect();
    const skim = distance => {
      ${timeline}.dispatchEvent(new PointerEvent('pointermove', {
        bubbles: true, pointerType: 'mouse', clientX: box.left + ${frameX}(box.width, 24) - distance, clientY: box.top + 18,
      }));
      return ${skimmerColor};
    };
    return { outside: skim(17), inside: skim(15) };
  })()`);
  await waitFor(`${preview}.dataset.frame === '24'`, 'The skimmer did not snap to the cut');
  assert.deepEqual(cutColors, { outside: 'rgb(255, 0, 0)', inside: snapColor },
    'The skimmer should snap within 16 CSS pixels at every display density');
  assert.deepEqual(await js(playheadColors), parkedColors);
  assert.equal(await js(`${timeline}.getAttribute('aria-valuenow')`), '0');
  const skimmer = "document.querySelector('[data-role=skimmer]')";
  await js(`(() => {
    ${timelineProperties}.focus({ preventScroll: true });
    const canvas = ${timeline}, box = canvas.getBoundingClientRect();
    canvas.dispatchEvent(new PointerEvent('pointermove', {
      bubbles: true, pointerType: 'mouse', clientX: box.left + ${frameX}(box.width, 24) - Math.min(15, (box.width - ${leadingSpace}) / 144),
      clientY: box.top + 18,
    }));
  })()`);
  assert.equal(await js(`document.activeElement === ${timelineProperties}`), true);
  const snappedPosition = await js(`${skimmer}.style.transform`);
  const modifierKey = process.platform === 'darwin' ? 'Meta' : 'Control';
  const modifierCode = modifierKey + 'Left';
  const modifierMask = modifierKey === 'Meta' ? 4 : 2;
  const holdSnapModifier = held => wc.debugger.sendCommand('Input.dispatchKeyEvent', {
    type: held ? 'rawKeyDown' : 'keyUp', key: modifierKey, code: modifierCode, modifiers: held ? modifierMask : 0,
  });
  await holdSnapModifier(true);
  await waitFor(`${preview}.dataset.frame === '23'`, 'Holding the modifier did not unsnap the stationary skim');
  assert.equal(await js(`${skimmer}.hasAttribute('data-snapped')`), false);
  assert.notEqual(await js(`${skimmer}.style.transform`), snappedPosition);
  assert.equal(await js(`${timeline}.getAttribute('aria-valuenow')`), '0');
  await holdSnapModifier(false);
  await waitFor(`${preview}.dataset.frame === '24'`, 'Releasing the modifier did not restore the stationary snap');
  assert.equal(await js(`${skimmer}.hasAttribute('data-snapped')`), true);
  assert.equal(await js(`${skimmer}.style.transform`), snappedPosition);
  assert.equal(await js(`${timeline}.getAttribute('aria-valuenow')`), '0');
  const hovered = await js(`({ ...${preview}.dataset })`);
  win.setContentSize(width, height);
  await waitFor(`+${preview}.dataset.pictureTargetGeneration > ${hovered.pictureTargetGeneration} &&
    ${preview}.dataset.frame === '${hovered.frame}' && ${fitted}`, 'Resizing did not preserve the skimmed frame');
  await js(`${timeline}.dispatchEvent(new PointerEvent('pointerleave', { bubbles: true }))`);
  await waitFor(`${preview}.dataset.frame === '0'`, 'Leaving the timeline did not restore frame 0');
  assert.deepEqual(await js(pixel), [255,0,0,255]);
  await waitFor(meterSilent, 'The previous skim peaks did not decay to silence');

  const grab = await js(`(() => {
    const { left, top } = ${playhead}.getBoundingClientRect();
    return { x: left + 7, y: top + 5 };
  })()`);
  const nearCut = await js(`(() => {
    const box = ${timeline}.getBoundingClientRect();
    return box.left + ${frameX}(box.width, 23.5);
  })()`);
  const playheadSnapped = `${playhead}.parentElement.hasAttribute('data-snapped')`;
  const toInputPixel = value => Math.round(value * wc.getZoomFactor());
  wc.sendInputEvent({
    type: 'mouseDown', x: toInputPixel(grab.x), y: toInputPixel(grab.y), button: 'left', clickCount: 1,
  });
  wc.sendInputEvent({
    type: 'mouseMove', x: toInputPixel(nearCut), y: toInputPixel(grab.y), modifiers: ['leftButtonDown'],
  });
  await waitFor(`${playheadSnapped} && ${preview}.dataset.frame === '24'`, 'The grabbed playhead did not snap to the cut');
  await holdSnapModifier(true);
  await waitFor(`!${playheadSnapped} && ${preview}.dataset.frame === '23'`, 'The modifier did not unsnap the stationary playhead drag');
  await holdSnapModifier(false);
  await waitFor(`${playheadSnapped} && ${preview}.dataset.frame === '24'`, 'Releasing the modifier did not restore the drag snap');
  await holdSnapModifier(true);
  wc.sendInputEvent({
    type: 'mouseUp', x: toInputPixel(nearCut), y: toInputPixel(grab.y), button: 'left',
    modifiers: [modifierKey === 'Meta' ? 'meta' : 'control'], clickCount: 1,
  });
  await holdSnapModifier(false);
  await waitFor(`!${playheadSnapped} && ${timeline}.getAttribute('aria-valuenow') === '23' && ${preview}.dataset.frame === '23'`,
    'The playhead did not land at the free frame when released with the modifier held');
  await js(`${timeline}.dispatchEvent(new KeyboardEvent('keydown', {key: 'Home', bubbles: true, cancelable: true}))`);
  await waitFor(`${preview}.dataset.frame === '0'`, 'The playhead did not return to frame 0');

  const clickPoint = await js(`(() => {
    const box = ${timeline}.getBoundingClientRect();
    return [box.left + ${frameX}(box.width, 36.75), box.top + 10];
  })()`);
  for (const type of ['mouseDown', 'mouseUp']) wc.sendInputEvent({
    type, button: 'left', clickCount: 1, x: toInputPixel(clickPoint[0]), y: toInputPixel(clickPoint[1]),
  });
  await waitFor(`${timeline}.getAttribute('aria-valuenow') === '37' && ${preview}.dataset.frame === '37'`,
    'A click in the back half of frame 36 did not settle on frame 37');
  await js(`${timeline}.dispatchEvent(new KeyboardEvent('keydown', {key: 'Home', bubbles: true}))`);
  await waitFor(`${preview}.dataset.frame === '0'`, 'The playhead did not return to frame 0 after the click');

  async function hoverFrame(frame, y = 18) {
    await js(`(() => {
      const canvas = ${timeline}, box = canvas.getBoundingClientRect();
      canvas.dispatchEvent(new PointerEvent('pointermove', {
        bubbles: true, pointerType: 'mouse', clientX: box.left + ${frameX}(box.width, ${frame} + .5),
        clientY: box.top + ${y},
      }));
    })()`);
  }
  const gate = holdPicture = { ...Promise.withResolvers(), frame: 36, reached: false };
  try {
    await hoverFrame(36);
    await waitFor(() => gate.reached && auditions.at(-1)?.frame === 36, 'Default timeline hover did not audition with a held picture');
    await waitFor(meterTone, 'The skim did not meter both channels at their pre-monitor levels with a picture held');
    await waitFor(`${meterTone} &&
      Number(${meter}.querySelector('[role=meter]').getAttribute('aria-valuenow')) <= -22`,
      'The held skim peak did not outlast the live bar');
    await hoverFrame(48);
    await waitFor(() => auditions.at(-1)?.frame === 48, 'Audio did not follow the pointer past the held picture');
    const cue = auditions.at(-1);
    assert.equal(cue.revision, Number(revision));
    assert.equal(await js(`${timeline}.getAttribute('aria-valuenow')`), '0');
    await js(`${timeline}.dispatchEvent(new PointerEvent('pointerleave', { bubbles: true }))`);
    await waitFor(() => auditions.at(-1)?.frame === null && auditions.at(-1).sequence > cue.sequence,
      'Leaving hover did not cancel the audio cue');
  } finally {
    holdPicture = undefined;
    gate.resolve();
  }
  await hoverFrame(36);
  await waitFor(() => auditions.at(-1)?.frame === 36, 'Audio did not resume on re-entering the timeline');
  await waitFor(`${preview}.dataset.frame === '36'`, 'The picture did not resume on re-entering the timeline');
  await js("window.dispatchEvent(new Event('blur'))");
  await waitFor(() => auditions.at(-1)?.frame === null, 'Losing window focus did not cancel the audio cue');
  await waitFor(`${preview}.dataset.frame === '0'`, 'Losing window focus did not restore frame 0');

  // At 2x on a 1x display the narrow plot can be only 216 CSS pixels.
  // Keep each frame above the 84px detail threshold at either density.
  const detailFrames = 2;
  const detailZoom = `(direction => {
    const canvas = ${timeline}, box = canvas.getBoundingClientRect();
    canvas.dispatchEvent(new WheelEvent('wheel', {
      bubbles: true, cancelable: true, ctrlKey: true, deltaY: direction * 160 * Math.log(72 / ${detailFrames}),
      clientX: box.left + ${frameX}(box.width, 30.5), clientY: box.top + 18,
    }));
  })`;
  await js(`${detailZoom}(-1)`);
  const detailedSkim = await js(`(() => {
    const canvas = ${timeline}, box = canvas.getBoundingClientRect();
    const line = document.querySelector('[data-role=skimmer]');
    const tint = document.querySelector('[data-role=skim-frame]');
    const move = offset => {
      canvas.dispatchEvent(new PointerEvent('pointermove', {
        bubbles: true, pointerType: 'mouse', clientX: box.left + ${frameX}(box.width, 30.5) + offset, clientY: box.top + 18,
      }));
      const band = tint.getBoundingClientRect();
      return { x: line.getBoundingClientRect().left, bandX: band.left, bandWidth: band.width, hidden: tint.hidden };
    };
    return { left: move(-8), right: move(8), frameWidth: (box.width - ${leadingSpace}) / ${detailFrames} };
  })()`);
  await waitFor(`${preview}.dataset.frame === '30'`, 'Close skim did not preview the frame under the cursor');
  const { left, right, frameWidth } = detailedSkim;
  assert.equal(right.x - left.x, 16, 'The skimmer must follow the pointer within a frame');
  assert.equal(left.bandX, right.bandX, 'The frame tint must stay on the same frame');
  assert.equal(right.hidden, false);
  assert.ok(Math.abs(right.bandWidth - frameWidth) < 1, 'The tint must fill one frame');
  await js(`${detailZoom}(1)`);
  assert.equal(await js(`document.querySelector('[data-role=skim-frame]').hidden`), true);
  await js(`${timeline}.dispatchEvent(new PointerEvent('pointerleave', { bubbles: true }))`);
  await waitFor(`${preview}.dataset.frame === '0'`, 'Leaving the detailed skim did not restore frame 0');

  await fitTimeline();
  const deadEnd = await js(`(async () => {
    const canvas = ${timeline};
    const box = canvas.getBoundingClientRect();
    const pan = deltaX => canvas.dispatchEvent(new WheelEvent('wheel', { bubbles: true, cancelable: true, deltaX }));
    const afterPaint = () => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
    pan(box.width / 4);
    await afterPaint();
    const skimmer = document.querySelector('[data-role=skimmer]');
    const skimAt = fraction => {
      canvas.dispatchEvent(new PointerEvent('pointermove', {
        bubbles: true, pointerType: 'mouse', clientX: box.left + box.width * fraction, clientY: box.top + 18,
      }));
      return skimmer.getBoundingClientRect().left;
    };
    const brightness = fraction => [...canvas.getContext('2d').getImageData(
      Math.floor(canvas.width * fraction), canvas.height - 2, 1, 1).data].slice(0, 3).reduce((sum, value) => sum + value, 0);
    const sample = {
      first: skimAt(.87), second: skimAt(.95), expected: box.left + box.width * .75,
      hidden: skimmer.hidden, inside: brightness(.7), outside: brightness(.9),
    };
    pan(box.width * 2);
    await afterPaint();
    return { ...sample, limit: skimAt(.8), expectedLimit: box.left + box.width * .5 };
  })()`);
  await waitFor(`${preview}.dataset.frame === '71'`, 'The empty tail did not preview the last frame');
  assert.equal(deadEnd.hidden, false);
  assert.equal(deadEnd.first, deadEnd.second, 'The skimmer must stay at the end across the empty tail');
  assert.ok(Math.abs(deadEnd.first - deadEnd.expected) < 1, 'The skimmer must sit on the end boundary');
  assert.ok(Math.abs(deadEnd.outside - deadEnd.inside * .9) <= 2, 'The empty tail should use the shared 10% tint');
  assert.ok(Math.abs(deadEnd.limit - deadEnd.expectedLimit) < 1, 'Overscroll should stop at half the visible time span');
  await fitTimeline();
  await js(`${timeline}.dispatchEvent(new PointerEvent('pointerleave', { bubbles: true }))`);
  await waitFor(`${preview}.dataset.frame === '0'`, 'Leaving the empty tail did not restore frame 0');

  async function selectZoom(value) {
    await waitFor(`!!${zoom}`, 'The zoom menu did not mount');
    await js(`(() => {
      const input = ${zoom};
      input.value = ${JSON.stringify(value)};
      input.dispatchEvent(new Event('change', { bubbles: true }));
    })()`);
  }
  await selectZoom('1');
  await waitFor(`${preview}.width === 1920 && ${preview}.height === 1080`, 'True size did not restore the native raster');
  const nativeGeneration = await js(`+${preview}.dataset.pictureTargetGeneration`);
  await selectZoom('2');
  await waitFor(`${zoom}.value === '2'`, 'The preview did not magnify');
  assert.equal(await js(`+${preview}.dataset.pictureTargetGeneration`), nativeGeneration);
  assert.equal(await js(`${preview}.width`), 1920);
  await selectZoom('fit');
  await waitFor(fitted, 'Fit did not restore the pane-sized raster');
  await waitFor(meterSilent, 'The skim peak still remained before playback');
  await setTimelinePropertiesOpen(true);
  await waitFor(loopReady, 'Loop Playback was unavailable');
  assert.equal(await js(`${loopPlayback}.checked`), false);
  assert.equal(await js(`${loopPlayback}.getAttribute('aria-label') ?? ${loopPlayback}.labels[0]?.textContent.trim()`),
    'Loop Playback');
  await setTimelinePropertiesOpen(false);
  await js(`${play}.click()`);
  await waitFor(`${play}.dataset.playing === 'true' && +${preview}.dataset.frame >= 2`, 'Playback did not start');
  await waitFor(meterTone, 'Playback did not meter both channels at their pre-monitor levels');
  assert.deepEqual(await js(playheadColors), ['rgb(255, 0, 0)', 'rgb(255, 0, 0)']);
  await setTimelinePropertiesOpen(true);
  await waitFor(loopReady, 'Loop Playback was disabled during playback');
  const loopGate = holdLoopPlayback = { ...Promise.withResolvers(), reached: false };
  try {
    await js(`${loopPlayback}.focus()`);
    assert.equal(await js(`document.activeElement === ${loopPlayback}`), true);
    const space = { key: ' ', code: 'Space', windowsVirtualKeyCode: 32, nativeVirtualKeyCode: 49 };
    await wc.debugger.sendCommand('Input.dispatchKeyEvent', { ...space, type: 'keyDown', text: ' ', unmodifiedText: ' ' });
    await wc.debugger.sendCommand('Input.dispatchKeyEvent', { ...space, type: 'keyUp' });
    await waitFor(() => loopGate.reached, 'Space did not activate Loop Playback');
    assert.equal(await js(`document.activeElement === ${loopPlayback}`), true, 'Loop Playback lost focus while awaiting acknowledgement');
    assert.equal(await js(`${loopPlayback}.getAttribute('aria-disabled')`), 'true');
    assert.equal(await js(`${play}.dataset.playing`), 'true', 'Space paused the transport instead of toggling Loop Playback');
  } finally {
    holdLoopPlayback = undefined;
    loopGate.resolve();
  }
  await waitFor(loopReady, 'Loop Playback did not settle');
  assert.equal(await js(`document.activeElement === ${loopPlayback}`), true, 'Loop Playback lost focus after acknowledgement');
  assert.equal(await js(`${loopPlayback}.checked`), true);
  await setTimelinePropertiesOpen(false);
  const playingGeneration = await js(`+${preview}.dataset.pictureTargetGeneration`);
  win.setContentSize(width - 103, height - 91);
  await waitFor(`${play}.dataset.playing === 'true' && +${preview}.dataset.pictureTargetGeneration > ${playingGeneration} && ${fitted}`,
    'Playback did not continue through a fitted target change');
  const playbackPlot = await js(`${timeline}.getBoundingClientRect().toJSON()`);
  const jumpPoint = {
    x: Math.round(playbackPlot.left + leadingSpace + (playbackPlot.width - leadingSpace) * 48.5 / 72),
    y: Math.round(playbackPlot.top + 10),
  };
  wc.sendInputEvent({ type: 'mouseDown', ...jumpPoint, button: 'left', clickCount: 1 });
  wc.sendInputEvent({ type: 'mouseUp', ...jumpPoint, button: 'left', clickCount: 1 });
  await waitFor(`${play}.dataset.playing === 'true' && +${preview}.dataset.frame > 48`,
    'Clicking the ruler did not jump and continue playing');
  await js(`(() => {
    const canvas = ${preview}, button = ${play};
    const observation = { frames: [], playbackChanged: false };
    // Previous values capture even the pictures that arrive between polls.
    observation.observer = new MutationObserver(records => {
      for (const record of records) {
        if (record.target === canvas) observation.frames.push(Number(record.oldValue));
        else observation.playbackChanged = true;
      }
    });
    observation.observer.observe(canvas, { attributeFilter: ['data-frame'], attributeOldValue: true });
    observation.observer.observe(button, { attributeFilter: ['data-playing'] });
    window.loopObservation = observation;
  })()`);
  await waitFor(`window.loopObservation.frames.some((frame, i, frames) => frame === 71 && frames[i + 1] === 0)`,
    'Playback did not wrap from the last frame to frame zero');
  assert.equal(await js('window.loopObservation.playbackChanged'), false, 'Playback state changed during the wrap');
  await js('window.loopObservation.observer.disconnect(); delete window.loopObservation;');
  await setTimelinePropertiesOpen(true);
  await waitFor(`${loopReady} && ${loopPlayback}.checked`, 'The control lost its checked state after the wrap');
  await js(`${loopPlayback}.click()`);
  await waitFor(`${loopReady} && !${loopPlayback}.checked`, 'Disabling Loop Playback did not update the control');
  await setTimelinePropertiesOpen(false);
  await js(`${play}.click()`);
  await waitFor(`${play}.dataset.playing === 'false'`, 'Playback did not pause');
  assert.deepEqual(await js(playheadColors), parkedColors);

  const timecode = "document.querySelector('[data-role=timecode]')";
  const enterTimecode = value => js(`(() => {
    const input = ${timecode};
    input.focus();
    input.value = ${JSON.stringify(value)};
    input.dispatchEvent(new KeyboardEvent('keydown', {key: 'Enter', bubbles: true, cancelable: true}));
  })()`);
  await enterTimecode('0:02.917');
  await waitFor(`${preview}.dataset.frame === '70'`, 'Could not seek to the penultimate frame');
  await js(`${play}.click()`);
  await waitFor(`${play}.dataset.playing === 'false' && ${timecode}.value === '0:03.000' &&
    ${preview}.dataset.frame === '71' && ${timeline}.getAttribute('aria-valuenow') === '71'`,
    'Natural completion did not show the duration and hold the final picture');

  const units = "document.querySelector('[data-role=timeline-timer-units]')";
  const duration = "document.querySelector('[data-role=timeline-duration]')";
  const setUnits = unit => js(`(() => {
    window.rulerLabels.length = 0;
    const select = ${units};
    select.value = ${JSON.stringify(unit)};
    select.dispatchEvent(new Event('change', { bubbles: true }));
  })()`);
  const endPosition = await js(`${playhead}.style.transform`);
  await js(`(() => {
    const canvas = ${timeline};
    const bodyTop = ${timelineTrack}.getBoundingClientRect().top - canvas.getBoundingClientRect().top;
    const ctx = canvas.getContext('2d');
    window.rulerLabels = [];
    ctx.fillText = function(label, x, y) {
      if (y < bodyTop) window.rulerLabels.push(label);
      return CanvasRenderingContext2D.prototype.fillText.call(this, label, x, y);
    };
  })()`);
  await setTimelinePropertiesOpen(true);
  await setUnits('frames');
  await waitFor(`${timecode}.value === '72' && ${duration}.value === '72 frames' &&
    window.rulerLabels.includes('0') && window.rulerLabels.some(label => Number(label) > 0)`,
    'Frames did not update the completed timecode, duration, and ruler together');
  assert.deepEqual(await js(`[${playhead}.style.transform, ${preview}.dataset.frame,
    ${timeline}.getAttribute('aria-valuenow'), ${timeline}.getAttribute('aria-valuetext')]`),
    [endPosition, '71', '71', 'End of film, Frame 72']);
  await setTimelinePropertiesOpen(false);
  await js(`${timeline}.dispatchEvent(new KeyboardEvent('keydown', {key: 'ArrowLeft', bubbles: true, cancelable: true}))`);
  await waitFor(`${timecode}.value === '71' && ${preview}.dataset.frame === '71'`,
    'Left from the completed position did not return to the start of the last frame');
  await enterTimecode('70');
  await waitFor(`${timecode}.value === '70' && ${preview}.dataset.frame === '70'`, 'Could not seek by frame number');
  await setTimelinePropertiesOpen(true);
  await setUnits('milliseconds');
  await waitFor(`${timecode}.value === '0:02.917' && ${duration}.value === '0:03.000' &&
    window.rulerLabels.some(label => label.includes(':'))`, 'Milliseconds did not restore the elapsed timer and ruler');
  assert.equal(await js(`${preview}.dataset.frame`), '70');
  await js(`delete ${timeline}.getContext('2d').fillText; delete window.rulerLabels;`);
  await setTimelinePropertiesOpen(false);

  const cursor = await js(`${timeline}.getAttribute('aria-valuenow')`);
  writeFileSync(join(root, 'red.nothing'), '<scene background="#00FF00FF"/>');
  await waitFor(`+${preview}.dataset.revision > ${revision} && ${fitted}`, 'The reloaded picture did not retain fitted sampling');
  assert.equal(await js(`${timeline}.getAttribute('aria-valuenow')`), cursor);

  await js(`${timeline}.focus()`);
  await hoverFrame(36, 45);
  await waitFor(`${preview}.dataset.frame === '36'`, 'The skimmer did not reach the marker position');
  for (const type of ['keyDown', 'keyUp']) wc.sendInputEvent({ type, keyCode: 'M' });
  await waitFor(() => /\[24,72\) V1 white\.nothing\n  marker \S+ at 12f\n/.test(readFileSync(join(root, 'composition.timeline'), 'utf8')),
    'M did not save a source-relative marker on the clip under the skimmer');
  assert.equal(await js(`${timeline}.getAttribute('aria-valuenow')`), '36');
  await js(`${timeline}.dispatchEvent(new KeyboardEvent('keydown', {key: 'Home', bubbles: true, cancelable: true}))`);
  await waitFor(`${timeline}.getAttribute('aria-valuenow') === '0' && ${preview}.dataset.frame === '0'`,
    'The playhead did not leave the new marker');
  await js(`(() => {
    const box = ${timeline}.getBoundingClientRect();
    ${timeline}.dispatchEvent(new PointerEvent('pointermove', {
      bubbles: true, pointerType: 'mouse', clientX: box.left + ${frameX}(box.width, 36) - 8, clientY: box.top + 18,
    }));
  })()`);
  await waitFor(`${preview}.dataset.frame === '36'`, 'The skimmer did not snap to the new marker');
  assert.equal(await js(skimmerColor), snapColor);
  assert.equal(await js(`${timeline}.getAttribute('aria-valuenow')`), '0');

  const addMarker = "document.querySelector('[data-role=canvas-tools] [data-role=add-marker]')";
  await hoverFrame(52);
  await waitFor(`${preview}.dataset.frame === '52' && ${addMarker}.matches(':enabled:not([hidden])')`,
    'The host marker action did not become available');
  await js(`${addMarker}.click()`);
  await waitFor(() => /^  marker \S+ at 28f$/m.test(readFileSync(join(root, 'composition.timeline'), 'utf8')),
    'The host Add Marker button did not save to the picture clip at the skimmed frame');
  await setTimelinePropertiesOpen(true);
  const finder = "document.querySelector('[data-role=timeline-find-marker]')";
  const details = "document.querySelector('[data-role=marker-details]')";
  await waitFor(`${finder}?.options.length === 3`, 'The host marker finder did not list both markers');
  await js(`(() => {
    const select = ${finder};
    select.selectedIndex = [...select.options].findIndex(option => option.text.includes('0:01.500'));
    select.dispatchEvent(new Event('change', { bubbles: true }));
  })()`);
  await waitFor(`${details}?.querySelector('[name=start]').value === '12'`, 'The finder did not open the source-relative marker form');
  assert.equal(await js(`${timeline}.getAttribute('aria-valuenow')`), '52');
  await js(`[...${details}.querySelectorAll('button')].find(button => button.textContent === 'Cancel').click()`);

  const index = join(root, 'composition.timeline');
  writeFileSync(index, readFileSync(index, 'utf8')
    .replace('[0,24) V1 red.nothing', 'marker ruler-note at 8f "Ruler note"\n[0,24) V1 red.nothing')
    // Leave room for a free skim between both 16px snap zones at 2x.
    .replace('[0,72) A1 tone.wav', '[0,48) A1 tone.wav')
    .replace('[24,72) V1 white.nothing', '[24,72) V1 white.nothing\n' +
      '  marker clip-note at 10f "Clip note"\n  marker clip-range range [16f,22f) "Clip range"'));
  const marker = id => `document.querySelector('[data-role=timeline-marker][data-marker-id=${id}]')`;
  await waitFor(`!!${marker('clip-note')} && !!${marker('clip-range')} && !!${marker('ruler-note')}`, 'The added marker notes did not reload');
  for (const [id, label] of [['clip-note', 'Clip note'], ['clip-range', 'Clip range']]) {
    assert.deepEqual(await js(`(() => {
      const marker = ${marker(id)};
      const row = ${timelineTrack}.getBoundingClientRect();
      const top = marker.getBoundingClientRect().top - row.top;
      return [Math.round(top), marker.textContent, marker.getAttribute('aria-label'), marker.title.startsWith(marker.getAttribute('aria-label'))];
    })()`), [1, '', label, true]);
  }
  assert.equal(await js(`${marker('ruler-note')}.textContent`), 'Ruler note');
  await js(`${timeline}.focus()`);
  await hoverFrame(60, 96);
  await waitFor(`${preview}.dataset.frame === '60'`, 'The skimmer did not reach the gap in Audio 1');
  for (const type of ['keyDown', 'keyUp']) wc.sendInputEvent({ type, keyCode: 'M' });
  await waitFor(() => /\[24,72\) V1 white\.nothing\n(?:  marker [^\n]*\n)*  marker \S+ at 36f\n/.test(readFileSync(index, 'utf8')),
    'M in the Audio 1 gap should save a source-relative marker on the picture clip');
}

app.once('browser-window-created', (_, win) => {
  observeViewer(win.webContents);
  const setDensity = () => {
    const display = screen.getDisplayMatching(win.getBounds());
    win.webContents.setZoomFactor(density / display.scaleFactor);
  };
  win.webContents.on('did-start-navigation', setDensity);
  win.webContents.once('dom-ready', setDensity);
  win.webContents.once('did-finish-load', () => verify(win).then(() => {
    clearTimeout(timeout);
    console.log(`Electron used fitted sampling at ${density}x for first open, resize, skim, playback and reload, with native sampling at true size and above`);
    console.log('Electron auditioned paused timeline hover independently of picture delivery');
    console.log('Electron inverted snap on modifier press and release during stationary skimming and playhead drags');
    console.log('Electron metered stereo playback and skimming with peak hold');
    console.log('Electron toggled Loop Playback from Timeline properties and wrapped without pausing');
    console.log('Electron showed the end timecode after playback and kept the last picture when stepping left');
    console.log('Electron switched the timer, duration, seek input, and ruler together');
    console.log('Electron added and reopened markers through host timeline controls');
    win.close();
  }, error => {
    console.error(error);
    app.exit(1);
  }));
});
require('../dist/main.cjs');
