import assert from 'node:assert/strict';
import test from 'node:test';
import { TimelineController, bodyTop, magneticEditing, rowHeight, trackHeight, trackEditing } from '../src/timeline/index.ts';
import type { Inspection, SeekIntent } from '../src/timeline/index.ts';
import type { EditorState, EditorTarget, RevisionChange, TimelineChange } from '../src/client/types.ts';

const doc: Inspection = {
  name: 'Edit',
  fps: [24000, 1001],
  fontReport: { missingFamilies: [] },
  duration: 150,
  placements: [
    {
      path: 'V1:card@0',
      name: 'card',
      track: 'V1',
      definition: 'card',
      local: [0, 50],
      project: [0, 50],
    },
    {
      path: 'V1:card@100',
      name: 'card',
      track: 'V1',
      definition: 'card',
      local: [100, 150],
      project: [100, 150],
    },
  ],
  definitions: {
    card: {
      layers: [
        {
          name: 'Title',
          kind: 'text',
          start: 5,
          end: 25,
          children: [],
          tracks: [
            {
              name: 'opacity',
              keys: [
                { frame: 0, value: 0 },
                { frame: 4, value: 1 },
              ],
            },
          ],
        },
      ],
    },
  },
};

test('quick marker uses the selected clip only while the playhead is inside it', async () => {
  const snapshot = structuredClone(doc);
  snapshot.placements[0].in = 8;
  const target = {kind: 'placement', occurrence: snapshot.placements[0].path} as const;
  const state: EditorState = {
    sessionId: 'session', revision: 1, hudVersion: 1, frame: 12, scope: 'root',
    selection: target, selections: [target], selectionSource: null, hud: null, marquee: null, hover: null,
    placementMove: null, transform: null, handle: null, tracks: [],
    dirty: false, conflict: false, canUndo: false, canRedo: false,
  };
  const requests: unknown[] = [];
  const timeline = new TimelineController(snapshot, () => {}, undefined, {
    select() {}, enterScope() {}, setTrackEnabled() {},
    beginPlacementMove() {}, updatePlacementMove() {}, finishPlacementMove() {}, cancelPlacementMove() {},
    async addMarker(...request) { requests.push(request); },
  });
  timeline.setEditorState(state);
  await timeline.addMarkerAtPlayhead();
  timeline.setPlaybackFrame(50);
  await timeline.addMarkerAtPlayhead();
  assert.deepEqual(requests, [
    ['root', target.occurrence, {kind: 'point', at: {kind: 'frames', frame: 20}}],
    ['root', undefined, {kind: 'point', at: {kind: 'frames', frame: 50}}],
  ]);
});

test('projects the native pick and track state through the timeline without accepting local edits', () => {
  const snapshot = structuredClone(doc);
  const card = snapshot.definitions.card.layers[0];
  snapshot.definitions.card.layers = [
    { ...card, name: 'Camera', kind: 'camera', tracks: [] },
    {
      ...card, name: 'Group', kind: 'transform-group', authoredPath: [0], tracks: [],
      children: [{ ...card, authoredPath: [0, 0] }],
    },
  ];
  snapshot.definitions.overlay = {
    layers: [{ ...card, name: 'Badge', kind: 'rect', authoredPath: [0], tracks: [] }],
  };
  snapshot.placements.push({
    path: 'V2:overlay@0', name: 'overlay', track: 'V2', definition: 'overlay',
    local: [0, 150], project: [0, 150], enabled: false,
  });
  const selected: EditorTarget = { kind: 'layer', occurrence: 'V1:card@100', layers: [0, 0] };
  const badge: EditorTarget = { kind: 'layer', occurrence: 'V2:overlay@0', layers: [0] };
  const state: EditorState = {
    sessionId: 'session', revision: 3, hudVersion: 4, frame: 111, scope: 'root',
    selection: selected, selections: [selected], selectionSource: null, hud: null, marquee: null, hover: null,
    placementMove: null, transform: null, handle: null,
    tracks: [{ scope: 'root', track: 'V2', enabled: false, editable: true }],
    dirty: true, conflict: false, canUndo: true, canRedo: false,
  };
  const selections: (EditorTarget | EditorTarget[])[] = [];
  const scopes: string[] = [];
  const trackChanges: [string, string, boolean][] = [];
  const c = new TimelineController(snapshot, () => {}, undefined, {
    select: target => selections.push(target),
    enterScope: scope => scopes.push(scope),
    setTrackEnabled: (...request) => trackChanges.push(request),
    beginPlacementMove() {}, updatePlacementMove() {}, finishPlacementMove() {}, cancelPlacementMove() {},
  });
  c.resize(800, 360);
  c.setEditorState(state);
  const root = c.layout();
  const picture = root.rows.find(row => row.id === 'lane/V1')!;
  assert.deepEqual(picture.clips.map(clip => clip.selected), [false, true]);
  const picked = root.rows.find(row => row.selected)!;
  assert.deepEqual([picked.label, picked.range], ['Group › Title', [105, 125]]);
  c.selectRow(picked.id);
  assert.deepEqual(selections, [selected]);
  const first = picture.clips[0];
  const x = (first.right + first.x) / 2, y = picture.top + 4;
  c.pointerDown(x, y);
  assert.deepEqual(selections, [selected]);
  c.pointerUp(x, y);
  assert.deepEqual(selections.at(-1), { kind: 'placement', occurrence: 'V1:card@0' });
  assert.equal(c.layout().rows.find(row => row.id === 'lane/V1')!.clips[1].selected, true);
  c.toggleTrack('lane/V2');
  assert.deepEqual(trackChanges, [['root', 'V2', true]]);
  assert.equal(c.layout().rows.find(row => row.id === 'lane/V2')?.track?.enabled, false);
  c.setEditorState({ ...state, hudVersion: 5, selections: [selected, badge] });
  const multi = c.layout();
  // The overlay lane lies above the shots, so its rows come first.
  assert.deepEqual(multi.rows.flatMap(row => row.clips.filter(clip => clip.selected).map(clip => clip.placement.path)),
    ['V2:overlay@0', 'V1:card@100']);
  assert.deepEqual(multi.rows.filter(row => row.selected).map(row => row.target), [badge, selected]);
  assert.equal(new Set(multi.rows.map(row => row.id)).size, multi.rows.length);
  c.enter('V1:card@100');
  assert.deepEqual(scopes, ['V1:card@100']);
  assert.equal(c.layout().scopePath, '');
  c.setEditorState({ ...state, hudVersion: 6, scope: 'V1:card@100', tracks: [] });
  assert.equal(c.layout().rows.find(row => row.id === 'layer/1/0')?.selected, true);
});

