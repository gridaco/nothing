import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { parse } from 'webidl2';


const spec = new URL('../../spec/', import.meta.url);
const output = new URL('../../docs/reference/', import.meta.url);
const guides = new URL('../../docs/guides/', import.meta.url);
const previewStart = '<!-- ncf-example -->';
const previewEnd = '<!-- /ncf-example -->';
const browseTitles = new Map([
  ['elements', 'Elements'],
  ['attributes', 'Attributes'],
  ['types', 'Abstract types'],
  ['mixins', 'Mixins'],
]);
const xmlName = /^[A-Za-z][A-Za-z0-9-]*$/;
const occurrences = new Map([
  ['1', 'Exactly one'],
  ['0..1', 'Optional, at most one'],
  ['0..*', 'Zero or more'],
  ['1..*', 'One or more'],
  ['2..*', 'Two or more'],
]);
const keyKinds = new Map([
  ['Scalar', 'Scalar'],
  ['Hold', 'Held'],
  ['Color', 'Color channels'],
  ['PointList', 'Point list'],
  ['Path', 'Path commands'],
  ['Focus', 'Scalar with held transitions at zero'],
  ['Control', 'Scalar or color channels'],
]);
// Syntax that isn't settled. A trial belongs to an open proposal. What is
// provisional has its rules in the specification, for the format owner to review.
const statusNotes = new Map([['Trial', 'Spatial trial.'], ['Provisional', 'Level 2, provisional.']]);
const ownerAnnotations = [
  'Xml', 'Title', 'Summary', 'Spec', 'Parents', 'TrialParents', 'DefaultOverride', 'ValuesOverride',
  'Meaning', 'Constraint', 'Status', 'Abstract',
];
const fieldAnnotations = [
  'Xml', 'Unit', 'Default', 'Required', 'Keys', 'Spec', 'Meaning', 'Constraint',
  'Status', 'Min', 'Order', 'Grammar', 'Target',
];

function annotations(node, allowed) {
  const result = new Map();
  for (const annotation of node.extAttrs) {
    const { name, rhs, arguments: args } = annotation;
    if (!allowed.includes(name) || result.has(name) || args.length) {
      throw new Error(`${node.name}: invalid or duplicate annotation ${name}`);
    }
    const expected = ['Required', 'Abstract', 'Target'].includes(name) ? undefined : ['Keys', 'Status'].includes(name) ? 'identifier' : 'string';
    if (rhs?.type !== expected) throw new Error(`${node.name}: invalid value for ${name}`);
    const value = rhs?.type === 'string' ? JSON.parse(rhs.value) : rhs?.value ?? true;
    if (!value || (name === 'Status' && !statusNotes.has(value))) {
      throw new Error(`${node.name}: invalid value for ${name}`);
    }
    result.set(name, value);
  }
  return result;
}

function addUnique(map, name, value, context) {
  if (map.has(name)) throw new Error(`${context}: duplicate ${name}`);
  map.set(name, value);
}

function names(value = '') {
  return value.trim().split(/\s+/).filter(Boolean);
}

function xmlNames(value, context) {
  const list = names(value);
  if (list.some((name) => !xmlName.test(name)) || new Set(list).size !== list.length) {
    throw new Error(`${context}: invalid or duplicate XML name`);
  }
  return list;
}

function requireAnnotation(meta, name, context) {
  if (!meta.has(name)) throw new Error(`${context}: missing ${name} annotation`);
  return meta.get(name);
}

