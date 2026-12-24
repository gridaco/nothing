import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { compareVocabulary, renderPages, resolveModel, vocabulary } from './generate.mjs';

const source = readFileSync(new URL('../../spec/scene.webidl', import.meta.url), 'utf8');
const model = resolveModel(source);

test('the shared reader inventory matches every WebIDL owner, including painted rigs', () => {
  const shared = readFileSync(new URL('../../spec/vocabulary.tsv', import.meta.url), 'utf8');
  assert.equal(vocabulary, shared);
  assert.equal(compareVocabulary(model.elements, shared), 376);
});

test('performance elements preserve the clock, placement and helper boundaries', () => {
  const owner = (name) => model.elements.get(name);
  const slot = (name, child) => owner(name).children.get(child);
  assert.equal(slot('scene', 'action').occurs, '0..*');
  assert.equal(slot('action', 'play').occurs, '1..*');
  assert.equal(owner('play').attributes.get('rate').defaultValue, '1');
  assert.equal(owner('animate').attributes.get('action').required, false);
  assert.equal(slot('sequence', 'performance').occurs, '0..1');
  assert.equal(owner('performance').attributes.get('inputs').required, true);
  assert.equal(slot('group', 'follow'), slot('group', 'aim'));
  assert.equal(slot('group', 'aim').occurs, '0..1');
  assert.equal(owner('follow').attributes.get('axis').defaultValue, 'xy');
  for (const name of ['follow', 'aim']) {
    assert.equal(owner(name).attributes.get('target').required, true);
    assert.equal(owner(name).attributes.get('mix').keys, 'Scalar');
    assert.equal(owner(name).attributes.get('mix').defaultValue, '1');
  }
});

test('provisional shaders stand in a source filter and give each control one kind of value', () => {
  const { elements } = model;
  const pages = renderPages(model);
  const shader = elements.get('shader');
  const param = elements.get('param');
  assert.deepEqual([...elements.values()].filter(({ status }) => status === 'Provisional'), [shader, param]);
  assert.deepEqual(shader.parents, ['filter']);
  assert.deepEqual(param.parents, ['shader']);
  assert.equal(elements.get('camera').children.get('filter').status, 'Provisional');
  assert.equal(elements.get('camera').children.get('filter').occurs, '0..1');
  assert.equal(elements.get('group').children.get('filter').status, undefined);
  assert.equal(shader.attributes.get('href').keys, undefined);
  assert.equal(param.attributes.get('name').keys, undefined);
  assert.equal(param.attributes.get('value').keys, 'Control');
  assert.match(pages.get('param.md'), /\*\*Keys\*\* Scalar or color channels\n\nLevel 2, provisional\./);
  assert.match(pages.get('camera.md'), /\| Level 2, provisional\. Operations on the picture/);
  assert.match(pages.get('animate.md'), /Provisional Level 2 owners are \[`<param>`\]\(\.\/param\.md\)/);
});

test('rig slots preserve the distinct mask, clip, warp and spring contracts', () => {
  const owner = (name) => model.elements.get(name);
  const field = (name, attr) => owner(name).attributes.get(attr);
  const slot = (name, child) => owner(name).children.get(child);
  assert.equal(slot('mask', 'mesh'), slot('mask', 'shape'));
  assert.equal(slot('mask', 'mesh').occurs, '1');
  for (const name of ['mesh', 'shape', 'group']) assert.equal(slot(name, 'clip').occurs, '0..1');
  assert.equal(slot('sequence', 'clip'), undefined);
  assert.equal(slot('warp', 'shape'), undefined);
  assert.equal(slot('warp', 'sequence'), undefined);
  assert.equal(slot('plane', 'mesh'), undefined);
  assert.equal(slot('plane', 'warp'), undefined);
  assert.equal(slot('mesh', 'skin').occurs, '0..1');
  assert.equal(slot('group', 'pose').occurs, '0..*');
  assert.equal(field('pose', 'fade').defaultValue, '0.5s');
  assert.equal(field('clip', 'invert').defaultValue, 'false');
  assert.equal(field('mesh', 'points').required, true);
  assert.equal(field('warp', 'points').required, false);
  assert.equal(field('mesh', 'triangles').keys, undefined);
  assert.deepEqual(field('mesh', 'blend-mode').values, ['normal', 'multiply', 'screen']);
  for (const name of ['mesh', 'warp']) {
    assert.equal(field(name, 'points').keys, 'PointList');
    assert.equal(slot(name, 'morph-target').occurs, '0..*');
  }
  for (const name of ['shape', 'mesh', 'group', 'sequence']) {
    assert.equal(field(name, 'order').keys, 'Scalar');
    assert.equal(field(name, 'order').defaultValue, '0');
  }
  assert.equal(field('warp', 'order'), undefined);
  for (const name of ['min', 'max']) assert.equal(field('morph', name).keys, undefined);
  assert.equal(field('spring', 'bones').required, false);
  assert.equal(field('spring', 'morphs').required, false);
  assert.equal(field('spring', 'scale').defaultValue, '1');
  assert.match(slot('spring', 'input').constraint, /Required with morphs and forbidden with bones/);
  assert.deepEqual(owner('input').parents, ['spring']);
  assert.equal(field('input', 'morph').required, true);
  assert.equal(slot('input', 'animate'), undefined);
});

