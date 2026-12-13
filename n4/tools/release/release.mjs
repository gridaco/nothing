import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { constants, copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { isDeepStrictEqual } from 'node:util';
import { join, resolve } from 'node:path';
import { setTimeout } from 'node:timers/promises';
import { parseArgs } from 'node:util';
import { execNpm } from './npm.mjs';
import { hostTarget, sdk, selector, selectorDependencies, tarballName, targets } from './targets.mjs';

const n4 = resolve(import.meta.dirname, '../..');
const registry = 'https://registry.npmjs.org';
const nativeTargets = Object.values(targets);
const names = [...nativeTargets.map(({ name }) => name), selector, sdk];
const manifestName = 'release-manifest.json';
const registryVisibilityTimeout = 30 * 60_000;

const { positionals: [command, ...candidates], values } = parseArgs({
  allowPositionals: true,
  options: {
    version: { type: 'string' },
    output: { type: 'string' },
    'build-dir': { type: 'string' },
  },
});
const { version } = values;
if (!['build', 'assemble', 'publish'].includes(command) || !version || !values.output ||
    candidates.length !== (command === 'assemble' ? nativeTargets.length : 0))
  throw new Error('Usage: node release.mjs <build|assemble|publish> --version VERSION --output DIRECTORY [--build-dir DIRECTORY] [CANDIDATE_DIR ...]');
const semver = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?$/;
const release = semver.exec(version);
if (!release || release[4]?.split('.').some(part => /^0\d+$/.test(part)))
  throw new Error('Specify one SemVer release version, for example 0.9.0');
const output = resolve(values.output);
const buildDir = resolve(values['build-dir'] ?? output + '-build');

function run(file, args) {
  execFileSync(file, args, { cwd: n4, stdio: 'inherit' });
}

function runNpm(args) {
  execNpm(args, { cwd: n4, stdio: 'inherit' });
}

function read(file, args) {
  return execFileSync(file, args, { cwd: n4, encoding: 'utf8' }).trim();
}

function checksum(bytes, algorithm, encoding) {
  return createHash(algorithm).update(bytes).digest(encoding);
}

function describePackages(directory, packages) {
  return packages.map(name => {
    const filename = tarballName(name, version);
    const path = join(directory, filename);
    const pkg = JSON.parse(read('tar', ['-xOzf', path, 'package/package.json']));
    if (pkg.name !== name || pkg.version !== version)
      throw new Error(filename + ' has a mismatched package name or version');
    if (typeof pkg.description !== 'string' || !pkg.description.trim())
      throw new Error(filename + ' must include a package description');
    if (pkg.publishConfig?.access !== 'public' || pkg.publishConfig?.tag !== 'latest')
      throw new Error(filename + ' must publish publicly under the latest tag');
    if (name === selector && !isDeepStrictEqual(pkg.optionalDependencies, selectorDependencies(version)))
      throw new Error('N4 selector must pin every native payload to the same version');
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
  const response = await fetch(registry + '/' + encodeURIComponent(name), {
    cache: 'no-store', signal: AbortSignal.timeout(15_000),
    headers: { Accept: 'application/vnd.npm.install-v1+json' },
  });
  if (response.status === 404) return {};
  if (!response.ok) throw new Error('npm lookup for ' + name + ' failed with HTTP ' + response.status);
  const metadata = await response.json();
  if (metadata.name !== name || !metadata.versions || !metadata['dist-tags'])
    throw new Error('Unexpected npm registry response for ' + name);
  const entry = metadata.versions[version];
  if (entry && !entry.dist?.integrity) throw new Error('Missing registry integrity for ' + name + '@' + version);
  return { integrity: entry?.dist.integrity, latest: metadata['dist-tags'].latest };
}

function isLaterRelease(taggedVersion) {
  const tagged = semver.exec(taggedVersion);
  if (!tagged) throw new Error('Cannot compare the existing latest tag version ' + taggedVersion);
  for (const index of [1, 2, 3]) {
    if (tagged[index] !== release[index]) return BigInt(tagged[index]) > BigInt(release[index]);
  }
  if (!tagged[4] || !release[4]) return !tagged[4] && Boolean(release[4]);
  const candidate = release[4].split('.');
  for (const [index, label] of tagged[4].split('.').entries()) {
    const other = candidate[index];
    if (label === other) continue;
    if (other === undefined) return true;
    const labelIsNumber = /^\d+$/.test(label);
    const otherIsNumber = /^\d+$/.test(other);
    if (labelIsNumber !== otherIsNumber) return !labelIsNumber;
    return labelIsNumber ? BigInt(label) > BigInt(other) : label > other;
  }
  return false;
}

const commit = read('git', ['rev-parse', 'HEAD']);
if (command === 'build') {
  const target = hostTarget();
  const native = targets[target];
  if (!native) throw new Error('Unsupported N4 package build target: ' + target);
  const dirty = read('git', ['status', '--porcelain']) !== '';
  mkdirSync(output);
  for (const script of ['typecheck', 'test', 'bundle']) {
    if (process.platform === 'win32') runNpm(['run', script]);
    else run('pnpm', ['run', script]);
  }
  run(process.execPath, [join(import.meta.dirname, 'package-js.mjs'), '--version', version, '--output', output]);
  run(process.platform === 'win32' ? 'python' : 'python3', ['-B', join(import.meta.dirname, 'package-native.py'),
    '--version', version, '--output', output, '--build-dir', buildDir]);
  const artifacts = describePackages(output, [native.name, selector, sdk]);
  run(process.execPath, [join(import.meta.dirname, 'verify.mjs'), '--version', version, '--artifacts', output]);
  if (commit !== read('git', ['rev-parse', 'HEAD']) || (!dirty && read('git', ['status', '--porcelain']) !== ''))
    throw new Error('Checkout changed during release preparation');
  writeFileSync(join(output, manifestName), JSON.stringify({
    version, commit, dirty, target, verifiedAt: new Date().toISOString(), artifacts,
  }, null, 2) + '\n', { flag: 'wx' });
  console.log('Verified N4 ' + target + ' artifacts in ' + output);
} else if (command === 'assemble') {
  const seen = new Set();
  const files = new Map();
  for (const path of candidates.map(path => resolve(path))) {
    const manifest = JSON.parse(readFileSync(join(path, manifestName), 'utf8'));
    const { target } = manifest;
    if (!Object.hasOwn(targets, target) || seen.has(target))
      throw new Error('Expected one candidate for each target, got ' + target);
    const artifacts = describePackages(path, [targets[target].name, selector, sdk]);
    if (manifest.version !== version || manifest.commit !== commit || manifest.dirty !== false ||
        !isDeepStrictEqual(manifest.artifacts, artifacts))
      throw new Error('The candidate must match a verified build of this exact clean revision: ' + target);
    seen.add(target);
    for (const artifact of artifacts) {
      const existing = files.get(artifact.name);
      if (existing && existing.artifact.integrity !== artifact.integrity)
        throw new Error(artifact.name + ' differs between platform builds');
      files.set(artifact.name, { path, artifact });
    }
  }
  mkdirSync(output);
  for (const name of names) {
    const { path, artifact } = files.get(name);
    copyFileSync(join(path, artifact.filename), join(output, artifact.filename), constants.COPYFILE_EXCL);
  }
  writeFileSync(join(output, manifestName), JSON.stringify({
    version, commit, dirty: false, targets: Object.keys(targets), verifiedAt: new Date().toISOString(),
    artifacts: describePackages(output, names),
  }, null, 2) + '\n', { flag: 'wx' });
  console.log('Assembled verified N4 release artifacts in ' + output);
} else {
  const manifest = JSON.parse(readFileSync(join(output, manifestName), 'utf8'));
  const artifacts = describePackages(output, names);
  if (manifest.version !== version || manifest.commit !== commit || manifest.dirty !== false ||
      !isDeepStrictEqual(manifest.targets, Object.keys(targets)) || !isDeepStrictEqual(manifest.artifacts, artifacts))
    throw new Error('The tarballs must match a verified build of this exact clean revision');
  // Check Windows publishing access before advancing existing native package tags.
  const windows = targets['win32-x64'].name;
  const publicationOrder = [artifacts.find(({ name }) => name === windows),
    ...artifacts.filter(({ name }) => name !== windows)];
  const published = await Promise.all(publicationOrder.map(({ name }) => registryState(name)));
  for (const [index, { name, integrity }] of publicationOrder.entries()) {
    const remote = published[index];
    if (remote.integrity && remote.integrity !== integrity)
      throw new Error('npm already has different bytes for ' + name + '@' + version);
    if (remote.latest && isLaterRelease(remote.latest))
      throw new Error(name + '@latest already points to newer release ' + remote.latest);
    if (remote.integrity && remote.latest !== version)
      throw new Error(name + '@latest must point to ' + version + ' before retrying a partial release');
  }
  for (const [index, { name, filename, integrity }] of publicationOrder.entries()) {
    if (published[index].integrity === integrity) {
      console.log(name + '@' + version + ' is already published with the verified integrity');
      continue;
    }
    runNpm(['publish', join(output, filename), '--tag', 'latest', '--access', 'public',
      '--ignore-scripts', '--registry', registry]);
    // npm can accept the upload before the public registry serves it.
    const deadline = Date.now() + registryVisibilityTimeout;
    for (;;) {
      const remote = await registryState(name);
      if (remote.integrity === integrity && remote.latest === version) break;
      if (Date.now() >= deadline || (remote.integrity && remote.integrity !== integrity))
        throw new Error('Could not confirm published integrity and latest tag for ' + name + '@' + version);
      await setTimeout(10_000);
    }
  }
}