test('a key of the selected layer is drawn under its clip and follows the pointer until the engine has moved it', async () => {
  const snapshot = structuredClone(doc);
  snapshot.definitions.card.layers = [{ ...snapshot.definitions.card.layers[0]!, authoredPath: [0], tracks: [] }];
  const layer = { occurrence: 'V1:card@100', layers: [0] };
  const selected: EditorTarget = { kind: 'layer', ...layer };
  const other: EditorTarget = { kind: 'layer', occurrence: 'V1:card@0', layers: [0] };
  const state: EditorState = {
    sessionId: 'session', revision: 3, hudVersion: 4, frame: 111, scope: 'root',
    selection: selected, selections: [selected, other], selectionSource: null, hud: null, marquee: null, hover: null,
    placementMove: null, transform: null, handle: null, tracks: [],
    dirty: false, conflict: false, canUndo: false, canRedo: false,
  };
  const moves: [string, number, number][] = [];
  const selections: (EditorTarget | EditorTarget[])[] = [];
  let moved = () => {};
  const seeks: SeekIntent[] = [];
  const c = new TimelineController(snapshot, seek => seeks.push(seek), undefined, {
    select: target => selections.push(target), enterScope() {}, setTrackEnabled() {},
    beginPlacementMove() {}, updatePlacementMove() {}, finishPlacementMove() {}, cancelPlacementMove() {},
    moveKey(_, property, frame, to) {
      moves.push([property, frame, to]);
      return new Promise<void>(resolve => { moved = resolve; });
    },
  });
  c.resize(800, 360);
  c.setEditorState(state);
  assert.equal(c.layout().rows.filter(row => row.kind === 'property').length, 0);
  c.setLayerKeys([{ layer, properties: [
    { name: 'position', label: 'Position', frames: [110, 120] },
    { name: 'rotation', label: 'Rotation', frames: [115] },
  ] }]);
  const tracks = () => c.layout().rows.filter(row => row.kind === 'property');
  assert.deepEqual(tracks().map(row => [row.label, row.keys.map(key => key.frame)]),
    [['Position', [110, 120]], ['Rotation', [115]]]);
  // A press holds the key and parks the playhead on it.
  const [position] = tracks();
  const mark = position!.keys[1]!;
  const y = position!.top + position!.height / 2;
  c.pointerDown(mark.x, y);
  assert.deepEqual(seeks.at(-1), { frame: 120, phase: 'exact' });
  assert.deepEqual(c.heldKey, { layer, property: 'position', frame: 120 });
  assert.ok(c.dragging && !c.movingKey);
  // Past the threshold the mark follows the pointer, and the engine has heard nothing.
  const frame = c.frameToX(1) - c.frameToX(0);
  c.pointerMove(mark.x + 2, y);
  assert.equal(tracks()[0]!.keys[1]!.x, mark.x);
  c.pointerMove(mark.x + 6 * frame, y);
  assert.ok(c.movingKey);
  assert.equal(tracks()[0]!.keys[1]!.x, c.frameToX(126));
  assert.deepEqual(moves, []);
  // Let go, the engine is asked once and the mark stays until the keys arrive.
  c.pointerUp(mark.x + 6 * frame, y);
  assert.deepEqual(moves, [['position', 120, 126]]);
  assert.deepEqual(selections, []);
  assert.ok(!c.dragging);
  assert.equal(tracks()[0]!.keys[1]!.x, c.frameToX(126));
  c.setLayerKeys([{ layer, properties: [{ name: 'position', label: 'Position', frames: [110, 126] }] }]);
  moved();
  await Promise.resolve();
  assert.deepEqual(tracks()[0]!.keys.map(key => [key.frame, key.held ?? false]), [[110, false], [126, true]]);
  assert.deepEqual(c.heldKey, { layer, property: 'position', frame: 126 });
  // Escape puts a dragged mark back, and a press elsewhere lets go of the key.
  const again = tracks()[0]!.keys[0]!;
  c.pointerDown(again.x, y);
  c.pointerMove(again.x + 8 * frame, y);
  assert.equal(c.keyboard('Escape'), true);
  c.pointerUp();
  assert.equal(tracks()[0]!.keys[0]!.x, c.frameToX(110));
  assert.equal(moves.length, 1);
  assert.deepEqual(selections, []);
  c.pointerDown(again.x + 200, bodyTop + 4);
  c.pointerUp(again.x + 200, bodyTop + 4);
  assert.equal(c.heldKey, null);
  // A completed tap narrows the layer selection.
  c.pointerDown(tracks()[0]!.keys[0]!.x, y);
  assert.deepEqual(selections, []);
  c.pointerUp(tracks()[0]!.keys[0]!.x, y);
  assert.deepEqual(selections, [selected]);
  const held = () => c.heldKey;
  assert.equal(held()?.frame, 110);
  // The layer can leave the selection before the host receives its new key list.
  c.setEditorState({ ...state, hudVersion: 5, selection: other, selections: [other] });
  assert.equal(c.heldKey, null);
  c.setLayerKeys([]);
  assert.equal(c.heldKey, null);
  assert.equal(tracks().length, 0);
});

test('accepted change marks name the two uses, preserve gaps and expose a one-frame change when zoomed out', () => {
  const card0 = 'V1:card@0', card1 = 'V1:card@100', child = card1 + '/V2:detail@1';
  const snapshot = structuredClone(doc);
  snapshot.placements[1]!.children = [{path: child, name: 'detail', track: 'V2',
    local: [1, 12], project: [101, 112]}];
  snapshot.placements.push({path:'V2:overlay@0', name:'overlay', track:'V2',
    local:[0,150], project:[0,150]});
  const seeks: SeekIntent[] = [];
  const c = new TimelineController(snapshot, seek => seeks.push(seek));
  c.resize(200, 300);
  const change = (timeline: TimelineChange): RevisionChange => ({fromRevision: 1, toRevision: 2,
    damage: {picture: {kind: 'ranges', ranges: [[10, 12], [101, 102]]}, audio: {kind: 'none'}}, timeline});
  c.replace(snapshot, change({kind:'known', thumbnails:[], occurrences:[
    {path:card0, ranges:[[10,12]]}, {path:child, ranges:[[101,102]]},
  ]}));
  const lane = (track: string) => c.layout().rows.find(row => row.id === 'lane/' + track)!;
  const [first, second] = lane('V1').clips;
  assert.deepEqual(first!.changedRanges, [[10,12]]);
  assert.deepEqual(second!.changedRanges, [[101,102]]);
  assert.deepEqual(lane('V2').clips[0]!.changedRanges, []);
  assert.deepEqual(c.layout().rulerChanges, []);
  const [left, right] = c.markBounds([101,102], second)!;
  assert.equal(right - left, 3);
  const x = right - 0.1, y = lane('V1').top + trackHeight - 5;
  assert.equal(c.hitTest(x, y)?.kind, 'clip');
  c.pointerDown(x, y);
  assert.deepEqual(seeks.at(-1), {frame: c.frameAt(x), phase: 'exact'});
  assert.deepEqual(c.selection, {id: card1});
  c.enter(card1);
  assert.deepEqual(c.layout().rulerChanges, [[101,102]]);
  assert.deepEqual(c.layout().rows[0]!.clips[0]!.changedRanges, [[101,102]]);
  c.replace(snapshot, change({kind: 'known', occurrences: [], thumbnails: []}));
  assert.deepEqual(c.layout().rulerChanges, []);
  assert.deepEqual(c.layout().rows[0]!.clips[0]!.changedRanges, []);
  c.up();
  c.replace(snapshot, change({kind: 'unknown'}));
  assert.deepEqual(c.layout().rulerChanges, [[10,12],[101,102]]);
  assert.ok(c.layout().rows.flatMap(row => row.clips).every(clip => !clip.changedRanges.length));
});

