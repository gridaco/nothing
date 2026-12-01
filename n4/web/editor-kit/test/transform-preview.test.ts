import assert from 'node:assert/strict';
import test from 'node:test';
import type { TransformState } from '../src/client/types.ts';
import { after, apply, gestureMatrix, handleCursor, inverse, type Matrix } from '../src/view/transform-preview.ts';

const layer = { occurrence: 'V1:card@0', layers: [0] };
const near = (actual: number[], expected: number[]) =>
  actual.forEach((value, index) => assert.ok(Math.abs(value - expected[index]) < 1e-9, `${actual} != ${expected}`));

test('a held layer goes with the pointer, and a constrained move keeps to its longer axis', () => {
  const state: TransformState = {
    gesture: 1, sequence: 0, layer, kind: 'move', edge: [0, 0], matrix: [[1, 0, 40], [0, 1, 30]],
    from: [60, 50], center: [40, 30], anchor: [40, 20], held: [40, 20],
  };
  assert.deepEqual(gestureMatrix(state, [72, 45]), [1, 0, 0, 1, 12, -5]);
  assert.deepEqual(gestureMatrix(state, [72, 45], true), [1, 0, 0, 1, 12, 0]);
  assert.deepEqual(gestureMatrix(state, [62, 20], true), [1, 0, 0, 1, 0, -30]);
});

test('a turn goes about its center by the angle the pointer has swept', () => {
  const state: TransformState = {
    gesture: 1, sequence: 0, layer, kind: 'rotate', edge: [1, 1], matrix: [[1, 0, 40], [0, 1, 30]],
    from: [140, 30], center: [40, 30], anchor: [0, 0], held: [80, 40],
  };
  // A quarter turn clockwise on a screen whose y points down.
  const turn = gestureMatrix(state, [40, 80]);
  near(apply(turn, [140, 30]), [40, 130]);
  near(apply(turn, [40, 30]), [40, 30]);
});

test('a Shift turn estimates the same absolute angle as the accepted rotation', () => {
  const state: TransformState = {
    gesture: 1, sequence: 0, layer, kind: 'rotate', edge: [1, 1], matrix: [[1, 0, 40], [0, 1, 30]],
    from: [140, 30], center: [40, 30], anchor: [0, 0], held: [80, 40], rotationStart: 22,
  };
  const rad = (degrees: number) => degrees * Math.PI / 180;
  const pointAt = (degrees: number): [number, number] => [40 + 100 * Math.cos(rad(degrees)), 30 + 100 * Math.sin(rad(degrees))];
  near(apply(gestureMatrix(state, state.from, true), state.from), state.from);
  near(apply(gestureMatrix(state, pointAt(10), true), state.from), pointAt(8));
  near(apply(gestureMatrix({ ...state, rotationStart: -7.5 }, [40, -70], true), state.from), pointAt(-97.5));
});

test('a side or corner is pulled along the layer\'s own axes, about the opposite one', () => {
  // A layer turned a quarter and twice as wide: its x axis points down the screen.
  const world: Matrix = [0, 2, -1, 0, 100, 50];
  const state: TransformState = {
    gesture: 1, sequence: 0, layer, kind: 'scale', edge: [1, 1], matrix: [[0, -1, 100], [2, 0, 50]],
    from: apply(world, [80, 40]), center: [100, 50], anchor: [0, 0], held: [80, 40],
  };
  // Pull the corner to where the layer's own point 120, 20 was.
  const pulled = gestureMatrix(state, apply(world, [120, 20]));
  near(apply(pulled, apply(world, [80, 40])), apply(world, [120, 20]));
  near(apply(pulled, apply(world, [0, 0])), apply(world, [0, 0]));
  // Held to its shape, both axes take the factor of the one pulled further.
  const shaped = gestureMatrix(state, apply(world, [120, 20]), true);
  near(apply(shaped, apply(world, [80, 40])), apply(world, [120, 60]));
  // A side leaves the other axis alone, and the pointer keeps the offset it began with.
  const side: TransformState = { ...state, edge: [1, 0], held: [80, 20], anchor: [0, 20], from: apply(world, [78, 33]) };
  near(apply(gestureMatrix(side, apply(world, [118, 5])), apply(world, [80, 40])), apply(world, [120, 40]));
});

