// Run from the repository root with pnpm exec electron hosts/electron/test/electron-editor.cjs.
// Real input in the harness: a switch on every overlay and sound lane, Space with a button
// focused, a near miss on a hairline, zoom about the pointer with an outline that keeps its
// width, marquee selection and undo, and which changes are pointed out.
const { app } = require('electron');
const assert = require('node:assert/strict');
const { writeFileSync, mkdtempSync, cpSync, readFileSync, rmSync } = require('node:fs');
const { tmpdir } = require('node:os');
const { join, resolve } = require('node:path');
const { setTimeout: delay } = require('node:timers/promises');
const temp = mkdtempSync(join(tmpdir(), 'n4-ux-'));
const film = join(temp, 'film');
cpSync(resolve(__dirname, '../../../examples/signal-atlas'), film, { recursive: true });
// A second sound track and a third video track, so every kind of lane is on screen.
const index = join(film, 'composition.timeline');
writeFileSync(index, readFileSync(index, 'utf8').replace('[64,128) V1 analysis\n', '[20,80) A2 assets/pings.wav in 128\n[64,128) V1 analysis\n[70,120) V3 transmission\n'));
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
    throw Error(message);
  }
  await waitFor(role('preview') + '?.dataset.frame !== undefined', 'no picture');
  await waitFor(role('timeline') + ".dataset.thumbnailsReady === 'true'", 'no filmstrips');
  await delay(300);
  const toggles = await js(`[...document.querySelectorAll('[data-role=timeline-track-toggle]')].map(b => b.dataset.track + ':' + b.dataset.state)`);
  assert.deepEqual(toggles.sort(), ['A1:heard', 'A2:heard', 'V2:shown', 'V3:shown']);
  assert.equal(await js(`[...document.querySelectorAll('[data-role=timeline-row]')].some(b => b.textContent === 'Audio mix')`), false);

  // Space with a button focused plays, and the button is not pressed.
  await js(`(() => {
    const closer = document.querySelector('[data-timeline-action=closer]');
    window.zoomClicks = 0;
    closer.addEventListener('click', () => { window.zoomClicks++; });
    closer.focus();
  })()`);
  assert.equal(await js("document.activeElement?.dataset.timelineAction"), 'closer');
  const key = keyCode => { wc.sendInputEvent({ type: 'keyDown', keyCode }); wc.sendInputEvent({ type: 'keyUp', keyCode }); };
  const playing = `${role('play')}.textContent.trim() === 'Pause'`;
  key('Space');
  await waitFor(playing, 'Space on a focused button did not play');
  key('Space');
  await waitFor('!(' + playing + ')', 'Space did not pause');
  assert.equal(await js('window.zoomClicks'), 0, 'Space pressed the focused button');
  await js(`document.querySelector('[data-role=timeline-track-toggle][data-track=A2]').focus()`);
  key('Space');
  await waitFor(playing, 'Space on a focused switch did not play');
  key('Space');
  await waitFor('!(' + playing + ')', 'Space did not pause');
  assert.equal(await js(`document.querySelector('[data-role=timeline-track-toggle][data-track=A2]').getAttribute('aria-pressed')`), 'true', 'Space pressed the switch');

  // Playback can park on another frame. Return to the title card for the picture tests.
  const click = point => { for (const type of ['mouseDown', 'mouseUp']) wc.sendInputEvent({ type, button: 'left', clickCount: 1, ...point }); };
  const ruler = await js(`${role('timeline')}.getBoundingClientRect().toJSON()`);
  click({ x: Math.round(ruler.x + 42.5 * ruler.width / 192), y: Math.round(ruler.y + 12) });
  wc.sendInputEvent({ type: 'mouseMove', x: 5, y: 5 });
  await waitFor(`${role('timeline')}.getAttribute('aria-valuenow') === '42' && ${role('preview')}.dataset.frame === '42'`, 'The title card did not park at frame 42');

  // A pointer three screen pixels from a hairline still points at it. The engine draws its outline.
  // The outline is drawn on a canvas that covers the pane in screen pixels. The rule runs
  // along y 475 from x 38 to 922. \`place\` gives a picture point on that canvas.
  const place = `const c = ${role('preview')}, h = ${role('preview-hud')}, b = c.getBoundingClientRect(), p = h.getBoundingClientRect();
    const d = h.width / p.width, s = b.width / c.width;
    const at = (x, y) => [Math.round((b.x - p.x + x * s) * d), Math.round((b.y - p.y + y * s) * d)];`;
  const traced = `(() => { ${place} const [x, y] = at(100, 475);
    return h.getContext('2d').getImageData(x - 2, y - 2, 5, 5).data.some((v, i) => i % 4 === 3 && v > 0); })()`;
  // The canvas of the film is the picture's own rectangle.
  const where = () => js(`(() => { const c = ${role('preview')}; const b = c.getBoundingClientRect();
    return { x: b.x, y: b.y, s: b.width / c.width, d: devicePixelRatio, w: c.width }; })()`);
  const picture = await where();
  const rule = { x: Math.round(picture.x + 480 * picture.s), y: picture.y + 475.5 * picture.s };
  wc.sendInputEvent({ type: 'mouseMove', x: rule.x, y: Math.round(rule.y - 14) });
  await delay(300);
  assert.equal(await js(traced), false, 'far from the rule, it is not pointed at');
  wc.sendInputEvent({ type: 'mouseMove', x: rule.x, y: Math.round(rule.y - 3) });
  await waitFor(traced, 'a near miss did not point at the rule');
  wc.sendInputEvent({ type: 'mouseMove', x: 5, y: 5 });
  await waitFor('!(' + traced + ')', 'the hover outline stayed');

  // Select the plate, then zoom about the pointer on the top edge of its outline.
  const zoomMenu = role('zoom');
  assert.equal(await js(zoomMenu + '.value'), 'fit');
  click({ x: Math.round(picture.x + 600 * picture.s), y: Math.round(picture.y + 300 * picture.s) });
  const selected = `window.n4Viewer.editor({op:'getState'}).then(reply => reply.result.hud?.outline?.showing ?? null)`;
  let quad;
  for (let i = 0; i < 100 && !(quad = await js(selected)); i++) await delay(40);
  assert.ok(quad, 'a click on the plate selected nothing');
  const xs = quad.map(point => point[0]), top = Math.min(...quad.map(point => point[1]));
  const edge = [Math.min(...xs) + (Math.max(...xs) - Math.min(...xs)) / 4, top];
  // The rows of full line across the top edge, counted in screen pixels.
  const line = () => js(`(() => { ${place} const [x, y] = at(${edge[0]}, ${edge[1]});
    const data = h.getContext('2d').getImageData(x, y - 16, 1, 32).data;
    let rows = 0;
    for (let i = 0; i < data.length; i += 4) if (data[i] === 37 && data[i + 1] === 99 && data[i + 2] === 235 && data[i + 3] === 255) rows++;
    return { rows, settled: h.style.transform === '' }; })()`);
  const steady = async message => {
    let seen;
    for (let i = 0; i < 100; i++) { seen = await line(); if (seen.settled && seen.rows === wide) return; await delay(40); }
    throw Error(message + ': ' + JSON.stringify(seen));
  };
  // The line is one logical pixel wide, in whole screen pixels, at every zoom.
  const wide = Math.max(1, Math.round(picture.d));
  await steady('fitted, the outline is not as wide as it should be');
  const pointer = { x: Math.round(picture.x + edge[0] * picture.s), y: Math.round(picture.y + edge[1] * picture.s) };
  const under = view => [(pointer.x - view.x) / view.s, (pointer.y - view.y) / view.s];
  const held = under(picture);
  wc.sendInputEvent({ type: 'mouseMove', ...pointer });
  for (let i = 0; i < 4; i++) wc.sendInputEvent({ type: 'mouseWheel', ...pointer, deltaX: 0, deltaY: 120, modifiers: ['control'], canScroll: true });
  await waitFor(zoomMenu + ".value === 'other'", 'the wheel with Control did not zoom');
  await delay(200);
  const near = await where();
  assert.ok(near.s > picture.s * 3, 'the picture did not grow: ' + JSON.stringify(near));
  // The picture point under the pointer stayed there, to within a screen pixel. The fitted
  // picture is centered across the pane until it is wider than the pane, so it may slip a little that way.
  // The fitted picture stands on a whole screen pixel, so the point read from it is known to half
  // of one, and the zoom carries that along.
  const snap = 0.5 / (picture.s * picture.d) * near.s;
  const now = under(near);
  assert.ok(Math.abs(now[1] - held[1]) * near.s <= 1 + snap && Math.abs(now[0] - held[0]) * near.s <= 8 + snap, `${held} moved to ${now}`);
  await steady('zoomed in, the outline is not as wide as it should be');
  // The wheel alone moves a picture that is larger than its pane, and stops at its edge.
  wc.sendInputEvent({ type: 'mouseWheel', ...pointer, deltaX: 0, deltaY: 60, canScroll: true });
  await delay(150);
  const moved = await where();
  assert.ok(Math.abs(moved.y - near.y - 60) <= 1, 'the wheel did not pan: ' + JSON.stringify([near, moved]));
  wc.sendInputEvent({ type: 'mouseWheel', ...pointer, deltaX: 0, deltaY: 100000, canScroll: true });
  await delay(150);
  const pane = await js(`(() => { const b = ${role('preview-pane')}.getBoundingClientRect(); return { x: b.x, y: b.y, w: b.width, h: b.height }; })()`);
  assert.ok(Math.abs((await where()).y - pane.y) <= 1, 'the picture left the edge of the pane');
  // Shift+0 is true size: a screen pixel for each picture pixel, on whole screen pixels.
  const chord = keyCode => { for (const type of ['keyDown', 'keyUp']) wc.sendInputEvent({ type, keyCode, modifiers: ['shift'] }); };
  chord('0');
  await waitFor(zoomMenu + ".value === '1'", 'Shift+0 did not show true size');
  const real = await where();
  assert.equal(Math.round(real.s * real.d * 1000) / 1000, 1);
  assert.equal(await js(`(() => { const c = ${role('preview')}, b = c.getBoundingClientRect(), p = ${role('preview-pane')}.getBoundingClientRect();
    return Number.isInteger(Math.round((b.x - p.x) * devicePixelRatio * 1000) / 1000) && Number.isInteger(Math.round((b.y - p.y) * devicePixelRatio * 1000) / 1000); })()`), true);
  // The menu zooms about the middle of the pane, and Shift+1 fits again.
  await js(`(() => { const menu = ${zoomMenu}; menu.value = '4'; menu.dispatchEvent(new Event('change')); })()`);
  await waitFor(zoomMenu + ".dataset.level === '4'", 'the menu did not zoom');
  assert.equal(await js(role('preview') + '.style.imageRendering'), 'pixelated');
  chord('1');
  await waitFor(zoomMenu + ".value === 'fit'", 'Shift+1 did not fit');
  const again = await where();
  assert.ok(Math.abs(again.x - picture.x) < 0.01 && Math.abs(again.s - picture.s) < 1e-9, 'fitting did not return to the start');
  await steady('fitted again, the outline is not as wide as it should be');

  // Preview marquee from the black beside the picture.
  const stateQuery = "window.n4Viewer.editor({op:'getState'}).then(reply => reply.result)";
  const beforeMarquee = await js(stateQuery);
  wc.sendInputEvent({ type: 'mouseMove', x: 5, y: 5 });
  const box = pane;
  const from = { x: Math.round(box.x + 40), y: Math.round(box.y + 60) };
  const to = { x: Math.round(box.x + box.w * 0.45), y: Math.round(box.y + box.h * 0.8) };
  wc.sendInputEvent({ type: 'mouseDown', button: 'left', clickCount: 1, ...from });
  wc.sendInputEvent({ type: 'mouseMove', x: to.x, y: Math.round((from.y + to.y) / 2), modifiers: ['leftButtonDown'] });
  wc.sendInputEvent({ type: 'mouseMove', ...to, modifiers: ['leftButtonDown'] });
  await delay(250);
  const band = await js(`(() => { const b = [...document.querySelectorAll('[data-role=marquee]')].find(e => e.style.display === 'block'); if (!b) return null; const r = b.getBoundingClientRect(); return [r.left, r.top, r.right, r.bottom].map(Math.round); })()`);
  assert.deepEqual(band, [from.x, from.y, to.x, to.y]);
  wc.sendInputEvent({ type: 'mouseUp', button: 'left', clickCount: 1, ...to });
  await waitFor(`${stateQuery}.then(state => !state.marquee && state.selections.length > 1)`, 'the marquee did not select several layers');
  const afterMarquee = await js(stateQuery);
  const matches = selections => `${stateQuery}.then(state => JSON.stringify(state.selections) === ${JSON.stringify(JSON.stringify(selections))})`;
  await js(role('undo') + '.click()');
  await waitFor(matches(beforeMarquee.selections), 'one undo did not restore the selection before the marquee');
  assert.equal((await js(stateQuery)).revision, beforeMarquee.revision, 'undoing a marquee changed the document revision');
  await waitFor(`!${role('redo')}.disabled`, 'marquee redo not ready');
  await js(role('redo') + '.click()');
  await waitFor(matches(afterMarquee.selections), 'redo did not restore the ordered marquee selection');
  assert.equal((await js(stateQuery)).revision, beforeMarquee.revision, 'redoing a marquee changed the document revision');

  // Timeline marquee over the empty right part of the top lanes down to the sound.
  const plot = await js(`(() => { const b = ${role('timeline')}.getBoundingClientRect(); return { x: b.x, y: b.y, w: b.width, h: b.height }; })()`);
  const a = { x: Math.round(plot.x + plot.w * 0.42), y: Math.round(plot.y + 26 + 20) };
  const b = { x: Math.round(plot.x + plot.w * 0.75), y: Math.round(plot.y + 26 + 56 * 3 + 30) };
  wc.sendInputEvent({ type: 'mouseDown', button: 'left', clickCount: 1, ...a });
  wc.sendInputEvent({ type: 'mouseMove', x: a.x + 30, y: a.y + 30, modifiers: ['leftButtonDown'] });
  wc.sendInputEvent({ type: 'mouseMove', ...b, modifiers: ['leftButtonDown'] });
  await delay(250);
  const lanes = await js(`(() => { const b = [...document.querySelectorAll('[data-role=marquee]')].find(e => e.style.display === 'block'); if (!b) return null; const r = b.getBoundingClientRect(); return [r.left, r.top, r.right, r.bottom].map(Math.round); })()`);
  assert.deepEqual(lanes, [a.x, a.y, b.x, b.y]);
  wc.sendInputEvent({ type: 'mouseUp', button: 'left', clickCount: 1, ...b });
  await waitFor(`!document.querySelector('[data-role=marquee][style*="display: block"]')`, 'the marquee stayed after release');
  await delay(300);

  // Switch a sound track off, then undo. Neither marks the timeline as changed from outside.
  let flashed = 0;
  await js(`new MutationObserver(list => { for (const m of list) for (const n of m.addedNodes) if (n.className === 'n4-timeline-change-cue') window.__flashes = (window.__flashes || 0) + 1; }).observe(document.querySelector('.n4-timeline-plot'), { childList: true })`);
  await js(`document.querySelector('[data-role=timeline-track-toggle][data-track=A1]').click()`);
  await waitFor(`document.querySelector('[data-role=timeline-track-toggle][data-track=A1]').getAttribute('aria-pressed') === 'false'`, 'A1 did not switch off');
  await waitFor('!' + role('undo') + '.disabled', 'undo not ready');
  await delay(300);
  await js(role('undo') + '.click()');
  await waitFor(`document.querySelector('[data-role=timeline-track-toggle][data-track=A1]').getAttribute('aria-pressed') === 'true'`, 'undo did not switch A1 on');
  await delay(300);
  flashed = await js('window.__flashes || 0');
  assert.equal(flashed, 0);
  // A change from outside is still pointed out.
  writeFileSync(join(film, 'survey.xml'), readFileSync(join(film, 'survey.xml'), 'utf8').replace('SIGNAL', 'SIGNAL '));
  await waitFor('(window.__flashes || 0) > 0', 'an outside change was not pointed out');
  console.log('Every overlay and sound lane has a switch, Space plays from a focused button, a near miss points at a hairline, the preview zooms about the pointer and its outline keeps its width, both marquees follow the pointer, one undo takes back the preview marquee, and only an outside change is pointed out.');
  app.exit(0);
}
app.once('browser-window-created', (_, win) => win.webContents.once('did-finish-load', () => run(win).catch(e => { console.error(e); app.exit(1); })));
require('../dist/main.cjs');
