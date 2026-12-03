// Run after just host-build with pnpm exec electron hosts/electron/test/electron-hud-continuity.cjs.
// Hold real native tiles at the IPC boundary while the preview changes its view and frame.
const { app } = require('electron');
const assert = require('node:assert/strict');
const { mkdtempSync, rmSync, writeFileSync } = require('node:fs');
const { tmpdir } = require('node:os');
const { join } = require('node:path');
const { setTimeout: delay } = require('node:timers/promises');

const temp = mkdtempSync(join(tmpdir(), 'n4-hud-continuity-'));
const duration = 48;
const initialFrame = 8;
writeFileSync(join(temp, 'composition.timeline'), `composition fps 24/1 size 640x360\n[0,${duration}) V1 title.nothing\n`);
writeFileSync(join(temp, 'title.nothing'), `<scene width="640" height="360" frame-rate="24" background="#304459FF">
  <shape translate-x="0">
    <rect anchor-u="0" anchor-v="0" offset-x="110" offset-y="100" width="145" height="74"/>
    <fill><paint><solid color="#F0E7D2FF"/></paint></fill>
    <animate attributeName="translate-x" fill="freeze">
      <key frame="0" value="0" ease="linear"/>
      <key frame="47" value="220"/>
    </animate>
  </shape>
</scene>
`);
process.argv = [process.argv[0], process.argv[1], temp, `--frame=${initialFrame}`];
app.setPath('userData', join(temp, 'profile'));
for (const flag of ['disable-backgrounding-occluded-windows', 'disable-renderer-backgrounding'])
  app.commandLine.appendSwitch(flag);
app.once('quit', () => rmSync(temp, { recursive: true, force: true }));

let held;
function holdTiles(matches) {
  const { promise, resolve } = Promise.withResolvers();
  const hold = {
    matches,
    ready: [],
    promise,
    release() {
      if (held === hold) held = undefined;
      resolve();
    },
  };
  held = hold;
  return hold;
}

function interceptHud(contents) {
  const register = contents.ipc.handle.bind(contents.ipc);
  contents.ipc.handle = (channel, handler) => {
    if (channel !== 'n4.viewer.hud') return register(channel, handler);
    register(channel, async (event, revision, frame, view) => {
      const hold = held?.matches(frame, view) ? held : undefined;
      const reply = await handler(event, revision, frame, view);
      if (hold) {
        hold.ready.push({ frame, view, hasTile: !!reply.tile });
        await hold.promise;
      }
      return reply;
    });
  };
}

