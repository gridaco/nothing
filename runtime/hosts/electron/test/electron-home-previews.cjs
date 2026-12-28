// Run after just host-build with pnpm exec electron hosts/electron/test/electron-home-previews.cjs.
const { app, dialog } = require('electron');
const assert = require('node:assert/strict');
const { mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, rmSync, writeFileSync } = require('node:fs');
const { tmpdir } = require('node:os');
const { basename, join } = require('node:path');
const { setTimeout: delay } = require('node:timers/promises');

const root = realpathSync(mkdtempSync(join(tmpdir(), 'nothing-home-previews-')));
const profile = join(root, 'profile');
mkdirSync(profile);
app.setPath('userData', profile);
app.commandLine.appendSwitch('disable-backgrounding-occluded-windows');
app.commandLine.appendSwitch('disable-renderer-backgrounding');
app.once('quit', () => rmSync(root, { recursive: true, force: true }));

const scene = (color, width = 64, height = 36) => `<scene width="${width}" height="${height}" background="${color}"/>\n`;
const color = (hex) => [...Buffer.from(hex.slice(1), 'hex')];

function makeProject(name, main, poster, changed, shortCover = false) {
  const path = join(root, name);
  mkdirSync(path);
  const files = {
    'composition.timeline': 'composition fps 24/1 size 1920x1080\n[0,24) V1 main.nothing\n',
    'main.nothing': scene(main, 1920, 1080),
  };
  if (poster) {
    files['poster.nothing'] = scene(poster);
    files['changed.nothing'] = scene(changed);
    const cut = shortCover ? '1f' : '2f';
    files['thumbnail.nothing'] = `<scene width="64" height="36" frame-rate="24">
  <sequence href="poster.nothing" begin="0f" dur="${cut}" source-start="0s"/>
  <sequence href="changed.nothing" begin="${cut}" dur="${shortCover ? '1f' : '70f'}" source-start="0s"/>
</scene>\n`;
  }
  for (const [name, source] of Object.entries(files)) writeFileSync(join(path, name), source);
  return { path, files, main: color(main), poster: poster && color(poster), changed: changed && color(changed) };
}

const a = makeProject('Project A', '#FFFFFFFF', '#FF0000FF', '#00FF00FF');
// A 24 fps two-frame loop exposes aliasing against a 12 Hz hover clock.
const b = makeProject('Project B', '#202020FF', '#0000FFFF', '#FFFF00FF', true);
const missing = makeProject('Missing cover', '#000000FF');
const projects = [a, b, missing];
writeFileSync(join(profile, 'recent-projects.json'), JSON.stringify(projects.map(project => project.path)));
process.argv.splice(2);

let home;
let held;
let opening = false;
let startupHeld = false;
const homeOpened = performance.now();
const metrics = {};
const timeout = setTimeout(() => fail(new Error('Electron home preview timed out')), 65_000);

function fail(error) {
  console.error(error);
  clearTimeout(timeout);
  app.exit(1);
}
dialog.showErrorBox = (title, detail) => fail(Error(`${title}\n${detail}`));

async function waitFor(predicate, description, diagnostic = async () => '') {
  const deadline = performance.now() + 12_000;
  do {
    const result = await predicate();
    if (result) return result;
    await delay(12);
  } while (performance.now() < deadline);
  throw new Error(`Timed out waiting for ${description} ${await diagnostic()}`);
}

function checkProjectFiles() {
  for (const { path, files } of projects) {
    assert.deepEqual(readdirSync(path).sort(), Object.keys(files).sort());
    for (const [name, source] of Object.entries(files)) {
      assert.equal(readFileSync(join(path, name), 'utf8'), source, `Preserve ${basename(path)}/${name}`);
    }
  }
}