test('selection, shared definitions and local keys follow the selected occurrence', () => {
  const seeks: SeekIntent[] = [];
  const c = new TimelineController(doc, (intent) => seeks.push(intent));
  c.resize(900, 300);
  const clip = c.layout().rows[0].clips[1];
  const x = (clip.x + clip.right) / 2, y = 64;
  c.pointerDown(x, y);
  c.pointerUp(x, y, 0);
  c.pointerDown(x, y);
  c.pointerUp(x, y, 100);
  assert.equal(c.layout().scopePath, clip.placement.path);
  assert.deepEqual(c.layout().rows[0].range, [105, 125]);
  c.pointerDown(10, c.layout().rows[0].top + 10);
  const row = c.layout().rows[1];
  assert.deepEqual(
    row.keys.map((k) => k.frame),
    [105, 109],
  );
  c.pointerDown(row.keys[1].x, row.top + 10);
  assert.deepEqual(seeks.at(-1), { frame: 109, phase: 'exact' });
  const use = c.layout().buttons.find((b) => b.action === 'nextUse')!;
  c.pointerDown(use.x + 1, 10);
  assert.equal(c.layout().scopePath, 'V1:card@0');
  assert.deepEqual(seeks.at(-1), { frame: 9, phase: 'exact' });
});

test('a pressed overlay or sound clip follows the pointer at once and settles on the engine', async () => {
  const snapshot = structuredClone(doc);
  snapshot.placements.push(
    { path: 'V2:badge@20', name: 'badge', track: 'V2', local: [20, 60], project: [20, 60] },
    { path: 'V2:badge@120', name: 'badge', track: 'V2', local: [120, 150], project: [120, 150] },
    { path: 'A1:cue@0', name: 'cue', track: 'A1', local: [0, 40], project: [0, 40] },
  );
  const state: EditorState = {
    sessionId: 'session', revision: 0, hudVersion: 0, frame: 0, scope: 'root',
    selection: null, selections: [], selectionSource: null, hud: null, marquee: null, hover: null,
    placementMove: null, transform: null, handle: null, tracks: [], dirty: false, conflict: false, canUndo: false, canRedo: false,
  };
  const calls: unknown[][] = [];
  const record = (name: string) => (...args: unknown[]) => { calls.push([name, ...args]); };
  let settle = () => {};
  const settled = (name: string) => () => {
    calls.push([name]);
    return new Promise<void>(resolve => { settle = resolve; });
  };
  const c = new TimelineController(snapshot, () => {}, undefined, {
    select: record('select'), enterScope: record('enterScope'), setTrackEnabled: record('track'),
    beginPlacementMove: record('begin'), updatePlacementMove: record('update'),
    finishPlacementMove: settled('finish'), cancelPlacementMove: settled('cancel'),
  });
  c.resize(810, 360);
  c.setEditorState(state);
  const take = () => calls.splice(0);
  const row = (track: string) => c.layout().rows.find(item => item.id === 'lane/' + track)!;
  const lane = (track: string) => row(track).top + 4;
  // The clip in the hand is painted last. Find the first badge by position.
  const badge = () => row('V2').clips.toSorted((a, b) => a.x - b.x)[0];
  const shown = () => [c.frameAt(badge().x), badge().shift];
  assert.equal(c.layout().pixelsPerFrame, 4);
  const grab = c.frameToX(30);

  // A click selects and parks without starting an edit.
  c.pointerDown(grab, lane('V2'));
  assert.deepEqual(calls, []);
  assert.equal(c.dragging, true);
  c.pointerMove(grab + 3);
  c.pointerUp(grab + 3, lane('V2'));
  assert.deepEqual(take(), [['select', { kind: 'placement', occurrence: 'V2:badge@20' }]]);
  assert.deepEqual([c.dragging, c.moving, c.cursor, badge().shift], [false, false, 30, undefined]);

  // The clip is drawn under the pointer before the engine has answered anything.
  c.pointerDown(grab, lane('V2'));
  c.pointerMove(grab + 40);
  assert.deepEqual([take(), c.moving], [[['begin', 'V2:badge@20'], ['update', { start: 30 }]], true]);
  assert.deepEqual(shown(), [30, 10]);
  // It goes anywhere in its scope, past its lane neighbor, up to the range the engine returns.
  c.pointerMove(grab + 1000);
  assert.deepEqual([take(), shown()], [[['update', { start: 110 }]], [110, 90]]);
  c.setEditorState({ ...state, hudVersion: 1, placementMove: { kind: 'slide', occurrence: 'V2:badge@20', track: 'V2', from: 20, range: [0, 70] } });
  c.pointerMove(grab + 999);
  c.pointerMove(grab - 1000);
  assert.deepEqual([take(), shown()], [[['update', { start: 70 }], ['update', { start: 0 }]], [0, -20]]);

  // An accepted revision moves the placement. The drawn clip stays with the pointer.
  const accept = (start: number) => {
    const next = structuredClone(snapshot);
    Object.assign(next.placements[2], { path: 'V2:badge@' + start, local: [start, start + 40], project: [start, start + 40] });
    // The viewer names the address the engine gave the clip in the hand.
    c.replace(next, undefined, next.placements[2].path);
    return next.placements[2].path;
  };
  c.pointerMove(grab + 40);
  accept(0);
  assert.deepEqual([shown(), badge().placement.path], [[30, 30], 'V2:badge@0']);

  // A release holds the last position until the engine has it.
  c.pointerUp(grab + 20);
  assert.deepEqual([take(), c.dragging, shown()], [[['update', { start: 30 }], ['update', { start: 25 }], ['finish']], false, [25, 25]]);
  const path = accept(25);
  c.setEditorState({ ...state, hudVersion: 2, selection: null });
  assert.deepEqual(shown(), [25, 0]);
  settle();
  await Promise.resolve().then(() => {});
  assert.deepEqual([c.frameAt(badge().x), badge().shift, path], [25, undefined, 'V2:badge@25']);

  // Losing the pointer or pressing Escape draws the clip where it began while the engine restores it.
  c.pointerDown(c.frameToX(30), lane('V2'));
  c.pointerMove(c.frameToX(30) + 32);
  c.pointerUp();
  assert.deepEqual([take(), shown()], [[['begin', 'V2:badge@25'], ['update', { start: 33 }], ['cancel']], [25, 0]]);
  settle();
  await Promise.resolve().then(() => {});
  c.pointerDown(c.frameToX(10), lane('A1'));
  c.pointerMove(c.frameToX(10) + 8);
  assert.equal(c.keyboard('Escape'), true);
  c.pointerMove(c.frameToX(10) + 80);
  c.pointerUp(c.frameToX(10) + 80);
  assert.deepEqual([take(), c.dragging], [[['begin', 'A1:cue@0'], ['update', { start: 2 }], ['cancel']], false]);
  settle();
  await Promise.resolve().then(() => {});

  // A gesture the engine ended, such as after an external reload, stops following.
  c.pointerDown(c.frameToX(10), lane('A1'));
  c.pointerMove(c.frameToX(10) + 16);
  c.setEditorState({ ...state, hudVersion: 3, placementMove: { kind: 'slide', occurrence: 'A1:cue@4', track: 'A1', from: 0, range: [0, 110] } });
  c.setEditorState({ ...state, hudVersion: 4 });
  c.pointerMove(c.frameToX(10) + 80);
  c.pointerUp(c.frameToX(10) + 80);
  assert.deepEqual([take(), c.dragging, row('A1').clips[0].shift], [[['begin', 'A1:cue@0'], ['update', { start: 4 }]], false, undefined]);

});

