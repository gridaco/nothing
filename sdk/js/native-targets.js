import catalog from './package-sets.json' with { type: 'json' };

const platforms = {
  'darwin-arm64': { os: 'darwin', cpu: 'arm64' },
  'linux-x64-gnu': { os: 'linux', cpu: 'x64', libc: 'glibc' },
  'win32-x64': { os: 'win32', cpu: 'x64' },
};

export const packageSetNames = Object.keys(catalog);

export function getPackageSet(name = 'legacy') {
  if (!Object.hasOwn(catalog, name)) throw new Error('Unknown Nothing npm package set: ' + name);
  const { editor, runtimes } = catalog[name];
  const targets = Object.fromEntries(Object.entries(platforms).map(([target, platform]) => [
    target, { name: runtimes[target], ...platform },
  ]));
  return { name, editor, targets };
}

export const { targets } = getPackageSet();

export function executableName(name, platform = process.platform) {
  return platform === 'win32' ? name + '.exe' : name;
}

export function hostTarget() {
  const platform = process.platform + '-' + process.arch;
  if (process.platform !== 'linux') return platform;
  return process.report.getReport().header.glibcVersionRuntime ? platform + '-gnu' : platform;
}
