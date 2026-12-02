import { execFile } from 'node:child_process';
import { copyFile, cp, mkdir } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { dirname, resolve } from 'node:path';
import { promisify } from 'node:util';
import { build } from 'esbuild';
import { bundleAssistantAdapters } from './build-assistant.mjs';

const src = 'hosts/electron/src';
const out = 'hosts/electron/dist';
const require = createRequire(import.meta.url);
const tailwindPackage = require.resolve('@tailwindcss/cli/package.json');
const tailwind = resolve(dirname(tailwindPackage), require(tailwindPackage).bin.tailwindcss);
await mkdir(out, { recursive: true });

const bundles = [
  ['styles/system-appearance.ts', 'system-appearance.js', 'browser', 'iife'],
  ['main/index.ts', 'main.cjs', 'node', 'cjs'],
  ['preload/index.ts', 'preload.cjs', 'node', 'cjs'],
  ['renderer/index.ts', 'renderer.js', 'browser', 'esm'],
  ['home/preload.ts', 'home-preload.cjs', 'node', 'cjs'],
  ['home/index.ts', 'home.js', 'browser', 'esm'],
  ['assistant/preload.ts', 'assistant-preload.cjs', 'node', 'cjs'],
  ['assistant/renderer.ts', 'assistant.js', 'browser', 'esm'],
  ['export/preload.ts', 'export-preload.cjs', 'node', 'cjs'],
  ['export/index.ts', 'export.js', 'browser', 'esm'],
].map(([entry, file, platform, format]) => build({
  entryPoints: [`${src}/${entry}`],
  outfile: `${out}/${file}`,
  platform,
  format,
  bundle: true,
  target: 'es2024',
  external: ['electron'],
  define: platform === 'browser' ? { 'process.env.NODE_ENV': '"production"' } : undefined,
}));

await Promise.all([
  ...bundles,
  bundleAssistantAdapters(out),
  build({
    entryPoints: [require.resolve('@fontsource-variable/inter')],
    outfile: `${out}/inter.css`,
    bundle: true,
    loader: { '.woff2': 'file' },
    assetNames: 'fonts/[name]-[hash]',
  }),
  copyFile(require.resolve('@fontsource-variable/inter/LICENSE'), `${out}/inter-OFL.txt`),
  copyFile(resolve(dirname(require.resolve('sonner')), '../LICENSE.md'), `${out}/sonner-LICENSE.md`),
  copyFile(`${src}/assistant/elements/LICENSE`, `${out}/assistant-ui-elements-LICENSE.txt`),
  cp(`${src}/assistant/agent-icons`, `${out}/agent-icons`, { recursive: true }),
  copyFile(`${src}/renderer/index.html`, `${out}/index.html`),
  copyFile(`${src}/home/index.html`, `${out}/home.html`),
  copyFile(`${src}/assistant/index.html`, `${out}/assistant.html`),
  copyFile(`${src}/export/index.html`, `${out}/export.html`),
  promisify(execFile)(process.execPath, [tailwind, '-i', `${src}/renderer/viewer.css`, '-o', `${out}/viewer.css`, '--minify']),
  promisify(execFile)(process.execPath, [tailwind, '-i', `${src}/home/home.css`, '-o', `${out}/home.css`, '--minify']),
]);
