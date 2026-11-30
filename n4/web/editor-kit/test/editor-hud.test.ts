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
  function deliver(index: number, empty = false) {
    const { revision, frame, answer } = requests[index];
    answer({ hudVersion: 1, tile: empty ? null : {
      revision, frame, generation: 1, x: 0, y: 0, width: 1, height: 1, rgba: new Uint8Array(4),
    } });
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
