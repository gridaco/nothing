import { execFileSync } from 'node:child_process';
import {
  constants, copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync,
} from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { dirname, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';
import selectorManifest from '../../../sdk/js/package.json' with { type: 'json' };
import { execNpm } from './npm.mjs';
import { sdk as sdkName, selector as selectorName, selectorDependencies } from './targets.mjs';

const { values: { version, output } } = parseArgs({
  options: { version: { type: 'string' }, output: { type: 'string' } },
});
if (!version || !output) throw new Error('Usage: node package-js.mjs --version VERSION --output DIR');

const n4 = fileURLToPath(new URL('../../', import.meta.url));
const { homepage, repository, keywords } = readJson(join(import.meta.dirname, 'npm-metadata.json'));
const workspacePath = join(n4, 'package.json');
const workspace = readJson(workspacePath);

function readJson(path) {
  return JSON.parse(readFileSync(path, 'utf8'));
}

function readText(path) {
  return readFileSync(path, 'utf8').replaceAll('\r\n', '\n');
}

function writeManifest(directory, manifest) {
  writeFileSync(join(directory, 'LICENSE'), readText(join(n4, 'LICENSE')));
  writeFileSync(join(directory, 'package.json'), JSON.stringify(manifest, null, 2) + '\n');
}

function stageSdk(directory, staging) {
  const sdk = join(n4, 'web', 'editor-kit');
  const input = join(sdk, 'src');
  const dist = join(directory, 'dist');
  const sourceManifest = readJson(join(sdk, 'package.json'));
  const require = createRequire(workspacePath);
  const compiler = require.resolve('typescript/package.json');
  const tsc = readJson(compiler);
  if (tsc.version !== workspace.devDependencies.typescript) {
    throw new Error('Install the pinned N4 TypeScript compiler before packaging');
  }

  const tsconfig = join(staging, 'tsconfig.json');
  const compilerPath = file => file.split(sep).join('/');
  // The temp directory and sources can be on different Windows drives.
  const files = readdirSync(input, { recursive: true, withFileTypes: true })
    .filter(entry => entry.isFile() && entry.name.endsWith('.ts'))
    .map(entry => compilerPath(join(entry.parentPath, entry.name))).sort();
  writeFileSync(tsconfig, JSON.stringify({
    extends: compilerPath(join(n4, 'tsconfig.json')),
    compilerOptions: {
      rootDir: compilerPath(input),
      outDir: compilerPath(dist),
      noEmit: false,
      newLine: 'lf',
      declaration: true,
      rewriteRelativeImportExtensions: true,
      typeRoots: [compilerPath(join(n4, 'node_modules', '@types'))],
    },
    include: [],
    files,
  }));
  execFileSync(process.execPath, [resolve(dirname(compiler), tsc.bin.tsc), '--project', tsconfig], { stdio: 'inherit' });

  // TypeScript can retain CRLF in multiline source text even with newLine set to LF.
  for (const entry of readdirSync(dist, { recursive: true, withFileTypes: true })) {
    if (!entry.isFile()) continue;
    const file = join(entry.parentPath, entry.name);
    writeFileSync(file, readText(file));
  }

  const exports = {};
  for (const [key, target] of Object.entries(sourceManifest.exports)) {
    if (typeof target !== 'string' || !target.startsWith('./src/')) {
      throw new Error('Unsupported SDK source export ' + key);
    }
    const file = relative(input, resolve(sdk, target));
    if (file.startsWith('..' + sep)) throw new Error('SDK export escapes src ' + key);
    const published = './dist/' + file.split(sep).join('/');
    if (file.endsWith('.css')) {
      const destination = join(dist, file);
      mkdirSync(dirname(destination), { recursive: true });
      writeFileSync(destination, readText(join(input, file)));
      writeFileSync(destination + '.d.ts', 'export {};\n');
      exports[key] = { types: published + '.d.ts', default: published };
    } else if (file.endsWith('.ts')) {
      const module = published.slice(0, -3);
      exports[key] = { types: module + '.d.ts', default: module + '.js' };
    } else {
      throw new Error('Unsupported SDK source export ' + key);
    }
  }

  const readme = readText(join(sdk, 'README.md'))
    .replace('`@n4/host-kit` is a source package in the pnpm workspace.', '`@nothing-sdk/n4-editor` is the N4 editor SDK.')
    .replaceAll('@n4/host-kit', sdkName)
    .replace(/\]\(([^\s):]+)\)/g, (link, href) => {
      if (href.startsWith('#')) return link;
      const [file, anchor] = href.split('#');
      const target = relative(resolve(n4, '..'), resolve(sdk, file)).split(sep).join('/');
      return '](' + repository + '/blob/main/' + target + (anchor ? '#' + anchor : '') + ')';
    });
  writeFileSync(join(directory, 'README.md'), readme);
  writeManifest(directory, {
    name: sdkName,
    version,
    description: sourceManifest.description,
    homepage,
    bugs: { url: repository + '/issues' },
    license: 'Apache-2.0',
    type: 'module',
    repository: { type: 'git', url: 'git+' + repository + '.git', directory: 'n4/web/editor-kit' },
    engines: workspace.engines,
    publishConfig: { access: 'public', tag: 'latest' },
    keywords: keywords.editor,
    files: ['dist'],
    exports,
    peerDependencies: sourceManifest.peerDependencies,
    peerDependenciesMeta: sourceManifest.peerDependenciesMeta,
  });
  return Object.values(exports).flatMap(Object.values);
}

function stageSelector(directory) {
  const source = join(n4, '..', 'sdk', 'js');
  const files = ['./index.js', './index.d.ts', './native-targets.js'];
  mkdirSync(directory);
  for (const file of [...files, './README.md']) {
    writeFileSync(join(directory, file), readText(join(source, file)));
  }
  writeManifest(directory, {
    ...selectorManifest,
    version,
    optionalDependencies: selectorDependencies(version),
  });
  return files;
}

function pack(staging, directory, name, entryPoints) {
  const [packed] = JSON.parse(execNpm([
    'pack', directory, '--json', '--ignore-scripts', '--logs-max=0',
    '--cache', join(staging, 'npm-cache'), '--pack-destination', staging,
  ], { encoding: 'utf8' }));
  if (packed.name !== name || packed.version !== version) throw new Error('Unexpected npm tarball identity');
  const files = new Set(packed.files.map(({ path }) => path));
  for (const file of [...entryPoints.map(entry => entry.slice(2)), 'package.json', 'README.md', 'LICENSE']) {
    if (!files.has(file)) throw new Error('Required file omitted from ' + name + ': ' + file);
  }
  return packed;
}

const staging = mkdtempSync(join(tmpdir(), 'n4-js-packages-'));
try {
  const sdk = join(staging, 'sdk');
  const selector = join(staging, 'selector');
  const packages = [
    pack(staging, sdk, sdkName, stageSdk(sdk, staging)),
    pack(staging, selector, selectorName, stageSelector(selector)),
  ];
  mkdirSync(output, { recursive: true });
  for (const { name, filename, integrity, size } of packages) {
    const file = resolve(output, filename);
    copyFileSync(join(staging, filename), file, constants.COPYFILE_EXCL);
    console.log(JSON.stringify({ name, version, file, integrity, size }));
  }
} finally {
  rmSync(staging, { recursive: true, force: true });
}
