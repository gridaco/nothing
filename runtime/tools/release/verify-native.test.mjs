import assert from 'node:assert/strict';
import { hash } from 'node:crypto';
import { mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import test from 'node:test';
import { checkNativeFiles, nativeExecutables, runtimeManifest } from './targets.mjs';
import { verifyNative } from './verify-native.mjs';

const cargoLockSha256 = hash('sha256', readFileSync(new URL('../../Cargo.lock', import.meta.url)));

function installation(t, target = 'linux-x64-gnu') {
  const root = mkdtempSync(join(tmpdir(), 'native package '));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const directory = join(realpathSync(root), 'native');
  const [platform, arch] = target.split('-');
  const suffix = platform === 'win32' ? '.exe' : '';
  const version = '1.2.3-alpha.1';
  const commit = 'a'.repeat(40);
  const ffmpegVersion = '8.0';
  const [triple, requirement, value] = {
    darwin: ['aarch64-apple-darwin', 'minimumMacOS', '13.0'],
    linux: ['x86_64-unknown-linux-gnu', 'minimumGlibc', '2.35'],
    win32: ['x86_64-pc-windows-msvc', 'visualCppRuntime', ['vcruntime140.dll']],
  }[platform];
  const runtime = { directory, executable: join(directory, 'nothing-host' + suffix), version };
  const manifest = {
    version, target, platform, arch, sourceRevision: commit, protocol: 6, ffmpeg: ffmpegVersion, mpeg4Export: true,
    [requirement]: value,
  };
  const build = {
    nothingCommit: commit, target: triple, cargoLockSha256, [requirement]: value,
    rust: 'rustc 1.93.0', compiler: 'clang 22', buildSDK: '26.0',
  };
  const files = nativeExecutables.map(name => name + suffix);
  if (platform === 'darwin') {
    build.engineCargoFeatures = ['host-audio', 'native-decode', 'openusd', 'n3'];
    files.push('sdk/libusd_usdShade.dylib', 'sdk/usd/plugInfo.json', 'sdk/usd/usdGeom/resources/generatedSchema.usda');
  }
  files.push({ darwin: 'lib/libavcodec.dylib', linux: 'lib/libavcodec.so.61', win32: 'avcodec-61.dll' }[platform]);
  const closure = files.map(name => {
    const file = join(directory, name);
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, name);
    const type = name.startsWith('sdk/usd/') ? { kind: 'usd-schema' } : { architecture: arch };
    return { path: 'native/' + name, ...type, bytes: name.length, sha256: hash('sha256', name) };
  });
  function verify() {
    writeFileSync(join(directory, runtimeManifest), JSON.stringify(manifest));
    writeFileSync(join(root, 'native-build.json'), JSON.stringify(build));
    writeFileSync(join(root, 'native-closure.json'), JSON.stringify(closure));
    verifyNative(runtime, { packageDirectory: root, target, version, ffmpegVersion, commit, cargoLockSha256 });
  }
  return { root, directory, runtime, manifest, build, requirement, closure, verify };
}

for (const target of ['darwin-arm64', 'linux-x64-gnu', 'win32-x64']) {
  test(`${target} tarball requires one descriptor and platform libraries in their expected locations`, t => {
    const { closure, manifest } = installation(t, target);
    const paths = closure.map(entry => entry.path);
    const check = () => checkNativeFiles(paths, manifest.platform);
    assert.throws(check, /Missing native manifest/);
    paths.push('native/' + runtimeManifest);
    check();
    paths.push(closure.at(-1).path);
    assert.throws(check, /Duplicate native runtime file/);
    paths.pop();
    paths.push(target === 'win32-x64' ? 'native/lib/extra.dll' : 'native/extra.dll');
    assert.throws(check, /Unexpected native runtime file/);
  });

  for (const name of nativeExecutables) {
    test(`${target} requires ${name} even when every remaining file is recorded`, t => {
      const { root, closure, verify } = installation(t, target);
      verify();
      const path = 'native/' + name + (target === 'win32-x64' ? '.exe' : '');
      closure.splice(closure.findIndex(entry => entry.path === path), 1);
      rmSync(join(root, path));
      assert.throws(verify, { message: `Missing native executable: ${path}` });
    });
  }

  test(`${target} build and runtime must declare the same platform requirements`, t => {
    const { build, manifest, requirement, verify } = installation(t, target);
    manifest[requirement] = target === 'win32-x64' ? [] : '99.0';
    assert.throws(verify, /Build and runtime disagree/);
    build[requirement] = manifest[requirement] = target === 'win32-x64' ? ['../other.dll'] : 'unknown';
    assert.throws(verify, /Invalid/);
    delete manifest[requirement];
    delete build[requirement];
    assert.throws(verify, assert.AssertionError);
  });
}

