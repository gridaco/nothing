// Read the installed package with the pinned TS 7 compiler. A development
// survey can inspect an older package without requiring today's methods.
import { readFileSync, realpathSync } from 'node:fs';
import { surface } from './js-surface.mjs';
import { createRequire } from 'node:module';
import { join, normalize } from 'node:path';

const require = createRequire(new URL('../../js/package.json', import.meta.url));
const ts = require('typescript/unstable/sync');
const { API } = ts;
const cwd = realpathSync(process.argv[2]);
const root = join(cwd, 'node_modules/libnothing');
const pkg = JSON.parse(readFileSync(join(root, 'package.json'), 'utf8'));
const entries = Object.entries(pkg.exports)
  .filter(([path]) => path !== './package.json')
  .map(([path, target]) => {
    const js = target?.import ?? target?.default;
    const file = p => typeof p === 'string' && p.startsWith('./') && !p.includes('..');
    if (!file(target?.types) || (js !== undefined && !file(js)) || path.includes('*')) {
      throw new Error(`Review the typed export map entry ${path}`);
    }
    return { name: pkg.name + path.slice(1), types: join(root, target.types), js };
  });
const config = join(cwd, 'tsconfig.json');
const api = new API({
  cwd,
  fs: {
    readFile(path) {
      if (normalize(path) === config) return JSON.stringify({
        files: entries.map(entry => entry.types),
        compilerOptions: {
          module: 'nodenext', target: 'es2022', types: [], strict: true, exactOptionalPropertyTypes: true,
        },
      });
    },
  },
});

// Keep the introductory signatures on the language landing page. The
// independent surface survey supplies the rest of the reference.
const edits = ['slip', 'replaceWindow', 'sourceTime'];
const reviewed = [
  ['Scene', ['freeze']], ['Track', ['setKey']], ['Drawing', ['ncf']],
  ['Sequence', edits, 'Scene', 'sequence'], ['Placement', edits, 'Composition', 'place'],
];

try {
  const { checker, program } = api.updateSnapshot({ openProjects: [config] }).getProject(config);
  const diagnostics = [...program.getSyntacticDiagnostics(), ...program.getSemanticDiagnostics()];
  if (diagnostics.length) throw new Error(`Invalid declarations: ${JSON.stringify(diagnostics)}`);
  for (const entry of entries) {
    const file = program.getSourceFile(entry.types);
    entry.module = file && checker.getSymbolAtLocation(file);
    if (!entry.module) throw new Error(`${entry.name}: missing declarations at ${entry.types}`);
  }
  const main = entries.find(entry => entry.name === pkg.name)?.module;
  const references = new Map();
  for (const [handle, methods, owner, method] of reviewed) {
    const named = main && checker.getMemberInModuleExports(main, handle);
    const route = owner && !named ? `${owner}.${method}()` : handle;
    for (const edit of methods) references.set(`${pkg.name}.${route}.${edit}`, `${handle}.${edit}`);
  }
  const rows = await surface(checker, ts, root, entries, references);
  if (process.argv[3] === '--surface') {
    console.log(JSON.stringify(rows));
  } else {
    // Reuse instantiated signatures, including factory types hidden by the package.
    const inventory = new Map(rows.map(row => [row.id, row]));
    const highlights = [...references].map(([id, name]) => {
      const row = inventory.get(id);
      if (!row?.help || row.kind !== 'method') throw new Error('Expected a documented method: ' + id);
      const receiver = name.split('.')[0].toLowerCase();
      return { name, signature: receiver + '.' + row.signature, help: row.help, source: row.source };
    });
    console.log(JSON.stringify({ version: pkg.version, entries: highlights }));
  }
} finally {
  api.close();
}
