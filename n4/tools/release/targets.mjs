export const selector = '@nothing-sdk/n4';
export const sdk = '@nothing-sdk/n4-editor';

export const targets = {
  'darwin-arm64': { name: '@nothing-sdk/n4-darwin-arm64', os: 'darwin', cpu: 'arm64' },
  'linux-x64-gnu': { name: '@nothing-sdk/n4-linux-x64-gnu', os: 'linux', cpu: 'x64', libc: 'glibc' },
};

export function hostTarget() {
  const platform = process.platform + '-' + process.arch;
  if (process.platform !== 'linux') return platform;
  return process.report.getReport().header.glibcVersionRuntime ? platform + '-gnu' : platform;
}

export function selectorDependencies(version) {
  return Object.fromEntries(Object.values(targets).map(({ name }) => [name, version]));
}

export function tarballName(name, version) {
  return name.slice(1).replace('/', '-') + '-' + version + '.tgz';
}
