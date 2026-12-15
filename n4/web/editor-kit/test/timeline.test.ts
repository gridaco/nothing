import assert from 'node:assert/strict';
import test from 'node:test';
import { TimelineController, bodyTop, magneticEditing, rowHeight, trackHeight, trackEditing } from '../src/timeline/index.ts';
import type { Inspection, SeekIntent, SourceSample } from '../src/timeline/index.ts';
import { playheadInView } from '../src/timeline/snap.ts';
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

test('clip source kinds distinguish a nested composition with no visible children from a scene and media', () => {
  const snapshot: Inspection = {
    ...doc,
    placements: [
      { path: 'V1:passage@0', name: 'passage', track: 'V1', definition: 'passage', local: [0, 50], project: [0, 50] },
      { path: 'V1:motion.nothing@50', name: 'motion.nothing', track: 'V1', definition: 'motion', local: [50, 100], project: [50, 100] },
      { path: 'V1:mist.mp4@100', name: 'mist.mp4', track: 'V1', definition: 'mist', local: [100, 150], project: [100, 150] },
    ],
    definitions: {
      passage: { file: 'passage/composition.timeline', layers: [], duration: 50 },
      motion: { file: 'motion.nothing', layers: [] },
      mist: { file: 'mist.mp4', source: 'mist.mp4', layers: [] },
    },
  };
  const timeline = new TimelineController(snapshot, () => {});
  timeline.resize(1000, 400);
  assert.deepEqual(timeline.layout().rows[0].clips.map(clip => clip.sourceKind), ['composition', 'scene', undefined]);
  assert.deepEqual(timeline.rowLayout().rows[0].clips.map(clip => [clip.name, clip.sourceKind]), [
    ['passage', 'composition'],
    ['motion.nothing', 'scene'],
    ['mist.mp4', undefined],
  ]);
});

test('quick markers target clips by frame regardless of the skim row', async () => {
  const snapshot = structuredClone(doc);
  snapshot.placements[0].in = 8;
  snapshot.placements.push(
    { path: 'V2:badge@10', name: 'badge', track: 'V2', local: [10, 75], project: [10, 75] },
    { path: 'V3:disabled@0', name: 'disabled', track: 'V3', local: [0, 30], project: [0, 30], enabled: false },
  );
  const target = {kind: 'placement', occurrence: snapshot.placements[0].path} as const;
  const state: EditorState = {
    sessionId: 'session', revision: 1, hudVersion: 1, frame: 12, scope: 'root',
    selection: target, selections: [target], selectionSource: null, hud: null, marquee: null, hover: null,
    placementMove: null, transform: null, handle: null, tracks: [],
    dirty: false, conflict: false, canUndo: false, canRedo: false,
  };
  const requests: unknown[] = [];
  const timeline = new TimelineController(snapshot, () => {}, () => {}, {
    select() {}, enterScope() {}, setTrackEnabled() {},
    beginPlacementMove() {}, updatePlacementMove() {}, finishPlacementMove() {}, cancelPlacementMove() {},
    async addMarker(...request) { requests.push(request); },
  });
  timeline.resize(1000, 400);
  timeline.setEditorState(state);
  await timeline.addMarkerAtPlayhead();
  const lowerLane = timeline.layout().rows.find(row => row.label === 'V1')!;
  const upperLane = timeline.layout().rows.find(row => row.label === 'V2')!;
  timeline.skimAt(timeline.frameToX(20), false, upperLane.top + 14);
  await timeline.addMarkerAtSkim();
  timeline.setEditorState({ ...state, hudVersion: 2, selection: null, selections: [] });
  await timeline.addMarkerAtPlayhead();
  // An empty V2 row still targets V1, including its eight-frame source trim.
  timeline.skimAt(timeline.frameToX(5), false, upperLane.top + 14);
  await timeline.addMarkerAtSkim();
  timeline.skimAt(timeline.frameToX(20), false, lowerLane.top + 14);
  await timeline.addMarkerAtSkim();
  timeline.skimAt(timeline.frameToX(65), false, lowerLane.top + 14);
  await timeline.addMarkerAtSkim();
  timeline.skimAt(timeline.frameToX(85), false, lowerLane.top + 14);
  await timeline.addMarkerAtSkim();
  assert.deepEqual(requests, [
    ['root', target.occurrence, {kind: 'point', at: {kind: 'frames', frame: 20}}],
    ['root', target.occurrence, {kind: 'point', at: {kind: 'frames', frame: 28}}],
    ['root', 'V2:badge@10', {kind: 'point', at: {kind: 'frames', frame: 2}}],
    ['root', target.occurrence, {kind: 'point', at: {kind: 'frames', frame: 13}}],
    ['root', 'V2:badge@10', {kind: 'point', at: {kind: 'frames', frame: 10}}],
    ['root', 'V2:badge@10', {kind: 'point', at: {kind: 'frames', frame: 55}}],
    ['root', undefined, {kind: 'point', at: {kind: 'frames', frame: 85}}],
  ]);
});

test('the quick marker action reports one pending edit and admits another after settlement', async () => {
  const pending = Promise.withResolvers<void>();
  let calls = 0;
  const timeline = new TimelineController(doc, () => {}, undefined, {
    select() {}, enterScope() {}, setTrackEnabled() {},
    beginPlacementMove() {}, updatePlacementMove() {}, finishPlacementMove() {}, cancelPlacementMove() {},
    addMarker() { calls++; return pending.promise; },
  });
  const busy: boolean[] = [];
  timeline.subscribe(() => busy.push(timeline.addingMarker));
  const first = timeline.addMarkerAtSkim();
  await timeline.addMarkerAtSkim();
  assert.equal(calls, 1);
  assert.deepEqual(busy, [true]);
  pending.resolve();
  await first;
  assert.deepEqual(busy, [true, false]);
  await timeline.addMarkerAtSkim();
  assert.equal(calls, 2);
});

