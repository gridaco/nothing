import assert from 'node:assert/strict';
import test, { type TestContext } from 'node:test';
import { setImmediate } from 'node:timers/promises';
import type { HudSample, HudView, ViewerBridge } from '../src/client/types.ts';
import { mountEditorHud, type HudPresentation } from '../src/view/editor-hud.ts';

function rig(t: TestContext) {
  const original = Object.getOwnPropertyDescriptor(globalThis, 'ImageData');
  Object.defineProperty(globalThis, 'ImageData', { configurable: true, value: class {} });
  const requests: { revision: number; frame: number; view?: HudView; answer: (sample: HudSample) => void }[] = [];
  const errors: unknown[] = [];
  const canvas = {
    width: 1,
    height: 1,
    style: { width: '', height: '', transform: '', transformOrigin: '' },
    dataset: {} as Record<string, string>,
    getContext: () => ({ clearRect() {}, putImageData() {} }),
  };
  const bridge = {
    hud(revision: number, frame: number, view?: HudView) {
      return new Promise<HudSample>(answer => requests.push({ revision, frame, view, answer }));
    },
  };
  const hud = mountEditorHud(canvas as unknown as HTMLCanvasElement, bridge as ViewerBridge, error => errors.push(error));
  t.after(() => {
    hud.dispose();
    if (original) Object.defineProperty(globalThis, 'ImageData', original);
    else Reflect.deleteProperty(globalThis, 'ImageData');
    assert.deepEqual(errors, []);
  });
  function deliver(index: number, empty = false, sample: Partial<HudSample> = {}) {
    const { revision, frame, answer } = requests[index];
    answer({ hudVersion: 1, tile: empty ? null : {
      revision, frame, generation: 1, x: 0, y: 0, width: 1, height: 1, rgba: new Uint8Array(4),
    }, ...sample });
  }
  return { hud, canvas, requests, deliver };
}

const INITIAL: HudPresentation = {
  sessionId: 'film', revision: 1, frame: 0, hudVersion: 1, subject: 'layer', selected: true,
  view: { size: [400, 300], origin: [20, 40], scale: 2, density: 2 },
};

test('resize reprojects the original CSS-sized raster and a superseded empty view cannot erase it', async t => {
  const { hud, canvas, requests, deliver } = rig(t);
  hud.draw(INITIAL);
  deliver(0);
  await setImmediate();
  const displayed = () => [canvas.dataset.frame, canvas.style.width, canvas.style.height, canvas.style.transform];
  assert.deepEqual(displayed(), ['0', '200px', '150px', '']);

  const view: HudView = { size: [900, 600], origin: [90, 90], scale: 6, density: 3 };
  hud.draw({ ...INITIAL, view });
  assert.deepEqual(displayed(), ['0', '200px', '150px', 'translate(10px, -10px) scale(2)']);
  const latest = { ...INITIAL, view: { ...view, size: [1200, 900] as [number, number] } };
  hud.draw(latest);
  deliver(1, true);
  await setImmediate();
  assert.deepEqual(displayed(), ['0', '200px', '150px', 'translate(10px, -10px) scale(2)']);

  deliver(2);
  await setImmediate();
  assert.deepEqual(displayed(), ['0', '400px', '300px', '']);
  hud.draw(latest);
  assert.equal(requests.length, 3);
});

test('a selection can bridge a seek until one deadline and only the displayed frame replaces it', async t => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const { hud, canvas, requests, deliver } = rig(t);
  const shown = () => canvas.dataset.frame;
  hud.draw(INITIAL);
  deliver(0);
  await setImmediate();

  hud.draw({ ...INITIAL, frame: 1 });
  assert.equal(shown(), '0');
  t.mock.timers.tick(100);
  hud.draw({ ...INITIAL, frame: 2 });
  deliver(1);
  await setImmediate();
  assert.deepEqual(requests.map(({ frame }) => frame), [0, 1, 2]);
  assert.equal(shown(), '0');
  t.mock.timers.tick(60);
  assert.equal(shown(), undefined);

  deliver(2);
  await setImmediate();
  assert.equal(shown(), '2');
  hud.draw({ ...INITIAL, frame: 2, hudVersion: 2 });
  requests[3].answer({ hudVersion: 2, tile: null });
  await setImmediate();
  assert.equal(shown(), undefined);
});