export function resolveModel(source) {
  const definitions = new Map();
  const includes = [];
  for (const node of parse(source)) {
    if (node.type === 'includes') {
      annotations(node, []);
      includes.push(node);
      continue;
    }
    if (!['interface', 'interface mixin', 'enum'].includes(node.type) || node.partial) {
      throw new Error(`${node.name}: unsupported definition ${node.type}`);
    }
    addUnique(definitions, node.name, node, 'Model definitions');
  }

  const traits = new Map();
  for (const { target, includes: mixin } of includes) {
    if (definitions.get(target)?.type !== 'interface' || definitions.get(mixin)?.type !== 'interface mixin') {
      throw new Error(`${target}: unknown interface or trait ${mixin}`);
    }
    const list = traits.get(target) ?? [];
    if (list.includes(mixin)) throw new Error(`${target}: duplicate trait ${mixin}`);
    traits.set(target, [...list, mixin]);
  }

  const metadata = new Map();
  for (const [name, node] of definitions) {
    const allowed = node.type === 'interface' ? ownerAnnotations
      : node.type === 'interface mixin' ? ['Title', 'Summary', 'Meaning', 'Spec', 'Status'] : [];
    metadata.set(name, annotations(node, allowed));
  }

  function collect(name, chain = []) {
    if (chain.includes(name)) throw new Error(`Cyclic inheritance: ${[...chain, name].join(' → ')}`);
    const node = definitions.get(name);
    const members = [];
    if (node.inheritance) {
      if (definitions.get(node.inheritance)?.type !== 'interface') {
        throw new Error(`${name}: unknown parent interface ${node.inheritance}`);
      }
      members.push(...collect(node.inheritance, [...chain, name]));
    }
    members.push(...node.members.map((field) => ({ field, declaredBy: name })));
    for (const mixin of traits.get(name) ?? []) members.push(...collect(mixin, [...chain, name]));
    return members;
  }

  const xmlTypes = new Map();
  for (const [name, node] of definitions) {
    if (node.type !== 'interface') continue;
    const meta = metadata.get(name);
    const xml = meta.get('Xml');
    if (meta.has('Abstract')) {
      annotations(node, ['Abstract', 'Title', 'Summary', 'Meaning', 'Spec', 'Status']);
      continue;
    }
    if (!xmlName.test(xml ?? '')) throw new Error(`${name}: invalid or missing XML name`);
    addUnique(xmlTypes, xml, node, 'XML elements');
  }

  // Check every interface even if no page or slot currently uses it.
  for (const [name, node] of definitions) {
    if (node.type === 'interface') collect(name);
  }

  function derivesFrom(node, parent) {
    return node.inheritance === parent
      || Boolean(node.inheritance && derivesFrom(definitions.get(node.inheritance), parent));
  }

  function childNames(type, context) {
    if (type.generic || type.extAttrs.length) throw new Error(`${context}: invalid child type`);
    if (type.union) return type.idlType.flatMap((variant) => childNames(variant, context));
    const name = type.idlType;
    if (definitions.get(name)?.type !== 'interface') throw new Error(`${context}: unknown child type ${name}`);
    const meta = metadata.get(name);
    if (!meta.has('Abstract')) return [meta.get('Xml')];
    const known = [...xmlTypes].filter(([, node]) => derivesFrom(node, name)).map(([xml]) => xml);
    if (!known.length) throw new Error(`${context}: no known children derive from ${name}`);
    return known;
  }

  const elements = new Map();
  const types = new Map();
  const pageIds = new Map([['index', 'Reference overview'], ...browseTitles]);
  for (const [name, node] of definitions) {
    if (node.type === 'enum') continue;
    const meta = metadata.get(name);
    const xml = meta.get('Xml');
    const id = xml ?? name.replace(/[A-Z]/g, (letter, index) => `${index ? '-' : ''}${letter.toLowerCase()}`);
    addUnique(pageIds, id, name, 'Reference page IDs');
    const title = requireAnnotation(meta, 'Title', name);
    const meaning = requireAnnotation(meta, 'Meaning', name);
    const summary = requireAnnotation(meta, 'Summary', name);
    const specLink = requireAnnotation(meta, 'Spec', name);
    const parents = xmlNames(meta.get('Parents'), name);
    const trialParents = xmlNames(meta.get('TrialParents'), name);
    xmlNames([...parents, ...trialParents].join(' '), name);
    const fields = new Map();
    const attributes = new Map();
    const targets = new Map();
    const children = new Map();
    const slots = [];
    for (const { field, declaredBy } of collect(name)) {
      const context = `${name}.${field.name}`;
      if (field.type !== 'attribute' || field.special || field.idlType.extAttrs.length) {
        throw new Error(`${context}: expected a model attribute`);
      }
      const fieldMeta = annotations(field, fieldAnnotations);
      const origin = metadata.get(declaredBy);
      const member = {
        name: field.name, declaredBy,
        specLink: fieldMeta.get('Spec') ?? origin.get('Spec'),
        status: fieldMeta.get('Status') ?? origin.get('Status'),
        meaning: requireAnnotation(fieldMeta, 'Meaning', context),
        constraint: fieldMeta.get('Constraint'),
      };
      addUnique(fields, field.name, member, `${name} members`);
      const type = field.idlType.idlType;
      if (field.readonly) {
        const repeated = field.idlType.generic === 'FrozenArray';
        const minimum = fieldMeta.get('Min');
        const occurs = repeated ? `${minimum ?? '0'}..*` : field.idlType.nullable ? '0..1' : '1';
        const childType = repeated ? field.idlType.idlType[0] : field.idlType;
        const xmlChildren = xmlNames(childNames(childType, context).join(' '), context);
        const order = requireAnnotation(fieldMeta, 'Order', context);
        if ((repeated && (field.idlType.nullable || childType.nullable))
            || (minimum && !repeated) || !occurrences.has(occurs)
            || ['Keys', 'Default', 'Required', 'Xml', 'Unit', 'Grammar', 'Target'].some((key) => fieldMeta.has(key))) {
          throw new Error(`${context}: invalid child slot`);
        }
        const slot = { ...member, xmlChildren, occurs, order };
        for (const child of xmlChildren) addUnique(children, child, slot, `${name} XML children`);
        slots.push(slot);
        continue;
      }

      const enumNode = definitions.get(type);
      const values = enumNode?.type === 'enum' ? enumNode.values.map(({ value }) => value) : [];
      if ((type !== 'double' && type !== 'DOMString' && !values.length) || field.readonly
          || field.idlType.generic || field.idlType.union || field.idlType.nullable
          || fieldMeta.has('Min') || fieldMeta.has('Order')) {
        throw new Error(`${context}: invalid XML attribute definition`);
      }
      const attribute = fieldMeta.get('Xml') ?? field.name;
      const keys = fieldMeta.get('Keys');
      const required = fieldMeta.has('Required');
      const target = fieldMeta.has('Target');
      const grammar = type === 'DOMString' ? requireAnnotation(fieldMeta, 'Grammar', context) : fieldMeta.get('Grammar');
      const defaultValue = fieldMeta.get('Default');
      if (!xmlName.test(attribute) || (keys && !keyKinds.has(keys))
          || (['Scalar', 'Focus'].includes(keys) && type !== 'double')
          || (target && (!keys || required)) || (keys && values.length && keys !== 'Hold')
          || (required && defaultValue !== undefined)
          || (defaultValue !== undefined && values.length && !values.includes(defaultValue))) {
        throw new Error(`${context}: invalid XML spelling, key kind or default`);
      }
      Object.assign(member, { attribute, values, type, keys, required, defaultValue, unit: fieldMeta.get('Unit'), grammar });
      addUnique(target ? targets : attributes, attribute, member, `${name} XML attributes or targets`);
    }
    for (const annotation of ['DefaultOverride', 'ValuesOverride']) {
      const seen = new Set();
      for (const override of names(meta.get(annotation))) {
        const separator = override.indexOf('=');
        const field = fields.get(override.slice(0, separator));
        const value = override.slice(separator + 1);
        const allowed = value.split(',');
        if (separator === -1 || attributes.get(field?.attribute) !== field || !field || !value
            || field.declaredBy === name || seen.has(field.name)
            || (annotation === 'DefaultOverride' && (field.required || (field.values.length && !field.values.includes(value))))
            || (annotation === 'ValuesOverride' && (new Set(allowed).size !== allowed.length
              || allowed.some((item) => !field.values.includes(item)) || (field.defaultValue && !allowed.includes(field.defaultValue))))) {
          throw new Error(`${name}: invalid inherited ${annotation === 'DefaultOverride' ? 'default' : 'values'} override ${override}`);
        }
        seen.add(field.name);
        if (annotation === 'DefaultOverride') field.defaultValue = value;
        else field.values = allowed;
      }
    }
    if (xml && [...attributes.values(), ...targets.values()].some(({ keys }) => keys)) {
      const slot = {
        xmlChildren: ['animate'], occurs: '0..*',
        meaning: 'A track targets one keyable property on this owner.',
        order: 'For equal activation times, the later track in document order applies last.',
        specLink: 'animation.md#evaluation',
      };
      addUnique(children, 'animate', slot, `${name} XML children`);
      slots.push(slot);
    }
    const type = {
      id, name, xml, title, meaning, summary, specLink, parents, trialParents, attributes, targets, slots, children,
      status: meta.get('Status'), constraint: meta.get('Constraint'),
      base: node.inheritance,
      traits: traits.get(name) ?? [],
      kind: node.type === 'interface mixin' ? 'Trait' : 'Type',
    };
    types.set(name, type);
    if (xml) elements.set(xml, type);
  }
  return { elements, types };
}

