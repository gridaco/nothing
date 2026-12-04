import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { setTimeout } from 'node:timers/promises';
import { parseArgs } from 'node:util';

const n4 = resolve(import.meta.dirname, '../..');
const registry = 'https://registry.npmjs.org';
const names = ['n4-darwin-arm64', 'n4', 'n4-editor'];
const nativePackage = '@nothing-sdk/n4-darwin-arm64';
const manifestName = 'release-manifest.json';
const registryVisibilityTimeout = 30 * 60_000;

const { positionals: [command], values } = parseArgs({
  allowPositionals: true,
  options: {
    version: { type: 'string' },
    output: { type: 'string' },
    'build-dir': { type: 'string' },
  },
});
const { version } = values;
if (!['build', 'publish'].includes(command) || !version || !values.output)
  throw new Error('Usage: node release.mjs <build|publish> --version VERSION --output DIRECTORY [--build-dir DIRECTORY]');
const semver = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?$/;
const release = semver.exec(version);
if (!release?.[4] || release[4].split('.').some(part => /^0\d+$/.test(part)))
  throw new Error('Specify one semver prerelease version, for example 0.1.0-alpha.4');
const output = resolve(values.output);
const buildDir = resolve(values['build-dir'] ?? output + '-build');

function run(file, args) {
  execFileSync(file, args, { cwd: n4, stdio: 'inherit' });
}

function read(file, args) {
  return execFileSync(file, args, { cwd: n4, encoding: 'utf8' }).trim();
}

function checksum(bytes, algorithm, encoding) {
  return createHash(algorithm).update(bytes).digest(encoding);
}

function describePackages() {
  return names.map(shortName => {
    const name = '@nothing-sdk/' + shortName;
    const filename = 'nothing-sdk-' + shortName + '-' + version + '.tgz';
    const path = join(output, filename);
    const pkg = JSON.parse(read('tar', ['-xOzf', path, 'package/package.json']));
    if (pkg.name !== name || pkg.version !== version)
      throw new Error(filename + ' has a mismatched package name or version');
    if (shortName === 'n4' &&
        (Object.keys(pkg.optionalDependencies ?? {}).length !== 1 || pkg.optionalDependencies[nativePackage] !== version))
      throw new Error('N4 selector must pin the matching Apple Silicon payload');
    if (name === nativePackage && (pkg.os?.join(',') !== 'darwin' || pkg.cpu?.join(',') !== 'arm64'))
      throw new Error('N4 native payload must declare macOS arm64');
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
  return { integrity: entry?.dist.integrity, next: metadata['dist-tags'].next };
}

function isLaterRelease(taggedVersion) {
  const tagged = semver.exec(taggedVersion);
  if (!tagged) throw new Error('Cannot compare the existing next tag version ' + taggedVersion);
  for (const index of [1, 2, 3]) {
    if (tagged[index] !== release[index]) return BigInt(tagged[index]) > BigInt(release[index]);
  }
  if (!tagged[4]) return true;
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
  const dirty = read('git', ['status', '--porcelain']) !== '';
  mkdirSync(output);
  run('pnpm', ['run', 'typecheck']);
  run('pnpm', ['test']);
  run(process.execPath, [join(import.meta.dirname, 'package-js.mjs'), '--version', version, '--output', output]);
  run('python3', ['-B', join(import.meta.dirname, 'package-native.py'),
    '--version', version, '--output', output, '--build-dir', buildDir]);
  const artifacts = describePackages();
  run(process.execPath, [join(import.meta.dirname, 'verify.mjs'), '--version', version, '--artifacts', output]);
  if (commit !== read('git', ['rev-parse', 'HEAD']) || (!dirty && read('git', ['status', '--porcelain']) !== ''))
    throw new Error('Checkout changed during release preparation');
  writeFileSync(join(output, manifestName), JSON.stringify({
    version, commit, dirty, verifiedAt: new Date().toISOString(), artifacts,
  }, null, 2) + '\n', { flag: 'wx' });
  console.log('Verified N4 prerelease artifacts in ' + output);
} else {
  const manifest = JSON.parse(readFileSync(join(output, manifestName), 'utf8'));
  const artifacts = describePackages();
  if (manifest.version !== version || manifest.commit !== commit || manifest.dirty !== false ||
      JSON.stringify(manifest.artifacts) !== JSON.stringify(artifacts))
    throw new Error('The tarballs must match a verified build of this exact clean revision');
  const published = await Promise.all(artifacts.map(({ name }) => registryState(name)));
  for (const [index, { name, integrity }] of artifacts.entries()) {
    const remote = published[index];
    if (remote.integrity && remote.integrity !== integrity)
      throw new Error('npm already has different bytes for ' + name + '@' + version);
    if (remote.next && isLaterRelease(remote.next))
      throw new Error(name + '@next already points to newer release ' + remote.next);
    if (remote.integrity && remote.next !== version)
      throw new Error(name + '@next must point to ' + version + ' before retrying a partial release');
  }
  for (const [index, { name, filename, integrity }] of artifacts.entries()) {
    if (published[index].integrity === integrity) {
      console.log(name + '@' + version + ' is already published with the verified integrity');
      continue;
    }
    run('npm', ['publish', join(output, filename), '--tag', 'next', '--access', 'public',
      '--ignore-scripts', '--registry', registry]);
    // npm can accept the upload before the public registry serves it.
    const deadline = Date.now() + registryVisibilityTimeout;
    for (;;) {
      const remote = await registryState(name);
      if (remote.integrity === integrity && remote.next === version) break;
      if (Date.now() >= deadline || (remote.integrity && remote.integrity !== integrity))
        throw new Error('Could not confirm published integrity and next tag for ' + name + '@' + version);
      await setTimeout(10_000);
    }
  }
}
