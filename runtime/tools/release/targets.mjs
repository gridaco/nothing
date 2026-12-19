import selectorManifest from '../../../sdk/js/package.json' with { type: 'json' };
import { getPackageSet } from '../../../sdk/js/native-targets.js';

export { executableName, getPackageSet, hostTarget, packageSetNames, targets } from '../../../sdk/js/native-targets.js';

export const selector = selectorManifest.name;
export const { editor: sdk } = getPackageSet();

export function selectorDependencies(version, packageSet = 'legacy') {
  return Object.fromEntries(Object.values(getPackageSet(packageSet).targets).map(({ name }) => [name, version]));
}

export function tarballName(name, version) {
  return name.replace(/^@/, '').replace('/', '-') + '-' + version + '.tgz';
}
