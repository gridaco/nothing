import assert from 'node:assert/strict';
import test from 'node:test';
import { PreviewViewport } from '../src/view/viewport.ts';

test('presentation targets follow whole-picture device pixels and keep the authored hit map', () => {
  const viewport = new PreviewViewport([1920, 1080]);
  assert.equal(viewport.pictureTarget, undefined);
  viewport.resize([399, 310], 1);
  assert.deepEqual(viewport.pictureTarget, { kind: 'fit', width: 399, height: 224 });
  viewport.resize([399, 310], 2);
  assert.deepEqual(viewport.pictureTarget, { kind: 'fit', width: 798, height: 449 });
  const [left, top] = viewport.origin;
  assert.deepEqual(viewport.toPicture([left + 399 / 2, top]), [960, 0]);
  viewport.zoomTo(0.5);
  viewport.pan(-40, 0);
  assert.deepEqual(viewport.pictureTarget, { kind: 'fit', width: 960, height: 540 });
  viewport.zoomTo(1);
  assert.deepEqual(viewport.pictureTarget, { kind: 'native' });
  viewport.zoomTo(4);
  assert.deepEqual(viewport.pictureTarget, { kind: 'native' });
  viewport.resize([399, 0], 2);
  assert.equal(viewport.pictureTarget, undefined);
});

test('true-size zoom uses native sampling at a fractional display density', () => {
  const viewport = new PreviewViewport([7, 9]);
  viewport.resize([3, 4], 1.27);
  viewport.zoomTo(1);
  assert.equal(viewport.zoom, 1);
  assert.deepEqual(viewport.pictureTarget, { kind: 'native' });
});

test('a tiny fractional scene keeps the native view extent with subpixel fitted HUD error', () => {
  const authored = [6.125, 8.375];
  const viewport = new PreviewViewport([7, 9]);
  viewport.resize([2.1, 2.7], 2);
  assert.deepEqual(viewport.pictureTarget, { kind: 'fit', width: 4, height: 5 });
  const { scale, origin, density } = viewport.view;
  const corner: [number, number] = [
    (origin[0] + authored[0] * scale) / density,
    (origin[1] + authored[1] * scale) / density,
  ];
  for (const [axis, hit] of viewport.toPicture(corner).entries()) {
    assert.ok(Math.abs(hit - authored[axis]) < 1e-9);
    // A fitted scene fills its raster. Its authored edge and the corresponding
    // HUD point differ by less than one device pixel when projected to the pane.
    assert.ok((Math.ceil(authored[axis]) - hit) * scale < 1);
  }
  viewport.zoomTo(1);
  assert.equal(viewport.view.scale, 1);
  assert.deepEqual(viewport.pictureTarget, { kind: 'native' });
});

test('a fitted picture is centered and stays fitted when the pane changes size', () => {
  const viewport = new PreviewViewport([1920, 1080]);
  viewport.resize([1000, 700], 2);
  assert.equal(viewport.fitted, true);
  assert.equal(viewport.scale, 1000 / 1920);
  // One is true size: a screen pixel for each picture pixel.
  assert.equal(viewport.zoom, 2000 / 1920);
  // The corner sits on a whole screen pixel: 68.75 becomes 69.
  assert.deepEqual(viewport.origin, [0, 69]);
  viewport.resize([400, 700], 2);
  assert.equal(viewport.scale, 400 / 1920);
  // A fitted picture has nowhere to go.
  viewport.pan(50, 50);
  assert.deepEqual(viewport.origin, [0, 237.5]);
});

test('true size is one screen pixel for each picture pixel, on whole screen pixels', () => {
  const viewport = new PreviewViewport([1920, 1080]);
  viewport.resize([1001, 701], 2);
  viewport.zoomTo(1);
  assert.equal(viewport.fitted, false);
  assert.equal(viewport.scale, 0.5);
  assert.deepEqual(viewport.origin, [20.5, 80.5]);
  assert.deepEqual(viewport.view, { scale: 1, origin: [41, 161], size: [2002, 1402], density: 2 });
  // The observer can report the exact surface, which need not be a whole multiple.
  viewport.resize([1001, 701], 1.5, [1501, 1052]);
  assert.deepEqual(viewport.view.size, [1501, 1052]);
  assert.equal(viewport.zoom, 1);
});

test('zooming keeps the picture point under the pointer and panning stops at the edges', () => {
  const viewport = new PreviewViewport([1920, 1080]);
  viewport.resize([960, 540], 1);
  const anchor: [number, number] = [700, 100];
  const held = viewport.toPicture(anchor);
  assert.deepEqual(held, [1400, 200]);
  viewport.zoomTo(2, anchor);
  assert.deepEqual(viewport.toPicture(anchor), held);
  assert.deepEqual(viewport.origin, [-2100, -300]);
  // The picture is larger than the pane now. It moves until an edge reaches the pane's.
  viewport.pan(5000, 0);
  assert.deepEqual(viewport.origin, [0, -300]);
  // A push past the edge is not remembered: the way back starts at once.
  viewport.pan(-10, 0);
  assert.deepEqual(viewport.origin, [-10, -300]);
  viewport.pan(-9000, -9000);
  assert.deepEqual(viewport.origin, [960 - 3840, 540 - 2160]);
  // Zoomed out past the pane on one axis, that axis is centered again.
  viewport.zoomTo(0.25, [0, 0]);
  assert.deepEqual(viewport.origin, [240, 135]);
  viewport.fit();
  assert.equal(viewport.fitted, true);
  assert.deepEqual(viewport.origin, [0, 0]);
});

test('the steps of one pinch do not drift from the point they started on', () => {
  // The pane has the shape of the picture, so neither axis is held in the middle.
  const viewport = new PreviewViewport([960, 540]);
  viewport.resize([800, 450], 2);
  const anchor: [number, number] = [497.3, 71.9];
  const held = viewport.toPicture(anchor);
  for (let step = 0; step < 40; step++) viewport.zoomBy(1.07, anchor);
  const now = viewport.toPicture(anchor);
  // Each corner is on a whole screen pixel, so the point is within half of one.
  assert.ok(Math.abs(now[0] - held[0]) * viewport.zoom <= 1 && Math.abs(now[1] - held[1]) * viewport.zoom <= 1,
    `${held} moved to ${now}`);
});

test('steps walk the listed levels and stop at the smallest and the largest', () => {
  const viewport = new PreviewViewport([1920, 1080]);
  viewport.resize([960, 540], 1);
  // Fitted is 50%. The next step up is 75% and the next down is 25%.
  viewport.step(1);
  assert.equal(viewport.zoom, 0.75);
  viewport.step(-1);
  assert.equal(viewport.zoom, 0.5);
  viewport.step(-1);
  assert.equal(viewport.zoom, 0.25);
  viewport.zoomTo(0.001);
  assert.equal(viewport.zoom, 0.1);
  viewport.zoomBy(1e6);
  assert.equal(viewport.zoom, 32);
  viewport.step(1);
  assert.equal(viewport.zoom, 32);
  // A pane too small to fit the picture at 10% still lets it zoom out to fit.
  const tiny = new PreviewViewport([1920, 1080]);
  tiny.resize([96, 54], 1);
  tiny.zoomTo(1);
  tiny.zoomTo(0.001);
  assert.equal(tiny.zoom, 0.05);
});
