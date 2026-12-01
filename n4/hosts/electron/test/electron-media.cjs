// Run from the repository root with pnpm exec electron hosts/electron/test/electron-media.cjs.
// Real input in the harness: a movie is dragged from the media pane onto the timeline and
// played, an image is dragged onto the picture and held by its handles, and a save writes both.
const { app } = require('electron');
const assert = require('node:assert/strict');
const { execFileSync } = require('node:child_process');
const { mkdtempSync, cpSync, readFileSync, rmSync, existsSync } = require('node:fs');
const { tmpdir } = require('node:os');
const { join, resolve } = require('node:path');
const { setTimeout: delay } = require('node:timers/promises');
const temp = mkdtempSync(join(tmpdir(), 'n4-media-'));
const film = join(temp, 'film');
cpSync(resolve(__dirname, '../../../examples/signal-atlas'), film, { recursive: true });
const index = join(film, 'composition.timeline');
const original = readFileSync(index, 'utf8');
// One second in the shape of the film, with a tone, tagged with the colour the engine reads.
const tagged = 'scale=out_color_matrix=bt709:out_range=tv,format=yuv420p,' +
  'setparams=range=limited:color_primaries=bt709:color_trc=bt709:colorspace=bt709';
const ffmpeg = (inputs, out) => execFileSync('ffmpeg', ['-nostdin', '-v', 'error', '-y', ...inputs, out]);
ffmpeg(['-f', 'lavfi', '-i', 'testsrc=size=960x540:rate=24:duration=1', '-f', 'lavfi', '-i', 'sine=frequency=440:duration=1',
  '-vf', tagged, '-color_range', 'tv', '-colorspace', 'bt709', '-color_primaries', 'bt709', '-color_trc', 'bt709',
  '-c:v', 'libx264', '-c:a', 'aac', '-shortest'], join(film, 'assets/clip.mp4'));
// A sound that lies outside the film until it is brought in.
const outside = join(temp, 'knock twice.wav');
ffmpeg(['-f', 'lavfi', '-i', 'sine=frequency=660:duration=0.5'], outside);
process.argv = [process.argv[0], process.argv[1], film, '--frame=40'];
app.setPath('userData', join(temp, 'profile'));
// Another window in front must not pause the animation frames this test waits on.
for (const flag of ['disable-backgrounding-occluded-windows', 'disable-renderer-backgrounding']) app.commandLine.appendSwitch(flag);
app.once('quit', () => rmSync(temp, { recursive: true, force: true }));