function readVocabulary(source) {
  const [header, ...lines] = source.trimEnd().split(/\r?\n/);
  if (header !== 'kind\towner\tname\tvalues\tmeaning') throw new Error('Invalid vocabulary header');
  const entries = new Map();
  for (const line of lines) {
    const [kind, ownerList, spellings, values, meaning, ...extra] = line.split('\t');
    if (!['element', 'attribute', 'property'].includes(kind) || !ownerList || !spellings || !meaning || extra.length) {
      throw new Error(`Invalid vocabulary entry: ${line}`);
    }
    const owners = ownerList === 'property owner' ? [ownerList] : xmlNames(ownerList, line);
    for (const name of xmlNames(spellings, line)) {
      for (const owner of owners) {
        addUnique(entries, `${kind} ${owner}.${name}`, { kind, owner, name, values: names(values), meaning }, 'Vocabulary');
      }
    }
  }
  return [...entries.values()];
}

export function compareVocabulary(elements, source) {
  const expected = new Map();
  const actual = new Map();
  function add(table, kind, owner, name, values = []) {
    addUnique(table, `${kind} ${owner}.${name}`, [...values].sort().join(' '), 'Vocabulary');
  }
  for (const { kind, owner, name, values } of readVocabulary(source)) {
    add(expected, kind, owner, name, values);
  }
  const edge = (owner, child) => `element ${owner}.${child}`;
  const addEdge = (owner, child) => actual.set(edge(owner, child), '');
  for (const { xml, parents, trialParents, children, attributes, targets } of elements.values()) {
    for (const parent of [...parents, ...trialParents]) {
      if (!['document', 'property'].includes(parent) && !elements.get(parent)?.children.has(xml)) {
        throw new Error(`${parent}.${xml}: declared parent has no corresponding child slot`);
      }
      if (parent === 'property') {
        if (xml !== 'animate') throw new Error(`${xml}: only animate takes property owners`);
        continue;
      }
      addEdge(parent, xml);
    }
    for (const child of children.keys()) {
      if (child === 'animate') {
        if (!elements.get(child)?.parents.includes('property')) throw new Error('Missing animate property owner declaration');
        addEdge('property owner', child);
        continue;
      }
      const owner = elements.get(child);
      if (!owner || ![...owner.parents, ...owner.trialParents].includes(xml)) {
        throw new Error(`${xml}.${child}: child does not declare this parent`);
      }
      addEdge(xml, child);
    }
    for (const { attribute, values } of attributes.values()) add(actual, 'attribute', xml, attribute, values);
    for (const { attribute, values } of targets.values()) add(actual, 'property', xml, attribute, values);
  }
  const problems = [...new Set([...expected.keys(), ...actual.keys()])].sort()
    .filter((key) => expected.get(key) !== actual.get(key))
    .map((key) => `${key}: model ${JSON.stringify(actual.get(key))}, inventory ${JSON.stringify(expected.get(key))}`);
  if (problems.length) throw new Error(`Vocabulary mismatch:\n${problems.join('\n')}`);
  return actual.size;
}

