import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { cpSync, mkdtempSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { basename, dirname, join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { pathToFileURL } from 'node:url';
import { parseArgs } from 'node:util';
import { inflateSync } from 'node:zlib';
import { releaseChannel } from './channels.mjs';
import { execNpm } from './npm.mjs';
import { examples, verifyAfterglow, verifyExample } from './verify-examples.mjs';
import { smokeFilm, verifyMovie } from './verify-movie.mjs';
import { verifyNative } from './verify-native.mjs';
import { executableName, hostTarget, sdk, selector, selectorDependencies, tarballName, targets } from './targets.mjs';

const { values: { version, artifacts, registry } } = parseArgs({
  options: {
    version: { type: 'string' }, artifacts: { type: 'string' }, registry: { type: 'boolean' },
  },
});
assert(version && artifacts,
  'Usage: node verify.mjs --version VERSION --artifacts DIR [--registry]');
const channel = releaseChannel(version);
const target = hostTarget();
assert(Object.hasOwn(targets, target), 'Unsupported Nothing verification target: ' + target);
const { name: native, os, cpu, libc } = targets[target];
const windows = process.platform === 'win32';
const npmRegistry = 'https://registry.npmjs.org';
const requireWorkspace = createRequire(new URL('../../package.json', import.meta.url));
const { version: ffmpegVersion } = requireWorkspace('./tools/ffmpeg.json');
const scratch = mkdtempSync(join(tmpdir(), 'nothing-npm-verify-'));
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
  const installInto = (cwd, sources) => execNpm([
    'install', ...(registry ? [] : ['--offline']),
    '--registry', npmRegistry, '--userconfig', userConfig, '--globalconfig', globalConfig,
    '--cache', join(scratch, 'npm-cache'), '--ignore-scripts', '--legacy-peer-deps',
    '--no-audit', '--no-fund', '--save-exact', ...sources,
  ], {
    cwd,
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

  const consumers = [selector, sdk];
  if (registry && channel !== 'latest') {
    const stable = join(scratch, 'stable');
    mkdirSync(stable);
    writeFileSync(join(stable, 'package.json'), '{"private":true}\n');
    installInto(stable, ['--package-lock-only', ...consumers]);
    const { packages } = json(join(stable, 'package-lock.json'));
    const stableSelector = packages['node_modules/' + selector];
    const baseline = stableSelector.version;
    assert.equal(releaseChannel(baseline), 'latest', 'A default install must resolve a stable release');
    assert.deepEqual(stableSelector.optionalDependencies, selectorDependencies(baseline));
    for (const name of [native, sdk]) assert.equal(packages['node_modules/' + name]?.version, baseline);
    console.log('Verified default dependency resolution remains on stable ' + baseline);
  }
  const requested = channel === 'latest' ? consumers : consumers.map(name => name + '@' + channel);
  installInto(scratch, registry ? requested : [native, selector, sdk].map(tarball));
  const { packages } = json(join(scratch, 'package-lock.json'));
  for (const name of [native, selector, sdk]) {
    const integrity = 'sha512-' + createHash('sha512').update(readFileSync(tarball(name))).digest('base64');
    const pkg = packages['node_modules/' + name];
    assert.equal(pkg?.version, version, name + ' did not install the release version');
    assert.equal(pkg.integrity, integrity, name + ' differs from the tested tarball');
    const manifest = installedManifest(name);
    assert.equal(manifest.name, name);
    assert.equal(manifest.version, version);
    assert.equal(manifest.publishConfig?.tag, channel);
  }
  const authoring = installedManifest(selector);
  assert.deepEqual(authoring.optionalDependencies, selectorDependencies(version));
  for (const field of ['private', 'scripts', 'devDependencies']) assert(!Object.hasOwn(authoring, field), field);
  const platform = installedManifest(native);
  assert.deepEqual(platform.os, [os]);
  assert.deepEqual(platform.cpu, [cpu]);
  assert.deepEqual(platform.libc, libc ? [libc] : undefined);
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
  writeFileSync(check, types + `\nimport { Scene } from '${selector}';\n` +
    `import { resolveRuntime, type NativeRuntime } from '${selector}/runtime';\n` +
    `import type { BindingOptions } from '${sdk}/electron-main';\n` +
    `import type { Editor } from '${sdk}/viewer';\n` +
    "export const drawing: Uint8Array = new Scene(160, 90, { fps: 24 }).freeze().ncf();\n" +
    "export const runtime: NativeRuntime = resolveRuntime();\n" +
    "export type Binding = BindingOptions;\n" +
    "export async function setLoopPlayback(editor: Editor, enabled: boolean): Promise<boolean | undefined> {\n" +
    "  await editor.setLoopPlayback(enabled);\n" +
    "  return editor.state.loopPlayback;\n" +
    "}\n");
  const compiler = requireWorkspace.resolve('typescript/package.json');
  execFileSync(process.execPath, [
    resolve(dirname(compiler), json(compiler).bin.tsc), '--noEmit', '--strict', '--skipLibCheck',
    '--target', 'es2024', '--module', 'nodenext', '--noUncheckedSideEffectImports', check,
  ], { cwd: scratch, stdio: 'inherit', timeout: 60_000 });

  const { build } = requireWorkspace('esbuild');
  for (const [platform, source] of [
    ['node', 'export {bindViewer} from "' + sdk + '/electron-main";'],
    ['node', 'export {exposeViewer} from "' + sdk + '/electron-preload";'],
    ['browser', 'export {Scene} from "' + selector + '";\nexport {Editor} from "' + sdk + '/viewer";\n' +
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
  const { Scene, controls } = await importInstalled(selector);
  const scene = new Scene(160, 90, { fps: 24 });
  scene.action('hop', { duration: 12 }).play({ start: 0 });
  assert.deepEqual(controls(scene.freeze().ncf()).actions, ['hop']);

  const { resolveRuntime } = await importInstalled(selector + '/runtime');
  const runtime = resolveRuntime();
  verifyNative(runtime, {
    packageDirectory: join(scratch, 'node_modules', native), target, version, ffmpegVersion,
    cargoLockSha256: createHash('sha256').update(readFileSync(join(import.meta.dirname, '../../Cargo.lock'))).digest('hex'),
    commit: execFileSync('git', ['rev-parse', 'HEAD'], { cwd: import.meta.dirname, encoding: 'utf8' }).trim(),
  });
  return runtime;
}

async function verifyExport(session, destination, expected = smokeFilm) {
  let status = await session.startExport(destination, session.document.revision, 'strict');
  const deadline = Date.now() + 60_000;
  while (status.state === 'running' && Date.now() < deadline) {
    await sleep(100);
    status = await session.exportStatus();
  }
  assert.equal(status.state, 'completed', JSON.stringify(status));
  assert.equal(status.report.frames, expected.frames);
  assert.equal(status.report.audio_sample_frames, expected.frames / expected.fps * 48000);
  return status.report;
}

function firstPngRed(path) {
  const png = readFileSync(path);
  assert.equal(png.subarray(0, 8).toString('hex'), '89504e470d0a1a0a');
  const { width, height } = smokeFilm;
  assert.deepEqual([png.readUInt32BE(16), png.readUInt32BE(20), png[24], png[25], png[28]],
    [width, height, 8, 6, 0], 'Expected non-interlaced eight-bit RGBA');
  const data = [];
  for (let offset = 8; offset < png.length;) {
    const length = png.readUInt32BE(offset);
    if (png.toString('ascii', offset + 4, offset + 8) === 'IDAT') data.push(png.subarray(offset + 8, offset + 8 + length));
    offset += length + 12;
  }
  const scanlines = inflateSync(Buffer.concat(data));
  assert.equal(scanlines.length, (width * 4 + 1) * height);
  // The first pixel has no filtering neighbors. The preceding byte is the filter type.
  return scanlines[1];
}

function verifyCli(run, cli, checkExport, project) {
  // The caller has no tools on PATH. The installed CLI resolves its own siblings.
  const command = (...args) => run(cli, args, scratch);
  const help = command('--help').toString();
  assert.match(help, /Usage: nothing(?:\.exe)? <COMMAND>/);
  // The usage line can reflect argv[0]. The hint identifies the compiled command.
  assert.match(help, /Run 'nothing <command> --help'/);
  for (const guide of ['film', 'format', 'timeline'])
    assert(help.split(/\r?\n/).some(line => line.endsWith('https://nothing.graphics/docs/' + guide)),
      'Expected the CLI help to link to the ' + guide + ' guide');
  const inspection = JSON.parse(command('inspect', project));
  assert.equal(inspection.duration, smokeFilm.frames);
  assert(inspection.placements.some(placement => placement.definition === 'colors.mov'));
  const validation = JSON.parse(command('check', project));
  assert.deepEqual(validation.missingFamilies, []);
  assert.throws(() => command('check', join(scratch, 'missing.nothing')), error => {
    assert.equal(error.status, 1);
    assert.match(error.stderr.toString(), /missing\.nothing/);
    return true;
  });

  const output = join(scratch, 'CLI Frames');
  command('render', '--strict', project, '--frames', '1,30', '--out', output);
  const rendered = json(join(output, 'receipt.json')).frames;
  assert.equal(rendered.length, 2);
  const [dark, bright] = rendered.map(({ file }) => firstPngRed(join(output, file)));
  assert(dark < 12 && bright > 240, 'Expected dark and bright media frames from the relocated CLI');

  const movie = join(scratch, 'CLI Film.mp4');
  command('export', '--strict', project, '--out', movie);
  checkExport(movie);
}

// A changed studio must paint before it can replace the accepted project.
// Send commands on the old revision while its replacement is still sampling.
async function verifyStudioReload(NativeSession, host, scene) {
  const original = readFileSync(scene, 'utf8');
  for (const editor of [false, true]) {
    writeFileSync(scene, original);
    const session = await NativeSession.open(host, scene, AbortSignal.timeout(60_000),
      { editor, renderPolicy: 'strict' });
    const reload = async () => {
      if (!editor) return session.reopen(3);
      const reply = await session.editor({ op: 'reload', revision: session.document.revision });
      assert(!reply.error, JSON.stringify(reply.error));
      return reply.transition;
    };
    const interrupt = async (sampleCount) => {
      writeFileSync(scene, original.replace(/samples="\d+"/, `samples="${sampleCount}"`));
      const stopped = reload().catch(error => error);
      // The acknowledgement must get through before the reload completes.
      await session.audioLevels();
      return { stopped };
    };
    try {
      await session.seek(0, 1, false, undefined, true);
      let changed = false;
      const stopWatching = session.onProjectChange(() => { changed = true; });
      const first = await interrupt(256);
      const scrub = await session.seek(3, 2, false, undefined, true);
      assert.match((await first.stopped).message, /reload superseded/);
      await session.audioLevels();
      stopWatching();
      assert(changed, 'The interrupted file change needs a new reload hint');
      assert.equal(scrub.revision, 0);
      assert.equal(scrub.frame, 3);
      assert.equal(session.document.revision, 0);
      writeFileSync(scene, original.replace(/samples="\d+"/, 'samples="4"'));
      // A pending replacement already captured the old permission. Its
      // commit must leave a hint to load the newly approved revision.
      let consentHint = false;
      const stopConsent = session.onProjectChange(() => { consentHint = true; });
      const candidate = reload();
      await session.allowShaders();
      const accepted = await candidate;
      await session.audioLevels();
      stopConsent();
      assert(consentHint, 'An approval during a reload needs a new change notice');
      assert.equal(accepted.parked.frame, 3);
      assert.equal(accepted.parked.render.fidelity, 'final');
      assert.equal(accepted.parked.revision, 1);
      const second = await interrupt(512);
      await session.close();
      assert.match((await second.stopped).message, /reload superseded/);
    } finally {
      await session.close();
      await session.closed;
    }
  }
  console.log('Verified interrupted studio reloads, a complete retry and close in both worker modes');
}

async function verifyRuntime(runtime) {
  const { NativeSession } = await importInstalled(sdk + '/client');
  const directory = registry ? runtime.directory : join(scratch, 'Relocated Runtime');
  if (!registry) cpSync(runtime.directory, directory, { recursive: true });
  const host = join(directory, basename(runtime.executable));

  const project = join(scratch, 'Smoke Film');
  mkdirSync(project);
  process.env.PATH = directory;
  if (os === 'darwin') {
    process.env.NOTHING_FINAL_STORE = join(scratch, 'Final cache');
    delete process.env.NOTHING_3D;
  }
  for (const name of Object.keys(process.env))
    if (/^(?:DYLD_|LD_)/.test(name)) delete process.env[name];
  // A worker that relies on system media tools must fail this check.
  const run = (file, args, searchPath = directory) => execFileSync(file, args, {
    cwd: scratch,
    env: {
      PATH: searchPath,
      ...(os === 'darwin' && { NOTHING_FINAL_STORE: process.env.NOTHING_FINAL_STORE }),
      ...(windows && { SystemRoot: process.env.SystemRoot, TEMP: scratch, TMP: scratch }),
    },
    timeout: 30_000,
  });
  assert.throws(() => run(host, ['--home-preview']), error => {
    assert.equal(error.status, 1, 'nothing-host must reject a launch without its frame pipe');
    const lines = error.stderr.toString().split(/\r?\n/);
    const expected = 'Error: nothing-host expects an inherited binary pipe on descriptor 3';
    assert(lines.includes(expected), `Expected ${host} to report: ${expected}\n${error.stderr}`);
    return true;
  });
  for (const tool of ['ffmpeg', 'ffprobe', 'ffmpeg-nothing-export']) {
    const reported = run(join(directory, executableName(tool)), ['-version']).toString('utf8').split(/\s+/, 3)[2];
    assert.equal(reported, ffmpegVersion, `Bundled ${tool} version differs from the pin`);
  }
  run(host, ['--init', project]);
  const ffmpeg = join(directory, executableName('ffmpeg'));
  const ffprobe = join(directory, executableName('ffprobe'));
  const checkExport = file => {
    const probe = JSON.parse(run(ffprobe, [
      '-v', 'error', '-show_frames', '-show_entries',
      'stream=codec_name,codec_type,width,height,time_base,duration,sample_rate,channels:format=duration,format_name:frame=media_type,pts',
      '-of', 'json', '-i', file,
    ]));
    const pcm = run(ffmpeg, [
      '-v', 'error', '-nostdin', '-xerror', '-i', file, '-map', '0:a:0', '-f', 's16le', 'pipe:1',
    ]);
    verifyMovie(probe, pcm, file);
    console.log(`Verified H.264 frame timestamps and decoded stereo AAC (${file})`);
  };
  assert.doesNotMatch(run(ffmpeg, ['-hide_banner', '-encoders']).toString(), /\blibx264\b/,
    'The playback FFmpeg must remain separate from the delivery encoder');
  const { width, height, frames, fps } = smokeFilm;
  const video = `s=${width}x${height}:r=${fps}:d=1`;
  run(ffmpeg, [
    '-v', 'error', '-f', 'lavfi', '-i', `color=c=black:${video}`,
    '-f', 'lavfi', '-i', `color=c=white:${video}`,
    '-filter_complex', '[0:v][1:v]concat=n=2:v=1:a=0[out]', '-map', '[out]',
    '-c:v', 'qtrle', '-pix_fmt', 'rgb24', join(project, 'colors.mov'),
  ]);
  run(ffmpeg, [
    '-v', 'error', '-f', 'lavfi', '-i', `sine=frequency=440:sample_rate=48000:duration=${frames / fps}`,
    '-af', 'volume=0.05', '-c:a', 'pcm_s16le', join(project, 'tone.wav'),
  ]);
  const index = join(project, 'composition.timeline');
  writeFileSync(index, `composition fps ${fps}/1 size ${width}x${height}\n[0,${frames}) V1 colors.mov\n[0,${frames}) A1 tone.wav\n`);
  const cli = join(directory, executableName('nothing'));
  verifyCli(run, cli, checkExport, project);

  if (os === 'darwin') {
    // Check both text and binary layers with only the relocated libraries
    // and schemas available. Recorder's USDC is a relative fixture link.
    for (const name of ['afterglow', 'aperture', 'recorder']) {
      const copy = join(scratch, name + ' studio');
      const source = join(import.meta.dirname, '../../examples', name, 'studio');
      if (name === 'afterglow') {
        cpSync(join(dirname(runtime.directory), 'examples', name), copy, { recursive: true });
        for (const file of ['main.nothing', 'paint.usda', 'set.usdc'])
          assert.deepEqual(readFileSync(join(copy, file)), readFileSync(join(source, file)), file);
      } else {
        cpSync(source, copy, { recursive: true, dereference: true });
      }
      const scene = join(copy, 'main.nothing');
      run(cli, ['check', scene], scratch);
      if (process.env.NOTHING_VERIFY_3D === '1') {
        const draft = join(scratch, name + ' Draft');
        run(cli, ['render', scene, '--strict', '--frames', '0', '--out', draft], scratch);
        const [moving] = json(join(draft, 'receipt.json')).frames;
        assert.equal(moving.render.fidelity, 'draft');
        assert.equal(moving.trace.graphics.path_traced_draft, 1);
        assert.equal(moving.trace.graphics.n3_live, 1);
        const out = join(scratch, name + ' Final');
        run(cli, ['render', scene, '--strict', '--final', '--frames', '0', '--out', out], scratch);
        const [frame] = json(join(out, 'receipt.json')).frames;
        assert.equal(frame.render.fidelity, 'final');
        assert.equal(frame.trace.graphics.path_traced_final, 1);
        assert.equal(frame.trace.graphics.n3_final, 1);
        if (name === 'afterglow') await verifyAfterglow(NativeSession, host, scene, join(copy, 'paint.usda'));
        if (name === 'recorder') await verifyStudioReload(NativeSession, host, scene);
        if (name === 'aperture') {
          const session = await NativeSession.open(host, scene, AbortSignal.timeout(60_000),
            { editor: false, renderPolicy: 'strict' });
          try {
            const parked = await session.seek(0, 1);
            assert.equal(parked.render.fidelity, 'final');
            const report = await verifyExport(session, join(scratch, 'Aperture.mp4'), { frames: 1, fps: 24 });
            assert.equal(report.rgba_sha256, createHash('sha256').update(parked.rgba).digest('hex'),
              'Aperture export does not match the approved Final');
          } finally {
            await session.close();
            await session.closed;
          }
        }
      }
    }
  }

  for (const example of examples) {
    const copy = join(scratch, example.name);
    cpSync(join(import.meta.dirname, '../../examples', example.name), copy, { recursive: true });
    run(cli, ['check', copy], scratch);
    await verifyExample(NativeSession, host, copy, example);
  }

  const open = () => NativeSession.open(host, project, AbortSignal.timeout(60_000),
    { editor: true, renderPolicy: 'strict' });
  let session;
  const exported = join(scratch, 'Exported Film.mp4');
  try {
    session = await open();
    await verifyExport(session, exported);
    checkExport(exported);
    if (registry) return;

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
    cwd: scratch, env: { ...process.env, NOTHING_HOST_BIN: host }, stdio: 'inherit', timeout: 90_000,
  };
  const harness = join(import.meta.dirname, 'verify-electron.cjs');
  // Distinguish replacement from leaving the existing valid MP4 untouched.
  const replacement = join(scratch, 'Replacement.mp4');
  const paddingBox = Buffer.alloc(8);
  paddingBox.writeUInt32BE(8);
  paddingBox.write('free', 4);
  const original = Buffer.concat([readFileSync(exported), paddingBox]);
  writeFileSync(replacement, original);
  execFileSync(electron, [harness, project, replacement, 'replace'], electronOptions);
  const replaced = readFileSync(replacement);
  assert(!replaced.equals(original), 'Electron left the original destination in place');
  checkExport(replacement);

  const cancelProject = join(scratch, 'Cancellation Film');
  mkdirSync(cancelProject);
  // Give even a fast machine enough frames to observe partial progress and cancel.
  writeFileSync(join(cancelProject, 'composition.timeline'),
    'composition fps 24/1 size 1280x720\n[0,480) V1 red.nothing\n');
  writeFileSync(join(cancelProject, 'red.nothing'), '<scene background="#FF0000FF"/>');
  execFileSync(electron, [harness, cancelProject, replacement, 'cancel'], electronOptions);
  assert(readFileSync(replacement).equals(replaced), 'Electron cancellation changed the original MP4');
  assert(!readdirSync(scratch).some(name => name.startsWith('.nothing-export-')),
    'Electron left an export staging directory');
  if (windows) {
    const mediaSmoke = join(import.meta.dirname, '../../hosts/electron/test/electron-frame-pipe.cjs');
    execFileSync(electron, [mediaSmoke, '--media'], electronOptions);
  }
}

try {
  install();
  const runtime = await verifySelector();
  console.log('Verified installed package integrity, scene authoring and native runtime selection');
  if (!registry) {
    await verifySdk();
    console.log('Verified SDK declarations and Electron bundles');
  }
  await verifyRuntime(runtime);
  console.log(registry
    ? 'Verified CLI and worker export from the npm-installed native runtime'
    : 'Verified relocated CLI and worker, bundled media tools, seek, playback, autosave, export and worker exit');
} finally {
  rmSync(scratch, { recursive: true, force: true, maxRetries: 3 });
}
