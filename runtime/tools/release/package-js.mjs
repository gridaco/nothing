import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import {
  chmodSync, constants, copyFileSync, cpSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync,
  rmSync, writeFileSync,
} from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { basename, dirname, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';
import selectorManifest from '../../../sdk/js/package.json' with { type: 'json' };
import { releaseChannel } from './channels.mjs';
import { execNpm } from './npm.mjs';
import { getPackageSet, selector as selectorName, selectorDependencies } from './targets.mjs';

const { values: { version, output, 'package-set': requestedPackageSet } } = parseArgs({
  options: { version: { type: 'string' }, output: { type: 'string' }, 'package-set': { type: 'string' } },
});
if (!version || !output) {
  throw new Error('Usage: node package-js.mjs --version VERSION --output DIR [--package-set legacy|branded]');
}
const { name: packageSet, editor: sdkName } = getPackageSet(requestedPackageSet);

// A checkout-only rehearsal can still pack the private development version.
const publication = version === selectorManifest.version && selectorManifest.private
  ? { private: true }
  : { publishConfig: { access: 'public', tag: releaseChannel(version) } };

const runtimeRoot = fileURLToPath(new URL('../../', import.meta.url));
const { homepage, repository, keywords } = readJson(join(import.meta.dirname, 'npm-metadata.json'));
const workspacePath = join(runtimeRoot, 'package.json');
const workspace = readJson(workspacePath);

function readJson(path) {
  return JSON.parse(readFileSync(path, 'utf8'));
}

function readText(path) {
  return readFileSync(path, 'utf8').replaceAll('\r\n', '\n');
}

function writeManifest(directory, manifest) {
  writeFileSync(join(directory, 'LICENSE'), readText(join(runtimeRoot, 'LICENSE')));
  writeFileSync(join(directory, 'package.json'), JSON.stringify(manifest, null, 2) + '\n');
}

function compile(root, project, dist) {
  const require = createRequire(join(root, 'package.json'));
  const compiler = require.resolve('typescript/package.json');
  const tsc = readJson(compiler);
  if (tsc.version !== require('./package.json').devDependencies.typescript) {
    throw new Error('Install the pinned TypeScript compiler in ' + root + ' before packaging');
  }
  execFileSync(process.execPath, [
    resolve(dirname(compiler), tsc.bin.tsc), '--project', project, '--outDir', dist, '--newLine', 'lf',
  ], { stdio: 'inherit' });
  // TypeScript can retain CRLF in multiline source text even with newLine set to LF.
  for (const entry of readdirSync(dist, { recursive: true, withFileTypes: true })) {
    if (!entry.isFile()) continue;
    const file = join(entry.parentPath, entry.name);
    writeFileSync(file, readText(file));
  }
}

function stageSdk(directory, staging) {
  const sdk = join(runtimeRoot, 'web', 'editor-kit');
  const input = join(sdk, 'src');
  const dist = join(directory, 'dist');
  const sourceManifest = readJson(join(sdk, 'package.json'));
  const tsconfig = join(staging, 'tsconfig.json');
  const compilerPath = file => file.split(sep).join('/');
  // The temp directory and sources can be on different Windows drives.
  const files = readdirSync(input, { recursive: true, withFileTypes: true })
    .filter(entry => entry.isFile() && entry.name.endsWith('.ts'))
    .map(entry => compilerPath(join(entry.parentPath, entry.name))).sort();
  writeFileSync(tsconfig, JSON.stringify({
    extends: compilerPath(join(runtimeRoot, 'tsconfig.json')),
    compilerOptions: {
      rootDir: compilerPath(input),
      noEmit: false,
      declaration: true,
      rewriteRelativeImportExtensions: true,
      typeRoots: [compilerPath(join(runtimeRoot, 'node_modules', '@types'))],
    },
    include: [],
    files,
  }));
  compile(runtimeRoot, tsconfig, dist);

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
    .replace('`' + sourceManifest.name + '` is a source package in the pnpm workspace.',
      '`' + sdkName + '` is the Nothing editor SDK.')
    .replaceAll(sourceManifest.name, sdkName)
    .replace(/\]\(([^\s):]+)\)/g, (link, href) => {
      if (href.startsWith('#')) return link;
      const [file, anchor] = href.split('#');
      const target = relative(resolve(runtimeRoot, '..'), resolve(sdk, file)).split(sep).join('/');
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
    repository: { type: 'git', url: 'git+' + repository + '.git', directory: 'runtime/web/editor-kit' },
    engines: workspace.engines,
    ...publication,
    keywords: keywords.editor,
    files: ['dist'],
    exports,
    peerDependencies: sourceManifest.peerDependencies,
    peerDependenciesMeta: sourceManifest.peerDependenciesMeta,
  });
  return Object.values(exports).flatMap(Object.values);
}

