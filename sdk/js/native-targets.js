export const targets = {
  'darwin-arm64': { name: '@nothing-sdk/n4-darwin-arm64', os: 'darwin', cpu: 'arm64' },
  'linux-x64-gnu': { name: '@nothing-sdk/n4-linux-x64-gnu', os: 'linux', cpu: 'x64', libc: 'glibc' },
  'win32-x64': { name: '@nothing-sdk/n4-win32-x64', os: 'win32', cpu: 'x64' },
};

export function executableName(name, platform = process.platform) {
  return platform === 'win32' ? name + '.exe' : name;
}

export function hostTarget() {
  const platform = process.platform + '-' + process.arch;
  if (process.platform !== 'linux') return platform;
  return process.report.getReport().header.glibcVersionRuntime ? platform + '-gnu' : platform;
}