// Hold one completed native picture at the transport boundary. The renderer
// still has an outstanding request when the pointer reaches the other card.
function watchPreviewReplies(webContents) {
  const ipc = webContents.ipc;
  const register = ipc.handle.bind(ipc);
  ipc.handle = (channel, listener) => {
    if (channel === 'nothing.home.preview.cancel') {
      return register(channel, (event, id) => {
        if (held?.id === id) held.cancelled = true;
        return listener(event, id);
      });
    }
    if (channel !== 'nothing.home.preview.frame') return register(channel, listener);
    return register(channel, async (event, id, tick) => {
      const reply = await listener(event, id, tick);
      if (held && tick > 0 && reply && !held.id) {
        held.id = id;
        await held.release.promise;
      }
      return reply;
    });
  };
}

function holdStartup(win, holdPicture) {
  const ipc = win.webContents.ipc;
  const register = ipc.handle.bind(ipc);
  const inspection = Promise.withResolvers();
  const allowInspection = Promise.withResolvers();
  const picture = holdPicture && Promise.withResolvers();
  const allowPicture = Promise.withResolvers();
  const acceptedPicture = holdPicture && Promise.withResolvers();
  const allowAcceptedPicture = Promise.withResolvers();
  ipc.handle = (channel, listener) => {
    if (picture && channel === 'nothing.viewer.openingPicture') {
      return register(channel, async (event, request) => {
        const reply = await listener(event, request);
        picture.resolve({ reply, target: request.pictureTarget });
        await allowPicture.promise;
        return reply;
      });
    }
    if (acceptedPicture && (channel === 'nothing.viewer.seek' || channel === 'nothing.viewer.setPictureTarget')) {
      return register(channel, async (event, ...args) => {
        const reply = await listener(event, ...args);
        if (reply?.rgba?.byteLength) {
          acceptedPicture.resolve();
          await allowAcceptedPicture.promise;
        }
        return reply;
      });
    }
    if (acceptedPicture && channel === 'nothing.viewer.editor') {
      return register(channel, (event, command) => {
        if (command.op === 'reload') throw new Error('Fixture rejected reload');
        return listener(event, command);
      });
    }
    if (channel !== 'nothing.viewer.inspect') return register(channel, listener);
    return register(channel, async (event, ...args) => {
      inspection.resolve();
      await allowInspection.promise;
      if (!win.isDestroyed()) return listener(event, ...args);
    });
  };
  return {
    inspection: inspection.promise, allowInspection: allowInspection.resolve,
    picture: picture && picture.promise, allowPicture: allowPicture.resolve,
    acceptedPicture: acceptedPicture && acceptedPicture.promise, allowAcceptedPicture: allowAcceptedPicture.resolve,
  };
}

