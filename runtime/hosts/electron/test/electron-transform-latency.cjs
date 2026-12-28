// Run after just host-build with pnpm exec electron hosts/electron/test/electron-transform-latency.cjs.
// Real Electron pointer input paced independently of canvas submission.
const { app, screen } = require('electron');
const assert = require('node:assert/strict');
const { execFileSync } = require('node:child_process');
const { createHash } = require('node:crypto');
const { cpSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } = require('node:fs');
const { arch, cpus, release, tmpdir } = require('node:os');
const { basename, join, resolve } = require('node:path');
const { setTimeout: delay } = require('node:timers/promises');

const root = resolve(__dirname, '../../..');
const size = process.env.NOTHING_TRANSFORM_SIZE || '960x540';
const mode = process.env.NOTHING_TRANSFORM_MODE || 'resize';
assert.ok(['960x540', '1920x1080'].includes(size), 'NOTHING_TRANSFORM_SIZE must be 960x540 or 1920x1080');
assert.ok(['move', 'resize'].includes(mode), 'NOTHING_TRANSFORM_MODE must be move or resize');
const layer = mode === 'resize' ? 0 : 4;
const temp = mkdtempSync(join(tmpdir(), 'nothing-transform-latency-'));
const project = join(temp, 'signal-atlas');
cpSync(join(root, 'examples/signal-atlas'), project, {
  recursive: true, filter: source => basename(source) !== 'generated',
});
execFileSync('python3', [join(project, 'generate.py')], { timeout: 30_000 });
if (size !== '960x540') {
  // Placed composition indexes must agree with the parent picture profile.
  for (const name of readdirSync(project, { recursive: true })) {
    if (basename(name) !== 'composition.timeline') continue;
    const index = join(project, name);
    const original = readFileSync(index, 'utf8');
    assert.ok(original.startsWith('#timeline 0.9\ncomposition fps 24/1 size 960x540\n'));
    writeFileSync(index, original.replace('size 960x540', `size ${size}`));
  }
}
const frame = 42, pointerHz = 60, steps = 40;
const cli = process.env.NOTHING_BIN || join(root, 'target/debug/nothing');
process.argv = [process.argv[0], process.argv[1], project, `--frame=${frame}`, '--measure-transform-preview'];
app.setPath('userData', join(temp, 'profile'));
for (const flag of ['disable-backgrounding-occluded-windows', 'disable-renderer-backgrounding'])
  app.commandLine.appendSwitch(flag);
app.once('quit', () => rmSync(temp, { recursive: true, force: true }));
const timeout = setTimeout(() => { console.error('Electron transform replay timed out'); app.exit(1); }, 90_000);

const acknowledgements = new Map();
const failures = [];
const changedKinds = new Set();
const commits = [];
function recordTransformReplies(contents) {
  const register = contents.ipc.handle.bind(contents.ipc);
  contents.ipc.handle = (channel, handler) => {
    if (channel !== 'nothing.viewer.editor') return register(channel, handler);
    register(channel, async (event, request) => {
      const reply = await handler(event, request);
      if (request?.op === 'viewportInput' && reply?.error) failures.push(reply.error);
      if (request?.op === 'viewportInput' && request.phase === 'up' && reply.transition) {
        const { dirty, revision, unsaved } = reply.result.state;
        commits.push({ dirty, revision, unsaved });
      }
      const held = reply?.result?.state?.transform;
      if (request?.op === 'viewportInput' && request.phase === 'move' && held?.sequence > 0) {
        const key = `${held.gesture}/${held.sequence}`;
        if (!acknowledgements.has(key)) acknowledgements.set(key, request.point);
        changedKinds.add(held.kind);
      }
      return reply;
    });
  };
}

function distribution(timings) {
  const sorted = timings.toSorted((a, b) => a - b);
  const percentile = share => sorted[Math.ceil(sorted.length * share) - 1];
  return { p50: percentile(0.50), p95: percentile(0.95), p99: percentile(0.99) };
}

