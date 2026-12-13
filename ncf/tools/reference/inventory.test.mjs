import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { compareVocabulary, renderPages, resolveModel, vocabulary } from './generate.mjs';

const source = readFileSync(new URL('../../spec/scene.webidl', import.meta.url), 'utf8');
const model = resolveModel(source);

test('the shared reader inventory matches WebIDL with every rig draft removed', () => {
  // Compare owners as well as elements. A group stays in the shared model,
  // but its id and its rig child slots belong to the drafts.
  const shared = readFileSync(new URL('../../spec/vocabulary.tsv', import.meta.url), 'utf8');
  const outsideDrafts = (members) => new Map([...members].filter(([, item]) => item.status !== 'Draft'));
  const elements = outsideDrafts(model.elements);
  for (const [xml, element] of elements) {
    elements.set(xml, {
      ...element,
      children: outsideDrafts(element.children),
      attributes: outsideDrafts(element.attributes),
      targets: outsideDrafts(element.targets),
    });
  }
  assert.equal(compareVocabulary(elements, shared), 235);
  assert.equal(compareVocabulary(model.elements, vocabulary), 293);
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
  assert.deepEqual(brush.attributes.get('type').values, ['stretch']);
  assert.equal(brush.attributes.get('type').required, true);
  assert.equal(brush.attributes.get('type').keys, 'Hold');
  assert.equal(brush.attributes.get('href').required, true);
  assert.equal(brush.attributes.get('href').keys, undefined);
  // The brush is Level 1. Its slice names Level 2 in prose.
  assert.equal(brush.status, undefined);
  assert.equal(brush.attributes.has('spacing'), false);
  assert.equal(brush.attributes.has('orient'), false);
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