const code = (name) => `\`${name}\``;
const codeList = (list) => list.map(code).join(', ');
const specLabels = {
  'animation.md#evaluation': 'Evaluating animation tracks',
  'attached-drawables.md#locators': 'Locators',
  'attached-drawables.md#order-and-compositing': 'Attachment order and compositing',
  'boxed-geometry.md#size-registration-and-offset': 'Size, registration and offset',
  'filters.md': 'Filters and shadows',
  'filters.md#backdrop-blur': 'Backdrop blur',
  'filters.md#outer-box-shadows': 'Outer box shadows',
  'graphics.md#mask-on-a-shape': 'Mask sources',
  'graphics.md#paint': 'Paint',
  'still-images.md#resource-and-format': 'Still images and file formats',
  'still-images.md#placement-and-color': 'Image placement and color',
  'painted-meshes.md#texture-files': 'Mesh texture coordinates',
  'graphics.md#rectangle-corners': 'Rectangle corners',
  'graphics.md#shapes': 'Shapes and geometry',
  'spatial.md#compositing-and-coverage': 'Compositing and coverage',
  'spatial.md#groups': 'Groups',
  'spatial.md#local-to-parent': 'Local-to-parent transforms',
  'README.md#a-complete-document': 'Complete document and source grammar',
  'README.md#canvas-and-clock': 'Canvas and clock',
  'README.md#source-preserving-editing': 'Source-preserving editing',
  'README.md#diagnostics-and-evidence': 'Diagnostics and evidence',
  'animation.md#authoring': 'Owning and authoring tracks',
  'animation.md#key-addresses': 'Frame and exact-time addresses',
  'contour-trim.md#directed-contour-and-distance': 'Directed contours and distance',
  'brush-strokes.md#pieces': 'Pieces of a brushed stroke',
  'brush-strokes.md#fitting-the-artwork': 'Fitting artwork to a piece',
  'brush-strokes.md#width-along-a-piece': 'Width along a brushed piece',
  'brush-strokes.md#protected-ends': 'Protected ends of brush artwork',
  'brush-strokes.md#the-artwork': 'Brush artwork',
  'brush-strokes.md#progressive-reveal': 'Progressive reveal',
  'brush-strokes.md#scattered-copies': 'Scattered copies',
  'brush-strokes.md#overlap-of-scattered-copies': 'Overlap of scattered copies',
  'brush-strokes.md#seeded-variation': 'Seeded variation',
  'fonts.md#authored-request': 'Authored font requests',
  'graphics.md#boolean-geometry': 'Boolean regions and operand order',
  'graphics.md#path-data': 'SVG path data',
  'filters.md#inset-box-shadows': 'Inset box shadows',
  'filters.md#operations': 'Source filter operations',
  'filters.md#shaders': 'Shaders',
  'filters.md#the-shader-file': 'The shader file',
  'filters.md#controls': 'Controls of a shader',
  'filters.md#on-a-camera': 'Filters on a camera',
  'sequences.md#sequence': 'Sequence placement and clock',
  'sequences.md#audio-sampling-and-mixing': 'Audio sampling and mixing',
  'performances.md#actions': 'Actions',
  'performances.md#saved-performances': 'Saved performances',
  'performances.md#following': 'Following',
  'performances.md#aiming': 'Aiming',
  'spatial.md#cameras': '2D cameras',
  'skinning.md#group-ids': 'Group IDs',
  'skinning.md#the-skin-element': 'Skins, bones and points',
  'skinning.md#weights': 'Skin weights',
  'shape-keys.md#morph-ids': 'Morph IDs',
  'shape-keys.md#the-morph-element': 'Morphs and weights',
  'shape-keys.md#the-morph-target-element': 'Morph targets',
  'shape-keys.md#reaching-a-morph': 'Reaching a morph',
  'shape-keys.md#in-betweens': 'In-betweens',
  'shape-keys.md#evaluating': 'Blending morph targets',
  'correctives.md#the-drive-element': 'Drives and their curves',
  'correctives.md#drive-by-an-angle': 'Drive by an angle',
  'correctives.md#groups-a-drive-reads': 'Groups a drive reads',
  'correctives.md#drive-by-a-weight': 'Drive by a weight',
  'correctives.md#the-combine-element': 'Combined weights',
  'correctives.md#one-source': 'One source per weight',
  'inverse-kinematics.md#the-ik-element': 'IK chains',
  'inverse-kinematics.md#groups-an-ik-names': 'Groups an ik names',
  'inverse-kinematics.md#solving-a-chain': 'Solving a chain',
  'inverse-kinematics.md#what-follows': 'Bend, reach and folding',
  'inverse-kinematics.md#mix-takes-the-shorter-way': 'Mixing keyed and solved poses',
  'springs.md#the-spring-element': 'Springs',
  'springs.md#groups-a-spring-names': 'Groups a spring names',
  'springs.md#the-model': 'The swing model',
  'springs.md#start': 'Starts and resets',
  'painted-meshes.md#the-mesh-element': 'Textured triangles',
  'painted-meshes.md#the-warp-element': 'Warp lattices',
  'painted-meshes.md#masks-and-clips': 'Mesh mask sources',
  'draw-order.md#the-order-attribute': 'Order in a paint scope',
  'poses.md#the-pose-element': 'Part selection and fading',
  'clips.md#the-clip-element': 'Clipping with other meshes',
  'parameters.md#the-range': 'Parameters and ranges',
  'physics.md#the-spring-that-writes-morphs': 'Spring inputs and outputs',
  'text.md#content-and-ownership': 'Text content and ownership',
  'text.md#typeface-and-paragraph': 'Typeface and paragraph',
  'text.md#appearance-and-editing': 'Span appearance and editing',
  '../rfcs/spatial-cameras.md#scene-and-camera-selection': 'Proposed projection selection',
  '../rfcs/spatial-cameras.md#camera-fields': 'Proposed spatial camera fields',
  '../rfcs/spatial-cameras.md#scene-integration--editable-2d-artwork': 'Proposed plane authoring and depth',
  '../rfcs/spatial-camera-focus.md#proposed-authoring-inputs': 'Proposed focus settings',
};
const sourceLink = (link) => {
  const trial = link.startsWith('../rfcs/');
  const label = specLabels[link] ?? (trial ? 'Spatial trial proposal' : 'Specification');
  return `[${label}](${trial ? '../../' + link.slice(3) : '../../spec/' + link})`;
};
const elementName = (xml) => code(`<${xml}>`);
const typeLink = ({ id, xml, title }) => `[${xml ? elementName(xml) : title}](./${id}.md)`;
const attributeLink = ({ id, xml, title }, attribute) =>
  `[${xml ? elementName(xml) : title}](./${id}.md#${attribute.toLowerCase()})`;
