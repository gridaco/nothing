import selectorManifest from '../../../sdk/js/package.json' with { type: 'json' };
import { editorPackage, executableName, hostTarget, selectorDependencies, targets } from '../../../sdk/js/native-targets.js';

export { editorPackage as sdk, executableName, hostTarget, selectorDependencies, targets };

export const selector = selectorManifest.name;
export const runtimeManifest = 'nothing-runtime.json';
export const nativeExecutables = ['nothing', 'nothing-host', 'ffmpeg', 'ffprobe', 'ffmpeg-nothing-export'];

export function tarballName(name, version) {
  return name.replace(/^@/, '').replace('/', '-') + '-' + version + '.tgz';
}

// OpenUSD discovers these data files relative to its shared libraries.
export const usdSchema = /^native\/sdk\/usd\/(?:plugInfo\.json|[\w]+\/resources\/(?:plugInfo\.json|generatedSchema\.usda))$/;
const usdLibrary = /^native\/sdk\/lib(?:usd_\w+|c\+\+\.1|python3\.12|tbb\.12)\.dylib$/;

// Check the same layout before and after npm.
export function checkNativeFiles(paths, os) {
  const required = new Set(nativeExecutables.map(name => 'native/' + executableName(name, os)));
  required.add('native/' + runtimeManifest);
  if (os === 'darwin') {
    required.add('native/sdk/libusd_usdShade.dylib');
    required.add('native/sdk/usd/plugInfo.json');
    required.add('native/sdk/usd/usdGeom/resources/generatedSchema.usda');
  }
  const library = {
    darwin: /^native\/lib\/[\w.+-]+\.dylib$/,
    linux: /^native\/lib\/[\w.+-]+\.so(?:\.\d+)*$/,
    win32: /^native\/[\w.+-]+\.dll$/i,
  }[os];
  const seen = new Set();
  for (const path of paths) {
    if (seen.has(path)) throw new Error('Duplicate native runtime file: ' + path);
    seen.add(path);
    const reader = os === 'darwin' && (usdSchema.test(path) || usdLibrary.test(path));
    if (!required.delete(path) && !library.test(path) && !reader)
      throw new Error('Unexpected native runtime file: ' + path);
  }
  for (const path of required)
    throw new Error('Missing native ' + (path.endsWith(runtimeManifest) ? 'manifest' : path.startsWith('native/sdk/') ? 'OpenUSD input' : 'executable') + ': ' + path);
}
