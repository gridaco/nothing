import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, sep } from 'node:path';
import { pathToFileURL } from 'node:url';
import { test } from 'node:test';
import { checkPages, compareVocabulary, renderPages, resolveModel, vocabulary } from './generate.mjs';

const source = readFileSync(new URL('../../spec/scene.webidl', import.meta.url), 'utf8');

test('illustrated reference pages record their gallery ID and show a checked pose in Markdown', () => {
  const pages = renderPages(resolveModel(source));
  const trim = pages.get('trim.md');
  assert.match(trim, /^referenceExample: signature-trim$/m);
  assert.match(trim, /^# `<trim>`$/m);
  assert.match(trim, /^<!-- ncf-example -->\n\n!\[The lettering is complete[^\]]+\]\(\.\.\/media\/signature-trim\/84\.webp\)/m);
  assert.match(trim, /\[Complete \.nothing scene\]\(\.\.\/\.\.\/conformance\/signature-write-on\.nothing\)\n\n<!-- \/ncf-example -->/);

  const sequence = pages.get('sequence.md');
  assert.match(sequence, /^referenceExample: moving-card$/m);
  assert.match(sequence, /\[Complete \.nothing scene\]\(\.\.\/\.\.\/examples\/composition-card\.nothing\) · \[card-picture\.nothing\]\(\.\.\/\.\.\/examples\/card-picture\.nothing\)/);
  for (const [name, id] of [['action', 'bird-hop'], ['play', 'bird-hop'], ['performance', 'bird-pair'],
    ['follow', 'ball-tracker'], ['aim', 'ball-tracker']]) {
    const article = pages.get(`${name}.md`);
    assert.ok(article.includes(`referenceExample: ${id}\n`));
    assert.ok(article.includes(`../media/${id}/8.webp`));
    assert.ok(article.includes(`../../examples/performances/${id}.nothing`));
  }
  assert.ok(pages.get('performance.md').includes('[bird-hop.nothing](../../examples/performances/bird-hop.nothing)'));
  assert.doesNotMatch(pages.get('line.md'), /^referenceExample:/m);
});

