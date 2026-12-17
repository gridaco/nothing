import selectorManifest from '../../../sdk/js/package.json' with { type: 'json' };
import { targets } from '../../../sdk/js/native-targets.js';

export { executableName, hostTarget, targets } from '../../../sdk/js/native-targets.js';

export const selector = selectorManifest.name;
export const sdk = '@nothing-sdk/n4-editor';

export function selectorDependencies(version) {
  return Object.fromEntries(Object.values(targets).map(({ name }) => [name, version]));
}

export function tarballName(name, version) {
  return name.replace(/^@/, '').replace('/', '-') + '-' + version + '.tgz';
}
