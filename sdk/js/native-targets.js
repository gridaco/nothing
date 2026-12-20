import packages from './native-packages.json' with { type: 'json' };

const platforms = {
  'darwin-arm64': { os: 'darwin', cpu: 'arm64' },
  'linux-x64-gnu': { os: 'linux', cpu: 'x64', libc: 'glibc' },
  'win32-x64': { os: 'win32', cpu: 'x64' },
};

export const editorPackage = packages.editor;
export const targets = Object.fromEntries(Object.entries(platforms).map(([target, platform]) => [
  target, { name: packages.runtimes[target], ...platform },
]));

export function selectorDependencies(version) {
  return Object.fromEntries(Object.values(targets).map(({ name }) => [name, version]));
}

export function executableName(name, platform = process.platform) {
  return platform === 'win32' ? name + '.exe' : name;
}

export function hostTarget() {
  const platform = process.platform + '-' + process.arch;
  if (process.platform !== 'linux') return platform;
  return process.report.getReport().header.glibcVersionRuntime ? platform + '-gnu' : platform;
}
