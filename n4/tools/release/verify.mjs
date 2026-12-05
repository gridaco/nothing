import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { cpSync, mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { pathToFileURL } from 'node:url';
import { parseArgs } from 'node:util';
import { execNpm } from './npm.mjs';
import { executableName, hostTarget, sdk, selector, selectorDependencies, tarballName, targets } from './targets.mjs';

const { values: { version, artifacts, registry } } = parseArgs({
  options: {
    version: { type: 'string' }, artifacts: { type: 'string' }, registry: { type: 'boolean' },
  },
});
assert(version && artifacts, 'Usage: node verify.mjs --version VERSION --artifacts DIR [--registry]');
const target = hostTarget();
assert(Object.hasOwn(targets, target), 'Unsupported N4 verification target: ' + target);
const { name: native } = targets[target];
const windows = process.platform === 'win32';
const npmRegistry = 'https://registry.npmjs.org';
const requireWorkspace = createRequire(new URL('../../package.json', import.meta.url));
const { version: ffmpegVersion } = requireWorkspace('./tools/ffmpeg.json');
const scratch = mkdtempSync(join(tmpdir(), 'n4-npm-verify-'));
const json = path => JSON.parse(readFileSync(path, 'utf8'));
const tarball = name => resolve(artifacts, tarballName(name, version));
const installedManifest = name => json(join(scratch, 'node_modules', name, 'package.json'));
const consumerRequire = createRequire(join(scratch, 'package.json'));
const importInstalled = name => import(pathToFileURL(consumerRequire.resolve(name)).href);

function install() {
  writeFileSync(join(scratch, 'package.json'), '{"private":true,"type":"module"}\n');
  const userConfig = join(scratch, 'user.npmrc');
  const globalConfig = join(scratch, 'global.npmrc');
  writeFileSync(userConfig, '');
  writeFileSync(globalConfig, '');
  const sources = registry ? [selector, sdk] :
    [native, selector, sdk].map(tarball);
  execNpm([
    'install', ...(registry ? [] : ['--offline']),
    '--registry', npmRegistry, '--userconfig', userConfig, '--globalconfig', globalConfig,
    '--cache', join(scratch, 'npm-cache'), '--ignore-scripts', '--legacy-peer-deps',
    '--no-audit', '--no-fund', ...sources,
  ], {
    cwd: scratch,
    env: {
      HOME: scratch, PATH: process.env.PATH,
      ...(windows && {
        SystemRoot: process.env.SystemRoot,
        USERPROFILE: scratch, APPDATA: scratch, LOCALAPPDATA: scratch,
        TEMP: scratch, TMP: scratch,
      }),
    },
    stdio: 'inherit', timeout: 120_000,
  });

  const { packages } = json(join(scratch, 'package-lock.json'));
  for (const name of [native, selector, sdk]) {
    const integrity = 'sha512-' + createHash('sha512').update(readFileSync(tarball(name))).digest('base64');
    const pkg = packages['node_modules/' + name];
    assert.equal(pkg?.version, version, name + ' did not install the release version');
    assert.equal(pkg.integrity, integrity, name + ' differs from the tested tarball');
    const manifest = installedManifest(name);
    assert.equal(manifest.name, name);
    assert.equal(manifest.version, version);
  }
  assert.deepEqual(installedManifest(selector).optionalDependencies, selectorDependencies(version));
  if (registry) assert.equal(packages['node_modules/' + native].optional, true);
}

async function verifySdk() {
  const expectedExports = Object.keys(requireWorkspace('./web/editor-kit/package.json').exports).sort();
  assert.deepEqual(Object.keys(installedManifest(sdk).exports).sort(), expectedExports);
  const imports = expectedExports.map(key => sdk + key.slice(1));
  for (const specifier of imports) {
    const path = consumerRequire.resolve(specifier);
    if (specifier.endsWith('.css')) assert(readFileSync(path, 'utf8').trim());
    else if (!specifier.endsWith('/electron-preload')) assert(Object.keys(await importInstalled(specifier)).length);
  }
  const types = imports.map(specifier => 'import ' + JSON.stringify(specifier) + ';').join('\n');
  const check = join(scratch, 'check.ts');
  writeFileSync(check, types + "\nimport { resolveRuntime, type NativeRuntime } from '@nothing-sdk/n4';\n" +
    "import type { BindingOptions } from '@nothing-sdk/n4-editor/electron-main';\n" +
    "export const runtime: NativeRuntime = resolveRuntime();\n" +
    "export type Binding = BindingOptions;\n");
  const compiler = requireWorkspace.resolve('typescript/package.json');
  execFileSync(process.execPath, [
    resolve(dirname(compiler), json(compiler).bin.tsc), '--noEmit', '--strict', '--skipLibCheck',
    '--target', 'es2024', '--module', 'nodenext', '--noUncheckedSideEffectImports', check,
  ], { cwd: scratch, stdio: 'inherit', timeout: 60_000 });

  const { build } = requireWorkspace('esbuild');
  for (const [platform, source] of [
    ['node', 'export {bindViewer} from "' + sdk + '/electron-main";'],
    ['node', 'export {exposeViewer} from "' + sdk + '/electron-preload";'],
    ['browser', 'export {Editor} from "' + sdk + '/viewer";\n' +
      imports.filter(specifier => specifier.endsWith('.css'))
        .map(specifier => 'import ' + JSON.stringify(specifier) + ';').join('\n')],
  ]) {
    const bundled = await build({
      absWorkingDir: scratch, stdin: { contents: source, resolveDir: scratch },
      platform, bundle: true, write: false, outdir: join(scratch, 'dist'), external: ['electron'],
    });
    if (platform === 'browser') assert(bundled.outputFiles.some(file => file.path.endsWith('.css')));
  }
}

async function verifySelector() {
  const { resolveRuntime } = await importInstalled(selector);
  const runtime = resolveRuntime();
  assert.equal(runtime.version, version);
  assert.equal(runtime.executable, join(runtime.directory, executableName('n4-host')));
  const manifest = json(join(runtime.directory, 'n4-runtime.json'));
  assert.equal(manifest.version, version);
  assert.equal(manifest.target, target);
  assert.equal(manifest.platform, process.platform);
  assert.equal(manifest.arch, process.arch);
  assert.equal(manifest.ffmpeg, ffmpegVersion, 'The package must declare the pinned FFmpeg version');
  return runtime;
}

async function verifyRuntime(runtime) {
  const { NativeSession } = await importInstalled(sdk + '/client');
  const directory = join(scratch, 'Relocated Runtime');
  cpSync(runtime.directory, directory, { recursive: true });
  const host = join(directory, executableName('n4-host'));

  const project = join(scratch, 'Smoke Film');
  mkdirSync(project);
  process.env.PATH = windows ? directory : '/usr/bin:/bin';
  for (const name of Object.keys(process.env))
    if (/^(?:DYLD_|LD_)/.test(name)) delete process.env[name];
  // A worker that relies on system media tools must fail this check.
  const run = (file, args) => execFileSync(file, args, {
    cwd: scratch,
    env: {
      PATH: process.env.PATH,
      ...(windows && { SystemRoot: process.env.SystemRoot, TEMP: scratch, TMP: scratch }),
    },
    timeout: 30_000,
  });
  for (const tool of ['ffmpeg', 'ffprobe']) {
    const reported = run(join(directory, executableName(tool)), ['-version']).toString('utf8').split(/\s+/, 3)[2];
    assert.equal(reported, ffmpegVersion, `Bundled ${tool} version differs from the pin`);
  }
  run(host, ['--init', project]);
  const ffmpeg = join(directory, executableName('ffmpeg'));
  run(ffmpeg, [
    '-v', 'error', '-f', 'lavfi', '-i', 'color=c=black:s=160x90:r=24:d=1',
    '-f', 'lavfi', '-i', 'color=c=white:s=160x90:r=24:d=1',
    '-filter_complex', '[0:v][1:v]concat=n=2:v=1:a=0[out]', '-map', '[out]',
    '-c:v', 'qtrle', '-pix_fmt', 'rgb24', join(project, 'colors.mov'),
  ]);
  run(ffmpeg, [
    '-v', 'error', '-f', 'lavfi', '-i', 'sine=frequency=440:sample_rate=48000:duration=2',
    '-af', 'volume=0.05', '-c:a', 'pcm_s16le', join(project, 'tone.wav'),
  ]);
  const index = join(project, 'composition.timeline');
  writeFileSync(index, 'composition fps 24/1 size 160x90\n[0,48) V1 colors.mov\n[0,48) A1 tone.wav\n');

  const open = () => NativeSession.open(host, project, AbortSignal.timeout(60_000),
    { editor: true, renderPolicy: 'strict' });
  let session;
  try {
    session = await open();
    assert.equal(session.document.editable, true);
    const dark = await session.mediaPicture('colors.mov', 1, 160);
    const bright = await session.seek(30, 1);
    assert.equal(dark?.frames, 48);
    assert.equal(bright.frame, 30);
    assert(dark.rgba[0] < 12 && bright.rgba[0] > 240, 'Expected dark media and bright timeline pixels');
    assert(Object.values(session.document.waveforms).some(peaks => peaks.some(peak => peak > 0)),
      'Expected a waveform for the installed runtime’s audio track');

    await session.play(0, 2);
    const deadline = Date.now() + 8000;
    let shown = 0;
    while (shown < 4 && Date.now() < deadline) {
      const sample = await session.next(2);
      assert(sample.playing || sample.picture, 'Playback stopped prematurely');
      if (sample.picture) {
        shown = sample.picture.frame;
        await session.presented(shown, 2);
      } else {
        await sleep(10);
      }
    }
    assert(shown >= 4, 'Expected playback to advance through multiple frames');
    await session.pause(3);

    const label = 'Installed release smoke';
    const edit = await session.editor({
      op: 'addMarker', revision: session.document.revision, scope: 'root',
      span: { kind: 'point', at: { kind: 'frames', frame: 16 } }, label,
    });
    assert(edit.result, JSON.stringify(edit.error));
    await session.close();
    await session.closed;
    session = await open();
    assert(session.document.snapshot.markerOccurrences?.some(marker => marker.label === label),
      'Expected the autosaved edit after reopening');
  } finally {
    await session?.close().catch(() => {});
    await session?.closed;
  }

  const electron = requireWorkspace('electron');
  const electronOptions = {
    cwd: scratch, env: { ...process.env, N4_HOST_BIN: host }, stdio: 'inherit', timeout: 90_000,
  };
  execFileSync(electron, [join(import.meta.dirname, 'verify-electron.cjs'), project], electronOptions);
  if (windows) {
    const mediaSmoke = join(import.meta.dirname, '../../hosts/electron/test/electron-frame-pipe.cjs');
    execFileSync(electron, [mediaSmoke, '--media'], electronOptions);
  }
}

try {
  install();
  const runtime = await verifySelector();
  console.log('Verified installed package integrity and native runtime selection');
  if (!registry) {
    await verifySdk();
    console.log('Verified SDK declarations and Electron bundles');
    await verifyRuntime(runtime);
    console.log('Verified relocated worker, bundled media tools, seek, playback, autosave and worker exit');
  }
} finally {
  rmSync(scratch, { recursive: true, force: true });
}
