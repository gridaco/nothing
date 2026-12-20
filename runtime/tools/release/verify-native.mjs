import assert from 'node:assert/strict';
import { hash } from 'node:crypto';
import { lstatSync, readFileSync, readdirSync, realpathSync } from 'node:fs';
import { join } from 'node:path';
import { executableName, nativeExecutables, runtimeManifest, targets } from './targets.mjs';

const buildTargets = {
  'darwin-arm64': ['aarch64-apple-darwin', 'minimumMacOS'],
  'linux-x64-gnu': ['x86_64-unknown-linux-gnu', 'minimumGlibc'],
  'win32-x64': ['x86_64-pc-windows-msvc', 'visualCppRuntime'],
};

function readMetadata(file) {
  assert(lstatSync(file).isFile(), `Expected a regular file: ${file}`);
  return JSON.parse(readFileSync(file, 'utf8'));
}

// Resolve files by walking the installation. Never open a path supplied by a closure record.
function installedFiles(root, relative, files) {
  for (const entry of readdirSync(join(root, relative), { withFileTypes: true })) {
    const path = relative + '/' + entry.name;
    if (entry.isDirectory()) installedFiles(root, path, files);
    else {
      assert(entry.isFile(), `Unexpected native runtime member: ${path}`);
      files.set(path, join(root, path));
    }
  }
}

function verifyBuild(build, manifest, target, cargoLockSha256) {
  const [triple, requirement] = buildTargets[target];
  assert.equal(build.target, triple, `Wrong Rust build target for ${target}`);
  assert.equal(build.cargoLockSha256, cargoLockSha256, 'Cargo.lock differs from checkout');
  for (const key of ['compiler', 'rust', 'buildSDK']) {
    assert.match(build[key], /\S/, `Missing native build metadata: ${key}`);
  }
  const value = build[requirement];
  if (requirement === 'visualCppRuntime') {
    assert(Array.isArray(value), 'Expected a list of Visual C++ runtime DLLs');
    for (const dll of value) assert.match(dll, /^[\w.-]+\.dll$/i, 'Invalid Visual C++ runtime DLL');
  } else {
    assert.match(value, /^\d+\.\d+(?:\.\d+)?$/, `Invalid ${requirement}`);
  }
  assert.deepEqual(manifest[requirement], value, `Build and runtime disagree on ${requirement}`);
}

export function verifyNative(runtime, { packageDirectory, target, version, ffmpegVersion, commit, cargoLockSha256 }) {
  const { os, cpu } = targets[target];
  assert(lstatSync(packageDirectory).isDirectory(), 'Expected an installed native package directory');
  const root = realpathSync(packageDirectory);
  assert.equal(runtime.directory, join(root, 'native'));
  assert.equal(runtime.executable, join(runtime.directory, executableName('nothing-host', os)));
  assert.equal(runtime.version, version);
  assert(lstatSync(runtime.directory).isDirectory(), 'Expected a native runtime directory');

  const manifest = readMetadata(join(runtime.directory, runtimeManifest));
  const build = readMetadata(join(root, 'native-build.json'));
  assert.equal(manifest.sourceRevision, commit, 'Runtime source revision differs from checkout');
  assert.equal(build.nothingCommit, commit, 'Native build revision differs from checkout');
  assert.equal(manifest.version, version);
  assert.equal(manifest.target, target);
  assert.equal(manifest.platform, os);
  assert.equal(manifest.arch, cpu);
  assert.equal(manifest.protocol, 6, 'Expected Nothing host protocol 6');
  assert.equal(manifest.ffmpeg, ffmpegVersion, 'The package must declare the pinned FFmpeg version');
  assert.equal(manifest.mpeg4Export, true, 'The release must include MP4 export');
  verifyBuild(build, manifest, target, cargoLockSha256);

  const files = new Map();
  installedFiles(root, 'native', files);
  // The packager writes this descriptor after recording the binaries and libraries.
  files.delete('native/' + runtimeManifest);
  for (const name of nativeExecutables) {
    const path = 'native/' + executableName(name, os);
    assert(files.has(path), `Missing native executable: ${path}`);
  }
  const retired = ['n4', 'n4-host', 'ffmpeg-n4-export'].map(name => executableName(name, os));
  for (const name of [...retired, 'n4-runtime.json'])
    assert(!files.has('native/' + name), `Unexpected retired runtime file: ${name}`);
  const closure = readMetadata(join(root, 'native-closure.json'));
  for (const { path, bytes, sha256, architecture } of closure) {
    const file = files.get(path);
    assert(file, `Missing or duplicate native file: ${path}`);
    files.delete(path);
    const content = readFileSync(file);
    assert.equal(architecture, cpu, `Wrong native architecture: ${path}`);
    assert.equal(content.length, bytes, `Wrong native file size: ${path}`);
    assert.equal(hash('sha256', content), sha256, `Wrong native SHA-256: ${path}`);
  }
  assert(!files.size, 'Installed files missing from the native closure: ' + [...files.keys()].join(', '));
}