function stageSelector(directory) {
  const source = join(runtimeRoot, '..', 'sdk', 'js');
  const { private: internal, scripts, devDependencies, ...manifest } = selectorManifest;
  compile(source, join(source, 'tsconfig.json'), join(directory, 'dist'));
  for (const file of [...manifest.files, 'README.md']) {
    if (file === 'dist') continue;
    writeFileSync(join(directory, file), readText(join(source, file)));
  }

  // The native consumer installs these tarballs offline with an empty npm cache.
  // Retain the packages' own notices and metadata, including transitive dependencies.
  const { packages } = readJson(join(source, 'package-lock.json'));
  // The npm archive omits LICENSE. Preserve the entire upstream file from
  // the gitHead recorded at https://registry.npmjs.org/saxes/6.0.0.
  const saxes = packages['node_modules/saxes'];
  if (saxes?.version !== '6.0.0' || saxes.license !== 'ISC')
    throw new Error('Review the bundled saxes notice against the new locked release');
  const notice = readText(join(import.meta.dirname, 'saxes-6.0.0.LICENSE'));
  if (createHash('sha256').update(notice).digest('hex') !== '0fac2374380621b22e6b50451057721a9c52935b02d16d106a9f04897f061d0e')
    throw new Error('The saxes 6.0.0 notice differs from its upstream LICENSE');
  for (const [path, entry] of Object.entries(packages)) {
    if (!path || entry.dev) continue;
    const dependency = join(source, path);
    if (readJson(join(dependency, 'package.json')).version !== entry.version)
      throw new Error('Run npm ci in sdk/js before packaging ' + path);
    cpSync(dependency, join(directory, path), {
      recursive: true, filter: file => basename(file) !== 'node_modules',
    });
  }
  const license = join(directory, 'node_modules/saxes/LICENSE');
  writeFileSync(license, notice, { flag: 'wx' });
  writeFileSync(license + '.source',
    'https://github.com/lddubeau/saxes/blob/211fa0ebec9b628affc09219199639887174bfc3/LICENSE\n', { flag: 'wx' });
  writeManifest(directory, {
    ...manifest,
    ...publication,
    version,
    bundleDependencies: Object.keys(manifest.dependencies),
    optionalDependencies: selectorDependencies(version, packageSet),
  });
  return [
    ...Object.values(manifest.exports).flatMap(target => typeof target === 'string' ? [target] : Object.values(target)),
    './native-targets.js', './package-sets.json', './node_modules/saxes/README.md', './node_modules/saxes/package.json',
    './node_modules/saxes/LICENSE', './node_modules/saxes/LICENSE.source',
    './node_modules/xmlchars/LICENSE', './node_modules/xmlchars/package.json',
  ];
}

function pack(staging, directory, name, entryPoints) {
  // npm includes permissions in the archive. These two packages contain no executables.
  for (const entry of readdirSync(directory, { recursive: true, withFileTypes: true })) {
    if (entry.isFile()) chmodSync(join(entry.parentPath, entry.name), 0o644);
  }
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

// npm can skip bundled dependencies through symlinked temp roots such as macOS /var.
const staging = mkdtempSync(join(realpathSync(tmpdir()), 'nothing-js-packages-'));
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