test('a placement with an in-point shows its layers and keys from that frame on', () => {
  // The card's title runs over its frames 5 to 25 and has keys at its own frames 0 and 4.
  const snapshot = structuredClone(doc);
  snapshot.placements[1] = { ...snapshot.placements[1], in: 7 };
  const c = new TimelineController(snapshot, () => {});
  c.resize(810, 360);
  c.enter('V1:card@100');
  c.toggleLayer('layer/0');
  const rows = c.layout().rows;
  // Seven frames of the definition lie before the placement, so everything is seven frames earlier
  // and what falls before film frame 100 is not shown.
  assert.deepEqual(rows.find(row => row.id === 'layer/0')!.range, [100, 118]);
  assert.deepEqual(rows.find(row => row.id === 'layer/0/t0')!.keys.map(key => key.frame), [102]);
  c.enter('V1:card@0');
  c.toggleLayer('layer/0');
  assert.deepEqual(c.layout().rows.find(row => row.id === 'layer/0')!.range, [5, 25]);
  assert.deepEqual(c.layout().rows.find(row => row.id === 'layer/0/t0')!.keys.map(key => key.frame), [5, 9]);
});

test('the end of an overlay or sound is a handle that trims it under the pointer', async () => {
  const snapshot = structuredClone(doc);
  snapshot.placements.push(
    { path: 'V2:badge@20', name: 'badge', track: 'V2', local: [20, 60], project: [20, 60] },
    { path: 'V2:badge@120', name: 'badge', track: 'V2', local: [120, 150], project: [120, 150] },
  );
  const state: EditorState = {
    sessionId: 'session', revision: 0, hudVersion: 0, frame: 5, scope: 'root',
    selection: null, selections: [], selectionSource: null, hud: null, marquee: null, hover: null,
    placementMove: null, transform: null, handle: null, tracks: [], dirty: false, conflict: false, canUndo: false, canRedo: false,
  };
  const calls: unknown[][] = [];
  const record = (name: string) => (...args: unknown[]) => { calls.push([name, ...args]); };
  let settle = () => {};
  const settled = (name: string) => () => {
    calls.push([name]);
    return new Promise<void>(resolve => { settle = resolve; });
  };
  const seeks: SeekIntent[] = [];
  const c = new TimelineController(snapshot, seek => seeks.push(seek), undefined, {
    select: record('select'), enterScope: record('enterScope'), setTrackEnabled: record('track'),
    beginPlacementMove: record('begin'), updatePlacementMove: record('update'),
    finishPlacementMove: settled('finish'), cancelPlacementMove: settled('cancel'),
  });
  c.resize(810, 360);
  c.setEditorState(state);
  const take = () => calls.splice(0);
  const row = () => c.layout().rows.find(item => item.id === 'lane/V2')!;
  const y = row().top + 4;
  const badge = () => row().clips.toSorted((a, b) => a.x - b.x)[0];
  const end = () => (badge().right - c.frameToX(0)) / 4;
  const edge = c.frameToX(60) - 3;

  // Only the last few pixels of the clip are the handle, and the base picture has none.
  assert.equal(c.hitTest(edge, y)?.kind, 'edge');
  assert.equal(c.hitTest(c.frameToX(60) - 10, y)?.kind, 'clip');
  assert.equal(c.hitTest(c.frameToX(50) - 3, c.layout().rows[0].top + 4)?.kind, 'clip');

  // A click on the handle selects without moving the playhead.
  c.pointerDown(edge, y);
  assert.deepEqual(take(), []);
  c.pointerUp(edge, y);
  assert.deepEqual([take(), seeks, c.cursor], [[['select', { kind: 'placement', occurrence: 'V2:badge@20' }]], [], 5]);
  // A small tap spanning the grip boundary still selects the same clip.
  const grip = c.frameToX(60) - 5, body = grip - 2;
  assert.equal(c.hitTest(grip, y)?.kind, 'edge');
  assert.equal(c.hitTest(body, y)?.kind, 'clip');
  c.pointerDown(grip, y);
  c.pointerUp(body, y);
  assert.deepEqual(take(), [['select', { kind: 'placement', occurrence: 'V2:badge@20' }]]);
  // Escape disarms the press even before the pointer crosses the drag threshold.
  c.pointerDown(edge, y);
  c.keyboard('Escape');
  c.pointerMove(edge - 40, y);
  c.pointerUp(edge - 40, y);
  assert.deepEqual(take(), []);
  // The edge then follows the pointer as one trim.
  c.pointerDown(edge, y);
  c.pointerMove(edge - 40);
  assert.deepEqual([take(), c.trimming, end(), badge().grow, c.cursor],
    [[['begin', 'V2:badge@20', 'end', 'trim'], ['update', { end: 50 }]], true, 50, -10, 49]);
  // It stops at the next clip on its lane and one frame after its own start.
  c.pointerMove(edge + 1000);
  c.pointerMove(edge - 1000);
  assert.deepEqual([take(), end(), c.cursor], [[['update', { end: 120 }], ['update', { end: 21 }]], 21, 20]);

  // An older answer from the engine does not pull the playhead off the edge.
  c.setEditorState({ ...state, hudVersion: 1, frame: 49,
    placementMove: { kind: 'trim', edge: 'end', occurrence: 'V2:badge@20', track: 'V2', from: 60, range: [21, 120] } });
  assert.equal(c.cursor, 20);
  c.pointerUp(edge - 80);
  assert.deepEqual([take(), c.dragging, end()], [[['update', { end: 40 }], ['finish']], false, 40]);
  // The engine accepts the end. The clip no longer needs its own drawing.
  const next = structuredClone(snapshot);
  Object.assign(next.placements[2], { local: [20, 40], project: [20, 40] });
  c.replace(next, undefined, 'V2:badge@20');
  c.setEditorState({ ...state, hudVersion: 2, frame: 39 });
  settle();
  await Promise.resolve().then(() => {});
  assert.deepEqual([end(), badge().grow, c.cursor], [40, undefined, 39]);

  // Escape draws the old end again while the engine restores it.
  c.pointerDown(c.frameToX(40) - 3, y);
  c.pointerMove(c.frameToX(40) + 37);
  assert.equal(c.keyboard('Escape'), true);
  assert.deepEqual([take(), end()], [[['begin', 'V2:badge@20', 'end', 'trim'], ['update', { end: 50 }], ['cancel']], 40]);
});

