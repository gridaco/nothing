// The package supplies the vocabulary. Choose a home for each source family,
// independently of the guides that happen to use it.
const topics = {
  python: {
    drawing: ['Scenes and shapes', '_scene.py', '_geometry.py'],
    transform: ['Transforms and effects', '_transform.py', '_effects.py', '_shader.py'],
    paint: ['Paint, strokes and brushes', 'paint.py', '_brush.py'],
    animation: ['Animation and timing', '_properties.py', 'animation.py', 'timing.py', 'exposure.py'],
    lettering: ['Text and choreography', '_text.py', 'typography.py', 'recipes.py'],
    performance: ['Rigs and performance', '_mesh.py', '_skin.py', '_constraints.py', '_morph.py'],
    composition: ['Sequences and composition', '_sequences.py', 'edit.py', '_controls.py'],
    timeline: ['Projects and sources', 'timeline.py', '_source.py'],
    delivery: ['Inspection, delivery and editing', 'delivery.py', 'editor.py', '_render.py'],
  },
  js: {
    drawing: ['Scenes and drawing', 'index.ts', 'groups.ts', 'shader.ts', 'xml.ts'],
    animation: ['Tracks and time', 'tracks.ts', 'time.ts'],
    composition: ['Controls and composition', 'timing.ts', 'composition.ts', 'controls.ts'],
    runtime: ['Native runtime', 'runtime.d.ts'],
  },
};

const tsHandles = {
  'Scene.action()': 'Action', 'Scene.action().play()': 'Play', 'Scene.sequence()': 'Sequence',
  'Group.text()': 'Text', 'Group.text().span()': 'Span', 'controls()': 'Controls', 'seconds()': 'Seconds',
};
const producers = {
  ...Object.fromEntries(Object.entries(tsHandles).map(([path, name]) =>
    [name, path[0].toLowerCase() + path.slice(1).replaceAll('()', '(…)')])),
  Drawing: 'scene.freeze()', Placement: 'film.place(…)', Group: 'scene.group(…)',
  Track: 'group.x.linear(…)', Channel: 'group.x', Ratio: 'ratio(…)', NativeRuntime: 'resolveRuntime()',
  Filtered: 'scene.camera(…)',
};

// Prefer the familiar producer for a shared definition. Survey traversal
// can encounter a mask before a scene or an attachment before a group.
const preferred = ['Scene', 'Group', 'Composition', 'Placement', 'Path', 'Rect', 'Text', 'Channel'];
const rank = name => {
  const i = preferred.indexOf(name.split('.')[0]);
  return i < 0 ? preferred.length : i;
};

function receiver(row) {
  if (row.owner) return row.owner;
  const path = row.id.replace(/^libnothing(?:\/runtime)?\./, '').split('.').slice(0, -1).join('.');
  return tsHandles[path] ?? path;
}

export function publicName(row) {
  if (row.reference) return row.reference;
  if (row.exported && row.kind === 'function' && row.id.startsWith('libnothing.')) return row.id;
  if (row.exported) return row.id.replace(/^libnothing(?:\/runtime)?\./, '');
  return receiver(row) + '.' + row.id.split('.').at(-1);
}

function signature(row, name) {
  if (row.id.startsWith('libnothing')) return row.signature;
  if (row.kind === 'type') return name + ' = ' + row.signature;
  if (row.kind === 'exception') return `class ${name}(${row.signature})`;
  const target = row.exported ? name : name.split('.').at(-1);
  if (row.kind === 'field' || row.kind === 'property') return target + ': ' + row.signature;
  return row.signature.split('\n').map(line => target + line).join('\n');
}

// Retain the checked, idiomatic signatures of the introductory calls. Fold
// inherited members only when spelling, meaning and definition agree.
export function expand(id, selected, rows) {
  const entries = [...selected.entries];
  const highlights = new Map(entries.map(item => [item.name, item]));
  const groups = new Map();
  const handles = new Map();
  const seen = new Set();
  for (const row of rows) {
    if (row.kind === 'retired') continue;
    const name = publicName(row);
    const owner = receiver(row);
    if (!row.exported) {
      const path = row.acquire ?? producers[owner];
      if (path) handles.set(owner, path);
    }
    if (row.reference && highlights.has(row.reference)) {
      if (!row.help.trim()) throw new Error('Missing installed help for ' + name);
      continue;
    }
    if (seen.has(name) || highlights.has(name)) throw new Error('Ambiguous public spelling ' + name);
    seen.add(name);
    const file = row.source?.split('/').at(-1);
    const topic = Object.keys(topics[id]).find(key => topics[id][key].slice(1).includes(file));
    if (!topic) throw new Error('Choose a reference topic for ' + row.id + ' in ' + row.source);
    const help = row.help.trim() || row.note;
    if (!help) throw new Error('Add installed help or document the value shape for ' + row.id);
    const text = signature(row, name);
    const identity = JSON.stringify([row.kind, row.source, name.split('.').at(-1), text, help]);
    const existing = groups.get(identity);
    if (existing) {
      const names = [existing.name, ...existing.aliases ?? [], name].sort((a, b) => rank(a) - rank(b));
      [existing.name, ...existing.aliases] = names;
    } else {
      const entry = { name, topic, kind: row.kind, signature: text, help, source: row.source };
      groups.set(identity, entry);
      entries.push(entry);
    }
  }
  for (const name of highlights.keys()) {
    if (!rows.some(row => row.reference === name && row.kind !== 'retired')) {
      throw new Error('Missing installed operation ' + name);
    }
  }
  const chapters = Object.fromEntries(Object.entries(topics[id])
    .filter(([key]) => entries.some(e => e.topic === key))
    .map(([key, [title]]) => [key, title]));
  return { version: selected.version, chapters, handles: Object.fromEntries(handles), entries };
}
