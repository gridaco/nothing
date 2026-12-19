// One private, local workflow. The website consumes the checked extract without these tools.
import { execFileSync, spawn } from 'node:child_process';
import {
  existsSync, mkdirSync, mkdtempSync, readFileSync,
  realpathSync, rmSync, watch, writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { parseArgs } from 'node:util';
import { baseline, inspect, install } from './docs/packages.mjs';
import { coverage, summary } from './docs/coverage.mjs';
import { expand } from './docs/reference.mjs';
import { manual, quickStart } from './docs/manual.mjs';

const sdk = dirname(import.meta.dirname);
const js = join(sdk, 'js');
const www = resolve(sdk, '../www');
const docs = join(sdk, 'docs');
const extract = join(docs, 'generated/api.json');
const readme = join(sdk, 'README.md');
const [mode = 'check', ...args] = process.argv.slice(2);
const node = process.execPath;
const tsc = join(js, 'node_modules/typescript/bin/tsc');
const read = path => readFileSync(path, 'utf8');
const run = (cmd, argv, cwd) => execFileSync(cmd, argv, { cwd, stdio: 'inherit' });

function reference(packages) {
  const selected = inspect(packages);
  return Object.fromEntries(Object.entries(selected).map(([id, intro]) =>
    [id, expand(id, intro, packages.surface[id])]));
}

function build(tmp) {
  const packages = install(tmp);
  packages.surface = inspect(packages, '--surface');
  return { ...packages, api: reference(packages) };
}

function report(packages, selected, base, json) {
  const versions = {
    python: execFileSync(packages.python, ['-IB', '-c',
      'from importlib.metadata import version; print(version("libnothing"))'], { encoding: 'utf8' }).trim(),
    js: JSON.parse(read(join(packages.consumer, 'node_modules/libnothing/package.json'))).version,
  };
  const result = coverage(packages.surface, versions, selected, base);
  console.log(json ? JSON.stringify(result, null, 2) : summary(result, mode === 'coverage'));
  if (result.python.unresolved.length || result.typescript.unresolved.length) {
    throw new Error('Review missing SDK references before regenerating the manual.');
  }
}

function installedGuides({ python, consumer }) {
  // Exercise the wheel description and starter with the distribution's own test.
  run(python, ['-IB', '-m', 'unittest', 'discover', '-s', join(sdk, 'python/examples'),
    '-p', 'test_distribution.py'], consumer);
  const guide = read(join(consumer, 'node_modules/libnothing/README.md'));
  if (guide.trim() !== read(join(js, 'README.md')).trim()) {
    throw new Error('The installed npm README differs from sdk/js/README.md');
  }
  const examples = [...guide.matchAll(/^```js\r?\n([\s\S]*?)^```/gm)];
  if (!examples.length) throw new Error('Expected runnable js examples in sdk/js/README.md');
  for (const [i, [, program]] of examples.entries()) {
    const work = mkdtempSync(join(consumer, 'readme-'));
    const entry = 'example-' + (i + 1) + '.mjs';
    writeFileSync(join(work, entry), program);
    run(node, [entry], work);
  }
  console.log('Installed package guides and Python starter passed.');
}

function exercise({ python, consumer }, { examples, downloads }, previous = new Map()) {
  const checked = new Map();
  for (const [task, { folder, programs, inputs: assets, table, verify }] of examples) {
    const contents = [...programs.flatMap(p => p.files), ...assets].map(file => downloads.get(folder + '/' + file));
    const inputs = JSON.stringify([programs, verify, table, contents]);
    checked.set(task, inputs);
    if (previous.get(task) === inputs) continue;

    const verifier = verify.replaceAll('-', '_');
    if (!existsSync(join(sdk, 'parity', verifier + '.py'))) {
      throw new Error(`${folder}: add parity/${verifier}.py or choose an existing check in example.json`);
    }
    const work = mkdtempSync(join(consumer, task + '-'));
    const outputs = [];
    try {
      for (const { syntax, files, runs } of programs) {
        const dir = join(work, syntax);
        outputs.push(dir);
        mkdirSync(dir);
        for (const file of [...files, ...assets]) writeFileSync(join(dir, file), downloads.get(folder + '/' + file));
        const [entry] = files;
        if (syntax === 'typescript') {
          writeFileSync(join(dir, 'package.json'), '{"type":"module"}');
          run(node, [tsc, '--ignoreConfig', '--noEmit', '--strict', '--exactOptionalPropertyTypes',
            '--target', 'es2022', '--module', 'nodenext', '--types', 'node',
            '--typeRoots', join(js, 'node_modules/@types'), entry], dir);
          run(node, [entry], dir);
        } else {
          // Allow sibling imports in the clean download directory only.
          for (const args of runs) run(python, ['-EBs', entry, ...args], dir);
        }
      }
      run(python, ['-IB', join(sdk, 'parity/verify_example.py'), verifier,
        join(docs, folder, 'expected.json'), ...outputs], sdk);
      const native = process.env.SDK_PICTURES === '1' ? 'native admission and pictures' :
        process.env.NOTHING_BIN ? 'native admission only' : 'native checks not requested';
      console.log(`${task} passed · ${programs.map(p => p.title).join(' and ')} · ${native}`);
    } catch (error) {
      if (error.status) throw new Error(`${folder}: check failed. See the output above.`);
      throw error;
    } finally {
      rmSync(work, { recursive: true, force: true });
    }
  }
  return checked;
}

function generate(api, pages) {
  const artifacts = [
    [extract, JSON.stringify(api, null, 2) + '\n'],
    [readme, quickStart(read(readme), pages)],
  ];
  const stale = artifacts.filter(([path, next]) => !existsSync(path) || read(path) !== next);
  if (mode === 'sync') {
    for (const [path, next] of stale) {
      mkdirSync(dirname(path), { recursive: true });
      writeFileSync(path, next);
      console.log('Updated ' + path);
    }
  } else if (stale.length) {
    throw new Error('Stale SDK documentation: ' + stale.map(([path]) => path).join(', ') +
      '\nRun node sdk/tools/docs.mjs sync and review the changes.');
  }
  if (!stale.length) console.log('SDK reference and README are current.');
}

async function preview(tmp, packages, checked) {
  const api = join(tmp, 'api.json');
  writeFileSync(api, JSON.stringify(packages.api));
  const env = { ...process.env, SDK_DOCS_PREVIEW: '1', SDK_DOCS_API: api };
  const site = spawn('pnpm', ['dev', '--hostname', '127.0.0.1', ...args], { cwd: www, env, stdio: 'inherit' });
  console.log('Open /docs/sdk on the local server. Use sync to update tracked outputs.');
  let timer;
  let rebuild = false;
  const examples = join(sdk, 'python/examples');
  const sources = [join(sdk, 'python/src'), join(js, 'src'), join(js, 'runtime.d.ts')];
  const watchers = [docs, examples, join(sdk, 'python/README.md'),
    resolve(sdk, '../ncf/docs/media/bird-pair'), ...sources].map(dir =>
    watch(dir, { recursive: true }, (_, file) => {
      if (!file || !/\.(md|py|mjs|ts|json|nothing)$/.test(file)) return;
      rebuild ||= sources.includes(dir) || dir.endsWith('README.md');
      clearTimeout(timer);
      timer = setTimeout(() => {
        const candidate = rebuild ? mkdtempSync(join(tmp, 'build-')) : null;
        try {
          const next = candidate ? build(candidate) : packages;
          const validated = exercise(next, manual(docs, next.api), candidate ? undefined : checked);
          if (candidate) writeFileSync(api, JSON.stringify(next.api));
          execFileSync(node, ['scripts/prepare-sdk.mjs'], { cwd: www, env, stdio: 'inherit' });
          if (candidate) {
            rmSync(packages.tmp, { recursive: true, force: true });
            packages = next;
          }
          checked = validated;
          rebuild = false;
        } catch (error) {
          if (candidate) rmSync(candidate, { recursive: true, force: true });
          console.error('Preview kept the previous valid pages.', error.message);
        }
      }, 250);
    }));
  const stop = () => site.kill();
  process.once('SIGINT', stop);
  process.once('SIGTERM', stop);
  try {
    await new Promise((done, fail) => {
      site.once('error', fail);
      site.once('exit', code => code ? fail(new Error('Local site exited with ' + code)) : done());
    });
  } finally {
    process.off('SIGINT', stop);
    process.off('SIGTERM', stop);
    clearTimeout(timer);
    for (const watcher of watchers) watcher.close();
  }
}

async function main() {
  if (!['dev', 'sync', 'check', 'coverage'].includes(mode)) {
    throw new Error('Usage: node sdk/tools/docs.mjs [check [--base REF]|sync|dev [--port PORT]|coverage [--base REF] [--json]]');
  }
  const { values } = parseArgs({
    args: mode === 'dev' ? [] : args,
    options: {
      ...(['check', 'coverage'].includes(mode) && { base: { type: 'string' } }),
      ...(mode === 'coverage' && { json: { type: 'boolean' } }),
    },
  });
  const executable = process.env.NOTHING_BIN || process.env.N4_BIN;
  if (executable) process.env.NOTHING_BIN = resolve(executable);
  const tmp = realpathSync(mkdtempSync(join(tmpdir(), 'libnothing-docs-')));
  try {
    const packages = install(mkdtempSync(join(tmp, 'build-')));
    packages.surface = inspect(packages, '--surface');
    // A removed method must still show up in the report, even if the
    // reference reader can no longer resolve its original signature.
    if (mode === 'coverage' || mode === 'check') {
      const empty = { entries: [] };
      const selected = existsSync(extract) ? JSON.parse(read(extract)) : { python: empty, js: empty };
      report(packages, selected, baseline(tmp, values.base), values.json);
      if (mode === 'coverage') return;
    }
    packages.api = reference(packages);
    if (mode === 'sync') report(packages, packages.api);
    const pages = manual(docs, packages.api);
    if (mode === 'check') installedGuides(packages);
    const checked = exercise(packages, pages);
    if (mode === 'dev') await preview(tmp, packages, checked);
    else generate(packages.api, pages);
  } finally {
    rmSync(tmp, { recursive: true, force: true });
  }
}

main().catch(error => {
  console.error(error.message);
  if (error.path === 'uv' || error.cmd?.startsWith('uv ')) {
    console.error('Use uv 0.9.26 with Python 3.12 installed, or set UV_PYTHON to a supported interpreter.');
  }
  process.exitCode = 1;
});