test('a pressed shot lifts, the others make room, and it drops into the nearest gap', async () => {
  const shot = (name: string, start: number, end: number) =>
    ({ path: `V1:${name}@${start}`, name, track: 'V1', local: [start, end], project: [start, end] }) as Inspection['placements'][number];
  const film = (...placements: Inspection['placements']): Inspection =>
    ({ name: 'Film', fps: [30, 1], duration: 150, definitions: {}, placements, fontReport: { missingFamilies: [] } });
  const state: EditorState = {
    sessionId: 'session', revision: 0, hudVersion: 0, frame: 0, scope: 'root',
    selection: null, selections: [], selectionSource: null, hud: null, marquee: null, hover: null,
    placementMove: null, transform: null, handle: null, tracks: [], dirty: false, conflict: false, canUndo: false, canRedo: false,
  };
  const calls: unknown[][] = [];
  const record = (name: string) => (...args: unknown[]) => { calls.push([name, ...args]); };
  let settle = () => {};
  const settled = (name: string) => () => {
    calls.push([name]);
    return new Promise<void>(resolve => { settle = resolve; });
  };
  const c = new TimelineController(
    film(shot('a', 0, 30), shot('b', 30, 90), shot('c', 90, 150),
      { path: 'V2:badge@20', name: 'badge', track: 'V2', local: [20, 60], project: [20, 60] }),
    () => {}, undefined, {
      select: record('select'), enterScope: record('enterScope'), setTrackEnabled: record('track'),
      beginPlacementMove: record('begin'), updatePlacementMove: record('update'),
      finishPlacementMove: settled('finish'), cancelPlacementMove: settled('cancel'),
    });
  c.resize(810, 360);
  c.setEditorState(state);
  const take = () => calls.splice(0).filter(([name]) => name !== 'select');
  const rows = () => c.layout().rows;
  // The overlay lane lies above the shots while the film has an overlay.
  const top = () => rows().find(row => row.id === 'lane/V1')!.top + 4;
  let y = top();
  // Each shot as drawn: its first frame, and whether it is the one in the hand.
  const drawn = () => Object.fromEntries(rows().find(row => row.id === 'lane/V1')!.clips
    .map(clip => [clip.placement.name, clip.lifted ? [c.frameAt(clip.x), 'lifted'] : c.frameAt(clip.x)]));
  const grab = c.frameToX(10);

  // Short of the next gap the lifted shot floats and nothing else has moved.
  c.pointerDown(grab, y);
  c.pointerMove(grab + 60);
  assert.deepEqual([take(), drawn()], [[['begin', 'V1:a@0']], { a: [15, 'lifted'], b: 30, c: 90 }]);
  // Nearer the gap after `b`: `b` closes up at once, before the engine has moved anything.
  c.pointerMove(grab + 140);
  assert.deepEqual([take(), drawn()], [[['update', { index: 1 }]], { a: [35, 'lifted'], b: 0, c: 90 }]);
  assert.equal(rows().find(row => row.id === 'lane/V1')!.clips.at(-1)!.placement.name, 'a');
  // The overlay keeps its film time.
  assert.equal(c.frameAt(rows().find(row => row.id === 'lane/V2')!.clips[0].x), 20);

  // The engine accepts the step. Nothing on screen moves.
  c.replace(film(shot('b', 0, 60), shot('a', 60, 90), shot('c', 90, 150)), undefined, 'V1:a@60');
  assert.deepEqual(drawn(), { a: [35, 'lifted'], b: 0, c: 90 });
  c.pointerMove(grab + 1000);
  assert.deepEqual([take(), drawn()], [[['update', { index: 2 }]], { a: [120, 'lifted'], b: 0, c: 60 }]);
  c.pointerMove(grab + 420);
  assert.deepEqual([take(), drawn()], [[], { a: [105, 'lifted'], b: 0, c: 60 }]);

  // On release it drops into the open gap and holds there until the engine has it.
  c.pointerUp(grab + 420);
  assert.deepEqual([take(), c.dragging, drawn()], [[['finish']], false, { a: [120, 'lifted'], b: 0, c: 60 }]);
  c.replace(film(shot('b', 0, 60), shot('c', 60, 120), shot('a', 120, 150)), undefined, 'V1:a@120');
  settle();
  await Promise.resolve().then(() => {});
  assert.deepEqual(drawn(), { a: 120, b: 0, c: 60 });

  // Escape opens the first gap again while the engine restores the order.
  y = top();
  c.pointerDown(c.frameToX(130), y);
  c.pointerMove(c.frameToX(130) - 400);
  assert.deepEqual([take(), drawn()], [[['begin', 'V1:a@120'], ['update', { index: 0 }]], { a: [20, 'lifted'], b: 30, c: 90 }]);
  assert.equal(c.keyboard('Escape'), true);
  assert.deepEqual([take(), drawn()], [[['cancel']], { a: [120, 'lifted'], b: 0, c: 60 }]);
  settle();
  await Promise.resolve().then(() => {});

  // A scope with a single shot has nowhere to move it.
  const alone = new TimelineController(film(shot('a', 0, 150)), () => {}, undefined, {
    select() {}, enterScope() {}, setTrackEnabled() {},
    beginPlacementMove: record('begin'), updatePlacementMove: record('update'),
    finishPlacementMove: record('finish'), cancelPlacementMove: record('cancel'),
  });
  alone.resize(810, 360);
  alone.pointerDown(alone.frameToX(10), y);
  alone.pointerMove(alone.frameToX(100));
  alone.pointerUp(alone.frameToX(100));
  assert.deepEqual([take(), alone.dragging], [[], false]);
});