test('continuous targets match the 100 table pairs plus painted geometry and draw order', () => {
  const chapter = readFileSync(new URL('../../spec/type-model.md', import.meta.url), 'utf8');
  const table = chapter.split('## Morph targets')[1].split('### Painted geometry and draw order')[0];
  const expected = new Set();
  const spellings = (cell) => [...cell.matchAll(/`([^`]+)`/g)].map((match) => match[1]);
  for (const row of table.split('\n').filter((line) => line.startsWith('| `'))) {
    const [, owners, names] = row.split('|');
    for (const owner of spellings(owners)) {
      for (const name of spellings(names)) expected.add(`${owner}.${name}`);
    }
  }
  assert.equal(expected.size, 100);
  for (const extra of ['mesh.points', 'mesh.x', 'mesh.y', 'mesh.opacity', 'warp.points',
    'shape.order', 'mesh.order', 'group.order', 'sequence.order']) expected.add(extra);
  assert.equal(expected.size, 109);
  const actual = new Set();
  for (const [name, owner] of model.elements) {
    if (!owner.children.has('morph-target')) continue;
    for (const [field, { keys }] of owner.attributes) {
      if (['Scalar', 'PointList', 'Path'].includes(keys)) actual.add(`${name}.${field}`);
    }
  }
  assert.deepEqual(actual, expected);
});