const header = (title, description, referenceExample) => [
  '---',
  `title: ${JSON.stringify(title)}`,
  `description: ${JSON.stringify(description)}`,
  ...(referenceExample ? [`referenceExample: ${referenceExample}`] : []),
  '---',
  '',
  `# ${title.startsWith('<') ? code(title) : title}`,
  '',
  '<!-- Generated by ncf/tools/reference/generate.mjs. -->',
  '',
];
const tableText = (text) => String(text ?? '').replaceAll('|', '\\|');
const tableRow = (cells) => `| ${cells.map(tableText).join(' | ')} |`;

const examples = JSON.parse(readFileSync(new URL('examples.json', import.meta.url), 'utf8'));
export const vocabulary = readFileSync(new URL('vocabulary.tsv', spec), 'utf8');
const illustrations = new Map(JSON.parse(readFileSync(new URL('../../conformance/reference-examples.json', import.meta.url), 'utf8'))
  .map((example) => [example.id, example]));

function previewLines(id) {
  const example = illustrations.get(id);
  if (!example?.frames.length) throw new Error(`Missing illustrated sample for ${id}`);
  // Show a pose reached during the edit when the example has several samples.
  const sample = example.frames[Math.floor(example.frames.length / 2)];
  const image = `../media/${id}/${sample.frame}.webp`;
  if (!existsSync(new URL(image, output))) throw new Error(`Missing checked illustration ${image}`);
  const relativeSource = (path) => `../../${path.slice('ncf/'.length)}`;
  const resources = example.resources.map((path) => `[${path.split('/').at(-1)}](${relativeSource(path)})`);
  return [
    previewStart,
    '',
    `![${sample.description}](${image})`,
    '',
    `**${sample.label}**`,
    '',
    `[Complete .nothing scene](${relativeSource(example.source)})${resources.length ? ` · ${resources.join(', ')}` : ''}`,
    '',
    previewEnd,
  ];
}

function updateGuidePreviews(check) {
  for (const filename of readdirSync(guides).filter((name) => name.endsWith('.md'))) {
    const url = new URL(filename, guides);
    const markdown = readFileSync(url, 'utf8');
    const frontmatter = /^---\n([\s\S]*?)\n---\n/.exec(markdown)?.[1];
    const id = /^referenceExample: ([a-z][a-z0-9-]*)$/m.exec(frontmatter ?? '')?.[1];
    const start = markdown.indexOf(previewStart);
    const end = markdown.indexOf(previewEnd);
    const existing = start !== -1 || end !== -1;
    const bounded = /^<!-- ncf-example -->\n[\s\S]*?^<!-- \/ncf-example -->$/m.test(markdown);
    if (existing && (!bounded || markdown.indexOf(previewStart, start + 1) !== -1 || markdown.indexOf(previewEnd, end + 1) !== -1)) {
      throw new Error(`${filename}: expected one complete illustrated example block`);
    }
    if (!id && !existing) continue;
    if (!id) throw new Error(`${filename}: illustrated example block requires referenceExample`);
    const preview = previewLines(id).join('\n');
    const expected = existing
      ? markdown.slice(0, start) + preview + markdown.slice(end + previewEnd.length)
      : `${markdown.trimEnd()}\n\n${preview}\n`;
    if (markdown === expected) continue;
    if (check) throw new Error(`${filename}: stale illustrated example block. Run npm run generate in ncf/tools/reference.`);
    writeFileSync(url, expected);
  }
}

