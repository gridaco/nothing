import assert from 'node:assert/strict';
import test from 'node:test';
import type { LayerProperties, LayerProperty } from '../src/client/types.ts';
import {
  easingName, keyAt, keyLeft, labelOf, layoutKey, rgbOf, scrubbed, settable, shownNumber, stepOf, typedNumber, withAxis, withRgb,
} from '../src/view/property-fields.ts';

const rotation: LayerProperty = { name: 'rotation', group: 'transform', type: 'number', state: 'default', value: 0, default: 0, unit: 'deg', keyable: true };
const skew: LayerProperty = { ...rotation, name: 'skew', range: [-89.99, 89.99], keyable: false };
const scale: LayerProperty = { name: 'scale', group: 'transform', type: 'pair', state: 'written', value: [2, 1], default: [1, 1], keyable: true };

test('a drag takes a number a step for each pixel, and the keys change how far', () => {
  // A degree and a pixel are counted in ones. A factor is counted in hundredths.
  assert.equal(stepOf(rotation), 1);
  assert.equal(stepOf(scale), 0.01);
  assert.equal(scrubbed(10, 25, rotation), 35);
  assert.equal(scrubbed(10, -25, rotation), -15);
  assert.equal(scrubbed(10, 25, rotation, { coarse: true }), 260);
  assert.equal(scrubbed(10, 25, rotation, { fine: true }), 12.5);
  assert.equal(scrubbed(1, 37, scale), 1.37);
  assert.equal(scrubbed(1, 37, scale, { fine: true }), 1.037);
  // No further than the property goes, and never a negative zero.
  assert.equal(scrubbed(80, 40, skew), 89.99);
  assert.equal(scrubbed(-80, -40, skew), -89.99);
  assert.ok(Object.is(scrubbed(0.01, -1, scale), 0));
});

test('a typed text is a number or nothing', () => {
  assert.equal(typedNumber(' 12.5 '), 12.5);
  assert.equal(typedNumber('-0'), 0);
  assert.equal(typedNumber('1e2'), 100);
  assert.equal(typedNumber('0.123456'), 0.1235);
  for (const wrong of ['', '  ', 'twelve', '12px', 'Infinity', 'NaN']) assert.equal(typedNumber(wrong), undefined, wrong);
  assert.equal(shownNumber(30), '30');
  assert.equal(shownNumber(0.30000000000000004), '0.3');
  assert.equal(shownNumber(-0), '0');
});

test('a colour well changes the colour and keeps its alpha', () => {
  assert.equal(rgbOf('#FFBA64'), '#ffba64');
  assert.equal(rgbOf('#ffba6480'), '#ffba64');
  assert.equal(rgbOf('none'), '#000000');
  assert.equal(withRgb('#ffba64', '#3366CC'), '#3366cc');
  assert.equal(withRgb('#ffba6480', '#3366cc'), '#3366cc80');
});

test('one number of a pair is replaced and the other stays', () => {
  assert.deepEqual(withAxis([2, 1], 0, 3), [3, 1]);
  assert.deepEqual(withAxis([2, 1], 1, 3), [2, 3]);
});

test('a pane names a property and knows which it can set', () => {
  assert.equal(labelOf('position'), 'Position');
  assert.equal(labelOf('source-over'), 'Source over');
  assert.ok(settable(rotation) && settable(scale));
  // A keyed value is set as a key at the playhead.
  assert.ok(settable({ ...rotation, state: 'keyed', value: 45 }));
  assert.ok(!settable({ state: 'held', value: undefined }));
});

test('the playhead is on a key or in a stretch that leaves one', () => {
  const keyed: LayerProperty = {
    ...rotation, state: 'keyed', value: 0,
    keys: [
      { frame: 16, value: 0, easing: 'hold' },
      { frame: 22, value: 30, easing: { cubic: [0.2, 0, 0.3, 1] } },
      { frame: 34, value: 90, easing: 'linear' },
    ],
  };
  assert.equal(keyAt(keyed, 22)?.value, 30);
  assert.equal(keyAt(keyed, 23), undefined);
  assert.equal(keyAt(rotation, 0), undefined);
  // Before the first key and from the last one on, the value stays.
  assert.equal(keyLeft(keyed, 10), undefined);
  assert.equal(keyLeft(keyed, 16)?.frame, 16);
  assert.equal(keyLeft(keyed, 21)?.frame, 16);
  assert.equal(keyLeft(keyed, 22)?.frame, 22);
  assert.equal(keyLeft(keyed, 34), undefined);
  assert.equal(keyLeft(rotation, 0), undefined);
  assert.equal(easingName('hold'), 'hold');
  assert.equal(easingName({ cubic: [0.2, 0, 0.3, 1] }), 'custom');
});

test('the fields are rebuilt for another layer or another set of properties, and not for a value', () => {
  const listed = (properties: LayerProperty[], layers = [1]): LayerProperties[] =>
    [{ layer: { occurrence: 'V1:card@0', layers }, kind: 'text', properties }];
  const key = layoutKey(listed([rotation, scale]));
  // A new value, and a value the file now states, keep the field under the pointer.
  assert.equal(layoutKey(listed([{ ...rotation, state: 'written', value: 45 }, { ...scale, value: [3, 3] }])), key);
  assert.notEqual(layoutKey(listed([rotation, scale], [2])), key);
  assert.notEqual(layoutKey(listed([rotation])), key);
  // Keys switched on leave the field where it is. A value that is held has another.
  assert.equal(layoutKey(listed([{ ...rotation, state: 'keyed', value: 10 }, scale])), key);
  assert.notEqual(layoutKey(listed([{ ...rotation, state: 'held', value: undefined }, scale])), key);
  const copy: LayerProperty = {
    name: 'copy', group: 'text', type: 'text', state: 'written', value: 'Title', default: '',
    keyable: false, canvasEditable: true,
  };
  assert.notEqual(layoutKey(listed([rotation, scale, copy])), key);
  assert.equal(layoutKey(listed([rotation, scale, copy]), true), key);
  assert.notEqual(layoutKey([]), key);
  assert.equal(layoutKey([]), '[]');
});