async function run(win) {
  win.setAlwaysOnTop(true, 'floating');
  win.webContents.setBackgroundThrottling(false);
  app.focus({ steal: true });
  win.show();
  win.focus();
  const web = win.webContents;
  const js = source => web.executeJavaScript(source);
  async function waitFor(expression, message) {
    for (let attempt = 0; attempt < 300; attempt++) {
      const value = await js(expression);
      if (value) return value;
      await delay(30);
    }
    throw new Error(message);
  }
  const preview = "document.querySelector('[data-role=preview]')";
  await waitFor(`+${preview}.dataset.frame === ${frame}`, 'The first picture did not arrive');
  await waitFor("document.querySelector('[data-role=timeline]').dataset.thumbnailsReady === 'true'", 'The filmstrips did not settle');
  const picture = await js(`(async () => {
    const canvas = ${preview}, box = canvas.getBoundingClientRect();
    const { size: [width, height] } = await window.nothingViewer.inspect();
    return { x: box.x, y: box.y, width, height, scale: box.width / width,
      raster: [canvas.width, canvas.height], revision: Number(canvas.dataset.revision) };
  })()`);
  assert.equal(`${picture.width}x${picture.height}`, size);
  const at = ([x, y]) => ({
    x: Math.round(picture.x + x * picture.scale),
    y: Math.round(picture.y + y * picture.scale),
  });
  const mouse = (type, point, held = false) => web.sendInputEvent({
    type, ...point, modifiers: held ? ['leftButtonDown'] : [],
    ...(type !== 'mouseMove' && { button: 'left', clickCount: 1 }),
  });
  // The masked survey plate has a real corner grip even at a 1080p fit.
  // The caption's narrow fit is still a useful repeat of the historic move.
  const pick = mode === 'resize' ? at([600, 300]) : await js(`(async () => {
    const canvas = ${preview};
    const ctx = canvas.getContext('2d');
    const { width, height } = canvas;
    const { x, y, width: shown } = canvas.getBoundingClientRect();
    const scale = ${picture.scale}, rasterScale = shown / width;
    const rasterScaleY = canvas.getBoundingClientRect().height / height;
    const rgba = ctx.getImageData(0, 0, width, height).data;
    for (let sy = Math.round(y + 399 * scale); sy < Math.round(y + 413 * scale); sy++) {
      for (let sx = Math.round(x + 90 * scale); sx < Math.round(x + 155 * scale); sx++) {
        const row = Math.floor((sy - y) / rasterScaleY);
        const column = Math.floor((sx - x) / rasterScale);
        const offset = (row * width + column) * 4;
        if (rgba[offset] !== 38 || rgba[offset + 1] !== 76 || rgba[offset + 2] !== 82) continue;
        const reply = await window.nothingViewer.editor({
          op: 'hitTest', frame: ${frame}, revision: ${picture.revision}, pixel: 1 / scale,
          point: [(sx - x) / scale, (sy - y) / scale]
        });
        if (reply.result?.hits?.[0]?.layers?.join('.') === '${layer}') return { x: sx, y: sy };
      }
    }
  })()`);
  assert.ok(pick, 'Could not find a pixel on the selected artwork');
  mouse('mouseMove', pick);
  await delay(80);
  mouse('mouseDown', pick);
  mouse('mouseUp', pick);
  const target = await waitFor(`window.nothingViewer.editor({op:'getState'}).then(reply => {
    const state = reply.result;
    return state?.selection?.layers?.join('.') === '${layer}' && state.hud?.compositionQuad;
  }, () => false)`, 'The artwork was not selected').catch(async error => {
    const state = await js(`window.nothingViewer.editor({op:'getState'}).then(reply => reply.result)`);
    throw new Error(`${error.message}: ${JSON.stringify({ pick, picture, state })}`);
  });
  const from = mode === 'resize' ? at(target[0]) : at([120, (target[0][1] + target[2][1]) / 2]);
  if (mode === 'resize') {
    from.x -= 2;
    from.y -= 2;
  }
  mouse('mouseMove', from);
  await delay(150);
  // Input dispatch and canvas submission share the renderer's monotonic clock.
  await js(`(() => {
    const canvas = ${preview}, pane = canvas.parentElement, box = canvas.getBoundingClientRect();
    const hud = document.querySelector('[data-role=preview-hud]');
    const start = performance.now(), time = () => performance.now() - start;
    const trace = window.transformTrace = {
      inputs: [], pictures: [], hudTiles: [], timings: [], visibility: [document.visibilityState]
    };
    const context = canvas.getContext('2d'), putImageData = context.putImageData.bind(context);
    const hudContext = hud.getContext('2d'), putHud = hudContext.putImageData.bind(hudContext);
    let submittedAt;
    let hudSubmittedAt;
    context.putImageData = (...args) => {
      putImageData(...args);
      submittedAt = time();
    };
    hudContext.putImageData = (...args) => {
      putHud(...args);
      hudSubmittedAt = time();
    };
    document.addEventListener('visibilitychange', () => trace.visibility.push(document.visibilityState));
    canvas.addEventListener('nothing.transformTiming', event => trace.timings.push(event.detail));
    for (const phase of ['pointerdown', 'pointermove', 'pointerup']) {
      pane.addEventListener(phase, event => {
        if (phase === 'pointermove' && !(event.buttons & 1)) return;
        trace.inputs.push({ phase, ms: time(),
          point: [(event.clientX - box.x) * ${picture.width} / box.width, (event.clientY - box.y) * ${picture.height} / box.height] });
      }, true);
    }
    new MutationObserver(() => {
      if (submittedAt === undefined) return;
      const { previewGesture, previewSequence, revision } = canvas.dataset;
      trace.pictures.push({ ms: submittedAt, revision: Number(revision),
        gesture: Number(previewGesture) || null, sequence: Number(previewSequence) || null });
      submittedAt = undefined;
    }).observe(canvas, { attributes: true, attributeFilter: ['data-preview-sequence', 'data-revision'] });
    new MutationObserver(() => {
      if (hudSubmittedAt === undefined) return;
      const { hudGesture, hudSequence } = hud.dataset;
      if (Number(hudSequence) > 0) trace.hudTiles.push({
        ms: hudSubmittedAt, gesture: Number(hudGesture), sequence: Number(hudSequence),
      });
      hudSubmittedAt = undefined;
    }).observe(hud, { attributes: true, attributeFilter: ['data-hud-sequence'] });
  })()`);
  const direction = mode === 'resize' ? -1 : 1;
  const step = (x, y) => ({ x: from.x + x * direction, y: from.y + y * direction });
  const released = step(steps * 2 + 9, steps + 5);
  const schedule = [...Array.from({ length: steps }, (_, i) => step(2 * (i + 1), i + 1)), released];
  mouse('mouseDown', from);
  await waitFor(`window.nothingViewer.editor({op:'getState'}).then(reply =>
    ['pending', 'transform'].includes(reply.result?.viewportGesture?.kind) &&
    reply.result?.selection?.layers?.join('.') === '${layer}', () => false)`,
    'The artwork did not take the press');
  const start = performance.now();
  for (let i = 0; i < schedule.length; i++) {
    const wait = start + (i + 1) * 1000 / pointerHz - performance.now();
    if (wait > 0) await delay(wait);
    const isRelease = i === schedule.length - 1;
    mouse(isRelease ? 'mouseUp' : 'mouseMove', schedule[i], !isRelease);
  }
  try {
    await waitFor(`+${preview}.dataset.revision === ${picture.revision + 1} && !${preview}.dataset.previewSequence`,
      'The committed picture did not land');
  } catch (error) {
    const status = await js(`(async () => ({
      canvas: { ...${preview}.dataset }, focused: document.hasFocus(),
      status: document.querySelector('#viewer-notifications')?.textContent,
      inputs: window.transformTrace?.inputs.slice(-4),
      pictures: window.transformTrace?.pictures.slice(-4),
      state: await window.nothingViewer.editor({op:'getState'}).then(reply => reply.result, () => undefined)
    }))()`);
    throw new Error(error.message + ': ' + JSON.stringify({ status, failures }));
  }
  const trace = await js('window.transformTrace');
  assert.ok(trace.visibility.every(state => state === 'visible'), 'The window was hidden during replay');
  assert.deepEqual(failures, [], 'The native editor rejected part of the replay');
  assert.deepEqual([...changedKinds], [mode === 'resize' ? 'scale' : 'move'],
    'The replay took a different viewport control');
  const { inputs, pictures, hudTiles, timings } = trace;
  assert.equal(inputs.at(-1)?.phase, 'pointerup', 'The terminal input did not arrive');
  const releaseInput = inputs.at(-1).ms;
  const moves = inputs.filter(input => input.phase === 'pointermove');
  assert.ok(moves.length > 0, 'No move input arrived');
  const committed = pictures.find(p => p.revision === picture.revision + 1);
  assert.ok(committed?.ms >= releaseInput);
  assert.deepEqual(commits, [{ dirty: false, revision: picture.revision + 1, unsaved: undefined }],
    'The terminal pointer sample did not publish one saved revision');
  const tentative = pictures.filter(p => p.sequence !== null && p.ms < releaseInput);
  assert.ok(tentative.length >= 3, 'The drag presented too few tentative pictures: ' + JSON.stringify({
    deliveredMoves: moves.length, acknowledgements: acknowledgements.size,
    tentative: tentative.length, hudTiles: hudTiles.length,
    releaseInput, pictures, timings,
  }));
  const motionLatency = samples => samples.flatMap(p => {
    const point = acknowledgements.get(`${p.gesture}/${p.sequence}`);
    // A picture can finish between two input acknowledgements in a batch. Only a
    // pose with an identified pointer source counts toward this latency sample.
    const input = point && moves.find(input => Math.hypot(input.point[0] - point[0], input.point[1] - point[1]) < 0.15);
    return input && p.ms >= input.ms ? [{ gesture: p.gesture, sequence: p.sequence,
      inputMs: input.ms, canvasMs: p.ms }] : [];
  });
  const matches = motionLatency(tentative);
  const hudMatches = motionLatency(hudTiles.filter(tile => tile.ms < releaseInput));
  const submitted = matches.map(match => match.canvasMs - match.inputMs);
  assert.ok(submitted.length > 0, 'No submitted picture matched a recorded pointer sample');
  assert.ok(timings.length > 0 && timings.every(timing => timing.native), 'The replay received no native render timings');
  assert.ok(hudMatches.length > 0, 'No native HUD draw matched a recorded pointer sample');
  const changes = [moves[0].ms, ...tentative.map(p => p.ms), releaseInput];
  const longestHold = Math.max(...changes.slice(1).map((time, i) => time - changes[i]));

  // Compare the released edit at native sampling with a fresh CLI render of the saved film.
  await js(`(() => {
    const zoom = document.querySelector('[data-role=zoom]');
    zoom.value = '1';
    zoom.dispatchEvent(new Event('change', { bubbles: true }));
  })()`);
  await waitFor(`${preview}.width === ${picture.width} && ${preview}.height === ${picture.height}`,
    'The native verification raster did not arrive');
  const hash = await js(`(async () => {
    const canvas = ${preview};
    const rgba = canvas.getContext('2d').getImageData(0, 0, canvas.width, canvas.height).data;
    const digest = await crypto.subtle.digest('SHA-256', rgba);
    return Array.from(new Uint8Array(digest), value => value.toString(16).padStart(2, '0')).join('');
  })()`);
  const reference = join(temp, 'reference');
  execFileSync(cli, ['render', project, '--frames', String(frame), '--out', reference], { timeout: 30_000 });
  const png = readdirSync(reference).find(name => name.endsWith('.png'));
  const pixels = execFileSync('ffmpeg', ['-v', 'error', '-i', join(reference, png), '-pix_fmt', 'rgba',
    '-f', 'rawvideo', 'pipe:1'], { maxBuffer: 40 * 1024 * 1024, timeout: 30_000 });
  assert.equal(hash, createHash('sha256').update(pixels).digest('hex'), 'Canvas pixels differ from a fresh CLI render');

  const report = {
    boundary: 'renderer pointer dispatch to successful preview canvas putImageData',
    workload: 'Signal Atlas', frame, mode, pointerHz, scheduledMoves: steps, deliveredMoves: moves.length,
    profile: process.env.NOTHING_BUILD_PROFILE || 'debug',
    system: { arch: arch(), cpu: cpus()[0]?.model, release: release(), electron: process.versions.electron,
      devicePixelRatio: await js('devicePixelRatio'), refreshHz: screen.getDisplayMatching(win.getBounds()).displayFrequency },
    picture, inputToCanvasMs: { matches: submitted.length, ...distribution(submitted) },
    inputToHudMs: {
      matches: hudMatches.length,
      ...distribution(hudMatches.map(match => match.canvasMs - match.inputMs)),
    },
    changedPoseReplies: acknowledgements.size, tentativePictures: tentative.length, longestHoldMs: longestHold,
    releaseToExactCanvasMs: committed.ms - releaseInput, pixelSha256: hash, commits, ...trace,
    matches, hudMatches,
    // The pull intervals overlap rendering when completion is still pending.
    stageMs: {
      renderSetup: distribution(timings.map(t => t.native.setupUs / 1000)),
      composition: distribution(timings.map(t => t.native.composeUs / 1000)),
      gpuSubmitAndReadback: distribution(timings.map(t => t.native.submitAndReadbackUs / 1000)),
      nativeControlAndRgbaPull: distribution(timings.map(t => t.native.nativePullMs)),
      rendererIpcRoundTrip: distribution(timings.map(t => t.bridgePullMs)),
      canvasSubmit: distribution(timings.map(t => t.canvasSubmitMs)),
    },
  };
  if (process.env.NOTHING_ELECTRON_REPORT) writeFileSync(process.env.NOTHING_ELECTRON_REPORT, JSON.stringify(report, null, 2) + '\n');
  else console.log(JSON.stringify(report, null, 2));
}

app.once('browser-window-created', (_, win) => {
  recordTransformReplies(win.webContents);
  win.webContents.once('did-finish-load', () => run(win).then(() => {
    clearTimeout(timeout);
    app.exit(0);
  }, error => { console.error(error); app.exit(1); }));
});
require('../dist/main.cjs');