test('drag keeps an immediate cursor and commits a clamped exact release', () => {
  const events: SeekIntent[] = [];
  const c = new TimelineController(doc, (event) => events.push(event));
  c.resize(810, 250);
  c.pointerDown(c.frameToX(20) + 0.5, 42);
  c.pointerMove(c.frameToX(31) + 0.5);
  c.setPlaybackFrame(10);
  assert.equal(c.cursor, 31);
  c.pointerMove(c.frameToX(31) + 0.5);
  c.pointerUp(1000);
  assert.deepEqual(events, [
    { frame: 20, phase: 'scrub' },
    { frame: 31, phase: 'scrub' },
    { frame: 149, phase: 'exact' },
  ]);
  c.keyboard('ArrowRight');
  assert.equal(c.cursor, 149);
  c.keyboard('Home');
  assert.equal(c.cursor, 0);
});

test('zoom, pan and reopened occurrences keep coordinates in range', () => {
  const c = new TimelineController(doc, () => {});
  c.resize(800, 200);
  c.enter('V1:card@100');
  c.zoom(0.5, 125);
  assert.equal(c.layout().visible[1] - c.layout().visible[0], 25);
  c.pan(10000);
  assert.deepEqual(c.layout().visible, [125, 150]);
  assert.equal(c.frameAt(c.frameToX(130) + 0.2), 130);
  c.replace({ ...doc, placements: [doc.placements[0]] });
  assert.equal(c.layout().scopePath, '');
  assert.deepEqual(c.layout().visible, [0, 150]);
});

test('repeated pointer zoom keeps the exact time under the pointer', () => {
  const c = new TimelineController(doc, () => {});
  const anchor = 91.75;
  const x = c.frameToX(anchor);
  for (let i = 0; i < 20; i++) {
    c.zoomAt(0.87, x);
    assert.ok(Math.abs(c.frameToX(anchor) - x) < 1e-7);
  }
  c.zoomAt(0.01, x);
  assert.ok(Math.abs(c.frameToX(anchor) - x) < 1e-7);
  const { gutter, width } = c.layout();
  assert.equal(c.frameAt(gutter), 91);
  assert.equal(c.frameAt(width), 92);
  c.pan(0.25);
  assert.ok(Math.abs(c.frameToX(anchor) - (x - 0.25)) < 1e-7);

  c.fit();
  const boundary = c.frameToX(83);
  for (let i = 0; i < 20; i++) {
    c.zoomAt(0.87, boundary);
    assert.equal(c.frameAt(boundary), 83);
  }
});

test('refresh preserves inspection at a surviving occurrence and drops a removed key', () => {
  const c = new TimelineController(doc, () => {});
  c.enter('V1:card@100');
  c.selectRow('layer/0');
  c.zoom(0.5, 112);
  const visible = c.layout().visible;
  const opacity = c.layout().rows[1]!;
  c.pointerDown(opacity.keys.find(k => k.frame === 109)!.x, opacity.top + 5);
  assert.deepEqual(c.selection, {id: 'layer/0/t0', frame: 109});
  const changed = structuredClone(doc);
  changed.definitions.card!.layers[0]!.tracks[0]!.keys[1]!.value = 0.5;
  c.replace(changed);
  assert.deepEqual(c.layout().visible, visible);
  assert.equal(c.layout().rows[0]!.expanded, true);
  assert.deepEqual(c.selection, {id: 'layer/0/t0', frame: 109});
  const retimed = structuredClone(changed);
  retimed.definitions.card!.layers[0]!.tracks[0]!.keys[1]!.frame++;
  c.replace(retimed);
  assert.equal(c.selection, null);
  assert.equal(c.cursor, 109);
  const replaced = structuredClone(retimed);
  replaced.definitions.card!.layers[0]!.name = 'Another layer';
  c.replace(replaced);
  assert.equal(c.layout().rows[0]!.expanded, false);
});

test('skimming follows the pointer without moving the parked timeline cursor', () => {
  const peeks: (number | null)[] = [];
  const seeks: SeekIntent[] = [];
  const timeline = new TimelineController(doc, intent => seeks.push(intent), frame => peeks.push(frame));
  timeline.setPlaybackFrame(20);
  const x = (frame: number) => timeline.frameToX(frame + 0.5);
  timeline.skimAt(x(32));
  timeline.skimAt(x(32));
  assert.equal(timeline.cursor, 20);
  assert.equal(timeline.skimFrame, 32);
  assert.deepEqual(seeks, []);
  timeline.zoomAt(0.5, x(32));
  timeline.pan(200);
  assert.ok(timeline.layout().visible[0] > 32);
  assert.equal(timeline.skimFrame, 32);
  assert.deepEqual(peeks, [32]);
  timeline.skimAt(x(50));
  assert.equal(timeline.skimFrame, 50);
  timeline.fit();
  assert.equal(timeline.skimFrame, 50);
  timeline.clearSkim();
  timeline.setSkimmingEnabled(false);
  timeline.skimAt(x(40));
  assert.deepEqual(peeks, [32, 50, null]);
  timeline.setSkimmingEnabled(true);
  timeline.skimAt(x(40));
  timeline.beginScrub(x(40));
  timeline.pointerUp();
  assert.equal(timeline.skimFrame, null);
  assert.equal(timeline.cursor, 40);
  assert.deepEqual(peeks, [32, 50, null, 40]);
  assert.deepEqual(seeks, [{ frame: 40, phase: 'scrub' }, { frame: 40, phase: 'exact' }]);
});

test('only visible rows can be hit; tracks come from the document', () => {
  const c = new TimelineController(
    {
      ...doc,
      placements: [...doc.placements, { ...doc.placements[0], track: 'V47', path: 'V47:card@0' }],
    },
    () => {},
  );
  c.resize(900, 82);
  // A higher video track lies above a lower one.
  assert.deepEqual(
    c.layout().rows.map((r) => r.label),
    ['V47'],
  );
  c.scrollRows(trackHeight);
  assert.deepEqual(
    c.layout().rows.map((r) => r.label),
    ['V1'],
  );
  assert.equal(c.hitTest(c.frameToX(51), 80)?.kind, 'time');
  const clip = c.hitTest(c.frameToX(49) + 0.2, 80);
  assert.equal(clip?.kind, 'clip');
  const hitEnd = c.hitTest(c.frameToX(50), 80);
  assert.equal(hitEnd?.kind, 'time');
});

