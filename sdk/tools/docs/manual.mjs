// This module is also the website's only SDK dependency. Never execute a guide here.
import { readFileSync, readdirSync, realpathSync } from 'node:fs';
import { join } from 'node:path';

const languages = {
  python: { title: 'Python', filename: 'main.py', syntax: 'python' },
  js: { title: 'TypeScript', filename: 'main.ts', syntax: 'typescript' },
};

function read(root, file) {
  const path = join(root, file);
  if (realpathSync(path) !== path) throw new Error(`Unexpected link in SDK docs: ${path}`);
  return readFileSync(path, 'utf8');
}

function fence(language, body) {
  if (body.includes('```')) throw new Error('Unexpected fence in ' + language);
  return '```' + language + '\n' + body.trimEnd() + '\n```';
}

// Only authored inline code is formatted. A docstring is text, never site markup.
function explanation(body) {
  return body.split(/(`[^`\n]+`)/g).map((part, i) => i % 2 ? part :
    part.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;')
      .replace(/([\\`*_[\]{}#|])/g, '\\$1')).join('');
}

const referenceUrl = (id, topic) => '/docs/sdk/reference/' + id + (topic ? '-' + topic : '');
const anchor = name => name.replaceAll('.', '').toLowerCase();

function references(docs, id, { version, entries, chapters, handles }, examples) {
  const { title, syntax } = languages[id];
  const guides = [...examples.values()].filter(e => e.programs.some(p => p.syntax === syntax));
  const names = new Set();
  const pages = [];
  for (const [topic, label] of [['', 'Reference'], ...Object.entries(chapters)]) {
    const page = [
      '---\ntitle: ' + title + (topic ? ' · ' + label : ' reference') +
        '\ndescription: ' + label + ' for the internal libnothing ' + version + ' build.\n---',
    ];
    pages.push(id + (topic ? '-' + topic : ''));
    if (!topic) {
      page.push(id === 'python'
        ? 'Start with `import nothing as n` and `scene = n.Scene(160, 90, fps=24)`. Import `Composition` from `nothing.edit` and `seconds` from `nothing.animation`.'
        : "Start with `import { Composition, Scene, seconds } from 'libnothing'`. Create `new Scene(160, 90, { fps: 24 })`. Use `import type` for type aliases.",
      'A heading such as `Track` names the handle you keep. Follow the producer shown with the member. The ellipsis stands for arguments. These signatures describe the installed build, including experiments.',
      '## Browse by task',
      Object.entries(chapters).map(([key, name]) => '- [' + name + '](' + referenceUrl(id, key) + ')').join('\n'),
      '## Try a revision', guides.map(e => '- ' + e.link).join('\n'),
      '## Capture and revise',
      'Use `seconds(3, 4)` for an exact three quarters of a second. A sequence takes a source head in seconds. A checked composition placement takes whole source frames.');
      if (id === 'python') {
        page.push('Migrating a call to `sequence.trim`? Use `crop` to narrow the parent interval or `replace_window` to set a new interval and source head together.');
      }
    } else {
      page.push('[' + title + ' reference](' + referenceUrl(id) + ') · Internal build `' + version + '`');
      if (topic === 'runtime') page.push("Import `resolveRuntime` and `type NativeRuntime` from `libnothing/runtime`. The authoring entry point does not load a native engine.");
    }
    const anchors = new Set();
    for (const entry of entries.filter(e => (e.topic ?? '') === topic)) {
      const { name, signature, help, source, aliases = [] } = entry;
      const all = [name, ...aliases];
      const owner = name.split('.')[0];
      if (anchors.has(anchor(name)) || !signature || !help.trim() ||
          !/^sdk\/(?:js\/runtime\.d\.ts|(?:js|python)\/src\/[\w/]+\.(?:py|ts))$/.test(source)) {
        throw new Error('Invalid SDK reference ' + id + '/' + name);
      }
      anchors.add(anchor(name));
      for (const key of all) {
        if (!/^\w+(?:\.\w+)*$/.test(key) || names.has(key)) throw new Error('Invalid or duplicate SDK reference ' + key);
        names.add(key);
      }
      const related = guides.filter(guide => guide.operations.some(op => all.includes(op)));
      const url = referenceUrl(id, topic) + '#' + anchor(name);
      for (const guide of related) {
        const matched = guide.operations.filter(item => all.includes(item));
        for (const op of matched) guide.resolved.add(op);
        const [op] = matched;
        guide.references.push('[' + title + ' `' + op + '`](' + url + ')');
      }
      page.push('## `' + name + '`');
      if (handles[owner] && name.includes('.')) page.push('Get this handle from `' + handles[owner] + '`.');
      page.push(fence(syntax, signature), explanation(help));
      if (aliases.length) page.push('Also available as ' + aliases.map(a => '`' + a + '`').join(', ') + '.');
      page.push([...related.map(g => g.link), '[Source on GitHub](https://github.com/gridaco/nothing/blob/main/' + source + ')'].join(' · '));
    }
    if (!anchors.size) throw new Error('Empty SDK reference for ' + label);
    docs.set('reference/' + pages.at(-1) + '.md', page.join('\n\n') + '\n');
  }
  if (names.size !== entries.reduce((n, entry) => n + 1 + (entry.aliases?.length ?? 0), 0)) {
    throw new Error('Unassigned reference topic in ' + id);
  }
  return pages;
}

// Keep the portable Python recipes in their tested, offline home. Split on
// existing headings so examples with shared setup remain in reading order.
function cookbook(root, docs) {
  const source = read(root, '../python/README.md');
  const starts = new Map([
    ['Choose a setup', ['start', 'Setup and tool finder']],
    ['Cut a film and a trailer', ['projects', 'Project edits and delivery']],
    ['Keep a working drawing and hand off a revision', ['timing', 'Drawings, routes and clocks']],
    ['Open a crescent moon', ['layers', 'Cameras, masks and composition']],
    ['Hold drawings through a cut', ['performance', 'Exposures and performance']],
    ['Move a group and keep the caption fixed', ['text', 'Text and measurement']],
    ['Follow a contour', ['contours', 'Paths, strokes and morphs']],
    ['Ask for source frames in any order', ['sources', 'Sources and recipes']],
  ]);
  const chapters = new Map();
  const links = new Map();
  // A source heading can carry an explicit GitHub anchor on the following line.
  const headings = /^(#{2,3} (.+))(?:\n\n<a id="([\w-]+)"><\/a>)?$/gm;
  let slug;
  for (const section of source.split(/^(?=## )/m).slice(1)) {
    const title = section.split('\n')[0].slice(3);
    const start = starts.get(title.replace(/ \(experimental\)$/, ''));
    if (start) {
      slug = start[0];
      chapters.set(slug, { title: start[1], sections: [] });
    }
    if (!slug) throw new Error('Missing first cookbook chapter');
    for (const [, , heading, alias] of section.matchAll(headings)) {
      const hash = heading.toLowerCase().replace(/[^\w -]/g, '').replaceAll(' ', '-');
      if (links.has(hash)) throw new Error('Duplicate cookbook anchor ' + hash);
      const url = '/docs/sdk/recipes/' + slug + '#' + (alias ?? hash);
      links.set(hash, url);
      if (alias && alias !== hash) {
        if (links.has(alias)) throw new Error('Duplicate cookbook anchor ' + alias);
        links.set(alias, url);
      }
    }
    chapters.get(slug).sections.push(section.trim().replace(headings,
      (match, title, _heading, alias) => alias ? title + ' [#' + alias + ']' : match));
  }
  if (chapters.size !== starts.size) throw new Error('Check chapter headings in sdk/python/README.md');
  const index = [];
  for (const [key, { title, sections }] of chapters) {
    const body = sections.join('\n\n').replace(/\]\(#([\w-]+)\)/g, (_, hash) => {
      if (!links.has(hash)) throw new Error('Unknown Python recipe anchor ' + hash);
      return '](' + links.get(hash) + ')';
    });
    const preamble = '---\ntitle: ' + title + '\ndescription: Python only. From the installed libnothing guide for Python 3.11 and later.\n---\n\n';
    docs.set('recipes/' + key + '.md', preamble + '[Python reference](/docs/sdk/reference/python) · [Set up the package](/docs/sdk/guides/first-cut#set-up-a-folder)\n\n' + body + '\n');
    index.push('- [' + title + '](/docs/sdk/recipes/' + key + ')');
  }
  docs.set('recipes/meta.json', JSON.stringify({ title: 'Python cookbook', pages: [...chapters.keys()] }));
  return index.join('\n');
}

// A guide can reuse a check by name, independently of where its files live.
// The manifest cannot point at an arbitrary script or import path.
function programsFor(root, task) {
  const folder = 'examples/' + task;
  const files = readdirSync(join(root, folder)).filter(name => name !== '.DS_Store');
  const spec = folder + '/example.json';
  const configured = files.includes('example.json');
  const options = configured ? JSON.parse(read(root, spec)) : {};
  if (!options || Array.isArray(options) || typeof options !== 'object') {
    throw new Error(spec + ': expected an object');
  }
  const { verify = task, language, asset, ...borrow } = options;
  if (typeof verify !== 'string' || !/^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$/.test(verify)) {
    throw new Error(spec + ': expected a guide name for verify');
  }
  const borrowed = Object.keys(borrow).length > 0;
  if (language !== undefined && (language !== 'python' || borrowed)) {
    throw new Error(spec + ': only standalone main.py uses "language": "python"');
  }
  // The original drawing is a declared input to the site and both SDK jobs.
  if (asset !== undefined && (asset !== 'ncf/docs/media/bird-pair/bird-hop.nothing' || borrowed)) {
    throw new Error(spec + ': unknown drawing input');
  }
  const writers = language ? [languages[language]] : Object.values(languages);
  const wanted = borrowed ? [] : writers.map(l => l.filename);
  if (configured) wanted.push('example.json');
  wanted.push('expected.json');
  if (files.length !== wanted.length || wanted.some(name => !files.includes(name))) {
    throw new Error(`${folder} requires exactly ${wanted.join(', ')}`);
  }
  if (!borrowed) {
    const programs = writers.map(({ title, syntax, filename }) => ({
      title, syntax, files: [filename], runs: [[]], source: folder,
    }));
    return { verify, programs, asset };
  }

  const { source, companions, runs } = borrow;
  const match = typeof source === 'string' && /^python\/examples\/([a-z][a-z0-9_]*\.py)$/.exec(source);
  if (Object.keys(borrow).sort().join() !== 'companions,runs,source' || !match ||
      !Array.isArray(companions) || companions.some(f => typeof f !== 'string' || !/^_[a-z0-9_]+\.py$/.test(f)) ||
      new Set(companions).size !== companions.length ||
      !Array.isArray(runs) || !runs.length || runs.some(args => !Array.isArray(args) ||
        args.some(arg => typeof arg !== 'string' || !/^(?:--)?[a-z0-9][a-z0-9_-]*$/.test(arg)))) {
    throw new Error(`${spec}: expected a python/examples/*.py entry, _*.py companions and simple argument lists`);
  }
  const programs = [{
    title: 'Python', syntax: 'python', files: [match[1], ...companions], runs,
    source: '../python/examples',
  }];
  return { verify, programs };
}

function observationTable(root, folder) {
  const path = folder + '/expected.json';
  const rows = JSON.parse(read(root, path));
  const columns = Object.keys(rows?.[0] ?? {});
  const cell = value => {
    if (!['string', 'number'].includes(typeof value) || /[|\r\n]/.test(value)) {
      throw new Error(`${path}: expected a single line of text or a number per cell`);
    }
    return String(value);
  };
  if (!Array.isArray(rows) || !columns.length || rows.some(row =>
    !row || Array.isArray(row) || typeof row !== 'object' ||
    Object.keys(row).length !== columns.length || columns.some(c => !Object.hasOwn(row, c)))) {
    throw new Error(path + ': expected observations with matching columns');
  }
  const line = values => '| ' + values.map(cell).join(' | ') + ' |';
  return [
    line(columns),
    line(columns.map(c => rows.every(row => typeof row[c] === 'number') ? '---:' : '---')),
    ...rows.map(row => line(columns.map(c => row[c]))),
  ].join('\n');
}

export function manual(root, api = JSON.parse(read(root, 'generated/api.json'))) {
  const docs = new Map();
  const downloads = new Map();
  const examples = new Map();

  const guides = readdirSync(join(root, 'guides')).filter(name => /^[a-z0-9-]+\.md$/.test(name)).sort();
  const first = guides.indexOf('first-cut.md');
  if (first > 0) guides.unshift(...guides.splice(first, 1));
  const links = [];
  for (const name of guides) {
    const task = name.slice(0, -3);
    const path = 'guides/' + name;
    const folder = 'examples/' + task;
    const guide = read(root, path);
    const title = /^---\ntitle: ([^\n]+)\n/.exec(guide)?.[1];
    const includes = [...guide.matchAll(/^\[[^\]\n]+\]\(\.\.\/examples\/([a-z0-9-]+)\/\)$/gm)];
    if (!title || includes.length !== 1 || includes[0][1] !== task) {
      throw new Error(`${path}: start with a title and include [Run the example](../${folder}/) on its own line`);
    }
    const { verify, programs, asset } = programsFor(root, task);
    const table = observationTable(root, folder);
    const blocks = [];
    const files = [];
    for (const { syntax, source, files: names } of programs) {
      for (const filename of names) {
        const body = read(root, source + '/' + filename);
        downloads.set(folder + '/' + filename, body);
        blocks.push(fence(`${syntax} title="${filename}"`, body));
        files.push(filename);
      }
    }

    const archive = files.length > programs.length ? task + '.zip' : undefined;
    const scope = programs.map(p => p.title).join(' and ') + (programs.length === 1 ? ' only' : '');
    const link = `[${title}](/docs/sdk/guides/${task})`;
    links.push(`- ${link} · ${scope}`);
    const inputs = [];
    if (asset) {
      const name = asset.split('/').at(-1);
      downloads.set(folder + '/' + name, read(root, '../../' + asset));
      inputs.push(name);
    }
    const names = archive ? [archive, ...files] : [...files, ...inputs];
    const download = 'Download ' + names.map(f => `[${f}](/sdk/${folder}/${f})`).join(' · ');
    const body = archive ? [download, table, ...blocks] : [...blocks, download, table];
    const text = guide.replace(/\]\(([a-z0-9-]+\.md)(#[\w-]+)?\)/g, (_, file, hash = '') => {
      if (!guides.includes(file)) throw new Error(`${path}: unknown guide ${file}`);
      return `](/docs/sdk/guides/${file.slice(0, -3)}${hash})`;
    }).replace(includes[0][0], () => body.join('\n\n'));
    if (text.includes('../examples/')) throw new Error('Unresolved example link in ' + path);
    docs.set(path, text);
    const operations = guide.split('\n---\n', 1)[0].match(/^calls: (.+)$/m)?.[1].split(/,\s*/) ?? [];
    examples.set(task, { folder, programs, inputs, verify, table, archive, link,
      operations, resolved: new Set(), references: [] });
  }
  for (const task of readdirSync(join(root, 'examples'))) {
    if (task !== '.DS_Store' && !examples.has(task)) throw new Error('Missing guide for SDK example ' + task);
  }
  const refs = [], chapters = [];
  for (const [id, { title }] of Object.entries(languages)) {
    chapters.push(...references(docs, id, api[id], examples));
    refs.push(`- [${title}](/docs/sdk/reference/${id}) · ${api[id].version}`);
    for (const [key, name] of Object.entries(api[id].chapters)) {
      refs.push(`  - [${name}](${referenceUrl(id, key)})`);
    }
  }
  for (const [task, { operations, resolved, references }] of examples) {
    const path = 'guides/' + task + '.md';
    const missing = operations.filter(op => !resolved.has(op));
    if (missing.length) throw new Error(path + ': unknown calls ' + missing.join(', '));
    if (references.length) docs.set(path, docs.get(path) + '\n## Related calls\n\n' +
      references.map(link => '- ' + link).join('\n') + '\n');
  }
  const index = read(root, 'index.md')
    .replaceAll('](guides/first-cut.md)', '](/docs/sdk/guides/first-cut)')
    .replaceAll('](../../ncf/spec/README.md)', '](/docs/format/spec)')
    .replaceAll('](../../runtime/README.md)', '](/docs/film)')
    .replace(/^\[[^\]\n]+\]\(guides\/\)$/m, () => links.join('\n'));
  docs.set('index.md', index + '\n## Reference for this build\n\n' + refs.join('\n') +
    '\n\n## Python cookbook\n\n' + cookbook(root, docs) + '\n');
  docs.set('meta.json', JSON.stringify({ title: 'SDK', pages: ['guides', 'reference', 'recipes'] }));
  docs.set('guides/meta.json', JSON.stringify({ title: 'Guides', pages: [...examples.keys()] }));
  docs.set('reference/meta.json', JSON.stringify({ pages: chapters }));
  return { docs, downloads, examples };
}

// Keep the checkout quick start readable on GitHub, including the existing setup and anchors.
export function quickStart(readme, { downloads, examples }) {
  const blocks = new Map([
    ...Object.values(languages).map(({ syntax, filename }) =>
      [syntax, fence(syntax, downloads.get('examples/first-cut/' + filename))]),
    ['results', examples.get('first-cut').table],
  ]);
  for (const [id, body] of blocks) {
    const open = `<!-- first-cut ${id} -->`;
    const close = `<!-- /first-cut ${id} -->`;
    const [before, rest, duplicate] = readme.split(open);
    if (!rest || duplicate !== undefined || rest.split(close).length !== 2) {
      throw new Error(`Expected one ${id} block in sdk/README.md`);
    }
    readme = before + open + '\n\n' + body + '\n\n' + close + rest.split(close)[1];
  }
  return readme;
}
