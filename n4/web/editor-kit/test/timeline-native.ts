// Run with a built headless n4 CLI to replay nested clicks against the current authors' files.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { cpSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import test from 'node:test';
import { TimelineController } from '../src/timeline/index.ts';
import type { Inspection, SeekIntent } from '../src/timeline/index.ts';
import type { EditorState } from '../src/client/types.ts';

const root = fileURLToPath(new URL('../../../', import.meta.url));
function inspect(project: string) {
  const cli = process.env.N4_CLI ?? join(root, 'target/debug/n4');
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
function expand(c: TimelineController, name: string) {
  const row = c.layout().rows.find((r) => r.label === name && r.kind === 'layer');
  assert.ok(row, name);
  c.pointerDown(10, row.top + 14);
  return row.id;
}
function clickKey(c: TimelineController, owner: string, name: string, frame: number) {
  const row = c
    .layout()
    .rows.find((r) => r.kind === 'property' && r.label === name && r.id.startsWith(owner + '/t'));
  const key = row?.keys.find((k) => k.frame === frame);
  assert.ok(row && key, 'Missing visible key ' + name + ' at ' + frame);
  c.pointerDown(key.x, row.top + 14);
}

test('Signal Atlas maps nested property keys and reused camera cuts to project time', () => {
  const project = join(root, 'examples/signal-atlas');
  const { c, intents } = inspect(project);
  clickClip(c, 'V1:analysis@64');
  const title = 'V1:analysis@64/V1:sounding@0';
  clickClip(c, title);
  expand(c, 'Sounder');
  const slide = expand(c, 'Instrument');
  const badge = expand(c, 'Signal lamp');
  clickKey(c, badge, 'opacity', 76);
  clickKey(c, slide, 'translate-y', 84);
  assert.deepEqual(intents.slice(-2), [
    { frame: 76, phase: 'exact' }, { frame: 84, phase: 'exact' },
  ]);
  assert.equal(c.layout().scopePath, title);

  const second = inspect(project);
  clickClip(second.c, 'V1:survey@0');
  const nextUse = second.c.layout().buttons.find(b => b.action === 'nextUse');
  assert.ok(nextUse);
  second.c.pointerDown(nextUse.x + 3, 12);
  assert.equal(second.c.layout().scopePath, 'V1:survey@128');
  clickClip(second.c, 'V1:survey@128/CAM:detail@12', 1);
  assert.deepEqual(second.intents.at(-1), { frame: 140, phase: 'exact' });
});

test('clips drag inside a whole use of a composition and not inside a windowed one', () => {
  const temp = mkdtempSync(join(tmpdir(), 'n4-timeline-'));
  try {
    const project = join(temp, 'film');
    cpSync(join(root, 'examples/signal-atlas'), project, { recursive: true });

    // Give the analysis an overlay, and place it a second time as a window of its middle.
    writeFileSync(join(project, 'analysis/composition.timeline'),
      'composition fps 24/1 size 960x540\n[0,64) V1 ../sounding\n[8,40) V2 ../transmission\n');
    writeFileSync(join(project, 'composition.timeline'), 'composition fps 24/1 size 960x540\n' +
      '[0,64) V1 survey\n[0,56) V2 transmission\n[0,128) A1 assets/pings.wav\n[64,128) V1 analysis\n' +
      '[128,152) V1 analysis in 4\n[128,192) A1 assets/pings.wav in 128\n[152,192) V1 survey\n');
    const snapshot: Inspection = JSON.parse(execFileSync(
      process.env.N4_CLI ?? join(root, 'target/debug/n4'), ['inspect', project], { encoding: 'utf8' }));
    assert.equal(snapshot.definitions.analysis.duration, 64);
    assert.deepEqual(snapshot.definitions.analysis.rows!.map(row => row.path), ['V1:sounding@0', 'V2:transmission@8']);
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
        .find(({ clip }) => clip.placement.path.startsWith(use + '/V2:transmission@8'));
      assert.ok(overlay, 'Missing the overlay inside ' + use);
      const x = (overlay.clip.x + overlay.clip.right) / 2;
      moves.pointerDown(x, overlay.row.top + 14);
      moves.pointerMove(x + 30);
      moves.pointerUp();
      enter('root');
    };
    // The whole use is dragged as before. The second use shows frames 4 to 27 of the analysis.
    drag('V1:analysis@64');
    assert.deepEqual(drags, ['V1:analysis@64/V2:transmission@8']);
    drag('V1:analysis@128');
    assert.deepEqual(drags, ['V1:analysis@64/V2:transmission@8']);
  } finally {
    rmSync(temp, { recursive: true, force: true });
  }
});