test('picture and sound lanes share scroll and hit-test geometry', () => {
  const placement = doc.placements[0];
  const controller = new TimelineController({
    ...doc,
    placements: [
      placement,
      { ...placement, track: 'A1', path: 'A1:card@0' },
      { ...placement, track: 'V2', path: 'V2:card@0' },
    ],
  }, () => {});
  controller.resize(900, bodyTop + 2 * trackHeight);
  assert.deepEqual(controller.layout().rows.map(row => [row.kind, row.top, row.height]), [
    ['lane', bodyTop, trackHeight],
    ['lane', bodyTop + trackHeight, trackHeight],
  ]);
  const lastOverlayPixel = controller.hitTest(10, bodyTop + trackHeight - 1);
  assert.equal(lastOverlayPixel?.kind === 'row' ? lastOverlayPixel.row.label : null, 'V2');
  const firstMainPicturePixel = controller.hitTest(10, bodyTop + trackHeight);
  assert.equal(firstMainPicturePixel?.kind === 'row' ? firstMainPicturePixel.row.label : null, 'V1');
  controller.scrollRows(999);
  assert.deepEqual(controller.layout().rows.map(row => [row.label, row.top, row.height]), [
    ['V1', bodyTop, trackHeight],
    ['A1', bodyTop + trackHeight, trackHeight],
  ]);
});

test('an edge trims, ripples or rolls as the editing model says, and a slide lands on a free track', () => {
  const clip = (track: string, name: string, start: number, end: number) =>
    ({ path: `${track}:${name}@${start}`, name, track, local: [start, end], project: [start, end] }) as Inspection['placements'][number];
  // `a` and `b` touch. A gap lies between `b` and `c`. Two badges share V2, and V3 has a note.
  const film: Inspection = { name: 'Film', fps: [30, 1], duration: 150, definitions: {}, fontReport: { missingFamilies: [] }, placements: [
    clip('V1', 'a', 0, 30), clip('V1', 'b', 30, 90), clip('V1', 'c', 100, 150),
    clip('V2', 'badge', 20, 60), clip('V2', 'mark', 80, 120), clip('V3', 'note', 0, 10),
  ] };
  const state: EditorState = {
    sessionId: 'session', revision: 0, hudVersion: 0, frame: 0, scope: 'root',
    selection: null, selections: [], selectionSource: null, hud: null, marquee: null, hover: null,
    placementMove: null, transform: null, handle: null, tracks: [], dirty: false, conflict: false, canUndo: false, canRedo: false,
  };
  const calls: unknown[][] = [];
  const record = (name: string) => (...args: unknown[]) => { calls.push([name, ...args]); };
  const c = new TimelineController(film, () => {}, undefined, {
    select() {}, enterScope() {}, setTrackEnabled() {},
    beginPlacementMove: record('begin'), updatePlacementMove: record('update'),
    finishPlacementMove: record('finish'), cancelPlacementMove: record('cancel'),
  });
  c.resize(600, 400);
  c.setEditorState(state);
  const take = () => calls.splice(0);
  const row = (track: string) => c.layout().rows.find(item => item.id === 'lane/' + track)!;
  const y = (track: string) => row(track).top + 4;
  // Each clip of a lane as drawn: the frames of its two ends.
  const at = (x: number) => Math.round((x - c.frameToX(0)) / c.layout().pixelsPerFrame);
  const drawn = (track: string) => Object.fromEntries(row(track).clips
    .map(item => [item.placement.name, [at(item.x), at(item.right)]]));
  assert.deepEqual(c.layout().rows.map(item => item.label), ['V3', 'V2', 'V1']);

  // Both ends of a clip are handles. The middle moves the clip.
  const edge = (frame: number, track: string) => {
    const hit = c.hitTest(c.frameToX(frame), y(track));
    return hit?.kind === 'edge' ? hit.edge : hit?.kind;
  };
  assert.deepEqual([edge(20.5, 'V2'), edge(40, 'V2'), edge(59.5, 'V2')], ['start', 'clip', 'end']);
  assert.deepEqual([edge(30.5, 'V1'), edge(29.5, 'V1')], ['start', 'end']);

  // The start of the badge: its other end and its pictures stay where they are.
  // An overlay floats in film time, so its edge trims in every editing model.
  c.pointerDown(c.frameToX(20.5), y('V2'));
  c.pointerMove(c.frameToX(25.5));
  assert.deepEqual(take(), [['begin', 'V2:badge@20', 'start', 'trim'], ['update', { start: 25 }]]);
  assert.deepEqual([drawn('V2').badge, c.cursor, c.trimming], [[25, 60], 25, true]);
  assert.equal(row('V2').clips.find(item => item.placement.name === 'badge')!.shift, undefined);
  // It cannot start before the first frame of what it shows.
  c.pointerMove(c.frameToX(-79.5));
  assert.deepEqual([take(), drawn('V2').badge], [[['update', { start: 20 }]], [20, 60]]);
  c.cancelDrag();
  take();

  // The few pixels on the cut between `a` and `b` are the cut itself. It rolls, held from either side.
  const cut = (frame: number) => {
    const hit = c.hitTest(c.frameToX(frame), y('V1'));
    return hit?.kind === 'edge' ? [hit.edge, hit.cut] : null;
  };
  assert.deepEqual([cut(29.5), cut(30.5), cut(28.5), cut(31.5), cut(89.5)],
    [['end', true], ['start', true], ['end', false], ['start', false], ['end', false]]);
  c.pointerDown(c.frameToX(29.5), y('V1'));
  c.pointerMove(c.frameToX(39.5));
  assert.deepEqual(take(), [['begin', 'V1:a@0', 'end', 'roll'], ['update', { end: 40 }]]);
  assert.deepEqual([drawn('V1'), c.cursor], [{ a: [0, 40], b: [40, 90], c: [100, 150] }, 39]);
  c.cancelDrag();
  take();
  c.pointerDown(c.frameToX(30.5), y('V1'));
  c.pointerMove(c.frameToX(40.5));
  assert.deepEqual(take(), [['begin', 'V1:b@30', 'start', 'roll'], ['update', { start: 40 }]]);
  assert.deepEqual([drawn('V1'), c.cursor], [{ a: [0, 40], b: [40, 90], c: [100, 150] }, 40]);
  c.cancelDrag();
  take();

  // Beside the cut, the edge of a shot does what the host's editing model says.
  // The film closes up behind a shorter shot, as in Final Cut Pro. What starts
  // after the shot comes along, and what starts on it stays.
  assert.equal(c.editing, magneticEditing);
  c.pointerDown(c.frameToX(28.5), y('V1'));
  c.pointerMove(c.frameToX(23.5));
  assert.deepEqual(take(), [['begin', 'V1:a@0', 'end', 'ripple'], ['update', { end: 25 }]]);
  assert.deepEqual([drawn('V1'), drawn('V2'), drawn('V3'), c.cursor],
    [{ a: [0, 25], b: [25, 85], c: [95, 145] }, { badge: [20, 60], mark: [75, 115] }, { note: [0, 10] }, 24]);
  c.cancelDrag();
  take();
  // At the head the shot keeps its first frame and loses ten frames of itself.
  // The overlay that starts on it goes with its picture.
  c.pointerDown(c.frameToX(31.5), y('V1'));
  c.pointerMove(c.frameToX(41.5));
  assert.deepEqual(take(), [['begin', 'V1:b@30', 'start', 'ripple'], ['update', { start: 40 }]]);
  assert.deepEqual([drawn('V1'), drawn('V2'), c.cursor],
    [{ a: [0, 30], b: [30, 80], c: [90, 140] }, { badge: [20, 60], mark: [70, 110] }, 30]);
  c.cancelDrag();
  take();
  // With the alternate key the same edge moves alone and leaves a gap.
  c.pointerDown(c.frameToX(28.5), y('V1'), true);
  c.pointerMove(c.frameToX(23.5));
  assert.deepEqual(take(), [['begin', 'V1:a@0', 'end', 'trim'], ['update', { end: 25 }]]);
  assert.deepEqual(drawn('V1'), { a: [0, 25], b: [30, 90], c: [100, 150] });
  c.cancelDrag();
  take();

  // One assignment gives the host the other school: an edge moves alone, as in
  // Premiere and Resolve, and stops at the next shot. The alternate key ripples.
  c.editing = trackEditing;
  c.pointerDown(c.frameToX(88.5), y('V1'));
  c.pointerMove(c.frameToX(93.5));
  assert.deepEqual(take(), [['begin', 'V1:b@30', 'end', 'trim'], ['update', { end: 95 }]]);
  c.pointerMove(c.frameToX(188.5));
  assert.deepEqual([take(), drawn('V1').b], [[['update', { end: 100 }]], [30, 100]]);
  c.cancelDrag();
  take();
  c.pointerDown(c.frameToX(88.5), y('V1'), true);
  c.pointerMove(c.frameToX(83.5));
  assert.deepEqual(take(), [['begin', 'V1:b@30', 'end', 'ripple'], ['update', { end: 85 }]]);
  assert.deepEqual(drawn('V1'), { a: [0, 30], b: [30, 85], c: [95, 145] });
  c.cancelDrag();
  take();
  c.editing = magneticEditing;

  // A slide over the other badge: V2 is taken there, so it is drawn on V3.
  c.pointerDown(c.frameToX(40), y('V2'));
  c.pointerMove(c.frameToX(100));
  assert.deepEqual(take(), [['begin', 'V2:badge@20'], ['update', { start: 80 }]]);
  assert.deepEqual([drawn('V2'), drawn('V3')], [{ mark: [80, 120] }, { note: [0, 10], badge: [80, 120] }]);
  // Back in free space it returns to its own track.
  c.pointerMove(c.frameToX(50));
  assert.deepEqual([take(), drawn('V2').badge, drawn('V3')], [[['update', { start: 30 }]], [30, 70], { note: [0, 10] }]);
});

