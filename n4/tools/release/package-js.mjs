import { execFileSync } from 'node:child_process';
import {
  constants, copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync,
} from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { dirname, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';
import { execNpm } from './npm.mjs';
import { executableName, sdk as sdkName, selector as selectorName, selectorDependencies, targets } from './targets.mjs';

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

function writeManifest(directory, name, description, repositoryDirectory, fields) {
  const manifest = {
    name,
    version,
    description,
    homepage,
    bugs: { url: repository + '/issues' },
    license: 'Apache-2.0',
    type: 'module',
    repository: { type: 'git', url: 'git+' + repository + '.git', directory: repositoryDirectory },
    engines: workspace.engines,
    publishConfig: { access: 'public', tag: 'latest' },
    ...fields,
  };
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
  writeManifest(directory, sdkName, sourceManifest.description, 'n4/web/editor-kit', {
    keywords: keywords.editor,
    files: ['dist'],
    exports,
    peerDependencies: sourceManifest.peerDependencies,
    peerDependenciesMeta: sourceManifest.peerDependenciesMeta,
  });
  return Object.values(exports).flatMap(Object.values);
}

function stageSelector(directory) {
  mkdirSync(directory);
  const nativePackages = Object.fromEntries(Object.values(targets).map(({ os, cpu, name }) => [
    os + '-' + cpu, { name, executable: executableName('n4-host', os) },
  ]));
  writeFileSync(join(directory, 'index.js'), `import { accessSync, constants } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';

const require = createRequire(import.meta.url);
const { optionalDependencies } = require('./package.json');
const nativePackages = ${JSON.stringify(nativePackages)};

export function resolveRuntime() {
  const platform = process.platform + '-' + process.arch;
  const target = nativePackages[platform];
  if (!target || (process.platform === 'linux' && !process.report.getReport().header.glibcVersionRuntime)) {
    throw new Error('This N4 preview supports Apple Silicon macOS, Linux x64 with glibc, and Windows x64.');
  }

  const nativePackage = target.name;
  let manifestPath;
  try {
    manifestPath = require.resolve(nativePackage + '/package.json');
  } catch (error) {
    if (error.code !== 'MODULE_NOT_FOUND') throw error;
    throw new Error('The N4 runtime is missing. Install @nothing-sdk/n4 with optional dependencies.', { cause: error });
  }

  const { name, version } = require(manifestPath);
  if (name !== nativePackage || version !== optionalDependencies[nativePackage]) {
    throw new Error('The installed N4 runtime does not match the selector version.');
  }

  const directory = join(dirname(manifestPath), 'native');
  accessSync(join(directory, 'n4-runtime.json'), constants.R_OK);
  const executable = join(directory, target.executable);
  accessSync(executable, constants.X_OK);
  return { directory, executable, version };
}
`);
  writeFileSync(join(directory, 'index.d.ts'), `export interface NativeRuntime {
  /** Directory containing the worker, N4 CLI, media tools, and runtime metadata. */
  readonly directory: string;
  readonly executable: string;
  readonly version: string;
}

export function resolveRuntime(): NativeRuntime;
`);
  writeFileSync(join(directory, 'README.md'), `# N4 runtime selector

This package selects the N4 editor runtime for Apple Silicon macOS, Linux
x64 with glibc, and Windows x64. Install it with the matching N4 editor SDK.
The selector pins each optional native package to the same version.

The Windows runtime requires Direct3D 12 and the Microsoft Visual C++ v14 x64
Redistributable on a supported x64 edition of Windows 10 or 11.

Import \`resolveRuntime\` from \`@nothing-sdk/n4\`. Pass the returned absolute
\`executable\` path to the editor SDK's Main binding. The selector throws if the
platform or runtime is unavailable.

The same runtime directory contains the \`n4\` CLI (\`n4.exe\` on Windows).

[N4 source and host contract](${repository}/tree/main/n4)

[Runtime redistribution and corresponding source](${repository}/blob/main/n4/docs/runtime-redistribution.md)
`);
  writeManifest(directory, selectorName, 'Selects the platform-specific N4 runtime package with the native editor sidecar, CLI, and media tools.', 'n4', {
    keywords: keywords.selector,
    exports: { '.': { types: './index.d.ts', default: './index.js' }, './package.json': './package.json' },
    files: ['index.js', 'index.d.ts'],
    optionalDependencies: selectorDependencies(version),
  });
  return ['./index.js', './index.d.ts'];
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