async function run(win) {
  const contents = win.webContents;
  contents.setBackgroundThrottling(false);
  app.focus({ steal: true });
  win.show();
  win.focus();
  const js = source => contents.executeJavaScript(source);
  const role = name => `document.querySelector('[data-role=${name}]')`;
  const preview = role('preview');
  const hud = role('preview-hud');
  const timeline = role('timeline');
  const pane = role('preview-pane');
  const click = point => {
    contents.sendInputEvent({ type: 'mouseMove', ...point });
    for (const type of ['mouseDown', 'mouseUp'])
      contents.sendInputEvent({ type, button: 'left', clickCount: 1, ...point });
  };
  async function waitFor(read, message) {
    for (let i = 0; i < 300; i++) {
      const result = await read();
      if (result) return result;
      await delay(30);
    }
    throw new Error(message);
  }
  const when = (condition, message) => waitFor(() => js(condition), message);
  const onPicture = ([x, y]) => js(`(() => {
    const c = ${preview}, b = c.getBoundingClientRect();
    return { x: Math.round(b.x + ${x} * b.width / c.width), y: Math.round(b.y + ${y} * b.height / c.height) };
  })()`);
  const inkProbe = `(point => {
    const c = ${preview}, h = ${hud}, p = ${pane}.getBoundingClientRect();
    const b = c.getBoundingClientRect(), o = h.getBoundingClientRect();
    const style = getComputedStyle(h);
    if (!h.width || !h.height || !o.width || !o.height || style.display === 'none' ||
        style.visibility !== 'visible' || +style.opacity === 0) return false;
    const x = point ? b.x + point[0] * b.width / c.width : null;
    const y = point ? b.y + point[1] * b.height / c.height : null;
    const left = Math.max(p.left, o.left, x === null ? -Infinity : x - 5);
    const top = Math.max(p.top, o.top, y === null ? -Infinity : y - 5);
    const right = Math.min(p.right, o.right, x === null ? Infinity : x + 5);
    const bottom = Math.min(p.bottom, o.bottom, y === null ? Infinity : y + 5);
    if (right <= left || bottom <= top) return false;
    const sx = h.width / o.width, sy = h.height / o.height;
    const x0 = Math.floor((left - o.left) * sx), y0 = Math.floor((top - o.top) * sy);
    const x1 = Math.ceil((right - o.left) * sx), y1 = Math.ceil((bottom - o.top) * sy);
    const data = h.getContext('2d').getImageData(x0, y0, x1 - x0, y1 - y0).data;
    for (let i = 0; i < data.length; i += 4)
      if (data[i] === 37 && data[i + 1] === 99 && data[i + 2] === 235 && data[i + 3] > 0) return true;
    return false;
  })`;
  const ink = point => js(`${inkProbe}(${JSON.stringify(point ?? null)})`);
  const edge = frame => [155 + 220 * frame / 47, 100];
  async function seek(frame) {
    click(await js(`(() => {
      const b = ${timeline}.getBoundingClientRect();
      return { x: Math.round(b.x + (${frame} + .5) * b.width / ${duration}), y: Math.round(b.y + 12) };
    })()`));
    await when(`${preview}.dataset.frame === '${frame}'`, `timeline did not draw frame ${frame}`);
  }

  await when(`${preview}?.dataset.frame === '${initialFrame}'`, 'no parked picture');
  click(await onPicture([210, 136]));
  await waitFor(() => ink(edge(initialFrame)), 'no selected outline');

  const [oldHudWidth, oldHudHeight] = await js(`[${hud}.width, ${hud}.height]`);
  const resize = holdTiles((frame, view) => frame === initialFrame &&
    (view.size[0] !== oldHudWidth || view.size[1] !== oldHudHeight));
  const [width, height] = win.getContentSize();
  win.setContentSize(width - 140, height - 100);
  const resized = await waitFor(() => resize.ready.find(item => item.hasTile), 'no replacement HUD after resize');
  assert.equal(resized.frame, initialFrame);
  assert.equal(await ink(edge(initialFrame)), true, 'the selected outline blinked during resize');
  await delay(230);
  assert.equal(await ink(edge(initialFrame)), true, 'a same-picture resize lost its outline while the tile was pending');
  resize.release();
  await when(`${hud}.style.transform === '' &&
    (${hud}.width !== ${oldHudWidth} || ${hud}.height !== ${oldHudHeight})`, 'the resized HUD did not settle');
  assert.equal(await ink(edge(initialFrame)), true, 'the resized outline lost its picture anchor');

  // Sample when a frame actually lands, before the brief hold can expire.
  await js(`(() => {
    const picture = ${preview}, probe = ${inkProbe};
    const continuity = window.hudContinuity = Object.create(null);
    new MutationObserver(() => { continuity[picture.dataset.frame] ??= probe(null); })
      .observe(picture, {attributes: true, attributeFilter: ['data-frame']});
  })()`);
  const previous = holdTiles(frame => frame === 18);
  await seek(18);
  await waitFor(() => previous.ready.some(item => item.frame === 18 && item.hasTile), 'no native HUD for frame 18');
  assert.equal(await js('window.hudContinuity[18]'), true, 'the selected outline blinked when the seek picture landed');
  await seek(28);
  const current = holdTiles(frame => frame === 28);
  previous.release();
  await waitFor(() => current.ready.some(item => item.frame === 28 && item.hasTile), 'no native HUD for frame 28');
  assert.notEqual(await js(`${hud}.dataset.frame`), '18', 'an obsolete tile installed after a newer seek');
  await waitFor(async () => !await ink(), 'the old outline stayed visible while the new picture remained unmatched');
  current.release();
  await when(`${hud}.dataset.frame === '28'`, 'the current frame never received its HUD');
  assert.equal(await ink(edge(28)), true, 'the accepted tile does not follow the animated layer');
  assert.equal(await ink(edge(initialFrame)), false, 'the accepted tile left the original outline behind');

  const [settledWidth, settledHeight] = await js(`[${hud}.width, ${hud}.height]`);
  const pending = holdTiles((frame, view) => frame === 28 &&
    (view.size[0] !== settledWidth || view.size[1] !== settledHeight));
  win.setContentSize(width, height);
  await waitFor(() => pending.ready.some(item => item.hasTile), 'no HUD to hold during deselection');
  assert.equal(await ink(edge(28)), true, 'the outline is absent before deselection');
  click(await onPicture([30, 30]));
  await waitFor(async () => !await ink(), 'deselection left the old HUD visible');
  pending.release();
  await js('new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))');
  assert.equal(await ink(), false, 'a reply after deselection resurrected the outline');
  console.log('The selection follows resize, bridges a seek, expires while the replacement is delayed, and clears on deselection. Superseded tiles stay out of the preview.');
}

app.once('browser-window-created', (_, win) => {
  interceptHud(win.webContents);
  win.webContents.once('did-finish-load', () => run(win).then(
    () => app.exit(0),
    error => { console.error(error); app.exit(1); },
  ));
});
require('../dist/main.cjs');
