import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { constants, copyFileSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { setTimeout } from 'node:timers/promises';
import { isDeepStrictEqual, parseArgs } from 'node:util';
import { confirmed, preflight, preflightBootstrap, releaseChannel } from './channels.mjs';
import { checkReceiptPackageSet, checkReceipts } from './receipts.mjs';
import { execNpm } from './npm.mjs';
import { getPackageSet, hostTarget, selector, selectorDependencies, tarballName } from './targets.mjs';

const runtimeRoot = resolve(import.meta.dirname, '../..');
const registry = 'https://registry.npmjs.org';
const manifestName = 'release-manifest.json';
const registryVisibilityTimeout = 30 * 60_000;

const { positionals: [command, ...candidates], values } = parseArgs({
  allowPositionals: true,
  options: {
    version: { type: 'string' },
    output: { type: 'string' },
    'build-dir': { type: 'string' },
    'package-set': { type: 'string' },
    bootstrap: { type: 'boolean' },
  },
});
const { version, bootstrap } = values;
const { name: packageSet, editor, targets } = getPackageSet(values['package-set']);
const nativeTargets = Object.values(targets);
const names = [...nativeTargets.map(({ name }) => name), selector, editor];
if (!['build', 'qualify', 'assemble', 'check-bootstrap', 'publish'].includes(command) || !version ||
    (command !== 'qualify' && !values.output) ||
    candidates.length !== (command === 'assemble' ? nativeTargets.length : 0))
  throw new Error('Usage: node release.mjs <build|qualify|assemble|check-bootstrap|publish> --version VERSION [--package-set legacy|branded] [--bootstrap] [--output DIRECTORY] [--build-dir DIRECTORY] [CANDIDATE_DIR ...]');
const channel = releaseChannel(version);
if (bootstrap && (command !== 'publish' || packageSet !== 'branded' || channel !== 'latest'))
  throw new Error('--bootstrap requires branded publication of a stable version');
if (command === 'check-bootstrap' && (packageSet !== 'branded' || channel !== 'latest'))
  throw new Error('check-bootstrap requires --package-set branded and a stable version');
const output = values.output && resolve(values.output);

function run(file, args) {
  execFileSync(file, args, { cwd: runtimeRoot, stdio: 'inherit' });
}

function runNpm(args) {
  execNpm(args, { cwd: runtimeRoot, stdio: 'inherit' });
}

function read(file, args) {
  return execFileSync(file, args, { cwd: runtimeRoot, encoding: 'utf8' }).trim();
}

function checksum(bytes, algorithm, encoding) {
  return createHash(algorithm).update(bytes).digest(encoding);
}

function describePackages(directory, packages) {
  const expected = packages.map(name => tarballName(name, version)).sort();
  const found = readdirSync(directory).filter(file => file.endsWith('.tgz')).sort();
  if (!isDeepStrictEqual(found, expected))
    throw new Error(directory + ' must contain exactly these npm tarballs: ' + expected.join(', '));
  return packages.map(name => {
    const filename = tarballName(name, version);
    const path = join(directory, filename);
    const pkg = JSON.parse(read('tar', ['-xOzf', path, 'package/package.json']));
    if (pkg.name !== name || pkg.version !== version)
      throw new Error(filename + ' has a mismatched package name or version');
    if (typeof pkg.description !== 'string' || !pkg.description.trim())
      throw new Error(filename + ' must include a package description');
    if (pkg.private || pkg.publishConfig?.access !== 'public' || pkg.publishConfig?.tag !== channel)
      throw new Error(filename + ' must publish publicly under the ' + channel + ' tag');
    if (name === selector && !isDeepStrictEqual(pkg.optionalDependencies, selectorDependencies(version, packageSet)))
      throw new Error('Nothing selector must pin every native payload to the same version');
    const native = nativeTargets.find(target => target.name === name);
    if (native && (!isDeepStrictEqual(pkg.os, [native.os]) || !isDeepStrictEqual(pkg.cpu, [native.cpu]) ||
        !isDeepStrictEqual(pkg.libc, native.libc ? [native.libc] : undefined)))
      throw new Error(filename + ' has incorrect OS, CPU or libc constraints');
    const bytes = readFileSync(path);
    return {
      name, filename,
      sha256: checksum(bytes, 'sha256', 'hex'),
      integrity: 'sha512-' + checksum(bytes, 'sha512', 'base64'),
    };
  });
}

async function registryState(name) {
  const accept = name === selector && packageSet === 'branded' ? 'application/json' : 'application/vnd.npm.install-v1+json';
  const response = await fetch(registry + '/' + encodeURIComponent(name), {
    cache: 'no-store', signal: AbortSignal.timeout(15_000),
    headers: { Accept: accept },
  });
  if (response.status === 404) return { exists: false, tags: {}, versions: [] };
  if (!response.ok) throw new Error('npm lookup for ' + name + ' failed with HTTP ' + response.status);
  const metadata = await response.json();
  if (metadata.name !== name || !metadata.versions || !metadata['dist-tags'])
    throw new Error('Unexpected npm registry response for ' + name);
  const entry = metadata.versions[version];
  if (entry && !entry.dist?.integrity) throw new Error('Missing registry integrity for ' + name + '@' + version);
  const tags = metadata['dist-tags'];
  return {
    exists: true, integrity: entry?.dist.integrity, tags, versions: Object.keys(metadata.versions),
    latestDependencies: metadata.versions[tags.latest]?.optionalDependencies,
  };
}

async function registryStates() {
  return new Map(await Promise.all(names.map(async name => [name, await registryState(name)])));
}

function verifiedAssembly(commit) {
  const manifest = JSON.parse(readFileSync(join(output, manifestName), 'utf8'));
  checkReceiptPackageSet(manifest, packageSet);
  const artifacts = describePackages(output, names);
  if (manifest.version !== version || manifest.channel !== channel || manifest.commit !== commit || manifest.dirty !== false ||
      !isDeepStrictEqual(manifest.targets, Object.keys(targets)) || !isDeepStrictEqual(manifest.artifacts, artifacts))
    throw new Error('The tarballs must match a verified build of this exact clean revision');
  return artifacts;
}

const commit = read('git', ['rev-parse', 'HEAD']);
const dirty = read('git', ['status', '--porcelain']) !== '';
if (command !== 'build' && dirty) throw new Error('Use a clean checkout to verify a release set');
const candidate = { version, channel, commit, packageSet };
if (command === 'build') {
  const buildDir = resolve(values['build-dir'] ?? output + '-build');
  const target = hostTarget();
  const native = targets[target];
  if (!native) throw new Error('Unsupported Nothing package build target: ' + target);
  mkdirSync(output);
  for (const script of ['typecheck', 'test', 'bundle']) {
    if (process.platform === 'win32') runNpm(['run', script]);
    else run('pnpm', ['run', script]);
  }
  const packageArgs = ['--version', version, '--package-set', packageSet];
  run(process.execPath, [join(import.meta.dirname, 'package-js.mjs'), ...packageArgs, '--output', output]);
  run(process.platform === 'win32' ? 'python' : 'python3', ['-B', join(import.meta.dirname, 'package-native.py'),
    ...packageArgs, '--output', output, '--build-dir', buildDir]);
  const artifacts = describePackages(output, [native.name, selector, editor]);
  run(process.execPath, [join(import.meta.dirname, 'verify.mjs'), ...packageArgs, '--artifacts', output]);
  if (commit !== read('git', ['rev-parse', 'HEAD']) || (!dirty && read('git', ['status', '--porcelain']) !== ''))
    throw new Error('Checkout changed during release preparation');
  writeFileSync(join(output, manifestName), JSON.stringify({
    ...candidate, dirty, target, verifiedAt: new Date().toISOString(), artifacts,
  }, null, 2) + '\n', { flag: 'wx' });
  console.log('Verified Nothing ' + packageSet + ' ' + target + ' artifacts in ' + output);
} else if (command === 'qualify') {
  const manifests = Object.values(JSON.parse(process.env.N4_RECEIPTS)).map(value => JSON.parse(value));
  checkReceipts(manifests, candidate);
  console.log('Verified matching ' + packageSet + ' candidate receipts for ' + version + ' at ' + commit);
  for (const { target, artifacts } of manifests)
    console.log(target, ...artifacts.map(({ filename, sha256 }) => filename + '=' + sha256));
} else if (command === 'assemble') {
  const manifests = candidates.map(path => JSON.parse(readFileSync(join(path, manifestName), 'utf8')));
  checkReceipts(manifests, candidate);
  const files = new Map();
  for (const [index, { target, artifacts }] of manifests.entries()) {
    const path = resolve(candidates[index]);
    if (!isDeepStrictEqual(artifacts, describePackages(path, [targets[target].name, selector, editor])))
      throw new Error('Tarballs differ from the verified candidate: ' + target);
    for (const artifact of artifacts) files.set(artifact.name, { path, artifact });
  }
  mkdirSync(output);
  for (const name of names) {
    const { path, artifact } = files.get(name);
    copyFileSync(join(path, artifact.filename), join(output, artifact.filename), constants.COPYFILE_EXCL);
  }
  writeFileSync(join(output, manifestName), JSON.stringify({
    ...candidate, dirty: false, targets: Object.keys(targets), verifiedAt: new Date().toISOString(),
    artifacts: describePackages(output, names),
  }, null, 2) + '\n', { flag: 'wx' });
  console.log('Assembled verified Nothing ' + packageSet + ' release artifacts in ' + output);
} else if (command === 'check-bootstrap') {
  const artifacts = verifiedAssembly(commit);
  preflightBootstrap(artifacts, await registryStates(), version);
  console.log('Verified the assembled branded candidate and registry prerequisites for ' + version);
} else if (command === 'publish') {
  const artifacts = verifiedAssembly(commit);
  // Check Windows publishing access before advancing existing native package tags.
  const windows = targets['win32-x64'].name;
  const publicationOrder = [artifacts.find(({ name }) => name === windows)];
  if (packageSet === 'branded') {
    // Advance the shared selector after its new dependencies and editor are available.
    publicationOrder.push(...artifacts.filter(({ name }) => name !== windows && name !== selector),
      artifacts.find(({ name }) => name === selector));
  } else {
    publicationOrder.push(...artifacts.filter(({ name }) => name !== windows));
  }
  const states = await registryStates();
  if (bootstrap) preflightBootstrap(artifacts, states, version);
  else preflight(artifacts, states, version, packageSet);
  for (const artifact of publicationOrder) {
    const { name, filename } = artifact;
    let previous = states.get(name);
    if (bootstrap && name === selector) {
      const current = await registryStates();
      if (!preflightBootstrap(artifacts, current, version))
        throw new Error('Confirm each branded package in the registry before advancing ' + selector);
      const shared = current.get(selector);
      if (!shared.integrity && !isDeepStrictEqual(shared.tags, previous.tags))
        throw new Error(selector + ' tags changed during the branded bootstrap. Check before retrying');
      previous = shared;
    }
    if (previous.integrity) {
      console.log(name + '@' + version + ' already has the verified integrity and tag');
      continue;
    }
    runNpm(['publish', join(output, filename), '--tag', channel, '--access', 'public',
      '--ignore-scripts', '--registry', registry]);
    // npm can accept the upload before the public registry serves it.
    const deadline = Date.now() + registryVisibilityTimeout;
    while (!confirmed(artifact, version, await registryState(name), previous)) {
      if (Date.now() >= deadline)
        throw new Error('Could not confirm published integrity and ' + channel + ' tag for ' + name + '@' + version);
      await setTimeout(10_000);
    }
  }
}
