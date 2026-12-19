import { accessSync, constants } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';
import { executableName, hostTarget, targets } from './native-targets.js';

const require = createRequire(import.meta.url);
const { name: selectorName, optionalDependencies = {} } = require('./package.json');

export function resolveRuntime() {
  const target = targets[hostTarget()];
  if (!target) {
    throw new Error('This N4 preview supports Apple Silicon macOS, Linux x64 with glibc, and Windows x64.');
  }

  const nativePackage = target.name;
  let manifestPath;
  try {
    manifestPath = require.resolve(nativePackage + '/package.json');
  } catch (error) {
    if (error.code !== 'MODULE_NOT_FOUND') throw error;
    throw new Error(`The N4 runtime is missing. Install ${selectorName} with optional dependencies.`, { cause: error });
  }

  const { name, version } = require(manifestPath);
  if (name !== nativePackage || version !== optionalDependencies[nativePackage]) {
    throw new Error('The installed N4 runtime does not match the selector version.');
  }

  const directory = join(dirname(manifestPath), 'native');
  accessSync(join(directory, 'n4-runtime.json'), constants.R_OK);
  const executable = join(directory, executableName('n4-host', target.os));
  accessSync(executable, constants.X_OK);
  return { directory, executable, version };
}
