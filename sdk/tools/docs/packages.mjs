// Run the checkout's readers against consumer installs, including for a Git base.
// Keep package files, baseline sources and temporary consumer outputs out of the site.
import { execFileSync } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, symlinkSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { execNpm } from '../../../runtime/tools/release/npm.mjs';

const sdk = resolve(import.meta.dirname, '../..');
const tools = join(sdk, 'js/node_modules');
const read = path => JSON.parse(readFileSync(path, 'utf8'));

function wheel(tmp, root) {
  const python = join(tmp, process.platform === 'win32' ? 'env/Scripts/python.exe' : 'env/bin/python');
  const uv = (...args) => execFileSync('uv', [...args, '--offline', '--quiet'], {
    cwd: tmp, stdio: ['ignore', 'ignore', 'inherit'],
  });
  uv('venv', '--python', process.env.UV_PYTHON || '3.12', 'env');
  uv('build', '--python', python, '--wheel', '--out-dir', tmp, join(root, 'python'));
  uv('pip', 'install', '--python', python, '--no-deps', readdirSync(tmp).find(name => name.endsWith('.whl')));
  return python;
}

function npmPackage(tmp, root) {
  const js = join(root, 'js');
  const source = join(tmp, 'package');
  const consumer = join(tmp, 'consumer');
  const pkg = read(join(js, 'package.json'));
  const lock = read(join(js, 'package-lock.json')).packages;
  const current = read(join(sdk, 'js/package-lock.json')).packages;
  // Use one pinned compiler on both sides. Do not substitute different runtime
  // dependencies if the baseline requires versions we don't have installed.
  const deps = Object.keys(lock).filter(p => p && !lock[p].dev).map(p => {
    if (lock[p].integrity !== current[p]?.integrity || lock[p].version !== current[p]?.version) {
      throw new Error(`Cannot use the checkout's dependency for ${p} at ${root}. Check the npm locks.`);
    }
    return join(sdk, 'js', p);
  });
  mkdirSync(consumer);
  for (const file of ['src', 'package.json', 'tsconfig.json', 'README.md', 'LICENSE', ...pkg.files]) {
    if (file !== 'dist') cpSync(join(js, file), join(source, file), { recursive: true });
  }
  symlinkSync(tools, join(source, 'node_modules'), 'junction');
  const options = ['--offline', '--cache', join(tmp, 'cache'), '--no-update-notifier', '--loglevel=error'];
  const stdio = ['ignore', 'ignore', 'inherit'];
  execNpm(['pack', ...options, '--pack-destination', tmp], { cwd: source, stdio });
  const archive = readdirSync(tmp).find(name => name.endsWith('.tgz'));
  execNpm(['install', ...options, '--ignore-scripts', '--no-audit', '--no-fund',
    join(tmp, archive), ...deps], { cwd: consumer, stdio });
  return consumer;
}

export function install(tmp, root = sdk) {
  if (!existsSync(join(tools, 'typescript/bin/tsc')) || !existsSync(join(tools, '@types/node'))) {
    throw new Error('Install the pinned tools with npm ci --ignore-scripts --prefix sdk/js');
  }
  return { tmp, python: wheel(tmp, root), consumer: npmPackage(tmp, root) };
}

export function inspect({ tmp, python, consumer }, ...args) {
  const json = (cmd, argv) => JSON.parse(execFileSync(cmd, [...argv, ...args], {
    cwd: tmp, encoding: 'utf8', maxBuffer: 16 * 1024 * 1024,
  }));
  return {
    python: json(python, ['-IB', join(import.meta.dirname, 'python_api.py')]),
    js: json(process.execPath, [join(import.meta.dirname, 'js-api.mjs'), consumer]),
  };
}

export function baseline(tmp, ref) {
  if (!ref) return;
  const cwd = resolve(sdk, '..');
  const commit = execFileSync('git', ['rev-parse', '--verify', '--end-of-options', ref + '^{commit}'],
    { cwd, encoding: 'utf8' }).trim();
  const markers = ['sdk/python/src/nothing/__init__.py', 'sdk/js/src/index.ts'];
  const files = execFileSync('git', ['ls-tree', '-r', '--name-only', commit, '--', ...markers],
    { cwd, encoding: 'utf8' }).split('\n');
  if (!markers.every(path => files.includes(path))) {
    return { commit, unavailable: 'Base predates the two authoring packages or has a different layout.' };
  }
  const dir = mkdtempSync(join(tmp, 'base-'));
  const archive = join(tmp, 'base.tar');
  execFileSync('git', ['archive', '--format=tar', '--output', archive, commit, '--', 'sdk/python', 'sdk/js'], { cwd });
  execFileSync('tar', ['-xf', archive], { cwd: dir });
  return { commit, inventory: inspect(install(dir, join(dir, 'sdk')), '--surface') };
}
