// Run with a built headless Nothing CLI to replay nested clicks against the current authors' files.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import test from 'node:test';
import { TimelineController } from '../src/timeline/index.ts';
import type { Inspection, SeekIntent } from '../src/timeline/index.ts';
import type { EditorState } from '../src/client/types.ts';

const root = fileURLToPath(new URL('../../../', import.meta.url));
function inspect(project: string) {
  const cli = process.env.NOTHING_BIN ?? process.env.N4_BIN ?? process.env.N4_CLI ?? join(root, 'target/debug/nothing');
  const snapshot: Inspection = JSON.parse(
    execFileSync(cli, ['inspect', project], { encoding: 'utf8' }),
  );
  const intents: SeekIntent[] = [];
  const c = new TimelineController(snapshot, (intent) => intents.push(intent));
  c.resize(1200, 2000);
  return { c, intents };
}
function clickClip(c: TimelineController, path: string, clicks = 2) {
  for (const row of c.layout().rows) {
    const clip = row.clips.find((clip) => clip.placement.path === path);
    if (clip) {
      const x = (clip.x + clip.right) / 2, y = row.top + 14;
      for (let i = 0; i < clicks; i++) {
        c.pointerDown(x, y);
        c.pointerUp(x, y, i * 100);
      }
      return;
    }
  }
  assert.fail('Missing visible clip ' + path);
}
function withFilm(check: (project: string) => void) {
  const temp = mkdtempSync(join(tmpdir(), 'nothing-timeline-'));
  try {
    mkdirSync(join(temp, 'analysis'));
    for (const name of ['survey', 'sounding', 'transmission']) {
      writeFileSync(join(temp, `${name}.nothing`), '<scene/>');
    }
    writeFileSync(join(temp, 'analysis/composition.timeline'),
      'composition fps 24/1 size 640x360\n[0,64) V1 ../sounding.nothing\n[8,40) V2 ../transmission.nothing\n' +
      '[42,56) V2 ../transmission.nothing\n');
    writeFileSync(join(temp, 'composition.timeline'), 'composition fps 24/1 size 640x360\n' +
      '[0,64) V1 survey.nothing\n[0,56) V2 transmission.nothing\n[64,128) V1 analysis\n' +
      '[128,152) V1 analysis in 4\n[152,192) V1 survey.nothing in 2\n');
    check(temp);
  } finally {
    rmSync(temp, { recursive: true, force: true });
  }
}

test('nested scene clips seek in project time and next use enters the other placement', () => {
  withFilm(project => {
    const { c, intents } = inspect(project);
    clickClip(c, 'V1:analysis@64');
    const scene = 'V1:analysis@64/V1:sounding.nothing@0';
    clickClip(c, scene);
    assert.equal(c.layout().scopePath, scene);
    assert.equal(intents.at(-1)?.phase, 'exact');
    assert.ok(intents.at(-1)!.frame >= 64 && intents.at(-1)!.frame < 128);

    const { c: reuse } = inspect(project);
    clickClip(reuse, 'V1:survey.nothing@0');
    const nextUse = reuse.layout().buttons.find(b => b.action === 'nextUse');
    assert.ok(nextUse);
    reuse.pointerDown(nextUse.x + 3, 12);
    assert.equal(reuse.layout().scopePath, 'V1:survey.nothing@152');
  });
});

test('clip drags are scoped to whole uses of a composition', () => {
  withFilm(project => {
    const snapshot: Inspection = JSON.parse(execFileSync(
      process.env.NOTHING_BIN ?? process.env.N4_BIN ?? process.env.N4_CLI ?? join(root, 'target/debug/nothing'), ['inspect', project], { encoding: 'utf8' }));
    assert.equal(snapshot.definitions.analysis.duration, 64);
    assert.deepEqual(snapshot.definitions.analysis.rows!.map(row => row.path),
      ['V1:sounding.nothing@0', 'V2:transmission.nothing@8', 'V2:transmission.nothing@42']);
    const drags: string[] = [];
    const state: EditorState = {
      sessionId: 'session', revision: 0, hudVersion: 0, frame: 0, scope: 'root',
      selection: null, selections: [], selectionSource: null, hud: null, marquee: null, hover: null,
      placementMove: null, transform: null, handle: null, tracks: [], dirty: false, conflict: false, canUndo: false, canRedo: false,
    };
    let version = 0;
    // The engine owns the scope. Answer as it would.
    const enter = (scope: string) => moves.setEditorState({ ...state, hudVersion: ++version, scope });
    const moves: TimelineController = new TimelineController(snapshot, () => {}, undefined, {
      select() {}, enterScope: enter, setTrackEnabled() {},
      beginPlacementMove(path) { drags.push(path); }, updatePlacementMove() {},
      finishPlacementMove() {}, cancelPlacementMove() {},
    });
    moves.resize(1200, 2000);
    moves.setEditorState(state);
    const drag = (use: string) => {
      enter(use);
      assert.equal(moves.layout().scopePath, use);
      const overlay = moves.layout().rows.flatMap(row => row.clips.map(clip => ({ row, clip })))
        .find(({ clip }) => clip.placement.path.startsWith(use + '/V2:transmission.nothing@8'));
      assert.ok(overlay, 'Missing the overlay inside ' + use);
      const x = (overlay.clip.x + overlay.clip.right) / 2;
      moves.pointerDown(x, overlay.row.top + 14);
      moves.pointerMove(x + 30);
      moves.pointerUp();
      enter('root');
    };
    // The whole use is dragged as before. The second use shows frames 4 to 27 of the analysis.
    drag('V1:analysis@64');
    assert.deepEqual(drags, ['V1:analysis@64/V2:transmission.nothing@8']);
    drag('V1:analysis@128');
    assert.deepEqual(drags, ['V1:analysis@64/V2:transmission.nothing@8']);
  });
});

test('the unused source of a trimmed composition shows authored clips as context', () => {
  withFilm(project => {
    const { c } = inspect(project);
    c.enter('V1:analysis@128');
    const { source, scope, rows } = c.layout();
    assert.deepEqual(source, [124, 188]);
    assert.deepEqual(scope, [128, 152]);
    const lane = rows.find(row => row.label === 'V2')!;
    assert.deepEqual(lane.clips.map(clip => [clip.placement.path, clip.reference ?? false]), [
      ['V1:analysis@128/V2:transmission.nothing@8', false],
      ['V1:analysis@128/V2:transmission.nothing@42', true],
    ]);
    assert.equal(lane.clips[0].right, c.frameToX(164));
    assert.equal(c.hitTest(c.frameToX(160), lane.top + 20)?.kind, 'time');
    assert.equal(c.hitTest(c.frameToX(170), lane.top + 20)?.kind, 'time');
    assert.equal(c.hitTest(c.frameToX(143), lane.top + 20)?.kind, 'clip');
  });
});
