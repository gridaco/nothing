import assert from 'node:assert/strict';
import test from 'node:test';
import { TimelineController, bodyTop, rowHeight, trackHeight } from '../src/timeline/index.ts';
import type { Inspection, SeekIntent } from '../src/timeline/index.ts';
import type { EditorState, EditorTarget, RevisionChange, TimelineChange } from '../src/client/types.ts';

const doc: Inspection = {
  name: 'Edit',
  fps: [24000, 1001],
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
    placementMove: null,
    tracks: [{ scope: 'root', track: 'V2', enabled: false, editable: true }],
    dirty: true, conflict: false, canUndo: true, canRedo: false,
  };
  const selections: EditorTarget[] = [];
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
  assert.deepEqual(root.rows[0].clips.map(clip => clip.selected), [false, true]);
  const picked = root.rows.find(row => row.selected)!;
  assert.deepEqual([picked.label, picked.range], ['Group › Title', [105, 125]]);
  c.selectRow(picked.id);
  assert.deepEqual(selections, [selected]);
  const first = root.rows[0].clips[0];
  c.pointerDown((first.right + first.x) / 2, root.rows[0].top + 4);
  assert.deepEqual(selections.at(-1), { kind: 'placement', occurrence: 'V1:card@0' });
  assert.equal(c.layout().rows[0].clips[1].selected, true);
  c.toggleTrack('lane/V2');
  assert.deepEqual(trackChanges, [['root', 'V2', true]]);
  assert.equal(c.layout().rows.find(row => row.id === 'lane/V2')?.track?.enabled, false);
  c.setEditorState({ ...state, hudVersion: 5, selections: [selected, badge] });
  const multi = c.layout();
  assert.deepEqual(multi.rows.flatMap(row => row.clips.filter(clip => clip.selected).map(clip => clip.placement.path)),
    ['V1:card@100', 'V2:overlay@0']);
  assert.deepEqual(multi.rows.filter(row => row.selected).map(row => row.target), [selected, badge]);
  assert.equal(new Set(multi.rows.map(row => row.id)).size, multi.rows.length);
  c.enter('V1:card@100');
  assert.deepEqual(scopes, ['V1:card@100']);
  assert.equal(c.layout().scopePath, '');
  c.setEditorState({ ...state, hudVersion: 6, scope: 'V1:card@100', tracks: [] });
  assert.equal(c.layout().rows.find(row => row.id === 'layer/1/0')?.selected, true);
});