test('a side can scale both axes symmetrically about the box center', () => {
  const world: Matrix = [0, 2, -1, 0, 100, 50];
  const state: TransformState = {
    gesture: 1, sequence: 0, layer, kind: 'scale', edge: [1, 0], matrix: [[0, -1, 100], [2, 0, 50]],
    from: apply(world, [78, 33]), center: [100, 50], anchor: [0, 20], held: [80, 20], scaleCenter: [40, 20],
  };
  const moved = apply(world, [98, 33]);
  const opposite = gestureMatrix(state, moved, true);
  near(apply(opposite, apply(world, [80, 40])), apply(world, [100, 45]));
  const symmetric = gestureMatrix(state, moved, true, true);
  near(apply(symmetric, apply(world, [40, 20])), apply(world, [40, 20]));
  near(apply(symmetric, apply(world, [80, 40])), apply(world, [100, 50]));
  near(apply(symmetric, apply(world, [0, 0])), apply(world, [-20, -10]));
});

test('matrices compose and invert as CSS writes them', () => {
  const m: Matrix = [2, 1, -1, 3, 10, -4];
  near(after(m, inverse(m)!), [1, 0, 0, 1, 0, 0]);
  near(apply(after([1, 0, 0, 1, 5, 0], m), [1, 1]), [apply(m, [1, 1])[0] + 5, apply(m, [1, 1])[1]]);
  assert.equal(inverse([1, 2, 2, 4, 0, 0]), undefined);
});

test('a cursor says what the pointer would hold', () => {
  assert.equal(handleCursor(null), '');
  assert.equal(handleCursor({ kind: 'move', edge: [0, 0], angle: 0 }), 'move');
  assert.match(handleCursor({ kind: 'scale', edge: [1, 0], angle: 0 }), /^url\(.*\) 16 16, ew-resize$/);
  assert.match(handleCursor({ kind: 'scale', edge: [0, -1], angle: -90 }), /^url\(.*\) 16 16, ns-resize$/);
  assert.match(handleCursor({ kind: 'scale', edge: [-1, 1], angle: 135 }), /^url\(.*\) 16 16, nesw-resize$/);
  assert.match(handleCursor({ kind: 'rotate', edge: [1, 1], angle: 27 }), /^url\(.*\) 16 16, grab$/);
});

test('custom cursor artwork uses the handle angle within the system fallback directions', () => {
  const angleOf = (cursor: string) => Number(decodeURIComponent(cursor).match(/rotate\(([-+.\d]+)[ ,)]/)?.[1]);
  const resizeAt = (angle: number) => handleCursor({ kind: 'scale', edge: [1, 1], angle });
  const rotateAt = (angle: number) => handleCursor({ kind: 'rotate', edge: [1, 1], angle });
  const swept = (from: number, to: number) => (to - from + 360) % 360;

  assert.match(resizeAt(27), /^url\(.*\) 16 16, nwse-resize$/);
  assert.match(resizeAt(45), /^url\(.*\) 16 16, nwse-resize$/);
  assert.equal(swept(angleOf(resizeAt(27)), angleOf(resizeAt(45))), 18);
  assert.equal(angleOf(rotateAt(27)), 117);
  assert.equal(swept(angleOf(rotateAt(27)), angleOf(rotateAt(57))), 30);

  const reflected = handleCursor({ kind: 'scale', edge: [1, 1], angle: 45 }, [-2, 0, 0, 1, 0, 0]);
  assert.equal(angleOf(reflected), 135);
});
