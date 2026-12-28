import selectorManifest from '../../../sdk/js/package.json' with { type: 'json' };
import { editorPackage, executableName, hostTarget, selectorDependencies, targets } from '../../../sdk/js/native-targets.js';

export { editorPackage as sdk, executableName, hostTarget, selectorDependencies, targets };

export const selector = selectorManifest.name;
export const runtimeManifest = 'nothing-runtime.json';
export const nativeExecutables = ['nothing', 'nothing-host', 'ffmpeg', 'ffprobe', 'ffmpeg-nothing-export'];

export function tarballName(name, version) {
  return name.replace(/^@/, '').replace('/', '-') + '-' + version + '.tgz';
}

// The packagers stage only the five programs, the runtime descriptor and
// the platform's shared libraries. Check the same layout before and after npm.
export function checkNativeFiles(paths, os) {
  const required = new Set(nativeExecutables.map(name => 'native/' + executableName(name, os)));
  required.add('native/' + runtimeManifest);
  const library = {
    darwin: /^native\/lib\/[\w.+-]+\.dylib$/,
    linux: /^native\/lib\/[\w.+-]+\.so(?:\.\d+)*$/,
    win32: /^native\/[\w.+-]+\.dll$/i,
  }[os];
  const seen = new Set();
  for (const path of paths) {
    if (seen.has(path)) throw new Error('Duplicate native runtime file: ' + path);
    seen.add(path);
    if (!required.delete(path) && !library.test(path))
      throw new Error('Unexpected native runtime file: ' + path);
  }
  for (const path of required)
    throw new Error('Missing native ' + (path.endsWith(runtimeManifest) ? 'manifest' : 'executable') + ': ' + path);
}