async function verifyHome(win) {
  home = win;
  const wc = win.webContents;
  // Use Chromium input so the test can drive the window while another app
  // has macOS focus. Keep the production blur and reduced-motion behavior.
  const debuggerSession = wc.debugger;
  debuggerSession.attach('1.3');
  await debuggerSession.sendCommand('Emulation.setFocusEmulationEnabled', { enabled: true });
  await debuggerSession.sendCommand('Emulation.setEmulatedMedia', {
    features: [{ name: 'prefers-reduced-motion', value: 'no-preference' }],
  });
  const js = source => wc.executeJavaScript(source);
  const row = project => `Array.from(document.querySelectorAll('[data-role=home-recent-project]'))
    .find(button => button.dataset.path === ${JSON.stringify(project.path)})`;
  const canvas = project => `(${row(project)})?.querySelector('[data-role=home-preview]')`;
  const read = project => js(`(() => {
    const canvas = ${canvas(project)};
    if (!canvas?.width || !canvas.height) return null;
    return {
      visible: canvas.getClientRects().length > 0,
      tick: canvas.dataset.tick,
      size: [canvas.width, canvas.height],
      rgba: [...canvas.getContext('2d').getImageData(Math.floor(canvas.width/2), Math.floor(canvas.height/2), 1, 1).data],
    };
  })()`);
  async function hasPicture(project, rgba, live) {
    const frame = await read(project);
    return frame?.visible && (live ? Number(frame.tick) > 0 : frame.tick === '0')
      && frame.rgba.join() === rgba.join() && frame;
  }
  const diagnostic = async () => JSON.stringify({ a: await read(a), b: await read(b), held: !!held?.id, focused: await js('document.hasFocus()') });
  async function move(target) {
    const point = await js(`(() => {
      const box = (${target}).getBoundingClientRect();
      return { x: Math.floor(box.left + box.width / 2), y: Math.floor(box.top + box.height / 2) };
    })()`);
    await debuggerSession.sendCommand('Input.dispatchMouseEvent', { type: 'mouseMoved', ...point });
  }
  const outside = "document.querySelector('[data-role=home-create]')";

  await move(outside);
  await waitFor(async () => (await hasPicture(a, a.poster, false)) || (await hasPicture(b, b.poster, false)), 'the first poster', diagnostic);
  metrics.homeOpenToFirstPosterMs = performance.now() - homeOpened;
  for (const project of [a, b]) {
    const poster = await waitFor(() => hasPicture(project, project.poster, false), `${basename(project.path)} poster`, diagnostic);
    assert.ok(poster.size[0] <= 320);
    assert.equal(poster.size[0] / poster.size[1], 16 / 9);
  }
  await waitFor(() => js(`!!(${row(missing)})`), 'the recent project without a cover');
  assert.ok(!(await read(missing))?.visible, 'A project without a cover uses its fallback');

  let started = performance.now();
  await move(row(a));
  await waitFor(() => hasPicture(a, a.changed, true), 'the first animated frame', diagnostic);
  metrics.hoverToFirstChangedMs = performance.now() - started;
  await move(outside);
  await waitFor(() => hasPicture(a, a.poster, false), 'the resting poster after leaving its card', diagnostic);

  started = performance.now();
  await move(row(a));
  await waitFor(() => hasPicture(a, a.changed, true), 'the first changed frame on return hover', diagnostic);
  metrics.returnHoverToFirstChangedMs = performance.now() - started;

  held = { release: Promise.withResolvers() };
  await waitFor(() => held.id, 'an outstanding reply from Project A', diagnostic);
  await move(row(b));
  await waitFor(() => held.cancelled, 'cancellation of the previous card on hover transfer', diagnostic);
  await waitFor(() => hasPicture(b, b.changed, true), 'the animated frame in Project B before releasing A', diagnostic);
  assert.ok(await hasPicture(a, a.poster, false));
  held.release.resolve();
  held = undefined;
  await js('new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))');
  assert.ok(await hasPicture(a, a.poster, false), 'A late reply must leave the poster in Project A');
  await waitFor(() => hasPicture(b, b.changed, true), 'the second frame of the short cover', diagnostic);
  await move(outside);
  await waitFor(() => hasPicture(b, b.poster, false), 'the resting poster in Project B', diagnostic);
  checkProjectFiles();

  opening = true;
  await js(`(${row(b)}).click()`);
  await waitFor(() => js(`!(${row(b)}).disabled`), 'Home to resume after cancelling editor startup');
  assert.equal(await js("document.querySelector('[data-role=home-error]').hidden"), true);
  const paths = (await js('window.nothingHome.recent()')).map(project => project.path);
  assert.deepEqual(paths, projects.map(project => project.path), 'A cancelled startup does not change recents');
  await move(row(b));
  await waitFor(() => hasPicture(b, b.changed, true), 'a live Home cover after cancelling startup', diagnostic);
  await move(outside);
  await js(`(${row(b)}).click()`);
}

