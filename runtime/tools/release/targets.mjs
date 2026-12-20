import selectorManifest from '../../../sdk/js/package.json' with { type: 'json' };
export { editorPackage as sdk, executableName, hostTarget, selectorDependencies, targets } from '../../../sdk/js/native-targets.js';

export const selector = selectorManifest.name;
export const runtimeManifest = 'nothing-runtime.json';
export const nativeExecutables = ['nothing', 'nothing-host', 'ffmpeg', 'ffprobe', 'ffmpeg-nothing-export'];

export function tarballName(name, version) {
  return name.replace(/^@/, '').replace('/', '-') + '-' + version + '.tgz';
}