test('a drag over the empty part of the lanes is a marquee, and a click there moves the playhead', () => {
  const snapshot = structuredClone(doc);
  snapshot.placements.push(
    { path: 'V2:badge@20', name: 'badge', track: 'V2', local: [20, 60], project: [20, 60] },
    { path: 'A1:score@0', name: 'score', track: 'A1', local: [0, 90], project: [0, 90] },
  );
  const state: EditorState = {
    sessionId: 'session', revision: 0, hudVersion: 0, frame: 0, scope: 'root',
    selection: null, selections: [], selectionSource: null, hud: null, marquee: null, hover: null,
    placementMove: null, transform: null, handle: null, tracks: [], dirty: false, conflict: false, canUndo: false, canRedo: false,
  };
  const selections: (EditorTarget | EditorTarget[])[] = [];
  const seeks: SeekIntent[] = [];
  const c = new TimelineController(snapshot, seek => seeks.push(seek), undefined, {
    select: target => selections.push(target), enterScope() {}, setTrackEnabled() {},
    beginPlacementMove() {}, updatePlacementMove() {}, finishPlacementMove() {}, cancelPlacementMove() {},
  });
  c.resize(810, 360);
  c.setEditorState(state);
  const lane = (track: string) => c.layout().rows.find(row => row.id === 'lane/' + track)!;
  const marked = () => c.layout().rows.flatMap(row => row.clips.filter(clip => clip.selected).map(clip => clip.placement.path));
  // Frames 60 to 100 of the picture lane hold nothing: the gap between the two shots.
  const x = c.frameToX(75), y = lane('V1').top + 20;
  c.pointerDown(x, y);
  assert.equal(c.dragging, true);
  assert.deepEqual([seeks, c.marquee], [[], null], 'a press waits to see whether it is a drag');
  // Up and to the left, across the overlay lane and the first shot.
  c.pointerMove(c.frameToX(40), lane('V2').top + 10);
  assert.deepEqual(c.marquee, [c.frameToX(40), lane('V2').top + 10, x, y]);
  assert.deepEqual(marked(), ['V2:badge@20', 'V1:card@0'], 'the clips under the marquee light up at once');
  // Down across the sound lane as well. The second shot starts beyond the right edge.
  c.pointerMove(c.frameToX(40), lane('A1').top + 10);
  assert.deepEqual(marked(), ['V1:card@0', 'A1:score@0']);
  c.pointerUp(c.frameToX(40), lane('A1').top + 10);
  assert.deepEqual([c.dragging, c.marquee, seeks], [false, null, []]);
  const picked: EditorTarget[] = [
    { kind: 'placement', occurrence: 'V1:card@0' }, { kind: 'placement', occurrence: 'A1:score@0' },
  ];
  assert.deepEqual(selections, [picked]);
  assert.deepEqual(marked(), ['V1:card@0', 'A1:score@0'], 'they stay marked until the engine answers');
  c.setEditorState({ ...state, hudVersion: 1, selection: picked[0], selections: picked });
  assert.deepEqual(marked(), ['V1:card@0', 'A1:score@0']);

  // A click in the same gap moves the playhead and lets go of the selection.
  c.pointerDown(x, y);
  c.pointerUp(x + 1, y);
  assert.deepEqual(selections.at(-1), []);
  assert.deepEqual(seeks, [{ frame: 75, phase: 'exact' }]);
  // Escape gives a marquee up, and the ruler still scrubs.
  c.pointerDown(x, y);
  c.pointerMove(x + 40, y + 10);
  assert.notEqual(c.marquee, null);
  assert.equal(c.keyboard('Escape'), true);
  assert.deepEqual([c.dragging, c.marquee, selections.length], [false, null, 2]);
  c.pointerDown(c.frameToX(30), bodyTop - 5);
  assert.deepEqual(seeks.at(-1), { frame: 30, phase: 'scrub' });
  c.pointerUp(c.frameToX(30));
});
