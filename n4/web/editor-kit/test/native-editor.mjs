import assert from 'node:assert/strict';
import { mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { NativeSession } from '@n4/host-kit/client';

const root = fileURLToPath(new URL('../../../', import.meta.url));
const bin = process.env.N4_HOST_BIN || join(root, 'target/debug/n4-host');

test('marker commits deliver metadata without preview work and compose with artwork and trim', {timeout: 30_000}, async t => {
  const project = await mkdtemp(join(tmpdir(), 'n4-native-markers-'));
  const index = join(project, 'composition.timeline');
  await writeFile(index, 'composition fps 24/1 size 64x36\n[0,12) V1 plate\n');
  await writeFile(join(project, 'plate.xml'),
    '<sequence background="#000000"><rect x="8" y="8" width="12" height="10" fill="#00ff00"/></sequence>');
  t.after(() => rm(project, {recursive: true, force: true}));
  const session = await NativeSession.open(bin, project, undefined, {editor: true});
  try {
    const parked = await session.seek(2, 1);
    const before = await session.stats();
    const point = frame => ({kind: 'point', at: {kind: 'frames', frame}});
    for (const command of [
      {op: 'addMarker', markerId: 'cue', scope: 'root', span: point(2)},
      {op: 'setMarker', markerId: 'cue', file: 'composition.timeline', span: point(3)},
      {op: 'remove'},
      {op: 'undo'},
      {op: 'redo'},
    ]) {
      const revision = session.document.revision;
      const reply = await session.editor({...command, revision});
      assert.equal(reply.error, undefined);
      assert.equal(reply.transition, undefined);
      assert.equal(reply.metadata.revision, revision + 1);
      assert.equal(reply.result.state.undoReplacesPreview, false);
      assert.equal(reply.result.state.redoReplacesPreview, false);
    }
    const after = await session.stats();
    assert.deepEqual(after.frames, before.frames);
    assert.equal(after.audioPreparations, before.audioPreparations);
    assert.doesNotMatch(await readFile(index, 'utf8'), /marker cue/);
    const cached = await session.seek(2, 2);
    assert.equal(cached.revision, 5);
    assert.deepEqual(cached.rgba, parked.rgba);

    const begin = await session.editor({op: 'beginTransform', revision: 5, frame: 2, point: [12, 12]});
    const {gesture} = begin.result.transform;
    await session.editor({op: 'updateTransform', revision: 5, point: [28, 12]});
    const tentative = await session.editorPreview(5, 2, gesture, 0);
    assert.equal(tentative.revision, 5);
    const transformed = await session.editor({op: 'finishTransform', revision: 5, point: [28, 12]});
    assert.equal(transformed.transition.parked.revision, 6);
    assert.equal(transformed.result.state.undoReplacesPreview, true);
    const trim = await session.editor({op: 'movePlacement', revision: 6, occurrence: 'V1:plate@0',
      mode: 'trim', edge: 'end', end: 10});
    assert.equal(trim.transition.parked.revision, 7);
    assert.equal(session.document.snapshot.duration, 10);
  } finally {
    await session.close();
  }
});

test('the sidecar sends tentative pixels independently of a saved transform', { timeout: 30_000 }, async t => {
  const project = await mkdtemp(join(tmpdir(), 'n4-native-transform-'));
  const artwork = join(project, 'badge.xml');
  const original = '<sequence background="#000000"><rect x="8" y="8" width="12" height="10" fill="#00ff00"/></sequence>';
  await writeFile(join(project, 'composition.timeline'), 'composition fps 24/1 size 64x36\n[0,12) V1 badge\n');
  await writeFile(artwork, original);
  t.after(() => rm(project, { recursive: true, force: true }));
  const session = await NativeSession.open(bin, project, undefined, { editor: true });
  const green = (picture, x) => picture.rgba[(12 * picture.width + x) * 4 + 1];
  async function edit(command) {
    const response = await session.editor(command);
    assert.ok(!response.error, JSON.stringify(response));
    return response;
  }
  try {
    const before = await session.seek(2, 1);
    assert.deepEqual([green(before, 12), green(before, 28)], [255, 0]);
    const begin = await edit({ op: 'beginTransform', revision: 0, frame: 2, point: [12, 12] });
    const { gesture } = begin.result.transform;
    const moved = await edit({ op: 'updateTransform', revision: 0, point: [28, 12] });
    assert.equal(moved.transition, undefined);
    assert.equal(moved.result.state.revision, 0);
    assert.equal(moved.result.state.canUndo, false);
    await assert.rejects(session.seek(6, 2), /finish or cancel the transform/);
    await assert.rejects(session.play(2, 2), /finish or cancel the transform/);
    assert.equal((await session.next(1)).playing, false);
    await assert.rejects(session.editor({ op: 'transformPreview', revision: 0, frame: 2, gesture,
      sequence: moved.result.state.transform.sequence }), /use seek.*editorpreview/);
    const preview = await session.editorPreview(0, 2, gesture, 0);
    assert.equal(preview.sequence, moved.result.state.transform.sequence);
    assert.deepEqual([green(preview, 12), green(preview, 28)], [0, 255]);
    assert.equal(await readFile(artwork, 'utf8'), original);
    const pending = session.editorPreview(0, 2, gesture, preview.sequence);
    assert.equal(await session.editorPreview(0, 2, gesture + 1, 0), null);
    const advanced = await edit({ op: 'updateTransform', revision: 0, point: [36, 12] });
    const latest = await pending;
    assert.equal(latest?.sequence, advanced.result.state.transform.sequence);
    assert.deepEqual([green(latest, 28), green(latest, 36)], [0, 255]);
    const untilRelease = session.editorPreview(0, 2, gesture, latest.sequence);
    const finished = await edit({ op: 'finishTransform', revision: 0 });
    assert.equal(await untilRelease, null);
    assert.equal(finished.result.state.revision, 1);
    assert.equal(finished.result.state.canUndo, true);
    assert.deepEqual(finished.transition.parked.rgba, latest.rgba);
    assert.notEqual(await readFile(artwork, 'utf8'), original);
    assert.equal(await session.editorPreview(0, 2, gesture, 0), null);
  } finally {
    await session.close();
  }
});

test('the editable sidecar shares parked picture, native HUD, and saved track state', { timeout: 30_000 }, async t => {
  const project = await mkdtemp(join(tmpdir(), 'n4-native-editor-'));
  const master = join(project, 'composition.timeline');
  const original = 'composition fps 24/1 size 64x36\n[0,12) V1 plate\n[0,7) V2 badge\n';
  await writeFile(master, original);
  await writeFile(join(project, 'plate.xml'),
    '<sequence background="#000000"><rect x="37" y="15" width="12" height="10" fill="#ff6600"/></sequence>');
  await writeFile(join(project, 'badge.xml'),
    '<sequence><rect x="12" y="8" width="22" height="12" fill="#00ff00"/></sequence>');
  t.after(() => rm(project, { recursive: true, force: true }));
  const session = await NativeSession.open(bin, project, undefined, {editor:true});
  async function editor(command) {
    const response = await session.editor(command);
    assert.ok(!response.error, JSON.stringify(response));
    return response;
  }
  function pixel(picture) {
    const offset = (10 * picture.width + 16) * 4;
    return [...picture.rgba.subarray(offset, offset + 4)];
  }
  try {
    assert.equal(session.document.editable, true);
    const initial = await editor({op:'getState'});
    assert.equal(initial.result.sessionId, session.document.sessionId);
    assert.equal((await session.hud(0, 3)).tile, null);
    assert.deepEqual(pixel(await session.seek(3, 1)), [0, 255, 0, 255]);
    assert.deepEqual(pixel(await session.seek(8, 2, true)), [0, 0, 0, 255]);

    const hover = await editor({op:'hoverAt', revision:0, frame:3, point:[16,10]});
    assert.deepEqual(hover.result.hover, {occurrence:'V2:badge@0', layers:[0]});
    assert.deepEqual(hover.result.selections, []);
    assert.equal(hover.result.canUndo, false);
    assert.ok((await session.hud(0, 3)).tile);
    assert.equal((await session.hud(0, 8)).tile, null);
    await editor({op:'clearHover', revision:0});
    assert.equal((await session.hud(0, 3)).tile, null);

    await editor({op:'beginMarquee', revision:0, frame:3, point:[52,27]});
    const box = await editor({op:'updateMarquee', revision:0, point:[10,6]});
    assert.deepEqual(box.result.marquee, [10,6,52,27]);
    assert.deepEqual(box.result.selections, []);
    // The host draws the rectangle. The engine reports its area and draws only outlines.
    assert.equal((await session.hud(0, 3)).tile, null);
    const multiple = await editor({op:'finishMarquee', revision:0, point:[10,6]});
    assert.deepEqual(multiple.result.selections.map(target => target.occurrence), ['V2:badge@0', 'V1:plate@0']);
    assert.equal(multiple.result.marquee, null);
    assert.equal(multiple.result.dirty, false);
    assert.equal(multiple.result.canUndo, true);
    const cleared = await editor({op:'undo', revision:0});
    assert.deepEqual(cleared.result.state.selections, []);
    assert.equal(cleared.result.state.canUndo, false);
    assert.equal(cleared.transition, undefined);
    const restored = await editor({op:'redo', revision:0});
    assert.deepEqual(restored.result.state.selections, multiple.result.selections);
    assert.equal(restored.transition, undefined);

    // A host that found several things itself, as a timeline marquee does, names them in order.
    const plate = {kind:'placement', occurrence:'V1:plate@0'}, badge = {kind:'placement', occurrence:'V2:badge@0'};
    const several = await editor({op:'select', revision:0, targets:[plate, badge, plate]});
    assert.deepEqual([several.result.selection, several.result.selections], [plate, [plate, badge]]);
    assert.deepEqual((await editor({op:'select', revision:0, targets:[]})).result.selections, []);
    const refused = await session.editor({op:'select', revision:0, target:plate, targets:[badge]});
    assert.equal(refused.error.code, 'invalidRequest');

    const selection = await editor({op:'selectAt', revision:0, frame:3, point:[16,10]});
    assert.equal(selection.result.frame, 3);
    assert.deepEqual(selection.result.selection, {kind:'layer', occurrence:'V2:badge@0', layers:[0]});
    const hud = await session.hud(0, 3);
    assert.equal(hud.hudVersion, selection.result.hudVersion);
    assert.ok(hud.tile);
    assert.ok(hud.tile.x + hud.tile.width <= 64 && hud.tile.y + hud.tile.height <= 36);
    assert.ok(hud.tile.rgba.some((v, i) => i % 4 === 3 && v !== 0));
    assert.ok(hud.tile.rgba.some((v, i) => i % 4 === 3 && v === 0));
    assert.equal((await session.hud(0, 8)).tile, null);
    // With a view, the tile is in the pixels of the host's surface: eight times the size, moved right.
    const view = {scale: 8, origin: [100, 0], size: [612, 288], density: 2};
    const zoomed = await session.hud(0, 3, view);
    assert.ok(zoomed.tile.x > 100 && zoomed.tile.width >= 22 * view.scale);
    assert.ok(zoomed.tile.x + zoomed.tile.width <= 612 && zoomed.tile.y + zoomed.tile.height <= 288);
    // A view that shows another part of the picture has no outline in it.
    assert.equal((await session.hud(0, 3, {...view, origin: [-4000, 0]})).tile, null);
    await assert.rejects(session.hud(0, 3, {...view, scale: 0}), /scale/);

    const disabled = await editor({op:'setTrackEnabled', revision:0, scope:'root', track:'V2', enabled:false});
    assert.equal(disabled.transition.parked.frame, 3);
    assert.deepEqual(pixel(disabled.transition.parked), [0, 0, 0, 255]);
    // The session writes the switch as it is made.
    assert.equal(disabled.result.state.dirty, false);
    assert.equal(disabled.result.state.autosave, true);
    assert.equal((await session.hud(1, 3)).tile, null);
    assert.equal(await readFile(master, 'utf8'), original.replace('\n', '\ntrack V2 off\n'));
    const undo = await editor({op:'undo', revision:1});
    assert.deepEqual(pixel(undo.transition.parked), [0, 255, 0, 255]);
    assert.ok((await session.hud(2, 3)).tile);
    const redo = await editor({op:'redo', revision:2});
    assert.deepEqual(pixel(redo.transition.parked), [0, 0, 0, 255]);
    assert.equal((await editor({op:'save', revision:3})).result.dirty, false);
    assert.equal(await readFile(master, 'utf8'), original.replace('\n', '\ntrack V2 off\n'));
  } finally {
    await session.close();
  }
  const reopened = await NativeSession.open(bin, project, undefined, {editor:true});
  try {
    const state = await reopened.editor({op:'getState'});
    assert.equal(state.result.tracks.find(track => track.track === 'V2').enabled, false);
    assert.deepEqual(pixel(await reopened.seek(3, 1)), [0, 0, 0, 255]);
  } finally {
    await reopened.close();
  }
});

test('a placement slide installs each position, leaves one undo step and saves one row', { timeout: 30_000 }, async t => {
  const project = await mkdtemp(join(tmpdir(), 'n4-native-slide-'));
  const master = join(project, 'composition.timeline');
  const original = 'composition fps 24/1 size 64x36\n[0,12) V1 plate\n[0,4) V2 badge  # cue\n[8,12) V2 badge\n';
  await writeFile(master, original);
  await writeFile(join(project, 'plate.xml'), '<sequence background="#000000"/>');
  await writeFile(join(project, 'badge.xml'),
    '<sequence><rect x="12" y="8" width="22" height="12" fill="#00ff00"/></sequence>');
  t.after(() => rm(project, { recursive: true, force: true }));
  const session = await NativeSession.open(bin, project, undefined, {editor:true});
  async function editor(command) {
    const response = await session.editor(command);
    assert.ok(!response.error, JSON.stringify(response));
    return response;
  }
  const lit = picture => picture.rgba[(10 * picture.width + 16) * 4 + 1] === 255;
  try {
    assert.equal(lit(await session.seek(5, 1)), false);
    await editor({op:'select', revision:0, target:{kind:'placement', occurrence:'V2:badge@0'}});
    const began = await editor({op:'beginPlacementMove', revision:0, occurrence:'V2:badge@0'});
    assert.deepEqual(began.result.placementMove, {kind:'slide', occurrence:'V2:badge@0', track:'V2', from:0, range:[0,8]});
    const first = await editor({op:'updatePlacementMove', revision:0, start:2});
    assert.equal(first.transition.parked.frame, 5);
    assert.equal(lit(first.transition.parked), true);
    assert.deepEqual(first.result.change.damage.picture, {kind:'ranges', ranges:[[0,6]]});
    const span = [{path:'V2:badge@2', ranges:[[2,6]]}];
    assert.deepEqual(first.result.change.timeline, {kind:'known', occurrences:span, thumbnails:span});
    assert.deepEqual(first.result.state.selection, {kind:'placement', occurrence:'V2:badge@2'});
    assert.ok(session.document.snapshot.placements.some(placement => placement.path === 'V2:badge@2'));
    // Named, the track is taken as asked, and the reader refuses the overlap with the other badge.
    const blocked = await session.editor({op:'updatePlacementMove', revision:1, start:6, track:'V2'});
    assert.equal(blocked.error.code, 'operationFailed');
    const second = await editor({op:'updatePlacementMove', revision:1, start:4});
    assert.equal(second.result.state.placementMove.occurrence, 'V2:badge@4');
    const finished = await editor({op:'finishPlacementMove', revision:2});
    assert.deepEqual([finished.result.placementMove, finished.result.canUndo], [null, true]);
    // The drag is written when it is let go.
    assert.equal(await readFile(master, 'utf8'), original.replace('[0,4) V2 badge', '[4,8) V2 badge'));

    const undone = await editor({op:'undo', revision:2});
    assert.equal(lit(undone.transition.parked), false);
    assert.equal(undone.result.state.canUndo, true);
    assert.deepEqual(undone.result.state.selection, {kind:'placement', occurrence:'V2:badge@0'});
    const redone = await editor({op:'redo', revision:3});
    assert.equal(lit(redone.transition.parked), true);
    await editor({op:'save', revision:4});
    assert.equal(await readFile(master, 'utf8'), original.replace('[0,4) V2 badge', '[4,8) V2 badge'));

    const once = await editor({op:'movePlacement', revision:4, occurrence:'V2:badge@4', start:1});
    assert.equal(lit(once.transition.parked), false);
    assert.equal((await session.editor({op:'movePlacement', revision:5, occurrence:'V1:plate@0', start:1})).error.code,
      'unsupportedPlacement');
  } finally {
    await session.close();
  }
});

test('a shot reorder trades places as one undo step and leaves the overlay in film time', { timeout: 30_000 }, async t => {
  const project = await mkdtemp(join(tmpdir(), 'n4-native-reorder-'));
  const master = join(project, 'composition.timeline');
  const original = 'composition fps 24/1 size 64x36\n[0,4) V1 red\n[2,6) V2 badge\n[4,12) V1 blue\n';
  await writeFile(master, original);
  await writeFile(join(project, 'red.xml'), '<sequence background="#ff0000"/>');
  await writeFile(join(project, 'blue.xml'), '<sequence background="#0000ff"/>');
  await writeFile(join(project, 'badge.xml'),
    '<sequence><rect x="12" y="8" width="22" height="12" fill="#00ff00"/></sequence>');
  t.after(() => rm(project, { recursive: true, force: true }));
  const session = await NativeSession.open(bin, project, undefined, {editor:true});
  async function editor(command) {
    const response = await session.editor(command);
    assert.ok(!response.error, JSON.stringify(response));
    return response;
  }
  // The plate at the corner and the badge in the middle.
  const colors = picture => [0, (10 * picture.width + 16) * 4].map(at => [...picture.rgba.subarray(at, at + 3)]);
  try {
    assert.deepEqual(colors(await session.seek(3, 1)), [[255, 0, 0], [0, 255, 0]]);
    await editor({op:'select', revision:0, target:{kind:'placement', occurrence:'V1:blue@4'}});
    const began = await editor({op:'beginPlacementMove', revision:0, occurrence:'V1:blue@4'});
    assert.deepEqual(began.result.placementMove, {kind:'reorder', occurrence:'V1:blue@4', track:'V1', from:1, range:[0,1]});
    const front = await editor({op:'updatePlacementMove', revision:0, index:0});
    // Frame 3 now shows the blue shot. The badge is still on at frames 2 to 5.
    assert.deepEqual(colors(front.transition.parked), [[0, 0, 255], [0, 255, 0]]);
    assert.deepEqual(front.result.state.selection, {kind:'placement', occurrence:'V1:blue@0'});
    assert.deepEqual(front.result.change.timeline, {
      kind: 'known',
      occurrences: [{path:'V1:blue@0', ranges:[[0,8]]}, {path:'V1:red@8', ranges:[[8,12]]}],
      thumbnails: [{path:'V1:blue@0', ranges:[[0,8]]}, {path:'V1:red@8', ranges:[[8,12]]}],
    });
    assert.deepEqual(session.document.snapshot.placements.map(placement => placement.path),
      ['V1:blue@0', 'V2:badge@2', 'V1:red@8']);
    assert.equal((await session.editor({op:'updatePlacementMove', revision:1, start:3})).error.code, 'invalidRequest');
    const finished = await editor({op:'finishPlacementMove', revision:1});
    assert.deepEqual([finished.result.placementMove, finished.result.canUndo], [null, true]);
    const undone = await editor({op:'undo', revision:1});
    assert.deepEqual(colors(undone.transition.parked), [[255, 0, 0], [0, 255, 0]]);
    assert.deepEqual(undone.result.state.selection, {kind:'placement', occurrence:'V1:blue@4'});
    await editor({op:'redo', revision:2});
    await editor({op:'save', revision:3});
    assert.equal(await readFile(master, 'utf8'),
      'composition fps 24/1 size 64x36\n[0,8) V1 blue\n[2,6) V2 badge\n[8,12) V1 red\n');
    const once = await editor({op:'movePlacement', revision:3, occurrence:'V1:red@8', index:0});
    assert.deepEqual(colors(once.transition.parked), [[255, 0, 0], [0, 255, 0]]);
  } finally {
    await session.close();
  }
});

test('a tail trim parks on the edge frame, is one undo step and saves one row', { timeout: 30_000 }, async t => {
  const project = await mkdtemp(join(tmpdir(), 'n4-native-trim-'));
  const master = join(project, 'composition.timeline');
  const original = 'composition fps 24/1 size 64x36\n[0,12) V1 plate\n[0,8) V2 badge  # cue\n';
  await writeFile(master, original);
  await writeFile(join(project, 'plate.xml'), '<sequence background="#000000"/>');
  await writeFile(join(project, 'badge.xml'),
    '<sequence><rect x="12" y="8" width="22" height="12" fill="#00ff00"/></sequence>');
  t.after(() => rm(project, { recursive: true, force: true }));
  const session = await NativeSession.open(bin, project, undefined, {editor:true});
  async function editor(command) {
    const response = await session.editor(command);
    assert.ok(!response.error, JSON.stringify(response));
    return response;
  }
  const lit = picture => picture.rgba[(10 * picture.width + 16) * 4 + 1] === 255;
  try {
    assert.equal(lit(await session.seek(6, 1)), true);
    const began = await editor({op:'beginPlacementMove', revision:0, occurrence:'V2:badge@0', edge:'end'});
    assert.deepEqual(began.result.placementMove, {kind:'trim', edge:'end', occurrence:'V2:badge@0', track:'V2', from:8, range:[1,12]});
    // The parked picture is the last frame the overlay keeps.
    const cut = await editor({op:'updatePlacementMove', revision:0, end:4});
    assert.deepEqual([cut.transition.parked.frame, lit(cut.transition.parked), cut.result.state.frame], [3, true, 3]);
    assert.deepEqual(cut.result.change.damage.picture, {kind:'ranges', ranges:[[4,8]]});
    assert.deepEqual(cut.result.change.timeline,
      {kind:'known', occurrences:[{path:'V2:badge@0', ranges:[[0,4]]}], thumbnails:[]});
    assert.equal(lit(await session.seek(6, 2)), false);
    const grown = await editor({op:'updatePlacementMove', revision:1, end:11});
    assert.deepEqual([grown.transition.parked.frame, lit(grown.transition.parked)], [10, true]);
    assert.deepEqual(grown.result.change.timeline.thumbnails, [{path:'V2:badge@0', ranges:[[4,11]]}]);
    // An end past the last frame would make the film longer, which is allowed. An end at the start is not.
    assert.equal((await session.editor({op:'updatePlacementMove', revision:2, end:0})).error.code, 'operationFailed');
    await editor({op:'finishPlacementMove', revision:2});
    const undone = await editor({op:'undo', revision:2});
    assert.equal(undone.result.state.canUndo, false);
    await editor({op:'redo', revision:3});
    await editor({op:'save', revision:4});
    assert.equal(await readFile(master, 'utf8'), original.replace('[0,8) V2 badge', '[0,11) V2 badge'));
    const once = await editor({op:'movePlacement', revision:4, occurrence:'V2:badge@0', end:2});
    assert.equal(once.result.state.frame, 10);
  } finally {
    await session.close();
  }
});