async function run(win) {
  const wc = win.webContents;
  wc.setBackgroundThrottling(false);
  app.focus({ steal: true }); win.show(); win.focus();
  const js = code => wc.executeJavaScript(code).catch(error => { throw Error(`${error.message}\n  in: ${code.slice(0, 300)}`); });
  const role = name => `document.querySelector('[data-role=${name}]')`;
  async function waitFor(code, message) {
    for (let i = 0; i < 400; i++) { if (await js(code)) return; await delay(40); }
    throw Error(message);
  }
  await waitFor(role('preview') + '?.dataset.frame !== undefined', 'no picture');
  await waitFor(role('timeline') + ".dataset.thumbnailsReady === 'true'", 'no filmstrips');
  const state = async () => {
    for (let i = 0; i < 200; i++) {
      const now = await js(`window.n4Viewer.editor({op:'getState'}).then(reply => reply.result ?? null, () => null)`);
      if (now) return now;
      await delay(20);
    }
    throw Error('the editor did not answer');
  };
  const inspect = () => js(`window.n4Viewer.editor({op:'inspect'}).then(reply => reply.result)`);
  const mouse = (type, point, held = true, modifiers = []) => wc.sendInputEvent({
    type, ...point, ...(type === 'mouseMove'
      ? { modifiers: [...modifiers, ...(held ? ['leftButtonDown'] : [])] }
      : { button: 'left', clickCount: 1, modifiers }),
  });
  const entry = source => `document.querySelector('.n4-media-item[data-source="${source}"]')`;
  // An entry low in the browser is scrolled to before the pointer goes to it.
  const middle = async code => js(`(() => { const e = ${code}; e.scrollIntoView({ block: 'nearest' }); const b = e.getBoundingClientRect();
    return { x: Math.round(b.x + b.width / 2), y: Math.round(b.y + b.height / 2) }; })()`);
  const chip = `document.querySelector('.n4-media-chip')`;

  // The pane lists what the film can place: its artwork, what is in its folders, and the new movie.
  await waitFor(`!!${entry('assets/clip.mp4')}`, 'the media pane did not list the movie');
  const listed = await js(`[...document.querySelectorAll('.n4-media-item')].map(row => row.dataset.kind + ' ' + row.dataset.source)`);
  for (const expected of ['artwork survey', 'image assets/relief.png', 'movie assets/clip.mp4', 'sound assets/pings.wav'])
    assert.ok(listed.includes(expected), `${expected} is not listed: ${listed}`);
  assert.match(await js(entry('assets/clip.mp4') + '.textContent'), /clip\.mp4.*960×540.*sound/);

  // Each entry with a picture shows a poster. A sound has none.
  await waitFor(['assets/clip.mp4', 'survey', 'assets/relief.png', 'analysis'].map(source => entry(source) + ".dataset.picture === 'shown'").join(' && '),
    'the browser shows no posters');
  assert.equal(await js(entry('assets/pings.wav') + '.dataset.picture'), undefined);
  // Moving over the movie skims it in the viewer, which names it. Leaving shows the film again.
  const skim = role('media-skim');
  await middle(entry('assets/clip.mp4'));
  const tile = await js(`(() => { const b = ${entry('assets/clip.mp4')}.querySelector('.n4-media-poster').getBoundingClientRect();
    return { x: b.x, y: b.y, w: b.width, h: b.height }; })()`);
  const along = fraction => ({ x: Math.round(tile.x + tile.w * fraction), y: Math.round(tile.y + tile.h / 2) });
  mouse('mouseMove', along(0.1), false);
  await waitFor(`!${skim}.hidden && ${skim}.dataset.source === 'assets/clip.mp4'`, 'skimming did not show the movie');
  const early = Number(await js(skim + '.dataset.frame'));
  mouse('mouseMove', along(0.9), false);
  await waitFor(`Number(${skim}.dataset.frame) > ${early + 10}`, 'the skimmed frame did not follow the pointer');
  assert.equal(await js(role('stage-name') + '.textContent'), 'clip.mp4');
  mouse('mouseMove', await middle(role('preview-pane')), false);
  await waitFor(`${skim}.hidden`, 'leaving the entry did not show the film again');
  assert.equal(await js(role('stage-name') + '.textContent'), 'film');

  // The canvas holds the plot: a 26 px ruler, the V2 lane, the V1 lane and the A1 lane, 56 px each, fitted to 192 frames.
  const plot = await js(`(() => { const b = ${role('timeline')}.getBoundingClientRect(); return { x: b.x, y: b.y, width: b.width }; })()`);
  const perFrame = plot.width / 192;
  const lane = { V2: plot.y + 26 + 28, V1: plot.y + 26 + 56 + 28, A1: plot.y + 26 + 112 + 28 };
  const onTrack = (track, frame) => ({ x: Math.round(plot.x + (frame + 0.5) * perFrame), y: Math.round(lane[track]) });
  // A pixel of the plot, to see what is drawn there.
  const drawn = point => js(`(() => { const canvas = ${role('timeline')}, b = canvas.getBoundingClientRect();
    const scale = canvas.width / b.width;
    return [...canvas.getContext('2d').getImageData(Math.round((${point.x} - b.x) * scale), Math.round((${point.y} - b.y) * scale), 1, 1).data]; })()`);

  // Drag the movie over the first shot, nearer its end. Where it would go in is drawn before it is let go.
  const from = await middle(entry('assets/clip.mp4'));
  const over = onTrack('V1', 50);
  // The top of the lane, above the filmstrip's label, where a ghost tints an empty stretch.
  const probe = { x: onTrack('V1', 76).x, y: Math.round(lane.V1 - 20) };
  const bare = await drawn(probe);
  mouse('mouseMove', from, false);
  mouse('mouseDown', from);
  mouse('mouseMove', { x: from.x + 20, y: from.y + 10 });
  await waitFor(`!!${chip}`, 'no chip follows the pointer');
  assert.equal(await js(chip + '.dataset.over'), 'false', 'the pane itself took the drop');
  mouse('mouseMove', over);
  await waitFor(chip + "?.dataset.over === 'true'", 'the timeline did not take the drag');
  // It goes in at the cut at frame 64, so its ghost covers frame 76 although the pointer is at 50.
  for (let i = 0; i < 100 && String(await drawn(probe)) === String(bare); i++) await delay(40);
  assert.notDeepEqual(await drawn(probe), bare, 'no ghost at the cut the movie would go in at');
  assert.equal((await state()).canUndo, false, 'the drag changed the film before it was let go');
  const before = (await state()).revision;
  mouse('mouseUp', over);
  for (let i = 0; i < 200 && (await state()).revision === before; i++) await delay(40);
  let now = await state();
  assert.deepEqual(now.selection, { kind: 'placement', occurrence: 'V1:clip.mp4@64' });
  assert.equal(await js(`!${chip}`), true, 'the chip stayed after the drop');
  let film_ = await inspect();
  const rows = film_.placements.map(row => `[${row.project}) ${row.track} ${row.name}`);
  // The film after the cut moved a second later, and the movie's sound took a free track.
  for (const expected of ['[64,88) V1 clip.mp4', '[64,88) A2 clip.mp4', '[88,152) V1 analysis', '[152,216) V1 survey', '[152,216) A1 pings.wav'])
    assert.ok(rows.includes(expected), `${expected} is not in the film: ${rows.join(', ')}`);
  assert.equal(film_.duration, 216);

  // Selecting a source puts the keyboard in the browser, without deleting the placed clip.
  const movie = entry('assets/clip.mp4');
  const mediaPoint = await middle(movie);
  mouse('mouseMove', mediaPoint, false);
  mouse('mouseDown', mediaPoint);
  mouse('mouseUp', mediaPoint);
  await waitFor(`document.activeElement === ${movie} && ${movie}.getAttribute('aria-selected') === 'true'`,
    'clicking the movie should focus and select its source');
  await js(`${movie}.addEventListener('keydown', event => { event.currentTarget.dataset.lastKey = event.key; })`);
  for (const keyCode of ['Backspace', 'Delete']) {
    for (const type of ['keyDown', 'keyUp']) wc.sendInputEvent({ type, keyCode });
    await waitFor(`${movie}.dataset.lastKey === '${keyCode}'`, `the movie did not receive ${keyCode}`);
  }
  const afterMediaKeys = await state();
  assert.equal(afterMediaKeys.revision, now.revision, 'media removal keys changed the film');
  assert.deepEqual(afterMediaKeys.selection, now.selection, 'media removal keys changed the film selection');

  // Play it. The picture runs through the movie.
  await js(`${role('timeline')}.focus()`);
  const playing = `${role('play')}.textContent.trim() === 'Pause'`;
  const shownFrame = () => js(`Number(${role('preview')}.dataset.frame)`);
  await waitFor('!' + role('play') + '.disabled', 'play is not ready');
  await js(role('play') + '.click()');
  await waitFor(playing, 'the film did not play');
  for (let i = 0; i < 300 && (await shownFrame()) < 70; i++) await delay(40);
  const reached = await shownFrame();
  await js(role('play') + '.click()');
  await waitFor('!(' + playing + ')', 'the film did not pause');
  assert.ok(reached >= 70, `playback stopped at frame ${reached}, before the movie`);

  // Drag the image onto the picture. Its outline goes with the pointer at its own size.
  await waitFor(role('preview') + '?.dataset.frame !== undefined', 'no picture');
  const where = await js(`(() => { const c = ${role('preview')}; const b = c.getBoundingClientRect();
    return { x: b.x, y: b.y, s: b.width / c.width }; })()`);
  const at = ([x, y]) => ({ x: Math.round(where.x + x * where.s), y: Math.round(where.y + y * where.s) });
  const image = await middle(entry('assets/relief.png'));
  const target = at([480, 270]);
  mouse('mouseMove', image, false);
  mouse('mouseDown', image);
  mouse('mouseMove', { x: image.x + 20, y: image.y + 10 });
  mouse('mouseMove', target);
  await waitFor(`${role('media-ghost')}.hidden === false`, 'no outline over the picture');
  const ghost = await js(`(() => { const b = ${role('media-ghost')}.getBoundingClientRect(); return [b.x + b.width / 2, b.y + b.height / 2, b.width, b.height]; })()`);
  assert.ok(Math.abs(ghost[0] - target.x) < 1.5 && Math.abs(ghost[1] - target.y) < 1.5, 'the outline is not about the pointer: ' + ghost);
  assert.ok(Math.abs(ghost[2] - 568 * where.s) < 1.5 && Math.abs(ghost[3] - 380 * where.s) < 1.5, 'the outline is not the size of the image: ' + ghost);
  const frame = await shownFrame();
  const then = (await state()).revision;
  mouse('mouseUp', target);
  for (let i = 0; i < 200 && (await state()).revision === then; i++) await delay(40);
  now = await state();
  // What was dropped is selected as a layer, and the pointer over it would move it.
  assert.equal(now.selection?.kind, 'layer');
  assert.deepEqual(now.selection.layers, [0]);
  assert.match(now.selection.occurrence, new RegExp(`^V\\d+:relief@${frame}$`));
  assert.equal(await js(`${role('media-ghost')}.hidden`), true, 'the outline stayed after the drop');
  mouse('mouseMove', { x: target.x + 3, y: target.y + 3 }, false);
  await waitFor(`${role('preview-pane')}.style.cursor === 'move'`, 'the dropped image cannot be held');
  const quad = now.hud.compositionQuad;
  assert.ok(Math.abs((quad[0][0] + quad[2][0]) / 2 - 480) < 1 && Math.abs((quad[0][1] + quad[2][1]) / 2 - 270) < 1,
    'the image is not about the point it was let go at: ' + JSON.stringify(quad));

  // A file from outside the film is copied beside it and listed.
  const imported = await js(`window.n4Viewer.editor({op:'importMedia', files:[${JSON.stringify(outside)}]}).then(reply => reply.result?.sources)`);
  assert.deepEqual(imported, ['assets/knock twice.wav']);
  assert.ok(existsSync(join(film, 'assets/knock twice.wav')));
  wc.emit('focus');
  await js(`window.dispatchEvent(new Event('focus'))`);
  await waitFor(`!!${entry('assets/knock twice.wav')}`, 'the imported sound was not listed');
  // Drag it over the V2 lane with nothing held: a sound goes to a sound track wherever it is let go.
  const sound = await middle(entry('assets/knock twice.wav'));
  const high = onTrack('V2', 100);
  mouse('mouseMove', sound, false);
  mouse('mouseDown', sound);
  mouse('mouseMove', { x: sound.x + 20, y: sound.y + 10 });
  mouse('mouseMove', high);
  await waitFor(chip + "?.dataset.over === 'true'", 'the timeline did not take the sound');
  const earlier = (await state()).revision;
  mouse('mouseUp', high);
  for (let i = 0; i < 200 && (await state()).revision === earlier; i++) await delay(40);
  film_ = await inspect();
  const heard = film_.placements.find(row => row.name === 'knock twice.wav');
  assert.ok(heard?.track.startsWith('A'), 'the sound is not on a sound track: ' + JSON.stringify(heard));

  // Escape during a drag leaves the film as it was.
  const count = (await state()).revision;
  mouse('mouseMove', from, false);
  mouse('mouseDown', from);
  mouse('mouseMove', { x: from.x + 20, y: from.y + 10 });
  mouse('mouseMove', onTrack('V1', 20));
  await waitFor(chip + "?.dataset.over === 'true'", 'the timeline did not take the second drag');
  for (const type of ['keyDown', 'keyUp']) wc.sendInputEvent({ type, keyCode: 'Escape' });
  await waitFor(`!${chip}`, 'Escape did not end the drag');
  mouse('mouseUp', onTrack('V1', 20));
  await delay(200);
  assert.equal((await state()).revision, count, 'a cancelled drag changed the film');

  // The browser and the timeline are resized by the hairlines beside them, by pointer and by key.
  const extent = (name, axis) => js(`${role(name)}.getBoundingClientRect().${axis}`);
  async function pull(name, by) {
    const grip = await middle(role(name));
    const to = { x: grip.x + by.x, y: grip.y + by.y };
    mouse('mouseMove', grip, false);
    mouse('mouseDown', grip);
    mouse('mouseMove', { x: grip.x + by.x / 2, y: grip.y + by.y / 2 });
    mouse('mouseMove', to);
    mouse('mouseUp', to);
  }
  const wide = await extent('media-pane', 'width');
  await pull('media-divider', { x: 60, y: 0 });
  await waitFor(`Math.abs(${role('media-pane')}.getBoundingClientRect().width - ${wide + 60}) < 2`, 'the browser did not widen');
  const tall = await extent('timeline-root', 'height');
  await pull('timeline-divider', { x: 0, y: -40 });
  await waitFor(`Math.abs(${role('timeline-root')}.getBoundingClientRect().height - ${tall + 40}) < 2`, 'the timeline did not grow');
  await js(role('media-divider') + '.focus()');
  wc.sendInputEvent({ type: 'keyDown', keyCode: 'Left' });
  wc.sendInputEvent({ type: 'keyUp', keyCode: 'Left' });
  await waitFor(`Math.abs(${role('media-pane')}.getBoundingClientRect().width - ${wide + 44}) < 2`, 'the left arrow did not narrow the browser');
  assert.equal(Number(await js(role('media-divider') + ".getAttribute('aria-valuenow')")), Math.round(await extent('media-pane', 'width')));
  // The sizes hold for the next window.
  assert.equal(await js("localStorage.getItem('n4.layout--media-width')"), String(Math.round(wide + 44)));

  // A save writes the rows and the artwork the image became. Three drops are three steps back.
  await waitFor(role('save') + ".dataset.saving === 'saved'", 'the harness does not say the film is saved');
  assert.equal((await state()).dirty, false, 'an edit is not in its file');
  const saved = readFileSync(index, 'utf8');
  assert.match(saved, /^\[64,88\) V1 assets\/clip\.mp4$/m);
  assert.match(saved, /^\[64,88\) A2 assets\/clip\.mp4$/m);
  assert.match(saved, /A\d+ "assets\/knock twice\.wav"$/m);
  // The image's corner is half its size up and left of the point it was let go at.
  const layer = readFileSync(join(film, 'relief.xml'), 'utf8').match(/<image name="relief" source="assets\/relief\.png" position="([\d.]+) ([\d.]+)"\/>/);
  assert.ok(layer && Math.abs(layer[1] - 196) < 1 && Math.abs(layer[2] - 80) < 1, 'the image was written elsewhere: ' + layer);
  for (let i = 0; i < 3; i++) {
    await waitFor('!' + role('undo') + '.disabled', 'undo not ready');
    const revision = (await state()).revision;
    await js(role('undo') + '.click()');
    for (let n = 0; n < 200 && (await state()).revision === revision; n++) await delay(40);
  }
  assert.equal((await state()).canUndo, false);
  await waitFor(role('save') + ".dataset.saving === 'saved'", 'the harness does not say the film is saved');
  assert.equal((await state()).dirty, false, 'an edit is not in its file');
  assert.equal(readFileSync(index, 'utf8'), original);

  console.log(`A movie dragged from the media pane went in at the cut and played to frame ${reached}. ` +
    `An image dragged onto the picture became a layer about the pointer, and a sound from outside the film was copied in and placed.`);
  app.exit(0);
}
app.once('browser-window-created', (_, win) => win.webContents.once('did-finish-load', () => run(win).catch(e => { console.error(e); app.exit(1); })));
require('../dist/main.cjs');