test('requires the candidate selector to prefer the canonical worker', t => {
  const { directory, runtime, verify } = installation(t);
  runtime.executable = join(directory, 'other-host');
  assert.throws(verify, assert.AssertionError);
});

for (const target of ['darwin-arm64', 'linux-x64-gnu', 'win32-x64']) {
  test(`${target} rejects extra programs and descriptors even when recorded in the native inventory`, t => {
    const { directory, closure, verify } = installation(t, target);
    const suffix = target === 'win32-x64' ? '.exe' : '';
    for (const name of ['other' + suffix, 'other-host' + suffix, 'other-runtime.json', 'ffmpeg-other-export' + suffix]) {
      const file = join(directory, name);
      writeFileSync(file, name);
      closure.push({ path: 'native/' + name, architecture: 'x64', bytes: name.length, sha256: hash('sha256', name) });
      assert.throws(verify, /Unexpected native runtime file/);
      closure.pop();
      rmSync(file);
    }
  });
}

test('rejects mismatched build inputs and empty toolchain details', t => {
  const { build, verify } = installation(t);
  const changes = {
    target: 'x86_64-pc-windows-msvc', cargoLockSha256: '0'.repeat(64),
    compiler: '', rust: '   ', buildSDK: undefined,
  };
  for (const [key, value] of Object.entries(changes)) {
    const actual = build[key];
    build[key] = value;
    assert.throws(verify, assert.AssertionError, key);
    build[key] = actual;
  }
});

test('both source revisions must match the checkout', t => {
  const { build, manifest, verify } = installation(t);
  build.nothingCommit = 'b'.repeat(40);
  assert.throws(verify, /Native build revision/);
  manifest.sourceRevision = build.nothingCommit;
  assert.throws(verify, /Runtime source revision/);
});

test('checks the declared version, target, protocol and media capabilities', t => {
  const { manifest, verify } = installation(t);
  for (const [key, value] of Object.entries(manifest)) {
    delete manifest[key];
    assert.throws(verify, assert.AssertionError, key);
    manifest[key] = value;
  }
  manifest.protocol = 5;
  assert.throws(verify, /host protocol/);
});

test('checks the Apple silicon renderer and its OpenUSD resources', t => {
  const { build, closure, verify } = installation(t, 'darwin-arm64');
  verify();
  build.engineCargoFeatures.pop();
  assert.throws(verify, /renderer feature: n3/);
  build.engineCargoFeatures.push('n3');
  const schema = closure.find(entry => entry.kind === 'usd-schema');
  schema.kind = 'other';
  assert.throws(verify, /Wrong OpenUSD resource/);
  schema.kind = 'usd-schema';
  schema.sha256 = '';
  assert.throws(verify, /Wrong native SHA-256/);
  const paths = [...closure.map(entry => entry.path), 'native/' + runtimeManifest];
  for (const extra of ['sdk/usd/extra.py', 'sdk/unrelated.dylib', 'sdk/usd/../resources/plugInfo.json'])
    assert.throws(() => checkNativeFiles([...paths, 'native/' + extra], 'darwin'), /Unexpected native/);
  assert.throws(() => checkNativeFiles(paths.filter(p => p !== schema.path), 'darwin'), /Missing native OpenUSD/);
});

test('checks the installed library bytes and architecture', t => {
  const { root, closure, verify } = installation(t);
  const library = closure.at(-1);
  const file = join(root, library.path);
  writeFileSync(file, 'short');
  assert.throws(verify, /Wrong native file size/);
  writeFileSync(file, Buffer.alloc(library.bytes));
  assert.throws(verify, /Wrong native SHA-256/);
  writeFileSync(file, library.path.slice('native/'.length));
  library.architecture = 'arm64';
  assert.throws(verify, /Wrong native architecture/);
});

test('requires exactly one record for every installed file', t => {
  const { closure, verify } = installation(t);
  const library = closure.pop();
  assert.throws(verify, /missing from the native closure/);
  closure.push(library, library);
  assert.throws(verify, /duplicate native file/);
});

test('rejects noncanonical paths without reading outside the installation', t => {
  const { closure, verify } = installation(t);
  for (const path of ['native/../native/nothing', 'native/../../outside', 'native\\..\\outside', 'C:/outside']) {
    closure[0].path = path;
    assert.throws(verify, /Missing or duplicate native file/);
  }
});

test('rejects linked directories in the runtime', t => {
  const { root, directory, verify } = installation(t);
  mkdirSync(join(root, 'outside'));
  symlinkSync(join(root, 'outside'), join(directory, 'linked'), 'junction');
  assert.throws(verify, /Unexpected native runtime member/);
});