test('accepted change marks name the two uses, preserve gaps and expose a one-frame cut when zoomed out', () => {
  const card0 = 'V1:card@0', card1 = 'V1:card@100', child = card1 + '/CAM:detail@1';
  const snapshot = structuredClone(doc);
  snapshot.placements[1]!.children = [{path: child, name: 'detail', track: 'CAM',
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
  const [first, second] = c.layout().rows[0]!.clips;
  assert.deepEqual(first!.changedRanges, [[10,12]]);
  assert.deepEqual(second!.changedRanges, [[101,102]]);
  assert.deepEqual(c.layout().rows[1]!.clips[0]!.changedRanges, []);
  assert.deepEqual(c.layout().rulerChanges, []);
  const [left, right] = c.markBounds([101,102], second)!;
  assert.equal(right - left, 3);
  const x = right - 0.1, y = bodyTop + trackHeight - 5;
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
  c.pointerDown((clip.x + clip.right) / 2, 64, 2);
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
    placementMove: null, tracks: [], dirty: false, conflict: false, canUndo: false, canRedo: false,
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
  const take = () => calls.splice(0).filter(([name]) => name !== 'select');
  const row = (track: string) => c.layout().rows.find(item => item.id === 'lane/' + track)!;
  const lane = (track: string) => row(track).top + 4;
  // The clip in the hand is painted last. Find the first badge by position.
  const badge = () => row('V2').clips.toSorted((a, b) => a.x - b.x)[0];
  const shown = () => [c.frameAt(badge().x), badge().shift];
  assert.equal(c.layout().pixelsPerFrame, 4);
  const grab = c.frameToX(30);

  // A click selects and parks without starting an edit.
  c.pointerDown(grab, lane('V2'));
  assert.deepEqual(calls, [['select', { kind: 'placement', occurrence: 'V2:badge@20' }]]);
  assert.equal(c.dragging, true);
  c.pointerMove(grab + 3);
  c.pointerUp(grab + 3);
  assert.deepEqual([take(), c.dragging, c.moving, c.cursor, badge().shift], [[], false, false, 30, undefined]);

  // The clip is drawn under the pointer before the engine has answered anything.
  c.pointerDown(grab, lane('V2'));
  c.pointerMove(grab + 40);
  assert.deepEqual([take(), c.moving], [[['begin', 'V2:badge@20'], ['update', { start: 30 }]], true]);
  assert.deepEqual(shown(), [30, 10]);
  // It stops at its lane neighbor without asking, then at the range the engine returns.
  c.pointerMove(grab + 1000);
  assert.deepEqual([take(), shown()], [[['update', { start: 80 }]], [80, 60]]);
  c.setEditorState({ ...state, hudVersion: 1, placementMove: { kind: 'slide', occurrence: 'V2:badge@20', from: 20, range: [0, 70] } });
  c.pointerMove(grab + 999);
  c.pointerMove(grab - 1000);
  assert.deepEqual([take(), shown()], [[['update', { start: 70 }], ['update', { start: 0 }]], [0, -20]]);

  // An accepted revision moves the placement. The drawn clip stays with the pointer.
  const accept = (start: number) => {
    const next = structuredClone(snapshot);
    Object.assign(next.placements[2], { path: 'V2:badge@' + start, local: [start, start + 40], project: [start, start + 40] });
    c.replace(next);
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
  c.setEditorState({ ...state, hudVersion: 3, placementMove: { kind: 'slide', occurrence: 'A1:cue@4', from: 0, range: [0, 110] } });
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
    placementMove: null, tracks: [], dirty: false, conflict: false, canUndo: false, canRedo: false,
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
  const take = () => calls.splice(0).filter(([name]) => name !== 'select');
  const row = () => c.layout().rows.find(item => item.id === 'lane/V2')!;
  const y = row().top + 4;
  const badge = () => row().clips.toSorted((a, b) => a.x - b.x)[0];
  const end = () => (badge().right - c.frameToX(0)) / 4;
  const edge = c.frameToX(60) - 3;

  // Only the last few pixels of the clip are the handle, and the base picture has none.
  assert.equal(c.hitTest(edge, y)?.kind, 'edge');
  assert.equal(c.hitTest(c.frameToX(60) - 10, y)?.kind, 'clip');
  assert.equal(c.hitTest(c.frameToX(50) - 3, c.layout().rows[0].top + 4)?.kind, 'clip');

  // Pressing the handle selects without moving the playhead. The edge then follows the pointer.
  c.pointerDown(edge, y);
  assert.deepEqual([calls.splice(0), seeks, c.cursor], [[['select', { kind: 'placement', occurrence: 'V2:badge@20' }]], [], 5]);
  c.pointerMove(edge - 40);
  assert.deepEqual([take(), c.trimming, end(), badge().grow, c.cursor],
    [[['begin', 'V2:badge@20', 'end'], ['update', { end: 50 }]], true, 50, -10, 49]);
  // It stops at the next clip on its lane and one frame after its own start.
  c.pointerMove(edge + 1000);
  c.pointerMove(edge - 1000);
  assert.deepEqual([take(), end(), c.cursor], [[['update', { end: 120 }], ['update', { end: 21 }]], 21, 20]);

  // An older answer from the engine does not pull the playhead off the edge.
  c.setEditorState({ ...state, hudVersion: 1, frame: 49,
    placementMove: { kind: 'trim', occurrence: 'V2:badge@20', from: 60, range: [21, 120] } });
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
  assert.deepEqual([take(), end()], [[['begin', 'V2:badge@20', 'end'], ['update', { end: 50 }], ['cancel']], 40]);
});

test('a pressed shot lifts, the others make room, and it drops into the nearest gap', async () => {
  const shot = (name: string, start: number, end: number) =>
    ({ path: `V1:${name}@${start}`, name, track: 'V1', local: [start, end], project: [start, end] }) as Inspection['placements'][number];
  const film = (...placements: Inspection['placements']): Inspection =>
    ({ name: 'Film', fps: [30, 1], duration: 150, definitions: {}, placements });
  const state: EditorState = {
    sessionId: 'session', revision: 0, hudVersion: 0, frame: 0, scope: 'root',
    selection: null, selections: [], selectionSource: null, hud: null, marquee: null, hover: null,
    placementMove: null, tracks: [], dirty: false, conflict: false, canUndo: false, canRedo: false,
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
  const y = rows().find(row => row.id === 'lane/V1')!.top + 4;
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
  assert.deepEqual(
    c.layout().rows.map((r) => r.label),
    ['V1'],
  );
  c.scrollRows(trackHeight);
  assert.deepEqual(
    c.layout().rows.map((r) => r.label),
    ['V47'],
  );
  assert.equal(c.hitTest(c.frameToX(51), 80)?.kind, 'time');
  const clip = c.hitTest(c.frameToX(49) + 0.2, 80);
  assert.equal(clip?.kind, 'clip');
  const hitEnd = c.hitTest(c.frameToX(50), 80);
  assert.equal(hitEnd?.kind, 'time');
});

test('media lanes and compact camera rows share scroll and hit-test geometry', () => {
  const placement = doc.placements[0];
  const controller = new TimelineController({
    ...doc,
    placements: [
      placement,
      { ...placement, track: 'A1', path: 'A1:card@0' },
      { ...placement, track: 'CAM', path: 'CAM:card@0' },
    ],
  }, () => {});
  controller.resize(900, bodyTop + trackHeight + rowHeight);
  assert.deepEqual(controller.layout().rows.map(row => [row.kind, row.top, row.height]), [
    ['lane', bodyTop, trackHeight],
    ['lane', bodyTop + trackHeight, rowHeight],
  ]);
  const lastVideoPixel = controller.hitTest(10, bodyTop + trackHeight - 1);
  assert.equal(lastVideoPixel?.kind === 'row' ? lastVideoPixel.row.label : null, 'V1');
  const firstCameraPixel = controller.hitTest(10, bodyTop + trackHeight);
  assert.equal(firstCameraPixel?.kind === 'row' ? firstCameraPixel.row.label : null, 'CAM');
  controller.scrollRows(999);
  assert.deepEqual(controller.layout().rows.map(row => [row.label, row.top, row.height]), [
    ['CAM', bodyTop, rowHeight],
    ['A1', bodyTop + rowHeight, trackHeight],
  ]);
});