test('marker times snap skimming and clip edits, and adding from the skim parks the playhead', async () => {
  const snapshot = structuredClone(doc);
  snapshot.placements = [{ path: 'V2:clip@20', name: 'clip', track: 'V2', local: [20, 40], project: [20, 40] }];
  snapshot.markerOccurrences = [{
    id: 'range', file: 'composition.timeline', occurrence: 'root', scope: 'root', projected: false, visible: true,
    span: { kind: 'range', start: { kind: 'frames', frame: 67 }, end: { kind: 'frames', frame: 89 } },
    start: 67, end: 89, exactStart: '67', exactEnd: '89',
  }];
  const calls: unknown[] = [];
  const timeline = new TimelineController(snapshot, seek => calls.push(seek), () => {}, {
    select() {}, enterScope() {}, setTrackEnabled() {}, beginPlacementMove() {},
    updatePlacementMove: destination => { calls.push(destination); }, finishPlacementMove() {}, cancelPlacementMove() {},
    async addMarker(...request) { calls.push(request); },
  });
  timeline.resize(1710, 400);
  timeline.setPlaybackFrame(10);
  timeline.skimAt(timeline.frameToX(68));
  assert.equal(timeline.skimBoundary, 67);
  assert.equal(timeline.cursor, 10);
  await timeline.addMarkerAtSkim();
  assert.equal(timeline.cursor, 67);
  assert.equal(timeline.skimFrame, null);
  assert.deepEqual(calls.splice(0), [
    { frame: 67, phase: 'exact' },
    ['root', undefined, { kind: 'point', at: { kind: 'frames', frame: 67 } }],
  ]);

  timeline.setPlaybackFrame(10);
  const y = timeline.layout().rows[0]!.top + 10;
  const edge = timeline.frameToX(40) - 1;
  timeline.pointerDown(edge, y);
  timeline.pointerMove(edge + 260, y);
  assert.equal(timeline.placementSnapFrame, 67);
  assert.deepEqual(calls.splice(0), [{ end: 67 }]);
  await timeline.cancelDrag();

  const grab = timeline.frameToX(30);
  timeline.pointerDown(grab, y);
  timeline.pointerMove(grab + 485, y);
  assert.equal(timeline.placementSnapFrame, 89);
  assert.deepEqual(calls, [{ start: 69 }]);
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
  const outline = c.rowLayout();
  const pickedLayer = outline.rows.find(row => row.target?.kind === 'layer' &&
    row.target.occurrence === layer.occurrence && row.kind === 'layer')!;
  assert.equal(pickedLayer.parentId, 'lane/V1');
  assert.deepEqual(outline.rows.filter(row => row.parentId === pickedLayer.id).map(row => row.label), ['Position', 'Rotation']);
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
  c.pointerMove(c.frameToX(117), y);
  assert.equal(c.editSnapFrame, 115, 'A key drag aligns to a key on another property');
  assert.equal(tracks()[0]!.keys[1]!.x, c.frameToX(115));
  c.setSkimSnapInverted(true);
  assert.equal(c.editSnapFrame, undefined);
  assert.equal(tracks()[0]!.keys[1]!.x, c.frameToX(117));
  c.setSkimSnapInverted(false);
  assert.equal(c.editSnapFrame, 115, 'Releasing the modifier resnaps without another pointer move');
  c.pointerMove(c.frameToX(108), y);
  assert.equal(c.editSnapFrame, undefined, 'Magnetism must not silently replace a key on the same property');
  c.pointerMove(mark.x + 6 * frame, y);
  assert.ok(c.movingKey);
  assert.equal(tracks()[0]!.keys[1]!.x, c.frameToX(126));
  assert.deepEqual(c.rowLayout().rows.find(row => row.label === 'Position')!.keys.map(key => [key.frame, key.at]),
    [[110, 110], [120, 126]]);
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

test('raw picture and audio clips stay in the enclosing timeline when opened', () => {
  const snapshot = structuredClone(doc);
  const media = [
    { track: 'V1', file: 'plate.mp4' },
    { track: 'A1', file: 'cue.wav' },
  ];
  for (const { track, file } of media) {
    snapshot.definitions[file] = { file, source: file, layers: [] };
    snapshot.placements.push({
      path: track + ':' + file + '@50', name: file, track, definition: file,
      local: [50, 100], project: [50, 100],
    });
  }
  const scopes: string[] = [];
  const c = new TimelineController(snapshot, () => {}, undefined, {
    select() {}, enterScope: scope => scopes.push(scope), setTrackEnabled() {},
    beginPlacementMove() {}, updatePlacementMove() {}, finishPlacementMove() {}, cancelPlacementMove() {},
  });
  for (const { track, file } of media) {
    const row = c.layout().rows.find(row => row.label === track)!;
    const clip = row.clips.find(clip => clip.placement.name === file)!;
    const x = (clip.x + clip.right) / 2, y = row.top + 10;
    for (const time of [0, 100]) {
      c.pointerDown(x, y);
      c.pointerUp(x, y, time);
    }
    const selected: EditorTarget = { kind: 'placement', occurrence: clip.placement.path };
    c.setEditorState({
      sessionId: 'session', revision: 0, hudVersion: 0, frame: 75, scope: 'root',
      selection: selected, selections: [selected], selectionSource: null, hud: null, marquee: null, hover: null,
      placementMove: null, transform: null, handle: null, tracks: [], dirty: false, conflict: false, canUndo: false, canRedo: false,
    });
    assert.equal(c.keyboard('Enter'), false);
    assert.equal(c.enter(clip.placement.path), false);
  }
  assert.deepEqual(scopes, []);
  assert.equal(c.enter(doc.placements[0].path), true);
  assert.deepEqual(scopes, [doc.placements[0].path]);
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
  c.resize(818, 360); // Four pixels per frame after the leading space.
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
  assert.equal(c.movingPicture, undefined);
  c.pointerMove(grab + 40);
  assert.deepEqual([take(), c.moving], [[['begin', 'V2:badge@20'], ['update', { start: 30 }]], true]);
  assert.deepEqual(shown(), [30, 10]);
  assert.deepEqual(c.movingPicture, { path: 'V2:badge@20', frame: 20, offset: 0 });
  // It goes anywhere in its scope, past its lane neighbor, up to the range the engine returns.
  c.pointerMove(grab + 1000);
  assert.deepEqual([take(), shown()], [[['update', { start: 110 }]], [110, 90]]);
  c.setEditorState({ ...state, hudVersion: 1, placementMove: { kind: 'slide', occurrence: 'V2:badge@20', track: 'V2', from: 20, range: [0, 70] } });
  c.pointerMove(grab + 999);
  c.pointerMove(grab - 1000);
  assert.deepEqual([take(), shown()], [[['update', { start: 70 }], ['update', { start: 0 }]], [0, -20]]);
  assert.deepEqual(c.movingPicture, { path: 'V2:badge@20', frame: 50, offset: 30 });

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
  assert.deepEqual(c.movingPicture, { path: 'V2:badge@0', frame: 0, offset: 0 });

  // A release holds the last position until the engine has it.
  c.pointerUp(grab + 20);
  assert.equal(c.movingPicture, undefined);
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
  assert.deepEqual([take(), shown()], [[['begin', 'V2:badge@25'], ['update', { start: 30 }], ['cancel']], [25, 0]]);
  settle();
  await Promise.resolve().then(() => {});
  c.pointerDown(c.frameToX(10), lane('A1'));
  c.pointerMove(c.frameToX(10) + 20);
  assert.equal(c.keyboard('Escape'), true);
  c.pointerMove(c.frameToX(10) + 80);
  c.pointerUp(c.frameToX(10) + 80);
  assert.deepEqual([take(), c.dragging], [[['begin', 'A1:cue@0'], ['update', { start: 5 }], ['cancel']], false]);
  settle();
  await Promise.resolve().then(() => {});

  // A gesture the engine ended, such as after an external reload, stops following.
  c.pointerDown(c.frameToX(10), lane('A1'));
  c.pointerMove(c.frameToX(10) + 20);
  c.setEditorState({ ...state, hudVersion: 3, placementMove: { kind: 'slide', occurrence: 'A1:cue@5', track: 'A1', from: 0, range: [0, 110] } });
  c.setEditorState({ ...state, hudVersion: 4 });
  c.pointerMove(c.frameToX(10) + 80);
  c.pointerUp(c.frameToX(10) + 80);
  assert.deepEqual([take(), c.dragging, row('A1').clips[0].shift], [[['begin', 'A1:cue@0'], ['update', { start: 5 }]], false, undefined]);

});

test('a placement with an in-point shows its layers and keys from that frame on', () => {
  // The card's title runs over its frames 5 to 25 and has keys at its own frames 0 and 4.
  const snapshot = structuredClone(doc);
  snapshot.placements[1] = { ...snapshot.placements[1], in: 7 };
  const c = new TimelineController(snapshot, () => {});
  c.resize(810, 360);
  c.enter('V1:card@100');
  const rows = c.layout().rows;
  // Seven frames of the definition lie before the placement, so everything is seven frames earlier
  // and what falls before film frame 100 is not shown.
  assert.deepEqual(rows.find(row => row.id === 'layer/0')!.range, [100, 118]);
  assert.deepEqual(rows.find(row => row.id === 'layer/0/t0')!.keys.map(key => key.frame), [102]);
  c.enter('V1:card@0');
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
  c.resize(818, 360); // Four pixels per frame after the leading space.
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
    [[['begin', 'V2:badge@20', 'end', 'trim'], ['update', { end: 50 }]], true, 50, -10, 5]);
  // It stops at the next clip on its lane and one frame after its own start.
  c.pointerMove(edge + 1000);
  c.pointerMove(edge - 1000);
  assert.deepEqual([take(), end(), c.cursor], [[['update', { end: 120 }], ['update', { end: 21 }]], 21, 5]);

  // Native edge previews and the finish reply leave the playhead parked.
  c.setEditorState({ ...state, hudVersion: 1, frame: 49,
    placementMove: { kind: 'trim', edge: 'end', occurrence: 'V2:badge@20', track: 'V2', from: 60, range: [21, 120] } });
  assert.equal(c.cursor, 5);
  c.pointerUp(edge - 80);
  assert.deepEqual([take(), c.dragging, end()], [[['update', { end: 40 }], ['finish']], false, 40]);
  // The engine accepts the end. The clip no longer needs its own drawing.
  const next = structuredClone(snapshot);
  Object.assign(next.placements[2], { local: [20, 40], project: [20, 40] });
  c.replace(next, undefined, 'V2:badge@20');
  c.setEditorState({ ...state, hudVersion: 2, frame: 39 });
  settle();
  await Promise.resolve().then(() => {});
  assert.deepEqual([end(), badge().grow, c.cursor], [40, undefined, 5]);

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
  c.resize(818, 360); // Four pixels per frame after the leading space.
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

test('a reorder keeps authored gaps and a queued trim hits the released edge', async () => {
  const shot = (name: string, start: number, end: number): Inspection['placements'][number] =>
    ({ path: `V1:${name}@${start}`, name, track: 'V1', local: [start, end], project: [start, end] });
  const snapshot = (...placements: Inspection['placements']): Inspection => ({ ...doc, duration: 60, placements });
  const edits: unknown[][] = [];
  const first = Promise.withResolvers<void>();
  let finishes = 0;
  const c = new TimelineController(snapshot(shot('a', 2, 12), shot('b', 17, 27), shot('c', 27, 47)),
    () => {}, undefined, {
      select() {}, enterScope() {}, setTrackEnabled() {},
      beginPlacementMove(...args) { edits.push(args); },
      updatePlacementMove(to) { edits.push([to]); },
      finishPlacementMove() { if (++finishes === 1) return first.promise; },
      cancelPlacementMove() {},
    });
  c.editing = trackEditing;
  c.resize(900, 220);
  const x = (frame: number) => c.frameToX(frame);
  const row = () => c.layout().rows.find(lane => lane.id === 'lane/V1')!;
  const y = row().top + 10;
  const drawn = () => Object.fromEntries(row().clips.map(clip =>
    [clip.placement.name, Math.round(c.frameAtExact(clip.x))]));
  assert.equal(c.hitTest(x(27) - 1, y)?.kind, 'edge');
  c.pointerDown(x(22), y);
  c.pointerUp(x(42), y);
  assert.deepEqual(drawn(), { a: 2, c: 17, b: 37 });
  assert.deepEqual(edits, [['V1:b@17'], [{ index: 2 }]]);

  const edge = c.hitTest(x(47) - 1, y);
  assert.equal(edge?.kind, 'edge');
  assert.equal(edge.cut, false);
  c.pointerDown(x(47) - 1, y);
  c.pointerUp(x(43) - 1, y);
  c.replace(snapshot(shot('a', 2, 12), shot('c', 17, 37), shot('b', 37, 47)), undefined, 'V1:b@37');
  assert.deepEqual(drawn(), { a: 2, c: 17, b: 37 });
  first.resolve();
  await Promise.resolve();
  assert.deepEqual(edits, [['V1:b@17'], [{ index: 2 }], ['V1:b@37', 'end', 'trim'], [{ end: 43 }]]);
  assert.equal(finishes, 2);
});

test('a buffered clip move leaves a later ruler drag alone and resumes after it ends', async () => {
  const snapshot = (start: number): Inspection => ({
    ...doc,
    placements: [
      { path: 'V1:a@0', name: 'a', track: 'V1', local: [0, 150], project: [0, 150] },
      { path: `V2:badge@${start}`, name: 'badge', track: 'V2',
        local: [start, start + 40], project: [start, start + 40] },
    ],
  });
  const edits: unknown[] = [];
  const first = Promise.withResolvers<void>();
  let finishes = 0;
  const c = new TimelineController(snapshot(20), () => {}, undefined, {
    select() {}, enterScope() {}, setTrackEnabled() {},
    beginPlacementMove(path) { edits.push(path); },
    updatePlacementMove(to) { edits.push(to); },
    finishPlacementMove() { if (++finishes === 1) return first.promise; },
    cancelPlacementMove() {},
  });
  c.resize(810, 360);
  const x = (frame: number) => c.frameToX(frame);
  const y = c.layout().rows.find(row => row.id === 'lane/V2')!.top + 10;
  c.pointerDown(x(30), y);
  c.pointerUp(x(50), y);
  c.pointerDown(x(50), y);
  c.pointerUp(x(70), y);

  const ruler = c.layout().bodyTop - 5;
  assert.equal(c.pointerDown(x(70), ruler), true);
  c.replace(snapshot(40), undefined, 'V2:badge@40');
  first.resolve();
  await Promise.resolve();
  assert.deepEqual(edits, ['V2:badge@20', { start: 40 }]);
  assert.equal(c.dragging, true);

  c.pointerUp(x(80), ruler);
  assert.equal(c.cursor, 80);
  assert.deepEqual(edits, ['V2:badge@20', { start: 40 }, 'V2:badge@40', { start: 60 }]);
  assert.equal(finishes, 2);
});

test('a second roll can grab the other side of the cut before the first reply', async () => {
  const snapshot = (cut: number): Inspection => ({
    ...doc,
    duration: 90,
    placements: [
      { path: 'V1:a@0', name: 'a', track: 'V1', local: [0, cut], project: [0, cut] },
      { path: `V1:b@${cut}`, name: 'b', track: 'V1', local: [cut, 90], project: [cut, 90], in: cut - 30 },
    ],
  });
  const edits: unknown[][] = [];
  const first = Promise.withResolvers<void>();
  let finishes = 0;
  const c = new TimelineController(snapshot(30), () => {}, undefined, {
    select() {}, enterScope() {}, setTrackEnabled() {},
    beginPlacementMove(...args) { edits.push(args); },
    updatePlacementMove(to) { edits.push([to]); },
    finishPlacementMove() { if (++finishes === 1) return first.promise; },
    cancelPlacementMove() {},
  });
  c.resize(900, 220);
  const x = (frame: number) => c.frameToX(frame);
  const y = c.layout().rows.find(lane => lane.label === 'V1')!.top + 10;
  c.pointerDown(x(30) - 1, y);
  c.pointerUp(x(38) - 1, y);
  c.pointerDown(x(38) + 1, y);
  c.pointerUp(x(45) + 1, y);
  assert.deepEqual(edits, [['V1:a@0', 'end', 'roll'], [{ end: 38 }]]);

  c.replace(snapshot(38), undefined, 'V1:a@0');
  first.resolve();
  await Promise.resolve();
  assert.deepEqual(edits, [
    ['V1:a@0', 'end', 'roll'], [{ end: 38 }],
    ['V1:b@38', 'start', 'roll'], [{ start: 45 }],
  ]);
  assert.equal(finishes, 2);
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

test('horizontal arrows step from the skim and then from the parked playhead', () => {
  const seeks: SeekIntent[] = [];
  const c = new TimelineController(doc, intent => seeks.push(intent), () => {});
  c.resize(3200, 260);
  c.setPlaybackFrame(20);

  c.skimAt(c.frameToX(50) - 10);
  assert.equal(c.skimBoundary, 50);
  assert.equal(c.keyboard('ArrowRight'), true);
  assert.equal(c.skimFrame, null);
  c.keyboard('ArrowRight');

  c.skimAt(c.frameToX(70) + 0.1);
  assert.equal(c.skimBoundary, null);
  c.keyboard('ArrowLeft');
  c.keyboard('ArrowLeft');
  assert.deepEqual(seeks, [
    { frame: 51, phase: 'exact' },
    { frame: 52, phase: 'exact' },
    { frame: 69, phase: 'exact' },
    { frame: 68, phase: 'exact' },
  ]);

  seeks.length = 0;
  c.skimAt(c.frameToX(50) - 10);
  c.keyboard('ArrowLeft', true);
  c.keyboard('ArrowRight', true);
  c.skimAt(c.frameToX(145) + 0.1);
  c.keyboard('ArrowRight', true);
  assert.deepEqual(seeks, [
    { frame: 40, phase: 'exact' },
    { frame: 50, phase: 'exact' },
    { frame: 149, phase: 'exact' },
  ]);
});

test('changing the timeline unit publishes only the new display preference', () => {
  const seeks: SeekIntent[] = [];
  const timeline = new TimelineController(doc, seek => seeks.push(seek));
  timeline.setPlaybackFrame(149);
  timeline.finishPlayback();
  timeline.pan(24);
  const layout = timeline.layout();
  const units: string[] = [];
  timeline.subscribe(() => units.push(timeline.timeUnit));

  assert.equal(timeline.timeUnit, 'milliseconds');
  timeline.setTimeUnit('frames');
  timeline.setTimeUnit('frames');
  timeline.setTimeUnit('milliseconds');

  assert.deepEqual(units, ['frames', 'milliseconds']);
  assert.equal(timeline.layout(), layout);
  assert.deepEqual([timeline.playheadPosition, timeline.cursor], [150, 149]);
  assert.deepEqual(seeks, []);
});

test('completed playback displays the end boundary while frame steps still select pictures', () => {
  const seeks: SeekIntent[] = [];
  const timeline = new TimelineController(doc, seek => seeks.push(seek));
  timeline.setPlaybackFrame(148);
  timeline.finishPlayback();
  assert.equal(timeline.playheadPosition, 148);
  timeline.keyboard('ArrowRight');
  timeline.keyboard('ArrowRight');
  assert.deepEqual(seeks.splice(0).map(({frame}) => frame), [149, 149]);

  timeline.finishPlayback();
  assert.deepEqual([timeline.playheadPosition, timeline.cursor], [150, 149]);
  timeline.updateMetadata({ ...doc, name: 'Renamed' });
  assert.equal(timeline.playheadPosition, 150);
  timeline.keyboard('ArrowRight');
  assert.equal(timeline.playheadPosition, 150);
  assert.deepEqual(seeks, []);
  timeline.keyboard('ArrowLeft');
  assert.equal(timeline.playheadPosition, 149);
  timeline.keyboard('ArrowLeft');
  assert.equal(timeline.playheadPosition, 148);
  assert.deepEqual(seeks.splice(0).map(({frame}) => frame), [149, 148]);

  timeline.setPlaybackFrame(149);
  timeline.finishPlayback();
  timeline.keyboard('End');
  assert.equal(timeline.playheadPosition, 149);
  assert.deepEqual(seeks.splice(0).map(({frame}) => frame), [149]);
  timeline.finishPlayback();
  timeline.replace(doc);
  assert.deepEqual([timeline.playheadPosition, timeline.cursor], [149, 149]);

  timeline.finishPlayback();
  timeline.keyboard('ArrowLeft', false, true);
  assert.deepEqual([timeline.playheadPosition, timeline.cursor], [100, 100]);
  assert.deepEqual(seeks.splice(0).map(({frame}) => frame), [100]);
});

test('the completed playhead snaps at the film boundary and scrubs to playable frames', () => {
  const seeks: SeekIntent[] = [];
  const skims: (number | null)[] = [];
  const timeline = new TimelineController(doc, seek => seeks.push(seek), frame => skims.push(frame));
  timeline.resize(6210, 260);
  timeline.setPlaybackFrame(149);
  timeline.finishPlayback();
  const endX = timeline.frameToX(timeline.playheadPosition);
  timeline.skimAt(endX - 10);
  assert.deepEqual([timeline.skimBoundary, timeline.skimFrame, timeline.skimSnappedToPlayhead], [150, 149, true]);
  assert.deepEqual(skims, [149]);

  timeline.beginScrub(endX);
  assert.equal(timeline.playheadPosition, 149);
  timeline.finishPlayback();
  assert.equal(timeline.playheadPosition, 149);
  timeline.pointerMove(timeline.frameToX(147));
  timeline.pointerUp(timeline.frameToX(147), bodyTop - 5);
  assert.equal(timeline.playheadPosition, 147);
  assert.deepEqual(seeks, [
    {frame: 149, phase: 'scrub'},
    {frame: 147, phase: 'scrub'},
    {frame: 147, phase: 'exact'},
  ]);
});

test('the completed boundary follows the film clock through nested timeline scopes', () => {
  const timeline = new TimelineController(doc, () => {});
  timeline.setPlaybackFrame(149);
  timeline.finishPlayback();
  timeline.enter(doc.placements[0].path);
  assert.deepEqual(timeline.layout().scope, [0, 50]);
  assert.equal(timeline.playheadPosition, 150);
  assert.equal(playheadInView(timeline.playheadPosition, timeline.cursor, timeline.layout()), false);
  timeline.enter(doc.placements[1].path);
  assert.deepEqual(timeline.layout().scope, [100, 150]);
  assert.ok(playheadInView(timeline.playheadPosition, timeline.cursor, timeline.layout()));
});

test('a one-frame film shares one picture between its start and completed boundary', () => {
  const seeks: SeekIntent[] = [];
  const timeline = new TimelineController({ ...doc, duration: 1, placements: [] }, seek => seeks.push(seek));
  assert.deepEqual([timeline.playheadPosition, timeline.cursor], [0, 0]);
  timeline.finishPlayback();
  assert.deepEqual([timeline.playheadPosition, timeline.cursor], [1, 0]);
  assert.deepEqual(seeks, []);
  timeline.keyboard('ArrowLeft');
  assert.deepEqual([timeline.playheadPosition, timeline.cursor], [0, 0]);
  assert.deepEqual(seeks, [{frame: 0, phase: 'exact'}]);
  timeline.finishPlayback();
  timeline.setPlaybackFrame(0);
  assert.equal(timeline.playheadPosition, 0);
});

test('command arrows jump from the skim through clip edges and markers, including offscreen targets', () => {
  const seeks: SeekIntent[] = [];
  const range = {
    id: 'range', file: 'composition.timeline', occurrence: 'root', scope: 'root', projected: false, visible: true,
    span: { kind: 'range', start: { kind: 'frames', frame: 67 }, end: { kind: 'frames', frame: 89 } },
    start: 67, end: 89, exactStart: '67', exactEnd: '89',
  } as const;
  const c = new TimelineController({
    ...doc, markerOccurrences: [range, { ...range, id: 'hidden', visible: false, start: 55 }],
  }, intent => seeks.push(intent), () => {});
  c.resize(3200, 260);
  c.setPlaybackFrame(20);
  c.zoomAt(0.5, c.frameToX(0));
  c.skimAt(c.frameToX(50) - 10);
  assert.equal(c.skimBoundary, 50);
  for (let i = 0; i < 5; i++) c.keyboard('ArrowRight', false, true);
  assert.deepEqual(seeks.map(seek => seek.frame), [67, 89, 100, 149]);
  assert.ok(c.cursor >= c.layout().visible[0] && c.cursor < c.layout().visible[1]);
  seeks.length = 0;
  for (let i = 0; i < 6; i++) c.keyboard('ArrowLeft', false, true);
  assert.deepEqual(seeks.map(seek => seek.frame), [100, 89, 67, 50, 0]);
  assert.equal(c.frameToX(0), c.layout().gutter + 8);
});

test('clicking the ruler during playback seeks once and dragging still scrubs', () => {
  const seeks: SeekIntent[] = [];
  const c = new TimelineController(doc, intent => seeks.push(intent));
  c.setSkimSnapEnabled(false);
  const y = bodyTop - 5;
  const x = c.frameToX(30.75);
  assert.equal(c.pointerDown(x, y, false, true), true);
  assert.deepEqual(seeks, []);
  c.pointerUp(x, y);
  assert.deepEqual(seeks.splice(0), [{ frame: 31, phase: 'exact' }]);

  c.pointerDown(x, y, false, true);
  c.pointerMove(c.frameToX(40.75), y);
  c.pointerUp(c.frameToX(46.75), y);
  assert.deepEqual(seeks, [{ frame: 40, phase: 'scrub' }, { frame: 46, phase: 'exact' }]);
});

test('unsnapped clicks land on the nearest frame start in the ruler, clips, and empty lanes', () => {
  const seeks: SeekIntent[] = [];
  const c = new TimelineController(doc, seek => seeks.push(seek), () => {}, {
    select() {}, enterScope() {}, setTrackEnabled() {},
    beginPlacementMove() {}, updatePlacementMove() {}, finishPlacementMove() {}, cancelPlacementMove() {},
  });
  c.resize(1800, 260);
  c.setSkimSnapEnabled(false);
  const ruler = bodyTop - 5;
  const lane = c.layout().rows[0].top + 20;
  const click = (frame: number, y: number) => {
    const x = c.frameToX(frame);
    c.pointerDown(x, y);
    c.pointerUp(x, y);
  };
  c.skimAt(c.frameToX(32.75));
  assert.equal(c.skimFrame, 32);
  click(32.25, ruler);
  click(32.5, ruler);
  click(32.75, lane);
  click(75.75, lane);
  click(149.75, ruler);
  assert.deepEqual(seeks.filter(seek => seek.phase === 'exact').map(seek => seek.frame), [32, 33, 33, 76, 149]);
  assert.deepEqual(seeks[2], { frame: 33, phase: 'scrub' }, 'A ruler press starts on the same frame it settles on');
});

test('timeline clicks park at the shown skim snap, and ruler drags snap before release', () => {
  const seeks: SeekIntent[] = [];
  const c = new TimelineController(doc, intent => seeks.push(intent), () => {}, {
    select() {}, enterScope() {}, setTrackEnabled() {},
    beginPlacementMove() {}, updatePlacementMove() {}, finishPlacementMove() {}, cancelPlacementMove() {},
  });
  c.resize(1600, 260);
  const cut = c.frameToX(50);
  const ruler = bodyTop - 5;
  const lane = c.layout().rows[0]!.top + 20;
  for (const [x, y, playing] of [
    [cut - 10, ruler, false],
    [cut - 10, ruler, true],
    [cut - 10, lane, false],
    [cut + 15, lane, false],
  ] as const) {
    c.setPlaybackFrame(20);
    assert.notEqual(c.frameAt(x), 50);
    c.skimAt(x);
    assert.equal(c.skimBoundary, 50);
    c.pointerDown(x, y, false, playing);
    c.setSkimSnapInverted(true);
    assert.deepEqual(seeks, []);
    c.pointerUp(x, y);
    assert.deepEqual(seeks.splice(0), [{ frame: 50, phase: 'exact' }]);
    assert.equal(c.cursor, 50);
    c.setSkimSnapInverted(false);
  }

  c.skimAt(cut - 10);
  c.pointerDown(cut - 10, ruler);
  c.pointerMove(cut - 5, ruler);
  assert.equal(c.scrubSnapped, true);
  c.pointerUp(c.frameToX(53), ruler);
  assert.equal(c.scrubSnapped, false);
  assert.deepEqual(seeks, [{ frame: 50, phase: 'scrub' }, { frame: 53, phase: 'exact' }]);
});

test('the snap modifier updates a stationary playhead drag and its release under either preference', () => {
  for (const baseline of [true, false]) {
    const seeks: SeekIntent[] = [];
    const timeline = new TimelineController(doc, intent => seeks.push(intent));
    timeline.resize(1600, 260);
    timeline.setSkimSnapEnabled(baseline);
    const nearCut = timeline.frameToX(49.5);
    const baselineFrame = baseline ? 50 : 49;
    const invertedFrame = baseline ? 49 : 50;

    timeline.beginScrub(timeline.frameToX(20));
    timeline.pointerMove(nearCut);
    assert.deepEqual([timeline.cursor, timeline.scrubSnapped], [baselineFrame, baseline]);
    timeline.setSkimSnapInverted(true);
    assert.deepEqual([timeline.cursor, timeline.scrubSnapped], [invertedFrame, !baseline]);
    timeline.setSkimSnapInverted(false);
    assert.deepEqual([timeline.cursor, timeline.scrubSnapped], [baselineFrame, baseline]);
    timeline.setSkimSnapInverted(true);
    timeline.pointerUp(nearCut);
    timeline.setSkimSnapInverted(false);
    assert.deepEqual(seeks, [
      { frame: 20, phase: 'scrub' },
      { frame: baselineFrame, phase: 'scrub' },
      { frame: invertedFrame, phase: 'scrub' },
      { frame: baselineFrame, phase: 'scrub' },
      { frame: invertedFrame, phase: 'scrub' },
      { frame: invertedFrame, phase: 'exact' },
    ]);
    assert.equal(timeline.scrubSnapped, false);
  }
});

test('dragging the playhead snaps to clip edges and markers within 16 CSS pixels', () => {
  const seeks: SeekIntent[] = [];
  const c = new TimelineController({
    ...doc,
    markerOccurrences: [{
      id: 'beat', file: 'composition.timeline', occurrence: 'root', scope: 'root', projected: false, visible: true,
      span: { kind: 'point', at: { kind: 'frames', frame: 75 } },
      start: 75, end: 75, exactStart: '75', exactEnd: '75',
    }],
  }, intent => seeks.push(intent));
  c.resize(3200, 260);
  const cut = c.frameToX(50);
  const marker = c.frameToX(75);
  c.setPlaybackFrame(20);
  c.beginScrub(c.frameToX(20));
  c.pointerMove(cut - 16);
  assert.deepEqual([c.cursor, c.scrubSnapped], [50, true]);
  c.pointerMove(cut + 17);
  assert.deepEqual([c.cursor, c.scrubSnapped], [50, false]);
  c.pointerMove(marker - 16);
  assert.deepEqual([c.cursor, c.scrubSnapped], [75, true]);
  c.pointerUp(marker - 12);
  assert.deepEqual([c.cursor, c.scrubSnapped], [75, false]);
  assert.deepEqual(seeks, [
    { frame: 20, phase: 'scrub' },
    { frame: 50, phase: 'scrub' },
    { frame: 75, phase: 'scrub' },
    { frame: 75, phase: 'exact' },
  ]);
});

test('zoom, pan and reopened occurrences keep coordinates in range', () => {
  const c = new TimelineController(doc, () => {});
  c.resize(800, 200);
  c.enter('V1:card@100');
  const fittedScale = c.layout().pixelsPerFrame;
  c.zoom(0.5, 125);
  assert.equal(c.layout().pixelsPerFrame, fittedScale * 2);
  c.pan(10000);
  const { gutter, width } = c.layout();
  assert.ok(Math.abs(c.frameToX(150) - (gutter + width) / 2) < 1e-7);
  assert.equal(c.frameAt(c.frameToX(140) + 0.2), 140);
  assert.equal(c.frameAt(c.frameToX(160)), 149);
  c.replace({ ...doc, placements: [doc.placements[0]] });
  assert.equal(c.layout().scopePath, '');
  assert.equal(c.frameToX(0), gutter + 8);
  assert.equal(c.frameToX(150), width);
});

test('the timeline starts with room for centered marks and scrolls that space away at the same scale', () => {
  const skims: (number | null)[] = [];
  const timeline = new TimelineController(doc, () => {}, frame => skims.push(frame));
  timeline.usePlotLayout();
  timeline.resize(300, 260);
  timeline.enter(doc.placements[1].path);
  const fitted = timeline.layout();
  assert.equal(timeline.frameToX(100), 8);
  assert.equal(timeline.frameToX(150), fitted.width);
  assert.equal(timeline.frameAtExact(fitted.gutter), fitted.visible[0]);
  assert.equal(timeline.frameAt(fitted.gutter), 100);
  assert.equal(timeline.dropAt(4, fitted.bodyTop + 1)?.film, 100);
  assert.ok(fitted.visible[0] < 99);
  assert.equal(playheadInView(99, 99, fitted), false);
  timeline.skimAt(4);
  assert.deepEqual(skims, [100]);
  timeline.pan(8);
  assert.ok(Math.abs(timeline.frameToX(100)) < 1e-7);
  assert.equal(timeline.layout().pixelsPerFrame, fitted.pixelsPerFrame);
  timeline.pan(-100);
  assert.equal(timeline.frameToX(100), 8);
  timeline.zoom(0.5, 100);
  assert.equal(timeline.frameToX(100), 8);
});

test('retiming keeps the timeline scale and leaves a scrollable tail', () => {
  const skims: (number | null)[] = [];
  const c = new TimelineController(doc, () => {}, frame => skims.push(frame));
  const original = c.layout();
  c.replace({ ...doc, duration: 100, placements: [doc.placements[0]!] });
  assert.deepEqual(c.layout().visible, original.visible);
  assert.equal(c.layout().pixelsPerFrame, original.pixelsPerFrame);
  c.skimAt(c.frameToX(90));
  c.skimAt(c.frameToX(120));
  c.skimAt(c.frameToX(130));
  assert.deepEqual(skims, [90, 99], 'The final frame stays visible while skimming the empty tail');
  assert.equal(c.frameAt(c.frameToX(120)), 99);
  assert.equal(c.dropAt(c.frameToX(120), bodyTop + 10)?.film, 120);

  c.pan(10000);
  const panned = c.layout();
  assert.ok(panned.visible[0] > 0 && panned.visible[1] > 100);
  c.replace({ ...doc, duration: 200 });
  assert.deepEqual(c.layout().visible, panned.visible);
  assert.equal(c.layout().pixelsPerFrame, original.pixelsPerFrame);
  c.fit();
  assert.equal(c.frameToX(0), c.layout().gutter + 8);
  assert.equal(c.layout().visible[1], 200);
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
  c.toggleLayer('layer/0');
  c.replace(retimed);
  assert.equal(c.layout().rows[0]!.expanded, false);
  const replaced = structuredClone(retimed);
  replaced.definitions.card!.layers[0]!.name = 'Another layer';
  c.replace(replaced);
  assert.equal(c.layout().rows[0]!.expanded, true);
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

test('skimming snaps to visible clip boundaries without moving the playhead', () => {
  const samples: (number | null)[] = [];
  const timeline = new TimelineController(doc, () => {}, frame => samples.push(frame));
  timeline.resize(3200, 260);
  timeline.setPlaybackFrame(20);
  const cut = timeline.frameToX(50);
  timeline.skimAt(cut - 16);
  assert.equal(timeline.skimBoundary, 50);
  assert.equal(timeline.skimFrame, 50);
  assert.equal(timeline.cursor, 20);
  timeline.skimAt(cut + 17);
  assert.equal(timeline.skimBoundary, null);
  assert.deepEqual(samples, [50], 'Leaving the snap in the same frame does not request another picture');
  timeline.skimAt(timeline.frameToX(150) - 1);
  assert.equal(timeline.skimBoundary, 150);
  assert.equal(timeline.skimFrame, 149);
  timeline.clearSkim();
  assert.equal(timeline.skimBoundary, null);
  assert.deepEqual(samples, [50, 149, null]);
});

test('the held modifier inverts either skim snap preference at the current hover point', () => {
  const samples: (number | null)[] = [];
  const seeks: SeekIntent[] = [];
  const timeline = new TimelineController(doc, intent => seeks.push(intent), frame => samples.push(frame));
  timeline.resize(1610, 260);
  timeline.setPlaybackFrame(20);
  const layout = timeline.layout();
  const hover = timeline.frameToX(50) - 5;
  const preferences: boolean[] = [];
  timeline.subscribe(() => preferences.push(timeline.skimSnapEnabled));

  assert.equal(timeline.skimSnapEnabled, true);
  timeline.skimAt(hover);
  timeline.setSkimSnapInverted(true);
  assert.deepEqual([timeline.skimFrame, timeline.skimBoundary], [49, null]);
  timeline.setSkimSnapInverted(true);
  timeline.setSkimSnapEnabled(false);
  assert.deepEqual([timeline.skimFrame, timeline.skimBoundary], [50, 50]);
  timeline.setSkimSnapEnabled(false);
  timeline.setSkimSnapInverted(false);
  assert.deepEqual([timeline.skimFrame, timeline.skimBoundary], [49, null]);
  timeline.setSkimSnapEnabled(true);
  assert.deepEqual(samples, [50, 49, 50, 49, 50]);
  assert.deepEqual(preferences, [true, true, false, false, true]);
  assert.equal(timeline.layout(), layout);
  assert.equal(timeline.cursor, 20);
  assert.deepEqual(seeks, []);
});

test('skim snap feedback updates within a frame and cannot revive a cleared skim', () => {
  const samples: (number | null)[] = [];
  const timeline = new TimelineController(doc, () => {}, frame => samples.push(frame));
  timeline.resize(1610, 260);
  const nextToCut = timeline.frameToX(50) + 1;
  timeline.skimAt(nextToCut, true);
  assert.deepEqual([timeline.skimFrame, timeline.skimBoundary], [50, null]);
  timeline.setSkimSnapInverted(false);
  assert.deepEqual([timeline.skimFrame, timeline.skimBoundary], [50, 50]);
  assert.deepEqual(samples, [50]);
  timeline.clearSkim();
  timeline.setSkimSnapEnabled(false);
  timeline.setSkimSnapInverted(true);
  assert.deepEqual([timeline.skimFrame, timeline.skimBoundary], [null, null]);
  assert.deepEqual(samples, [50, null]);
});

test('moving the playhead discards the stored skim point', () => {
  const samples: (number | null)[] = [];
  const timeline = new TimelineController(doc, () => {}, frame => samples.push(frame));
  timeline.resize(1610, 260);
  for (const movePlayhead of [() => timeline.keyboard('Home'), () => timeline.setPlaybackFrame(20)]) {
    timeline.setSkimSnapInverted(false);
    timeline.skimAt(timeline.frameToX(50) - 5);
    movePlayhead();
    timeline.setSkimSnapInverted(true);
    assert.deepEqual([timeline.skimFrame, timeline.skimBoundary], [null, null]);
  }
  assert.deepEqual(samples, [50, 50]);
});

test('the parked playhead takes precedence over an equally close cut when skimming', () => {
  const timeline = new TimelineController(doc, () => {}, () => {}, undefined, 110);
  timeline.resize(1610, 260);
  timeline.setPlaybackFrame(20);
  timeline.skimAt(timeline.frameToX(20) - 16);
  assert.equal(timeline.skimFrame, 20);
  assert.equal(timeline.skimSnappedToPlayhead, true);
  timeline.skimAt(timeline.frameToX(20) + 17);
  assert.equal(timeline.skimSnappedToPlayhead, false);
  timeline.setPlaybackFrame(50);
  timeline.skimAt(timeline.frameToX(50) - 4);
  assert.equal(timeline.skimBoundary, 50);
  assert.equal(timeline.skimSnappedToPlayhead, true);
  timeline.setPlaybackFrame(52);
  timeline.skimAt(timeline.frameToX(51));
  assert.equal(timeline.skimBoundary, 52);
  assert.equal(timeline.skimSnappedToPlayhead, true);
  timeline.clearSkim();
  assert.equal(timeline.skimSnappedToPlayhead, false);
});

test('the default 16 CSS pixel skimmer radius stays fixed across zoom levels', () => {
  const timeline = new TimelineController(doc, () => {}, () => {}, undefined, 110);
  timeline.resize(1618, 260);
  timeline.setPlaybackFrame(20);
  // The same pointer distance spans different numbers of frames at each zoom.
  for (const [zoom, pixelsPerFrame] of [[1, 10], [0.5, 20], [0.5, 40]]) {
    timeline.zoom(zoom, 50);
    assert.equal(timeline.layout().pixelsPerFrame, pixelsPerFrame);
    const cut = timeline.frameToX(50);
    timeline.skimAt(cut - 16);
    assert.deepEqual([timeline.skimBoundary, timeline.skimFrame, timeline.cursor], [50, 50, 20]);
    timeline.skimAt(cut - 17);
    assert.equal(timeline.skimBoundary, null);
  }
});

test('the skimmer ignores hidden markers and cues on clips outside the viewport', () => {
  const clip = 'V2:badge@20';
  const marker = (frame: number, visible: boolean, owner?: string): NonNullable<Inspection['markerOccurrences']>[number] => ({
    id: String(frame), file: 'composition.timeline', scope: 'root', occurrence: owner ?? 'root',
    visible, projected: owner !== undefined, clip: owner,
    span: { kind: 'point', at: { kind: 'frames', frame } },
    start: frame, end: frame, exactStart: String(frame), exactEnd: String(frame),
  });
  const timeline = new TimelineController({
    ...doc,
    placements: [...doc.placements, { path: clip, track: 'V2', name: 'badge', local: [20, 40], project: [20, 40] }],
    markerOccurrences: [marker(30, true, clip), marker(34, false), marker(61, true)],
  }, () => {}, () => {}, undefined, 110);
  timeline.resize(710, bodyTop + trackHeight);
  timeline.zoom(0.4, 0);
  assert.equal(timeline.layout().visible[1], 60);
  const skimNear = (frame: number) => {
    timeline.skimAt(timeline.frameToX(frame) - 1);
    return timeline.skimBoundary;
  };
  // A visible cue can snap its clip, while hidden and offscreen cues never pull the pointer.
  assert.equal(skimNear(30), 30);
  assert.equal(skimNear(34), null);
  assert.equal(skimNear(60), null);
  timeline.scrollRows(trackHeight);
  assert.deepEqual(timeline.layout().rows.map(row => row.label), ['V1']);
  assert.equal(skimNear(30), null);
  timeline.pan(20);
  assert.equal(skimNear(61), 61);
});

test('two completed clicks enter the same clip within 350 ms and less than four CSS pixels', () => {
  for (const [gap, distance, differentClip, opens] of [
    [350, 3.75, false, true],
    [351, 0, false, false],
    [100, 4, false, false],
    [100, 0, true, false],
  ] as const) {
    const entered: string[] = [];
    const timeline = new TimelineController(doc, () => {}, undefined, {
      select() {}, enterScope: path => entered.push(path), setTrackEnabled() {},
      beginPlacementMove() {}, updatePlacementMove() {}, finishPlacementMove() {}, cancelPlacementMove() {},
    });
    timeline.resize(1710, 260);
    const y = timeline.layout().rows[0]!.top + 10;
    const click = (x: number, time: number) => {
      timeline.pointerDown(x, y);
      timeline.pointerUp(x, y, time);
    };
    // Both shots use the same scene. A second occurrence cannot complete the first one's click pair.
    click(timeline.frameToX(25), 100);
    click(timeline.frameToX(differentClip ? 125 : 25) + distance, 100 + gap);
    assert.deepEqual(entered, opens ? ['V1:card@0'] : [], `gap ${gap}, distance ${distance}, other clip ${differentClip}`);
  }
});

test('a drag or pointer cancellation clears the clip double-click sequence', () => {
  for (const interrupt of ['drag', 'cancel'] as const) {
    const opened: string[] = [];
    const timeline = new TimelineController(doc, () => {}, undefined, {
      select() {}, enterScope: path => opened.push(path), setTrackEnabled() {},
      beginPlacementMove() {}, updatePlacementMove() {}, finishPlacementMove() {}, cancelPlacementMove() {},
    });
    timeline.resize(1710, 260);
    const x = timeline.frameToX(25), y = timeline.layout().rows[0]!.top + 10;
    const click = (time: number) => {
      timeline.pointerDown(x, y);
      timeline.pointerUp(x, y, time);
    };
    click(100);
    timeline.pointerDown(x, y);
    if (interrupt === 'drag') {
      // Returning to the same position still counts as a drag.
      timeline.pointerMove(x + 4, y);
      timeline.pointerUp(x, y, 150);
    } else {
      timeline.cancelDrag();
    }
    click(200);
    assert.deepEqual(opened, []);
    click(250);
    assert.deepEqual(opened, ['V1:card@0']);
  }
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

test('the shared row model includes offscreen rows and uses the same scroll and key layout as the plot', () => {
  const picture = doc.placements[0];
  const children = doc.definitions.card.layers;
  const timeline = new TimelineController({
    ...doc,
    placements: [...doc.placements, { ...picture, track: 'A1', path: 'A1:card@0' }],
    definitions: { card: { layers: [{ name: 'Group', kind: 'group', start: 0, end: null, children, tracks: [] }] } },
  }, () => {});
  timeline.usePlotLayout();
  timeline.resize(900, 82);
  const first = timeline.rowLayout();
  assert.equal(first.scope, 'root');
  assert.deepEqual(first.rows.map(row => [row.id, row.parentId, row.top]), [['lane/V1', null, 0], ['lane/A1', null, 56]]);
  assert.deepEqual([first.rulerHeight, first.scrollTop, first.contentHeight, first.viewportHeight], [26, 0, 112, 56]);
  assert.deepEqual(timeline.layout().rows.map(row => row.id), ['lane/V1']);
  timeline.selectRow('lane/A1');
  assert.equal(timeline.rowLayout().rows[1]!.selected, true);
  assert.equal(first.rows[1]!.selected, false);
  timeline.setScrollTop(1000);
  const scrolled = timeline.rowLayout();
  assert.equal(scrolled.scrollTop, 56);
  const lane = scrolled.rows[1]!;
  assert.deepEqual(timeline.layout().rows.map(row => [row.id, row.top]), [[lane.id, scrolled.rulerHeight + lane.top - scrolled.scrollTop]]);

  timeline.enter(picture.path);
  const scope = timeline.rowLayout();
  assert.equal(scope.scope, picture.path);
  assert.deepEqual(timeline.scopeNavigation.currentUse, { index: 1, count: 3 });
  const [group, layer, property] = scope.rows;
  assert.equal(group.expanded, true);
  assert.equal(layer.parentId, group.id);
  assert.equal(layer.expanded, true);
  assert.equal(property.parentId, layer.id);
  assert.deepEqual(property.keys.map(key => key.frame), [5, 9]);
  timeline.pan(400);
  assert.deepEqual(timeline.rowLayout().rows[2]!.keys.map(key => key.frame), [5, 9]);
  timeline.setRowExpanded(group.id, false);
  assert.equal(timeline.rowLayout().rows.length, 1);
  timeline.up();
  timeline.enter(picture.path);
  assert.deepEqual(timeline.rowLayout().rows.map(row => row.id), [group.id, layer.id, property.id]);
});

test('custom ruler, track and expanded row heights drive layout, input and scrolling', () => {
  const picture = doc.placements[0];
  const timeline = new TimelineController({
    ...doc,
    placements: [...doc.placements, { ...picture, track: 'A1', path: 'A1:card@0' }],
  }, () => {});
  assert.deepEqual(timeline.layout().heights, { ruler: 26, track: 56, row: 28 });
  timeline.setHeights({ ruler: 36, track: 40, row: 18 });
  const rowsTop = bodyTop + 10;
  timeline.resize(900, rowsTop + 40);
  assert.equal(timeline.layout().bodyTop, rowsTop);
  assert.deepEqual(timeline.layout().rows.map(row => [row.label, row.top, row.height]), [['V1', rowsTop, 40]]);
  const x = timeline.frameToX(20);
  assert.equal(timeline.hitTest(x, rowsTop - 1)?.kind, 'time');
  assert.equal(timeline.hitTest(x, rowsTop)?.kind, 'clip');
  assert.equal(timeline.dropAt(x, rowsTop - 1), null);
  assert.equal(timeline.dropAt(x, rowsTop)?.track, 'V1');

  timeline.keyboard('ArrowDown');
  assert.equal(timeline.layout().rows[0].top, rowsTop - 18);
  timeline.keyboard('PageDown');
  assert.deepEqual(timeline.layout().rows.map(row => [row.label, row.top, row.height]), [['A1', rowsTop, 40]]);

  timeline.enter(picture.path);
  assert.deepEqual(timeline.layout().rows.map(row => [row.kind, row.top, row.height]), [
    ['layer', rowsTop, 18],
    ['property', rowsTop + 18, 18],
  ]);

  timeline.setHeights({ track: 48.5 });
  const partial = timeline.layout();
  assert.deepEqual(partial.heights, { ruler: 26, track: 48.5, row: 28 });
  assert.throws(() => timeline.setHeights({ ruler: 40, row: 0 }), RangeError);
  assert.equal(timeline.layout(), partial);
  timeline.setHeights();
  assert.deepEqual(timeline.layout().heights, { ruler: 26, track: 56, row: 28 });
});

test('the full source supports skimming and parking while key edits stay inside the used range', () => {
  const snapshot = structuredClone(doc);
  snapshot.duration = 190;
  snapshot.placements[0].in = 7;
  snapshot.placements[1].in = 7;
  snapshot.definitions.card.sourceDuration = 80;
  const [title] = snapshot.definitions.card.layers;
  snapshot.definitions.card.layers = [{ ...title, start: 0, authoredPath: [0], tracks: [], end: null,
    children: [{ ...title, start: 0, authoredPath: [0, 0], tracks: [], end: null }],
  }];
  const seeks: SeekIntent[] = [];
  const skims: (number | null | SourceSample)[] = [];
  const moves: number[] = [];
  const c = new TimelineController(snapshot, intent => seeks.push(intent), (frame, source) => skims.push(source ?? frame), {
    select() {}, enterScope() {}, setTrackEnabled() {},
    beginPlacementMove() {}, updatePlacementMove() {}, finishPlacementMove() {}, cancelPlacementMove() {},
    moveKey(_layer, _property, _frame, to) { moves.push(to); },
  });
  c.resize(1000, 400);
  const scope = snapshot.placements[1].path;
  const state: EditorState = {
    sessionId: 'session', revision: 0, hudVersion: 1, frame: 120, scope,
    selection: null, selections: [], selectionSource: null, hud: null, marquee: null, hover: null,
    placementMove: null, transform: null, handle: null, tracks: [], dirty: false, conflict: false, canUndo: false, canRedo: false,
  };
  c.setEditorState(state);
  const targets = c.sceneLayerTargets();
  assert.deepEqual(targets, [{ occurrence: scope, layers: [0] }, { occurrence: scope, layers: [0, 0] }]);
  c.setSceneLayerKeys(targets.map((layer, index) => ({
    layer, properties: [{ name: 'opacity', label: 'Opacity', frames: [92, 99, 106 + index, 149, 150, 172, 173] }],
  })));
  const properties = () => c.rowLayout().rows.filter(row => row.kind === 'property');
  assert.deepEqual(c.layout().source, [93, 173]);
  assert.deepEqual(c.layout().scope, [100, 150]);
  assert.deepEqual(properties().map(row => row.keys.map(key => key.frame)),
    [[99, 106, 149, 150, 172], [99, 107, 149, 150, 172]]);
  assert(properties().every(row => !row.selected));
  const x = (frame: number) => c.frameToX(frame);
  const row = c.layout().rows.find(row => row.kind === 'property')!;
  const y = row.top + row.height / 2;
  assert.equal(c.hitTest(x(99), y)?.kind, 'time');
  assert.equal(c.hitTest(x(150), y)?.kind, 'time');
  assert.equal(c.pointerDown(x(99), y), true);
  c.pointerUp(x(99), y);
  assert.equal(c.cursor, 120, 'Parking on unused source keeps the film edit frame');
  assert.equal(c.playheadPosition, 99);
  assert.deepEqual(c.sourceSample(c.previewFrame), { source: 'card', frame: 6 });
  assert.equal(c.dropAt(x(151), y), null);
  c.setPlaybackFrame(120);
  c.skimAt(x(130));
  c.skimAt(x(160));
  assert.deepEqual(skims, [130, { source: 'card', frame: 67 }]);
  c.skimAt(x(100.25));
  assert.equal(c.skimBoundary, null, 'The nearby diamond in the unused source range has no snap target');
  c.clearSkim();

  c.pointerDown(x(102), y - 3);
  c.pointerMove(x(160), y + 3);
  c.pointerUp(x(160), y + 3);
  assert.deepEqual(properties()[0].keys.filter(key => key.selected).map(key => key.frame), [106, 149]);
  c.pointerDown(x(106), y);
  c.pointerMove(x(160), y);
  c.pointerUp(x(160), y);
  assert.deepEqual(moves, [149]);
  c.beginScrub(x(120));
  c.pointerMove(x(94));
  c.pointerMove(x(120));
  assert.equal(c.previewFrame, 120, 'Dragging back onto the parked frame immediately leaves the source preview');
  c.pointerUp(x(160));
  assert.deepEqual(seeks.slice(-4), [
    { frame: 120, phase: 'scrub' },
    { frame: 120, phase: 'scrub', source: { source: 'card', frame: 1 } },
    { frame: 120, phase: 'scrub' },
    { frame: 120, phase: 'exact', source: { source: 'card', frame: 67 } },
  ]);

  c.setPlaybackFrame(149);
  c.finishPlayback();
  assert.equal(c.playheadPosition, 150);
  assert.equal(c.cursor, 149);
  c.setRowExpanded('layer/0/0', false);
  assert.equal(properties().length, 1);
  c.setRowExpanded('layer/0/0', true);
  assert.equal(properties().length, 2);
  c.setEditorState({ ...state, frame: 10, hudVersion: 2, scope: snapshot.placements[0].path });
  assert.equal(properties().length, 0);
  c.seekTo(-5);
  assert.equal(c.playheadPosition, -5);
  assert.equal(c.cursor, 10);
  assert.deepEqual(c.sourceSample(c.previewFrame), { source: 'card', frame: 2 });
  assert.deepEqual(seeks.at(-1), { frame: 10, phase: 'exact', source: { source: 'card', frame: 2 } });
});

test('a keyframe marquee selects diamonds across property rows and keeps the playhead parked', () => {
  const snapshot = structuredClone(doc);
  const layer = snapshot.definitions.card.layers[0];
  layer.tracks.push({ name: 'scale', keys: [{ frame: 0, value: 1 }, { frame: 6, value: 2 }] });
  const seeks: SeekIntent[] = [];
  const c = new TimelineController(snapshot, intent => seeks.push(intent));
  c.resize(900, 300);
  c.enter(snapshot.placements[0].path);
  const rows = c.layout().rows.filter(row => row.kind === 'property');
  const top = rows[0].top + 3, below = rows[1].top + rows[1].height - 3;
  const left = c.frameToX(4), right = c.frameToX(10);
  const selected = () => c.rowLayout().rows.filter(row => row.kind === 'property')
    .map(row => row.keys.filter(key => key.selected).map(key => key.frame));
  c.pointerDown(left, top);
  c.pointerMove(right, below);
  assert.deepEqual(selected(), [[5, 9], [5]]);
  c.pointerUp(right, below);
  assert.equal(c.marquee, null);
  assert.equal(c.hasMarqueeKeySelection, true);
  assert.deepEqual(selected(), [[5, 9], [5]]);
  assert.deepEqual(seeks, []);

  c.pointerDown(c.frameToX(20), below);
  c.pointerMove(c.frameToX(13), top);
  assert.deepEqual(selected(), [[], []]);
  c.pointerUp();
  assert.deepEqual(selected(), [[5, 9], [5]], 'canceling another drag keeps the selection');
  c.keyboard('Escape');
  assert.equal(c.shownScope, snapshot.placements[0].path);
  assert.deepEqual(selected(), [[], []]);
});

test('shot edges ripple by default, Option trims, and shared cuts roll from either side', () => {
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
  c.resize(1710, 400);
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
  assert.deepEqual([edge(20.1, 'V2'), edge(40, 'V2'), edge(59.9, 'V2')], ['start', 'clip', 'end']);
  assert.deepEqual([edge(30.1, 'V1'), edge(29.9, 'V1')], ['start', 'end']);

  // The start of the badge: its other end and its pictures stay where they are.
  // An overlay floats in film time, so its edge trims in every editing model.
  c.pointerDown(c.frameToX(20.1), y('V2'));
  c.pointerMove(c.frameToX(25.1));
  assert.deepEqual(take(), [['begin', 'V2:badge@20', 'start', 'trim'], ['update', { start: 25 }]]);
  assert.equal(row('V2').clips[0]?.trimEdge, 'start');
  assert.deepEqual([drawn('V2').badge, c.cursor, c.trimming], [[25, 60], 0, true]);
  assert.equal(row('V2').clips.find(item => item.placement.name === 'badge')!.shift, undefined);
  // It cannot start before the first frame of what it shows.
  c.pointerMove(c.frameToX(-79.9));
  assert.deepEqual([take(), drawn('V2').badge], [[['update', { start: 20 }]], [20, 60]]);
  c.cancelDrag();
  assert.equal(row('V2').clips[0]?.trimEdge, undefined);
  c.setPlaybackFrame(0);
  take();

  // The few pixels on the cut between `a` and `b` are the cut itself. It rolls, held from either side.
  const cut = (frame: number) => {
    const hit = c.hitTest(c.frameToX(frame), y('V1'));
    return hit?.kind === 'edge' ? [hit.edge, hit.cut] : null;
  };
  assert.deepEqual([cut(29.9), cut(30.1), cut(29.6), cut(30.4), cut(89.9)],
    [['end', true], ['start', true], ['end', false], ['start', false], ['end', false]]);
  c.pointerDown(c.frameToX(29.9), y('V1'));
  c.pointerMove(c.frameToX(39.9));
  assert.deepEqual(take(), [['begin', 'V1:a@0', 'end', 'roll'], ['update', { end: 40 }]]);
  assert.deepEqual([drawn('V1'), c.cursor], [{ a: [0, 40], b: [40, 90], c: [100, 150] }, 0]);
  c.cancelDrag();
  c.setPlaybackFrame(0);
  take();
  c.pointerDown(c.frameToX(30.1), y('V1'));
  c.pointerMove(c.frameToX(40.1));
  assert.deepEqual(take(), [['begin', 'V1:b@30', 'start', 'roll'], ['update', { start: 40 }]]);
  assert.deepEqual([drawn('V1'), c.cursor], [{ a: [0, 40], b: [40, 90], c: [100, 150] }, 0]);
  c.cancelDrag();
  c.setPlaybackFrame(0);
  take();

  // Beside the cut, the edge of a shot does what the host's editing model says.
  // The film closes up behind a shorter shot, as in Final Cut Pro. What starts
  // after the shot comes along, and what starts on it stays.
  c.pointerDown(c.frameToX(29.6), y('V1'));
  c.pointerMove(c.frameToX(24.6));
  assert.deepEqual(take(), [['begin', 'V1:a@0', 'end', 'ripple'], ['update', { end: 25 }]]);
  assert.deepEqual([drawn('V1'), drawn('V2'), drawn('V3'), c.cursor],
    [{ a: [0, 25], b: [25, 85], c: [95, 145] }, { badge: [20, 60], mark: [75, 115] }, { note: [0, 10] }, 0]);
  c.cancelDrag();
  c.setPlaybackFrame(0);
  take();
  // At the head the shot keeps its first frame and loses ten frames of itself.
  // The overlay that starts on it goes with its picture.
  c.pointerDown(c.frameToX(30.4), y('V1'));
  c.pointerMove(c.frameToX(40.4));
  assert.deepEqual(take(), [['begin', 'V1:b@30', 'start', 'ripple'], ['update', { start: 40 }]]);
  assert.deepEqual([drawn('V1'), drawn('V2'), c.cursor],
    [{ a: [0, 30], b: [30, 80], c: [90, 140] }, { badge: [20, 60], mark: [70, 110] }, 0]);
  c.cancelDrag();
  c.setPlaybackFrame(0);
  take();
  // With the alternate key the same edge moves alone and leaves a gap.
  c.pointerDown(c.frameToX(29.6), y('V1'), true);
  c.pointerMove(c.frameToX(24.6));
  assert.deepEqual(take(), [['begin', 'V1:a@0', 'end', 'trim'], ['update', { end: 25 }]]);
  assert.deepEqual(drawn('V1'), { a: [0, 25], b: [30, 90], c: [100, 150] });
  c.cancelDrag();
  c.setPlaybackFrame(0);
  take();

  // One assignment gives the host the other school: an edge moves alone, as in
  // Premiere and Resolve, and stops at the next shot. The alternate key ripples.
  c.editing = trackEditing;
  c.pointerDown(c.frameToX(89.6), y('V1'));
  c.pointerMove(c.frameToX(94.6));
  assert.deepEqual(take(), [['begin', 'V1:b@30', 'end', 'trim'], ['update', { end: 95 }]]);
  c.pointerMove(c.frameToX(189.6));
  assert.deepEqual([take(), drawn('V1').b], [[['update', { end: 100 }]], [30, 100]]);
  c.cancelDrag();
  c.setPlaybackFrame(0);
  take();
  c.pointerDown(c.frameToX(89.6), y('V1'), true);
  c.pointerMove(c.frameToX(84.6));
  assert.deepEqual(take(), [['begin', 'V1:b@30', 'end', 'ripple'], ['update', { end: 85 }]]);
  assert.deepEqual(drawn('V1'), { a: [0, 30], b: [30, 85], c: [95, 145] });
  c.cancelDrag();
  c.setPlaybackFrame(0);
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

test('trim and slide edits commit the snapped edge', () => {
  const overlay: Inspection['placements'][number] = {
    path: 'V2:badge@20', name: 'badge', track: 'V2', local: [20, 40], project: [20, 40],
  };
  const anchor: Inspection['placements'][number] = {
    path: 'V1:shot@60', name: 'shot', track: 'V1', local: [60, 100], project: [60, 100],
  };
  const updates: unknown[] = [];
  const c = new TimelineController({ ...doc, placements: [anchor, overlay] }, () => {}, undefined, {
    select() {}, enterScope() {}, setTrackEnabled() {}, beginPlacementMove() {},
    updatePlacementMove: destination => updates.push(destination),
    finishPlacementMove: () => { updates.push('finish'); }, cancelPlacementMove() {},
  });
  c.resize(1710, 400);
  const laneY = c.layout().rows[0]!.top + 10;
  const tail = c.frameToX(40) - 1;
  c.pointerDown(tail, laneY);
  c.pointerMove(tail + 190, laneY);
  assert.equal(c.placementSnapFrame, 60);
  assert.equal(c.layout().rows[0]?.clips[0]?.trimEdge, 'end');
  assert.deepEqual(updates, [{ end: 60 }]);
  c.pointerUp(tail + 190, laneY);
  assert.equal(c.placementSnapFrame, undefined);
  assert.equal(c.layout().rows[0]?.clips[0]?.trimEdge, undefined);
  assert.deepEqual(updates.splice(0), [{ end: 60 }, 'finish']);

  c.setPlaybackFrame(120);
  const grab = c.frameToX(30);
  c.pointerDown(grab, laneY);
  assert.equal(c.cursor, 120, 'A press that could become a move leaves the playhead parked');
  c.pointerMove(grab + 190, laneY);
  assert.equal(c.placementSnapFrame, 60);
  assert.deepEqual(updates, [{ start: 40 }], 'The trailing edge snaps to the next clip');
  c.pointerMove(grab + 990, laneY);
  assert.equal(c.placementSnapFrame, 120);
  assert.equal(c.cursor, 120);
  assert.deepEqual(updates, [{ start: 40 }, { start: 120 }], 'The leading edge snaps to the parked playhead');
  c.pointerUp(grab + 990, laneY);
  assert.equal(c.placementSnapFrame, undefined);
  assert.equal(c.cursor, 120);
  assert.deepEqual(updates, [{ start: 40 }, { start: 120 }, 'finish']);
});

test('plotted diamonds snap the skimmer, playhead and clip edits, and command arrows find them offscreen', () => {
  const snapshot = structuredClone(doc);
  const occurrence = snapshot.placements[1].path;
  const layer = { occurrence, layers: [0] };
  const selection = { kind: 'layer' as const, ...layer };
  snapshot.definitions.card.layers[0].authoredPath = [0];
  snapshot.placements.push({ path: 'V2:badge@20', name: 'badge', track: 'V2', local: [20, 40], project: [20, 40] });
  const seeks: SeekIntent[] = [];
  const c = new TimelineController(snapshot, seek => seeks.push(seek), () => {}, {
    select() {}, enterScope() {}, setTrackEnabled() {}, beginPlacementMove() {},
    updatePlacementMove() {}, finishPlacementMove() {}, cancelPlacementMove() {},
  });
  c.resize(1710, 400);
  c.setEditorState({
    sessionId: 'session', revision: 0, hudVersion: 0, frame: 50, scope: 'root',
    selection, selections: [selection], selectionSource: null, hud: null, marquee: null, hover: null,
    placementMove: null, transform: null, handle: null, tracks: [], dirty: false, conflict: false, canUndo: false, canRedo: false,
  });
  c.setLayerKeys([{ layer, properties: [{ name: 'opacity', label: 'Opacity', frames: [122] }] }]);
  const x = (frame: number) => c.frameToX(frame);
  c.skimAt(x(121));
  assert.equal(c.skimBoundary, 122);
  c.setSkimSnapInverted(true);
  assert.equal(c.skimBoundary, null);
  c.setSkimSnapInverted(false);
  assert.equal(c.skimBoundary, 122);
  c.beginScrub(x(50));
  c.pointerMove(x(121));
  assert.equal(c.scrubSnapped, true);
  c.pointerUp(x(121));
  assert.deepEqual(seeks.at(-1), { frame: 122, phase: 'exact' });

  c.setPlaybackFrame(50);
  const lane = c.layout().rows.find(row => row.label === 'V2')!;
  const y = lane.top + 14;
  const tail = x(40) - 1;
  c.pointerDown(tail, y);
  c.pointerMove(tail + x(121) - x(40), y);
  assert.equal(c.placementSnapFrame, 122);
  c.cancelDrag();

  const grab = x(30);
  c.pointerDown(grab, y);
  c.pointerMove(grab + x(122.5) - x(40), y);
  assert.equal(c.placementSnapFrame, 122);
  c.cancelDrag();

  c.setPlaybackFrame(105);
  c.zoom(1 / 10, 105);
  assert.ok(c.layout().visible[1] < 122);
  c.keyboard('ArrowRight', false, true);
  assert.deepEqual(seeks.at(-1), { frame: 122, phase: 'exact' });
});

test('trim and slide snap the moving edge within 16 CSS pixels at every tested zoom', () => {
  const snapshot: Inspection = {
    ...doc,
    placements: [
      { path: 'V2:badge@20', name: 'badge', track: 'V2', local: [20, 40], project: [20, 40] },
      { path: 'V1:shot@60', name: 'shot', track: 'V1', local: [60, 100], project: [60, 100] },
    ],
  };
  const updates: unknown[] = [];
  const timeline = new TimelineController(snapshot, () => {}, undefined, {
    select() {}, enterScope() {}, setTrackEnabled() {}, beginPlacementMove() {},
    updatePlacementMove: to => updates.push(to), finishPlacementMove() {}, cancelPlacementMove() {},
  }, 110);
  timeline.resize(1610, 260);
  const y = timeline.layout().rows[0]!.top + 10;
  // Both the grabbed trim edge and the trailing slide edge approach the same cut.
  for (const zoom of [1, 0.5, 0.5]) {
    timeline.zoom(zoom, 45);
    const delta = timeline.frameToX(60) - timeline.frameToX(40);
    for (const [grab, expected] of [
      [timeline.frameToX(40) - 1, { end: 60 }],
      [timeline.frameToX(36), { start: 40 }],
    ] as const) {
      updates.length = 0;
      timeline.pointerDown(grab, y);
      timeline.pointerMove(grab + delta - 16, y);
      assert.equal(timeline.placementSnapFrame, 60);
      assert.deepEqual(updates, [expected]);
      timeline.pointerMove(grab + delta - 17, y);
      assert.equal(timeline.placementSnapFrame, undefined);
      timeline.cancelDrag();
    }
  }
});

test('dropping within 16 px of the original placement cancels a trim, slide or reorder', () => {
  const overlay: Inspection['placements'][number] = {
    path: 'V2:badge@20', name: 'badge', track: 'V2', local: [20, 40], project: [20, 40],
  };
  for (const [track, grabFrame, departure, original] of [
    ['V2', 39.9, 80, 40], // Trim the overlay's end.
    ['V2', 30, 80, 20], // Slide the overlay by its body.
    ['V1', 25, 850, 0], // Reorder the first shot across a gap.
  ] as const) {
    const calls: unknown[] = [];
    const c = new TimelineController({ ...doc, placements: [...doc.placements, overlay] }, () => {}, undefined, {
      select() {}, enterScope() {}, setTrackEnabled() {}, beginPlacementMove() {},
      updatePlacementMove: destination => calls.push(destination),
      finishPlacementMove: () => { calls.push('finish'); },
      cancelPlacementMove: () => { calls.push('cancel'); },
    });
    c.resize(1710, 400);
    c.setPlaybackFrame(75);
    const row = () => c.layout().rows.find(item => item.label === track)!;
    const y = row().top + 10;
    const grab = c.frameToX(grabFrame);
    c.pointerDown(grab, y);
    c.pointerMove(grab + departure, y);
    assert.equal(calls.length, 1);
    c.pointerMove(grab + 16, y);
    assert.equal(c.placementSnapFrame, original);
    if (track === 'V1') assert.equal(row().clips.find(clip => clip.placement.project[0] === 100)?.x, c.frameToX(100));
    c.pointerUp(grab + 16, y);
    assert.equal(calls.at(-1), 'cancel');
    assert.equal(c.placementSnapFrame, undefined);
  }
});

test('vertical clip drags name compatible lanes and cancel when the drop overlaps', async () => {
  for (const [source, destination] of [['V2', 'V3'], ['A1', 'A2']] as const) {
    const moving = { path: `${source}:moving@20`, name: 'moving', track: source,
      local: [20, 40] as [number, number], project: [20, 40] as [number, number] };
    const neighbor = { path: `${destination}:neighbor@70`, name: 'neighbor', track: destination,
      local: [70, 100] as [number, number], project: [70, 100] as [number, number] };
    const snapshot = { ...doc, placements: [...doc.placements, moving, neighbor] };
    const calls: unknown[] = [];
    const c = new TimelineController(snapshot, () => {}, undefined, {
      select() {}, enterScope() {}, setTrackEnabled() {}, beginPlacementMove() {},
      updatePlacementMove: to => { calls.push(to); },
      finishPlacementMove: () => { calls.push('finish'); }, cancelPlacementMove: () => { calls.push('cancel'); },
    });
    c.resize(1710, 400);
    const row = (label: string) => c.layout().rows.find(row => row.label === label)!;
    const x = c.frameToX(30);
    c.pointerDown(x, row(source).top + 10);
    c.pointerMove(x, row(destination).top + 10);
    assert.deepEqual(calls, [{ start: 20, track: destination }]);
    assert.ok(row(destination).clips.some(clip => clip.placement.path === moving.path));
    const accepted = { ...moving, track: destination, path: `${destination}:moving@20` };
    c.replace({ ...snapshot, placements: [...doc.placements, accepted, neighbor] }, undefined, accepted.path);
    assert.equal(row(source).clips.length, 0, 'The source lane holds its place during the drag');
    c.pointerMove(x, row(source).top + 10);
    assert.deepEqual(calls, [{ start: 20, track: destination }, { start: 20 }]);
    c.pointerUp(x, row(source).top + 10);
    assert.equal(calls.at(-1), 'cancel');
    await Promise.resolve();

    c.replace(snapshot);
    c.pointerDown(x, row(source).top + 10);
    c.pointerMove(x, row(destination).top + 10);
    c.pointerMove(x + 600, row(destination).top + 10);
    assert.equal(c.blockedMove, true);
    c.pointerUp(x + 600, row(destination).top + 10);
    assert.deepEqual(calls.slice(-2), [{ start: 20, track: destination }, 'cancel']);
    await Promise.resolve();

    c.pointerDown(x, row(source).top + 10);
    c.pointerUp(x, row(destination).top + 10);
    assert.deepEqual(calls.slice(-2), [{ start: 20, track: destination }, 'finish']);
  }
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
