import { copyFile, mkdir, readdir, readFile, writeFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { dirname, join, resolve } from 'node:path';
import { build } from 'esbuild';

const require = createRequire(import.meta.url);
const packageDirectory = name => dirname(require.resolve(`${name}/package.json`));

function dependencyDirectory(input) {
  const path = resolve(input).replaceAll('\\', '/');
  const marker = '/node_modules/';
  const offset = path.lastIndexOf(marker);
  if (offset < 0) return undefined;
  const start = offset + marker.length;
  const name = path.slice(start).match(/^(?:@[^/]+\/)?[^/]+/)?.[0];
  return name && path.slice(0, start + name.length);
}

async function notices(directory) {
  const names = (await readdir(directory)).filter(name => /^(?:licen[cs]e|notice|copying)(?:[.-]|$)/i.test(name));
  if (!names.length) return [];
  const { name, version } = JSON.parse(await readFile(join(directory, 'package.json'), 'utf8'));
  return Promise.all(names.sort().map(async file => `${name}@${version} — ${file}\n${await readFile(join(directory, file), 'utf8')}`));
}

export async function bundleAssistantAdapters(out) {
  const directory = join(out, 'assistant-adapters');
  const codex = packageDirectory('@agentclientprotocol/codex-acp');
  const claude = packageDirectory('@agentclientprotocol/claude-agent-acp');
  await mkdir(directory, { recursive: true });

  // Codex publishes a single executable JS bundle. Claude publishes a module tree.
  const [{ metafile }] = await Promise.all([
    build({
      entryPoints: [join(claude, 'dist/index.js')],
      outfile: join(directory, 'claude.mjs'),
      bundle: true,
      platform: 'node',
      format: 'esm',
      target: 'node24',
      metafile: true,
      banner: { js: 'import { createRequire as __nothingRequire } from "node:module"; const require = __nothingRequire(import.meta.url);' },
    }),
    copyFile(join(codex, 'dist/index.js'), join(directory, 'codex.mjs')),
  ]);

  const packages = new Set([codex, ...Object.keys(metafile.inputs).map(dependencyDirectory).filter(Boolean)]);
  const licenses = await Promise.all([...packages].sort().map(notices));
  await writeFile(join(directory, 'NOTICES.txt'), licenses.flat().join('\n\n'));
}