test('object resize paints each available native pose at its own size and ignores a cancelled pose', async t => {
  const { hud, canvas, deliver } = rig(t);
  const gesture = 17;
  const scale = (sequence: number): HudPresentation => ({
    ...INITIAL, hudVersion: sequence + 1, transform: { gesture, sequence, kind: 'scale' },
  });
  hud.draw(INITIAL);
  deliver(0);
  await setImmediate();
  hud.draw(scale(1));
  hud.lead({ gesture, matrix: [2, 0, 0, 3, 20, 10] });
  assert.equal(canvas.style.transform, '');
  assert.equal(canvas.dataset.hudSequence, undefined);

  // Input is ahead of the painter. The completed tile is still worth drawing.
  hud.draw(scale(2));
  deliver(1, false, { hudVersion: 2, transform: {
    gesture, sequence: 1, matrix: [[2, 0, 20], [0, 3, 10]],
  } });
  await setImmediate();
  assert.equal(canvas.dataset.hudSequence, '1');
  assert.equal(canvas.style.transform, '');

  hud.draw({ ...INITIAL, hudVersion: 4 });
  assert.equal(canvas.dataset.hudSequence, undefined);
  deliver(2, false, { hudVersion: 4, transform: {
    gesture, sequence: 2, matrix: [[3, 0, 30], [0, 4, 10]],
  } });
  await setImmediate();
  assert.equal(canvas.dataset.hudVersion, undefined);
  deliver(3, false, { hudVersion: 4 });
  await setImmediate();
  assert.equal(canvas.dataset.hudVersion, '4');
  assert.equal(canvas.dataset.hudSequence, undefined);
  assert.equal(canvas.style.transform, '');
});

test('a tentative outline clears across a seek or reload that interrupts the gesture', async t => {
  for (const [kind, picture] of [['seek', { frame: 1 }], ['reload', { revision: 2 }]] as const) {
    await t.test(kind, async t => {
      const { hud, canvas, deliver } = rig(t);
      hud.draw({ ...INITIAL, transform: { gesture: 17, sequence: 1, kind: 'scale' } });
      deliver(0, false, { transform: { gesture: 17, sequence: 1, matrix: [[2, 0, 20], [0, 2, 10]] } });
      await setImmediate();
      assert.equal(canvas.dataset.hudGesture, '17');

      hud.draw({ ...INITIAL, ...picture, hudVersion: 2 });
      assert.equal(canvas.dataset.frame, undefined);
      assert.equal(canvas.dataset.hudGesture, undefined);
    });
  }
});

test('a committed transform can bridge only its accepted picture', async t => {
  const { hud, canvas, deliver } = rig(t);
  hud.draw({ ...INITIAL, transform: { gesture: 17, sequence: 1, kind: 'scale' } });
  deliver(0, false, { transform: { gesture: 17, sequence: 1, matrix: [[2, 0, 20], [0, 2, 10]] } });
  await setImmediate();

  hud.commitTransform(17, 2, 0);
  hud.draw({ ...INITIAL, revision: 2, hudVersion: 2 });
  assert.equal(canvas.dataset.hudGesture, '17');

  hud.draw({ ...INITIAL, revision: 2, frame: 1, hudVersion: 3 });
  assert.equal(canvas.dataset.frame, undefined);
  deliver(1, false, { hudVersion: 2 });
  await setImmediate();
  assert.equal(canvas.dataset.frame, undefined);
  deliver(2, false, { hudVersion: 3 });
  await setImmediate();
  assert.equal(canvas.dataset.frame, '1');
});

test('move lead applies only the displacement beyond the pose baked into the tile', async t => {
  const { hud, canvas, deliver } = rig(t);
  const gesture = 11;
  hud.draw(INITIAL);
  deliver(0);
  await setImmediate();
  hud.draw({ ...INITIAL, hudVersion: 2, transform: { gesture, sequence: 1, kind: 'move' } });
  hud.lead({ gesture, matrix: [1, 0, 0, 1, 30, 0] });
  assert.equal(canvas.style.transform, 'matrix(1, 0, 0, 1, 30, 0)');
  // The service sampled a newer pose than the request. Rebase from its stamp.
  deliver(1, false, { hudVersion: 3, transform: {
    gesture, sequence: 2, matrix: [[1, 0, 20], [0, 1, 0]],
  } });
  await setImmediate();
  assert.equal(canvas.style.transform, '');
  hud.draw({ ...INITIAL, hudVersion: 3, transform: { gesture, sequence: 2, kind: 'move' } });
  assert.equal(canvas.style.transform, 'matrix(1, 0, 0, 1, 10, 0)');
});
