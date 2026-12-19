import { accessSync, constants } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';
import { executableName, getPackageSet, hostTarget, packageSetNames, targets } from './native-targets.js';

const require = createRequire(import.meta.url);
const { name: selectorName, version: selectorVersion, optionalDependencies = {} } = require('./package.json');

export function resolveRuntime() {
  const platform = hostTarget();
  if (!Object.hasOwn(targets, platform)) {
    throw new Error('The Nothing runtime supports Apple Silicon macOS, Linux x64 with glibc, and Windows x64.');
  }

  const dependencyCount = Object.keys(optionalDependencies).length;
  const missingRuntime = 'The Nothing runtime is missing. Install ' + selectorName + ' with optional dependencies.';
  if (dependencyCount === 0) throw new Error(missingRuntime);

  const matchingSet = packageSetNames.map(name => getPackageSet(name)).find(({ targets }) => {
    const nativeTargets = Object.values(targets);
    return nativeTargets.length === dependencyCount && nativeTargets.every(({ name }) =>
      Object.hasOwn(optionalDependencies, name) && optionalDependencies[name] === selectorVersion);
  });
  if (!matchingSet) throw new Error('The Nothing runtime selector has an invalid package set or version pins.');
  const target = matchingSet.targets[platform];
  const nativePackage = target.name;
  let manifestPath;
  try {
    manifestPath = require.resolve(nativePackage + '/package.json');
  } catch (error) {
    if (error.code !== 'MODULE_NOT_FOUND') throw error;
    throw new Error(missingRuntime, { cause: error });
  }

  const { name, version } = require(manifestPath);
  if (name !== nativePackage || version !== selectorVersion) {
    throw new Error('The installed Nothing runtime does not match the selector version.');
  }

  const directory = join(dirname(manifestPath), 'native');
  accessSync(join(directory, 'n4-runtime.json'), constants.R_OK);
  let executable = join(directory, executableName('nothing-host', target.os));
  try {
    accessSync(executable, constants.X_OK);
  } catch (error) {
    if (error.code !== 'ENOENT') throw error;
    executable = join(directory, executableName('n4-host', target.os));
    accessSync(executable, constants.X_OK);
  }
  return { directory, executable, version };
}