async function verifyViewer(win, pending) {
  assert.ok(opening, 'An editor window should only open after choosing the recent project');
  const js = source => win.webContents.executeJavaScript(source);
  if (!pending.picture) {
    try {
      await pending.inspection;
      await waitFor(() => win.isVisible(), 'a visible editor shell while inspection is pending');
      assert.equal(home.isDestroyed(), false, 'Home remains available during startup');
      const recent = await home.webContents.executeJavaScript('window.nothingHome.recent()');
      const chosen = recent.find(project => project.path === b.path);
      assert.equal(await home.webContents.executeJavaScript(`window.nothingHome.openPreview(${JSON.stringify(chosen.id)})`), 0,
        'Home suspends cover preparation during startup');
      const cancel = "document.querySelector('[data-role=cancel-startup]')";
      await waitFor(() => win.webContents.executeJavaScript(`!!${cancel}?.getClientRects().length`), 'the startup cancel control');
      await win.webContents.executeJavaScript(`${cancel}.click()`);
      await waitFor(() => win.isDestroyed(), 'the cancelled editor to close');
    } finally { pending.allowInspection(); }
    return;
  }

  let openingSize;
  try {
    await pending.inspection;
    const { reply, target } = await pending.picture;
    assert.ok(reply?.rgba?.byteLength, 'The original pane has an actual opening picture waiting');
    openingSize = [reply.width, reply.height];
    const [width, height] = win.getContentSize();
    win.setContentSize(width - 240, height - 170);
    const pane = "document.querySelector('[data-role=preview-pane]')";
    await waitFor(() => js(`Math.round(${pane}.clientWidth * devicePixelRatio) < ${target.width} &&
      Math.round(${pane}.clientHeight * devicePixelRatio) < ${target.height}`), 'the resized viewer pane');
    pending.allowPicture();
    await js('new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))');
    assert.equal(await js("document.querySelector('[data-role=opening-picture]').hidden"), true);
  } finally {
    pending.allowPicture();
    pending.allowInspection();
  }
  try {
    await pending.acceptedPicture;
    win.webContents.send('nothing.viewer.inputsChanged');
    await waitFor(() => js("document.body.textContent.includes('Showing the last valid revision.')"),
      'a rejected reload to report a diagnostic while the initial seek is held');
    assert.equal(win.isDestroyed(), false, 'A recoverable reload leaves the accepted editor open');
    assert.equal(await js("document.querySelector('[data-role=preview]').dataset.frame"), undefined);
  } finally {
    pending.allowAcceptedPicture();
  }
  await waitFor(() => js(`document.querySelector('h1')?.textContent === ${JSON.stringify(basename(b.path))}
    && document.querySelector('[data-role=preview]')?.dataset.frame === '0'`), 'the chosen project in the editor');
  await waitFor(() => home.isDestroyed(), 'the home window to close');
  assert.equal(await js("performance.getEntriesByName('nothing-opening-picture').length"), 0,
    'A stale opening picture never reached the resized canvas');
  const { size, cssPixels } = await js(`(() => {
    const canvas = document.querySelector('[data-role=preview]'), box = canvas.getBoundingClientRect();
    return { size: [canvas.width, canvas.height], cssPixels: [box.width * devicePixelRatio, box.height * devicePixelRatio] };
  })()`);
  assert.notDeepEqual(size, openingSize);
  assert.ok(size.every((side, axis) => Math.abs(side - cssPixels[axis]) <= 1),
    `The accepted picture ${size} fits the resized pane ${cssPixels}`);
  const pixel = await js("[...document.querySelector('[data-role=preview]').getContext('2d').getImageData(8,8,1,1).data]");
  assert.deepEqual(pixel, b.main, 'Opening a recent project displays its real composition');
  assert.equal(readFileSync(join(b.path, 'composition.timeline'), 'utf8'), b.files['composition.timeline']);
  await waitFor(() => js("document.querySelector('[data-role=timeline]')?.dataset.thumbnailsReady === 'true'"),
    'the editor thumbnails to settle');
  clearTimeout(timeout);
  console.log('Electron Home resumes live covers after cancellation. A resized editor keeps the accepted revision after a rejected reload and shows its fitted picture.');
  console.log(JSON.stringify(Object.fromEntries(Object.entries(metrics).map(([name, ms]) => [name, Math.round(ms)]))));
  win.close();
}

app.on('browser-window-created', (_, win) => {
  win.webContents.setBackgroundThrottling(false);
  let pending;
  if (!home) {
    // The test drives Chromium directly. Keep desktop input out of the home window.
    win.show = () => {};
    watchPreviewReplies(win.webContents);
  } else {
    pending = holdStartup(win, startupHeld);
    startupHeld = true;
  }
  win.webContents.once('did-finish-load', () => {
    const url = new URL(win.webContents.getURL());
    void (url.pathname.endsWith('/home.html') ? verifyHome(win) : verifyViewer(win, pending)).catch(fail);
  });
});
require('../dist/main.cjs');