test('owner contexts resolve different meanings, grammar, and keyability', () => {
  const attr = (element, name) => model.elements.get(element).attributes.get(name);
  assert.equal(attr('rect', 'width').required, true);
  assert.equal(attr('rect', 'width').keys, 'Scalar');
  assert.equal(attr('scene', 'width').required, false);
  assert.equal(attr('scene', 'width').keys, undefined);
  assert.equal(attr('scene', 'width').specLink, 'README.md#canvas-and-clock');
  assert.match(attr('scene', 'width').constraint, /supplied together/);
  assert.match(attr('circle', 'r').meaning, /Nonnegative/);
  assert.match(attr('gradient', 'r').meaning, /Positive/);
  assert.deepEqual(attr('gradient', 'gradientUnits').values, ['userSpaceOnUse']);
  assert.equal(attr('image', 'preserveAspectRatio').grammar, 'xMidYMid slice');
  assert.equal(attr('image', 'preserveAspectRatio').defaultValue, undefined);
  assert.equal(attr('sequence', 'source-start').keys, undefined);
  assert.equal(attr('sequence', 'gain').keys, 'Scalar');
  assert.equal(attr('text', 'font-size').required, true);
  assert.equal(attr('span', 'font-size').defaultValue, 'inherit sampled size');
  assert.equal(attr('animate', 'fill').defaultValue, 'remove');
  assert.deepEqual(attr('animate', 'fill').values, ['remove', 'freeze']);
  assert.equal(attr('animate', 'fill').keys, undefined);
  assert.equal(attr('key', 'value').required, true);
  assert.match(attr('key', 'value').grammar, /Target property's grammar/);

  const mode = (owner) => attr(owner, 'blend-mode');
  assert.equal(mode('shape').defaultValue, 'normal');
  assert.equal(mode('group').defaultValue, 'pass-through');
  assert.equal(mode('sequence').defaultValue, 'normal');
  assert.ok(mode('shape').values.includes('pass-through'));
  assert.ok(mode('group').values.includes('pass-through'));
  assert.deepEqual(mode('sequence').values, ['normal', 'multiply', 'screen']);
  assert.deepEqual(mode('paint').values, mode('sequence').values);
  assert.match(renderPages(model).get('attributes.md'), /\(\.\/sequence\.md#blend-mode\)\. Defaults to `normal`\. Keyable with held keys\. Values are `normal`, `multiply`, `screen`\./);
});

test('animation-only targets are held copy with an independent owner heading', () => {
  const pages = renderPages(model);
  for (const xml of ['text', 'span']) {
    const owner = model.elements.get(xml);
    assert.equal(owner.attributes.has('value'), false);
    assert.equal(owner.targets.get('value').keys, 'Hold');
    assert.match(owner.targets.get('value').constraint, /no child spans/);
    assert.match(pages.get(`${xml}.md`), /^## Animation-only targets[\s\S]+^### `value`$/m);
    assert.ok(pages.get('attributes.md').includes(`(./${xml}.md#value)`));
  }
});

test('distinguishes the trial plane and optics fields from the Level 1 camera', () => {
  const { elements } = model;
  const pages = renderPages(model);
  const plane = elements.get('plane');
  const camera = elements.get('camera');
  const scene = elements.get('scene');
  assert.deepEqual([...elements.values()].filter(({ status }) => status === 'Trial'), [plane]);
  assert.equal(plane.children.get('shape').occurs, '0..*');
  assert.deepEqual(elements.get('sequence').trialParents, ['plane']);
  assert.equal(scene.children.get('plane').status, 'Trial');
  assert.equal(scene.attributes.get('meters-per-unit').status, 'Trial');
  assert.equal(scene.attributes.get('meters-per-unit').keys, undefined);
  assert.deepEqual(camera.attributes.get('projection').values, ['2d', 'perspective']);
  assert.equal(camera.attributes.get('projection').status, 'Trial');
  assert.equal(camera.attributes.get('projection').keys, undefined);
  assert.equal(camera.attributes.get('center-x').status, undefined);
  assert.equal(camera.attributes.get('f-stop').keys, 'Focus');
  assert.equal(camera.attributes.get('focus-distance').specLink, '../rfcs/spatial-camera-focus.md#proposed-authoring-inputs');
  assert.match(pages.get('camera.md'), /ratified under the \[perspective optics contract\]/);
  assert.match(pages.get('plane.md'), /Spatial trial\./);
  assert.throws(() => compareVocabulary(resolveModel(source.replace('TrialParents="plane"', 'TrialParents="camera"')).elements, vocabulary), /camera\.shape/);
});

test('a brush is an optional stroke child with a held type and a static artwork reference', () => {
  const { elements } = model;
  const stroke = elements.get('stroke');
  const brush = elements.get('brush');
  assert.equal(stroke.children.get('brush').occurs, '0..1');
  assert.equal(stroke.children.get('brush').specLink, 'brush-strokes.md#pieces');
  assert.deepEqual(brush.parents, ['stroke']);
  assert.deepEqual(brush.attributes.get('type').values, ['stretch', 'stretch-progressive', 'scatter']);
  assert.equal(brush.attributes.get('type').required, true);
  assert.equal(brush.attributes.get('type').keys, 'Hold');
  assert.equal(brush.attributes.get('type').specLink, 'brush-strokes.md#progressive-reveal');
  assert.equal(brush.attributes.has('trim-mode'), false);
  assert.equal(brush.attributes.get('type').defaultValue, undefined);
  assert.equal(brush.attributes.get('href').required, true);
  assert.equal(brush.attributes.get('href').keys, undefined);
  // The brush is Level 1. The added types and attributes name Level 2 in prose.
  assert.equal(brush.status, undefined);
  assert.equal(brush.attributes.get('spacing').keys, 'Scalar');
  assert.equal(brush.attributes.get('phase').keys, 'Scalar');
  assert.equal(brush.attributes.get('phase').defaultValue, '0');
  assert.equal(brush.attributes.get('orient').keys, 'Hold');
  assert.deepEqual(brush.attributes.get('overlap').values, ['accumulate', 'max']);
  assert.equal(brush.attributes.get('overlap').defaultValue, 'accumulate');
  assert.equal(brush.attributes.get('overlap').keys, 'Hold');
  for (const name of ['seed', 'size-variation', 'angle-variation']) {
    const field = brush.attributes.get(name);
    assert.equal(field.keys, name === 'seed' ? 'Hold' : 'Scalar');
    assert.equal(field.defaultValue, '0');
    assert.equal(field.specLink, 'brush-strokes.md#seeded-variation');
  }
  for (const name of ['spacing', 'phase', 'orient', 'overlap', 'seed', 'size-variation', 'angle-variation']) {
    assert.match(brush.attributes.get(name).meaning, /^Level 2\./);
  }
  assert.match(brush.attributes.get('slice').meaning, /^Level 2\./);
  assert.ok(brush.children.has('animate'));
});

test('animation context links each actual property owner and calls out trial parents', () => {
  const page = renderPages(model).get('animate.md');
  const expected = [...model.elements.values()].filter((owner) => owner.children.has('animate'));
  const animateContext = page.split('## Usage context')[1].split('## Attributes')[0];
  for (const owner of expected) assert.ok(animateContext.includes(`(./${owner.xml}.md)`), owner.xml);
  assert.doesNotMatch(animateContext, /\[object Object\]/);
  assert.match(animateContext, /spatial trial also allows \[`<plane>`\]\(\.\/plane.md\)/);
  assert.doesNotMatch(animateContext, /\(\.\/(?:filter|key|animate)\.md\)/);
});