function exampleLines(heading, { source, collection = 'conformance', firstLine, afterLine, beforeLine, element, title, description, evidence }) {
  if (!['conformance', 'examples'].includes(collection)
      || !/^(?:[\w-]+\/)*[\w-]+\.nothing$/.test(source) || (element && !xmlName.test(element))) {
    throw new Error(`Invalid reference example source ${collection}/${source}`);
  }
  const path = `../../${collection}/${source}`;
  const fixture = readFileSync(new URL(path, import.meta.url), 'utf8');
  const lines = fixture.split(/\r?\n/);
  const matches = (_, index) => lines[index].trim() === firstLine
    && (!afterLine || lines[index - 1]?.trim() === afterLine)
    && (!beforeLine || lines[index + 1]?.trim() === beforeLine);
  const start = lines.findIndex(matches);
  if (start < 0 || lines.findLastIndex(matches) !== start) {
    throw new Error(`${source}: missing or ambiguous reference excerpt at ${firstLine}`);
  }
  const indent = lines[start].match(/^\s*/)[0];
  const opening = element ? new RegExp(`<${element}(?=[\\s/>])`) : /^<[A-Za-z][A-Za-z0-9-]*(?=[\s/>])/;
  const offset = firstLine.search(opening);
  if (offset < 0) throw new Error(`${source}: missing example opening tag at ${firstLine}`);

  // Ignore comments and CDATA. Angle brackets within attribute quotes do not end a tag.
  const xml = lines.slice(start).map((line) => line.startsWith(indent) ? line.slice(indent.length) : line).join('\n').slice(offset);
  const tokens = /<!--[\s\S]*?-->|<!\[CDATA\[[\s\S]*?\]\]>|<\/?[A-Za-z][\w-]*(?:[^<>"']|"[^"]*"|'[^']*')*>/g;
  let depth = 0;
  let end;
  for (const match of xml.matchAll(tokens)) {
    const [token] = match;
    if (token.startsWith('<!')) continue;
    if (token.startsWith('</')) depth -= 1;
    else if (!token.endsWith('/>')) depth += 1;
    if (depth === 0) {
      end = match.index + token.length;
      break;
    }
  }
  if (!end) throw new Error(`${source}: unclosed reference excerpt at ${firstLine}`);
  return [
    `## ${heading}`,
    '',
    ...(title ? [`### ${title}`, ''] : []),
    description,
    '',
    '```xml',
    xml.slice(0, end),
    '```',
    '',
    `[Complete .nothing source](${path})${evidence ? ` · [Sample checks](../../${evidence})` : ''}`,
    '',
  ];
}

function groupByName(entries) {
  const groups = new Map();
  for (const entry of entries) {
    if (!groups.has(entry.name)) groups.set(entry.name, []);
    groups.get(entry.name).push(entry);
  }
  return [...groups].sort(([a], [b]) => a < b ? -1 : a > b ? 1 : 0);
}

function statusNote(status) {
  return statusNotes.get(status) ?? '';
}

function renderElementIndex(elements, entries) {
  const lines = [
    ...header('Elements', 'Find XML tags in the .nothing scene format and see what each element does.'),
    'Each tag links to its reference article. The spatial trial identifies proposed syntax. Provisional syntax has rules that the format owner still reviews.',
    '',
  ];
  for (const [name] of groupByName(entries)) {
    const article = elements.get(name);
    const summary = [statusNote(article.status), article.summary].filter(Boolean).join(' ');
    lines.push(`## ${elementName(name)}`, '', `${summary} [Reference article](./${article.id}.md)`, '');
  }
  return lines;
}

function attributeFacts(field) {
  return [
    field.required && 'Required.',
    field.defaultValue?.startsWith('sampled ') && `Defaults to the sampled ${code(field.defaultValue.slice(8))}.`,
    field.defaultValue !== undefined && !field.defaultValue.startsWith('sampled ')
      && `Defaults to ${code(field.defaultValue)}.`,
    field.keys === 'Scalar' && 'Independently keyable with scalar keys.',
    field.keys === 'Hold' && 'Keyable with held keys.',
    field.keys && !['Scalar', 'Hold'].includes(field.keys) && `Keys use ${keyKinds.get(field.keys).toLowerCase()} interpolation.`,
    !field.keys && 'Static.',
    field.values.length && `Values are ${codeList(field.values)}.`,
  ].filter(Boolean).join(' ');
}

function renderAttributeIndex({ elements, types }, attributes, properties) {
  const lines = [
    ...header('Attributes', 'Find XML attribute spellings by element owner and look up animation-only targets.'),
    'Attribute names are case-sensitive. Each entry names the elements on which the spelling is valid. [Animation-only targets](#animation-only-targets) are listed separately.',
    '',
    'A rig element, a group ID or a track on `order` activates the rig vocabulary for its document. Without one, new spellings such as `weight`, `at` and `order` remain [host metadata](../../spec/README.md#source-and-names).',
    '',
  ];
  for (const [name, entries] of groupByName(attributes)) {
    lines.push(`## ${code(name)}`, '');
    const modeled = new Map();
    for (const { owner } of entries) {
      const field = elements.get(owner).attributes.get(name);
      const declaration = types.get(field.declaredBy);
      const declared = declaration.attributes.get(name);
      if (!modeled.has(declaration)) modeled.set(declaration, { declared, owners: [], overrides: [] });
      const group = modeled.get(declaration);
      if (field.defaultValue === declared.defaultValue && field.values.join() === declared.values.join()) {
        group.owners.push(attributeLink(elements.get(owner), name));
      } else {
        group.overrides.push(`- ${attributeLink(elements.get(owner), name)}. ${attributeFacts(field)}`);
      }
    }
    for (const [declaration, { declared, owners, overrides }] of modeled) {
      const facts = owners.length ? attributeFacts(declared) : '';
      const exceptionalOwners = overrides.length ? 'See the owner definitions for exceptions.' : '';
      const grammar = declared.grammar ? `${code(declared.grammar.replace(/\.$/, ''))}.` : '';
      const details = [declared.meaning, grammar, declared.constraint, facts, exceptionalOwners].filter(Boolean).join(' ');
      const label = owners.length ? owners.join(', ') : attributeLink(declaration, name);
      const origin = declaration.xml || !owners.length ? '' : `Declared by ${attributeLink(declaration, name)}. `;
      lines.push(`- ${label} · ${[statusNote(declared.status), origin + details].filter(Boolean).join(' ')}`);
      if (overrides.length) lines.push(...overrides.map((line) => `  ${line}`));
    }
    lines.push('');
  }
  lines.push('## Animation-only targets', '', 'Use these spellings in `animate.attributeName` on the listed owners.', '');
  for (const [name, entries] of groupByName(properties)) {
    for (const { owner } of entries) {
      const target = elements.get(owner).targets.get(name);
      lines.push(`### ${code(`${owner}.${name}`)}`, '',
        `${target.meaning} ${target.constraint} ${attributeFacts(target)} ${attributeLink(elements.get(owner), name)}`, '');
    }
  }
  lines.push('');
  return lines;
}

function inheritsFrom(type, ancestor, types) {
  return Boolean(type.base && (type.base === ancestor || inheritsFrom(types.get(type.base), ancestor, types)));
}

function includesMixin(type, mixin, types) {
  return type.traits.includes(mixin) || Boolean(type.base && includesMixin(types.get(type.base), mixin, types));
}

function renderTypeIndex(types, mixins) {
  const id = mixins ? 'mixins' : 'types';
  const lines = [
    ...header(browseTitles.get(id), mixins
      ? 'Browse shared sets of properties and child slots in the .nothing format type model.'
      : 'Browse the element families defined by inheritance in the .nothing format type model.'),
    mixins ? 'A mixin adds attributes or child slots to the types that include it.'
      : 'An abstract type describes the shared structure of its derived types.',
    '',
  ];
  for (const type of types.values()) {
    if (type.xml || (type.kind === 'Trait') !== mixins) continue;
    const summary = [statusNote(type.status), type.summary].filter(Boolean).join(' ');
    lines.push(`## ${type.title}`, '', `${typeLink(type)}. ${summary}`);
    const owners = [...types.values()];
    if (mixins) {
      const direct = owners.filter((owner) => owner.traits.includes(type.name));
      const inherited = owners.filter((owner) => owner.base && includesMixin(types.get(owner.base), type.name, types));
      if (direct.length) lines.push('', `Directly included by ${direct.map(typeLink).join(', ')} in the model.`);
      if (inherited.length) lines.push('', `Inherited by ${inherited.map(typeLink).join(', ')} in the model.`);
    } else {
      const descendants = owners.filter((owner) => inheritsFrom(owner, type.name, types));
      if (descendants.length) lines.push('', `Documented descendants are ${descendants.map(typeLink).join(', ')}.`);
    }
    lines.push('');
  }
  return lines;
}

export function renderPages({ elements, types }, inventory = vocabulary) {
  const pages = new Map();
  const elementLink = (xml) => elements.has(xml) ? `[${elementName(xml)}](./${xml}.md)` : elementName(xml);
  const link = typeLink;
  const origin = (declaredBy, current) => {
    if (!declaredBy) return 'Animation';
    if (declaredBy === current.name) return current.xml ? elementName(current.xml) : current.title;
    return link(types.get(declaredBy));
  };
  const index = [
    ...header('Reference', 'Look up XML elements, attributes, abstract types and mixins in the .nothing scene format.'),
    'Browse by XML spelling or by the shared types that define scene structure.',
    '',
    '- [Elements](./elements.md) lists XML tags and links to their reference articles.',
    '- [Attributes](./attributes.md) lists XML spellings and their element owners, with animation-only targets in their own section.',
    '- [Abstract types](./types.md) shows families of elements related by inheritance.',
    '- [Mixins](./mixins.md) shows which types share attributes and child slots.',
    '',
    '## Elements',
    '',
    'An element article describes where the element is allowed, which children it accepts, and what happens when an attribute is omitted.',
    '',
    '## Types and traits',
    '',
    'Element articles link to the shared types that declare their inherited attributes and child slots.',
    '',
    '## See also',
    '',
    '- [Level 1 specification](../../spec/README.md)',
    '- [Scene format type model](../../spec/type-model.md)',
    '- [Keyword inventory](../vocabulary.md)',
    '- [Authoring guides](../guides/index.md)',
    '- [Conformance cases and samples](../../conformance/README.md)',
  ];
  const entries = readVocabulary(inventory);
  const ofKind = (kind) => entries.filter((entry) => entry.kind === kind);
  const indexes = new Map([
    ['index', index],
    ['elements', renderElementIndex(elements, ofKind('element'))],
    ['attributes', renderAttributeIndex({ elements, types }, ofKind('attribute'), ofKind('property'))],
    ['types', renderTypeIndex(types, false)],
    ['mixins', renderTypeIndex(types, true)],
  ]);
  for (const [id, lines] of indexes) pages.set(`${id}.md`, `${lines.join('\n').trimEnd()}\n`);
  for (const element of types.values()) {
    const { id, name, kind, title, xml, meaning, summary, constraint, parents, trialParents, status, specLink, attributes, targets, slots, base, traits } = element;
    const example = examples[id];
    const lines = header(xml ? `<${xml}>` : title, summary, example?.referenceExample);
    lines.push(meaning, '');
    if (example) lines.push(...exampleLines(xml ? 'Syntax' : 'Example', example));
    if (example?.referenceExample) lines.push(...previewLines(example.referenceExample), '');
    lines.push('## Usage context', '');
    if (xml) {
      if (parents.includes('document')) lines.push('Use this element as the single document root.', '');
      else if (parents.includes('property')) {
        const owners = [...elements.values()].filter((owner) => owner.children.has(xml));
        const levelOne = owners.filter(({ status }) => !status).map(({ xml }) => elementLink(xml));
        const unsettled = (kind) => owners.filter(({ status }) => status === kind).map(({ xml }) => elementLink(xml));
        const [trial, provisional] = ['Trial', 'Provisional'].map(unsettled);
        lines.push(`Use directly under a keyable property owner. The selected property must support keys in that context. Level 1 owners are ${levelOne.join(', ')}.`, '');
        if (trial.length) lines.push(`The spatial trial also allows ${trial.join(', ')} as a property owner.`, '');
        if (provisional.length) lines.push(`Provisional Level 2 owners are ${provisional.join(', ')}.`, '');
      } else if (parents.length) lines.push(`Allowed parents are ${parents.map(elementLink).join(', ')}.`, '');
      if (trialParents.length) {
        lines.push(`The [spatial trial](../../rfcs/spatial-cameras.md) also allows ${trialParents.map(elementLink).join(', ')}.`, '');
      }
    } else {
      lines.push(`${kind} ${code(name)} in the [scene format type model](../../spec/type-model.md).`, '');
      const related = [...types.values()].filter((type) => type.base === name || type.traits.includes(name));
      if (related.length) lines.push(`Related pages in this reference are ${related.map(link).join(', ')}.`, '');
    }
    if (status) lines.push(statusNote(status), '');
    if (base) lines.push(`Inherits from ${link(types.get(base))}.`, '');
    if (traits.length) lines.push(`Includes ${traits.map((trait) => link(types.get(trait))).join(', ')}.`, '');
    if (constraint) lines.push(constraint, '');
    const governingSpecs = new Set([specLink]);
    if (xml === 'scene') {
      governingSpecs.add('README.md#source-preserving-editing');
      governingSpecs.add('README.md#diagnostics-and-evidence');
    }
    for (const [heading, members] of [['Attributes', attributes], ['Animation-only targets', targets]]) {
      if (!members.size) continue;
      lines.push(`## ${heading}`, '', '[Property animation](../../spec/animation.md#property-types-and-exceptions)', '');
      for (const attribute of members.values()) {
        const { attribute: spelling, values, unit, type, required, defaultValue, keys, specLink, meaning, grammar, constraint, status, declaredBy } = attribute;
        const value = values.length ? codeList(values) : grammar ? code(grammar.replace(/\.$/, ''))
          : unit ?? (type === 'double' ? 'Scalar' : 'Text');
        const inheritedOwners = xml ? [] : [...elements.values()].filter((owner) => {
          const field = (heading === 'Attributes' ? owner.attributes : owner.targets).get(spelling);
          return field?.declaredBy === declaredBy;
        });
        const resolveField = (owner) => (heading === 'Attributes' ? owner.attributes : owner.targets).get(spelling);
        const defaults = inheritedOwners.filter((owner) => resolveField(owner).defaultValue !== defaultValue);
        const narrowed = inheritedOwners.filter((owner) => resolveField(owner).values.join() !== values.join());
        const omitted = defaults.length ? `See ${defaults.map((owner) => attributeLink(owner, spelling)).join(', ')}`
          : defaultValue?.startsWith('sampled ') ? `Sampled ${code(defaultValue.slice(8))}`
          : defaultValue === undefined ? undefined : code(defaultValue);
        const declaration = types.get(declaredBy);
        const facts = [
          `**Value** ${value}`,
          grammar && unit && `**Units** ${unit}`,
          required ? '**Required**' : omitted && `**If omitted** ${omitted}`,
          `**Keys** ${keys ? keyKinds.get(keys) : 'Static'}`,
          declaredBy !== name && `**Declared by** ${attributeLink(declaration, spelling)}`,
        ].filter(Boolean).join(' · ');
        governingSpecs.add(specLink);
        const exceptions = narrowed.length
          ? `See the allowed values on ${narrowed.map((owner) => attributeLink(owner, spelling)).join(', ')}.` : '';
        const note = [statusNote(status), meaning, constraint, exceptions,
          specLink !== declaration.specLink ? sourceLink(specLink) : ''].filter(Boolean).join(' ');
        lines.push(`### ${code(spelling)}`, '', facts, '', note, '');
      }
    }
    if (slots.length) {
      lines.push('## Children', '', '| Elements | Cardinality | Declared by | Role and source order |', '| --- | --- | --- | --- |');
      const orderedSlots = [...slots.filter(({ declaredBy }) => declaredBy === name),
        ...slots.filter(({ declaredBy }) => declaredBy !== name)];
      for (const { xmlChildren, occurs, order, meaning, specLink, constraint, status, declaredBy } of orderedSlots) {
        governingSpecs.add(specLink);
        const note = [statusNote(status), meaning, order, constraint,
          specLink !== types.get(declaredBy)?.specLink ? sourceLink(specLink) : ''].filter(Boolean).join(' ');
        lines.push(tableRow([xmlChildren.map(elementLink).join(', '), occurrences.get(occurs), origin(declaredBy, element), note]));
      }
      lines.push('');
    }
    lines.push('## Specifications', '', ...[...governingSpecs].map((href) => `- ${sourceLink(href)}`), '');
    pages.set(`${id}.md`, `${lines.join('\n').trimEnd()}\n`);
  }
  return pages;
}

export function checkPages(pages, directory) {
  const problems = [];
  for (const file of readdirSync(directory, { withFileTypes: true })) {
    if (file.isFile() && file.name.endsWith('.md') && !pages.has(file.name)) {
      problems.push(`Orphan reference page ${fileURLToPath(new URL(file.name, directory))}.`);
    }
  }
  for (const [filename, markdown] of pages) {
    const path = new URL(filename, directory);
    let existing;
    try {
      existing = readFileSync(path, 'utf8');
    } catch (error) {
      if (error.code !== 'ENOENT') throw error;
    }
    if (existing !== markdown) problems.push(`Stale reference page ${fileURLToPath(path)}.`);
  }
  if (problems.length) {
    throw new Error(`${problems.join('\n')}\nRun npm run generate in ncf/tools/reference and review orphan pages.`);
  }
}

function main() {
  const args = process.argv.slice(2);
  if (args.length > 1 || (args.length && args[0] !== '--check')) throw new Error('Usage: node generate.mjs [--check]');
  const model = resolveModel(readFileSync(new URL('scene.webidl', spec), 'utf8'));
  const { elements } = model;
  const count = compareVocabulary(elements, vocabulary);
  for (const { id } of model.types.values()) {
    if (!examples[id]) throw new Error(`Missing worked example for ${id}`);
  }
  for (const id of Object.keys(examples)) {
    if (![...model.types.values()].some((type) => type.id === id)) throw new Error(`Orphan worked example for ${id}`);
  }
  const pages = renderPages(model);
  if (args.length) {
    checkPages(pages, output);
  } else {
    for (const [filename, markdown] of pages) writeFileSync(new URL(filename, output), markdown);
  }
  updateGuidePreviews(args.length > 0);
  process.stdout.write(`Checked ${count} expanded vocabulary entries for ${elements.size} elements.\n`);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    main();
  } catch (error) {
    process.stderr.write(`${error.message}\n`);
    process.exitCode = 1;
  }
}