test('resolves inherited transforms, owner defaults and registration', () => {
  const { elements } = resolveModel(source);
  assert.equal(elements.size, 51);
  const shape = elements.get('shape').attributes;
  const group = elements.get('group').attributes;
  const rect = elements.get('rect').attributes;
  assert.equal(shape.get('rotate').declaredBy, 'Transform');
  assert.equal(shape.get('rotate').keys, 'Scalar');
  assert.equal(group.get('opacity').declaredBy, 'Blending');
  assert.equal(shape.get('blend-mode').defaultValue, 'normal');
  assert.equal(group.get('blend-mode').defaultValue, 'pass-through');
  assert.equal(rect.has('rotate'), false);
  assert.equal(rect.get('width').required, true);
  assert.equal(rect.get('anchor-u').defaultValue, '0.5');
  assert.equal(rect.get('corner-top-left-radius').defaultValue, 'sampled corner-radius');
  const pages = renderPages(resolveModel(source));
  assert.match(pages.get('rect.md'), /Inherits from \[Geometry\]\(\.\/geometry\.md\)/);
  assert.match(pages.get('rect.md'), /### `width`\n\n\*\*Value\*\* local units · \*\*Required\*\* · \*\*Keys\*\* Scalar/);
  assert.match(pages.get('shape.md'), /### `rotate`\n\n\*\*Value\*\* degrees · \*\*If omitted\*\* `0` · \*\*Keys\*\* Scalar · \*\*Declared by\*\* \[Transform\]\(\.\/transform\.md#rotate\)/);
  assert.match(pages.get('shape.md'), /Inherits from \[Drawable\]\(\.\/drawable\.md\)/);
  assert.match(pages.get('drawable.md'), /Includes \[Transform\]/);
  assert.match(pages.get('blending.md'), /See \[`<shape>`\]\(\.\/shape\.md#blend-mode\), \[`<group>`\]\(\.\/group\.md#blend-mode\), \[`<sequence>`\]\(\.\/sequence\.md#blend-mode\) · \*\*Keys\*\* Held/);
  assert.match(pages.get('circle.md'), /Includes \[Registration\]/);
});

test('publishes the complete Level 1 rig vocabulary alongside the separate spatial trial', () => {
  const model = resolveModel(source);
  const pages = renderPages(model);
  const { elements } = model;
  assert.equal([...elements.values()].filter((item) => !item.status).length, 50);
  for (const name of ['morph', 'morph-target', 'skin', 'drive', 'combine', 'ik', 'spring',
    'mesh', 'warp', 'clip', 'pose', 'input', 'action', 'play', 'performance', 'follow', 'aim']) {
    assert.equal(elements.get(name).status, undefined);
    assert.doesNotMatch(pages.get(`${name}.md`), /^\*\*Draft\.\*\*/m);
  }
  assert.equal(elements.get('group').attributes.get('id').status, undefined);
  assert.equal(elements.get('path').children.get('skin').status, undefined);
  assert.equal(elements.get('shape').children.get('morph-target').status, undefined);
  for (const name of ['morph', 'ik', 'mesh', 'warp', 'follow', 'aim']) {
    assert.ok(pages.get('animate.md').split('Level 1 owners are ')[1].split('\n')[0].includes(`<${name}>`));
  }
  assert.match(pages.get('morph.md'), /^referenceExample: turn-and-blink$/m);
  assert.match(pages.get('morph.md'), /\.\.\/media\/turn-and-blink\/12\.webp/);
});

test('each attribute gets a dedicated heading with its XML spelling', () => {
  const model = resolveModel(source);
  const pages = renderPages(model);
  for (const { id, attributes, targets } of model.types.values()) {
    const headings = [...pages.get(`${id}.md`).matchAll(/^### `([^`]+)`$/gm)]
      .map(([, name]) => name);
    assert.deepEqual(headings, [...attributes.keys(), ...targets.keys()], id);
  }
});

test('concrete references use exact XML titles and lead with fixture excerpts', () => {
  const model = resolveModel(source);
  const pages = renderPages(model);
  const descriptions = new Set();
  for (const [filename, markdown] of pages) {
    const description = /^description: "(.+)"$/m.exec(markdown)?.[1];
    assert.ok(description, filename);
    assert.ok(!descriptions.has(description), `Duplicate description on ${filename}`);
    descriptions.add(description);
    assert.ok(!markdown.split('\n\n')[1]?.includes(description), `Description repeated in ${filename}`);
  }
  for (const xml of model.elements.keys()) {
    const markdown = pages.get(`${xml}.md`);
    assert.ok(markdown.startsWith(`---\ntitle: "<${xml}>"\n`));
    assert.match(markdown, new RegExp(`## Syntax[\\s\\S]+\\n<${xml}(?=[\\s/>])[\\s\\S]+## Usage context`));
    assert.match(markdown, /\[Complete \.nothing source\]\(\.\.\/\.\.\/(?:conformance|examples)\/.+\.nothing\)/);
  }
});

test('worked XML excerpts come from their linked scene, including inline and multiline markup', () => {
  const model = resolveModel(source);
  const pages = renderPages(model);
  const reference = new URL('../../docs/reference/', import.meta.url);
  for (const { id, xml } of model.types.values()) {
    const markdown = pages.get(`${id}.md`);
    const snippet = /^## (?:Example|Syntax)\r?\n[\s\S]*?^\x60\x60\x60xml\r?\n([\s\S]*?)^\x60\x60\x60$/m.exec(markdown)?.[1];
    const path = /\[Complete \.nothing source\]\((\.\.\/\.\.\/(?:conformance|examples)\/.+\.nothing)\)/.exec(markdown)?.[1];
    assert.ok(snippet && path, `Missing a fixture example on ${id}`);
    const trimLines = (xml) => xml.trim().split(/\r?\n/).map((line) => line.trim()).join('\n');
    const fixture = readFileSync(new URL(path, reference), 'utf8');
    assert.ok(trimLines(fixture).includes(trimLines(snippet)), `Example differs from its fixture on ${id}`);
  }
});

test('resolves typed child slots and reads attachment order from the model', () => {
  const { elements } = resolveModel(source);
  const shape = elements.get('shape');
  const group = elements.get('group');
  assert.equal(shape.children.get('rect').occurs, '1');
  assert.equal(shape.children.get('ellipse'), shape.children.get('rect'));
  assert.equal(shape.children.get('shape').occurs, '0..*');
  assert.match(shape.children.get('group').order, /relative to geometry/);
  assert.equal(shape.children.get('fill').occurs, '0..1');
  assert.equal(group.children.get('mask').occurs, '0..1');
  assert.match(group.children.get('animate').order, /equal activation times.*later track in document order applies last/);
  assert.deepEqual(shape.trialParents, ['plane']);
  assert.equal(compareVocabulary(elements, vocabulary), 370);
  assert.equal(elements.get('animate').children.get('key').occurs, '2..*');
  assert.equal(elements.get('blur').parents.length, 2);
  assert.equal(elements.get('filter').children.get('blur').occurs, '0..*');
  assert.equal(elements.get('backdrop-filter').children.get('blur').occurs, '1');
  assert.equal(elements.get('boolean').children.get('shape').occurs, '2..*');
  assert.equal(elements.get('span').children.get('fill').occurs, '0..1');
  assert.equal(elements.get('fill').children.get('paint').occurs, '1..*');
  assert.equal(elements.get('gradient').children.get('stop').occurs, '0..*');
  assert.equal(elements.get('scene').children.get('plane').status, 'Trial');
  assert.equal(elements.get('mask').children.get('shape').occurs, '1');
  assert.equal(elements.get('paint').children.get('solid'), elements.get('paint').children.get('gradient'));
});

test('rejects an unknown trait, parent interface or child slot type', () => {
  assert.throws(() => resolveModel(source.replace('includes Locator', 'includes Unknown')), /unknown interface or trait Unknown/);
  assert.throws(() => resolveModel(source.replace('Shape : Drawable', 'Shape : Unknown')), /unknown parent interface Unknown/);
  assert.throws(() => resolveModel(source.replace('attribute Geometry geometry', 'attribute Unknown geometry')), /unknown child type Unknown/);
});

test('rejects duplicate inherited members and ambiguous XML spellings', () => {
  assert.throws(() => resolveModel(source.replace('attribute double anchorU', 'attribute double width')), /duplicate width/);
  assert.throws(() => resolveModel(source.replace('Xml="anchor-u"', 'Xml="width"')), /XML attributes or targets: duplicate width/);
  assert.throws(() => resolveModel(source.replace('FrozenArray<Stroke>', 'FrozenArray<Fill>')), /XML children: duplicate fill/);
  assert.throws(() => resolveModel(source.replace('Xml="circle"', 'Xml="rect"')), /XML elements: duplicate rect/);
});

test('index routes are reserved for indexes as the model grows', () => {
  for (const route of ['index', 'elements', 'attributes', 'types', 'mixins']) {
    const collision = source.replace('Xml="rect"', `Xml="${route}"`);
    assert.throws(() => resolveModel(collision), new RegExp(`Reference page IDs: duplicate ${route}`));
  }
  assert.throws(() => resolveModel(source.replaceAll('Registration', 'Mixins')), /Reference page IDs: duplicate mixins/);
});

test('overview links to each browse index and retains its original headings', () => {
  const pages = renderPages(resolveModel(source));
  const overview = pages.get('index.md');
  for (const page of ['elements', 'attributes', 'types', 'mixins']) {
    assert.ok(overview.includes(`(./${page}.md)`), page);
    assert.ok(pages.has(`${page}.md`), page);
  }
  const headings = [...overview.matchAll(/^## (.+)$/gm)].map(([, heading]) => heading);
  assert.deepEqual(headings, ['Elements', 'Types and traits', 'See also']);
  const types = pages.get('types.md');
  assert.match(types, /\[Drawable\]\(\.\/drawable\.md\)[\s\S]*?\[`<shape>`\]\(\.\/shape\.md\)/);
  assert.match(types, /\[Geometry\]\(\.\/geometry\.md\)[\s\S]*?\[`<rect>`\]\(\.\/rect\.md\)/);
  assert.doesNotMatch(types, /\.\/transform\.md/);
  const mixins = pages.get('mixins.md');
  assert.match(mixins, /\[Transform\]\(\.\/transform\.md\)[\s\S]*?\[Drawable\][\s\S]*?\[`<shape>`\]/);
  assert.match(mixins, /\[Registration\]\(\.\/registration\.md\)/);
  assert.doesNotMatch(mixins, /^## Geometry$/m);
});

function indexSections(markdown) {
  return new Map(markdown.split('\n## ').slice(1).map((section) => {
    const end = section.indexOf('\n');
    return [section.slice(0, end), section.slice(end + 1)];
  }));
}

test('element and attribute indexes cover every vocabulary spelling and XML owner', () => {
  const pages = renderPages(resolveModel(source));
  const elements = indexSections(pages.get('elements.md'));
  const attributes = indexSections(pages.get('attributes.md'));
  const expectedElements = new Set();
  const expectedAttributes = new Map();
  for (const row of vocabulary.trimEnd().split('\n').slice(1)) {
    const [kind, owners, names] = row.split('\t');
    for (const name of names.split(' ')) {
      if (kind === 'element') expectedElements.add(`\`<${name}>\``);
      if (kind === 'attribute') {
        const heading = `\`${name}\``;
        if (!expectedAttributes.has(heading)) expectedAttributes.set(heading, new Set());
        for (const owner of owners.split(' ')) expectedAttributes.get(heading).add(owner);
      }
    }
  }
  assert.deepEqual(new Set(elements.keys()), expectedElements);
  assert.deepEqual(new Set(attributes.keys()), new Set([...expectedAttributes.keys(), 'Animation-only targets']));
  for (const [heading, owners] of expectedAttributes) {
    const shown = [...attributes.get(heading).matchAll(/`<([^>]+)>`/g)].map(([, owner]) => owner);
    assert.deepEqual(new Set(shown), owners, heading);
  }
  assert.match(elements.get('`<rect>`'), /\(\.\/rect\.md\)/);
  for (const heading of expectedElements) {
    const xml = heading.slice(2, -2);
    assert.ok(elements.get(heading).includes(`(./${xml}.md)`), heading);
  }
  assert.equal(expectedElements.size, 51);
  assert.equal(expectedAttributes.size, 145);
  assert.equal([...expectedAttributes.values()].reduce((total, owners) => total + owners.size, 0), 255);
  assert.match(elements.get('`<plane>`'), /Spatial trial/);
});

test('attribute results show shared declarations, owner-specific facts, and trial and animation coverage', () => {
  const attributes = indexSections(renderPages(resolveModel(source)).get('attributes.md'));
  for (const xml of ['rect', 'circle', 'ellipse']) {
    assert.ok(attributes.get('`anchor-u`').includes(`(./${xml}.md#anchor-u)`));
  }
  assert.match(attributes.get('`anchor-u`'), /Declared by \[Registration\]\(\.\/registration\.md#anchor-u\)/);
  assert.match(attributes.get('`width`'), /`<rect>`[\s\S]*?Required\. Independently keyable/);
  assert.match(attributes.get('`width`'), /`<scene>`[\s\S]*?Canvas dimensions are supplied together/);
  assert.match(attributes.get('`blend-mode`'), /\[Blending\]\(\.\/blending\.md#blend-mode\)/);
  assert.match(attributes.get('`blend-mode`'), /\(\.\/shape\.md#blend-mode\)\. Defaults to `normal`/);
  assert.match(attributes.get('`blend-mode`'), /\(\.\/group\.md#blend-mode\)\. Defaults to `pass-through`/);
  assert.match(attributes.get('`fill`'), /`<animate>`[\s\S]*?Values are `remove`, `freeze`/);
  assert.match(attributes.get('`value`'), /`<key>`[\s\S]*?Target property's grammar/);
  assert.match(attributes.get('Animation-only targets'), /`text\.value`[\s\S]*?`span\.value`/);
  assert.match(attributes.get('`rotate`'), /\(\.\/plane\.md#rotate\) · Spatial trial\./);
});

test('rejects an invalid owner override or changes to covered vocabulary', () => {
  assert.throws(() => resolveModel(source.replace('blendMode=normal', 'blendMode=unknown')), /invalid inherited default override/);
  const { elements } = resolveModel(source);
  assert.throws(() => compareVocabulary(elements, vocabulary.replace('anchor-u anchor-v', 'anchor-u anchor-w')), /Vocabulary mismatch:[\s\S]+rect\.anchor-v/);
  assert.throws(() => compareVocabulary(elements, vocabulary.replace('normal multiply screen pass-through', 'normal multiply pass-through')), /Vocabulary mismatch:[\s\S]+shape\.blend-mode/);
  assert.throws(() => compareVocabulary(elements, vocabulary.replace('element\tshape\trect', 'element\tgroup\trect')), /Vocabulary mismatch:[\s\S]+shape\.rect/);
  assert.throws(() => compareVocabulary(elements, vocabulary + 'element\tdocument\tunknown\t\tNew document.\n'), /Vocabulary mismatch:[\s\S]+document\.unknown/);
  assert.throws(() => compareVocabulary(elements, vocabulary.replace('property\ttext span\tvalue', 'property\ttext\tvalue')), /Vocabulary mismatch:[\s\S]+span\.value/);
  assert.throws(() => compareVocabulary(elements, vocabulary + 'attribute\tcamera\tnew-argument\t\tExtra field.\n'), /Vocabulary mismatch:[\s\S]+camera\.new-argument/);
});

test('generated reference links reach the authored source sections', () => {
  const directory = new URL('../../docs/reference/', import.meta.url);
  const pages = renderPages(resolveModel(source));
  for (const markdown of pages.values()) {
    for (const [, path, fragment] of markdown.matchAll(/\]\((\.{1,2}\/[^)#]+)(?:#([^)]*))?\)/g)) {
      const target = path.startsWith('./') ? pages.get(path.slice(2))
        : readFileSync(new URL(path, directory), 'utf8');
      assert.ok(target, `Missing generated link target ${path}`);
      if (!fragment) continue;
      const headings = [...target.matchAll(/^#{1,6} (.+)$/gm)]
        .map(([, heading]) => heading.toLowerCase().replace(/[^a-z0-9 -]/g, '').replaceAll(' ', '-'));
      assert.ok(headings.includes(fragment), `${path} has no #${fragment}`);
    }
  }
});


test('freshness check reports missing, changed and orphan pages without removing them', (t) => {
  const temp = mkdtempSync(join(tmpdir(), 'ncf-reference-'));
  t.after(() => rmSync(temp, { recursive: true, force: true }));
  const dir = pathToFileURL(temp + sep);
  const pages = new Map([['index.md', 'Reference\n'], ['shape.md', 'Shape\n']]);
  writeFileSync(new URL('index.md', dir), 'Stale\n');
  writeFileSync(new URL('old.md', dir), 'Old reference\n');
  assert.throws(() => checkPages(pages, dir), /Orphan reference page .*old\.md\.[\s\S]+Stale reference page .*index\.md\.[\s\S]+Stale reference page .*shape\.md\./);
  assert.equal(readFileSync(new URL('old.md', dir), 'utf8'), 'Old reference\n');
});
