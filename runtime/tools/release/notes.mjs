// Turn one changelog section into the notes for its GitHub release.
import { readFileSync } from 'node:fs';
import { posix } from 'node:path';
import { parseArgs } from 'node:util';
import { releaseChannel } from './channels.mjs';
import { sdk, selector } from './targets.mjs';

const repository = 'https://github.com/gridaco/nothing';

function pythonVersion(version) {
  return version.replace(/-(alpha|beta|rc)\./, (_, label) => ({ alpha: 'a', beta: 'b', rc: 'rc' })[label]);
}

// GitHub renders each newline in release notes as a line break. Join wrapped
// prose and list text, and keep code fences, tables and other blocks.
function unwrap(markdown) {
  const lines = [];
  let fenced = false, open = false;
  for (const line of markdown.split('\n')) {
    const fence = /^\s*```/.test(line);
    const block = fenced || fence || /^\s*(?:$|[-*+] |\d+\. |[|>#])/.test(line);
    if (open && !block) lines.push(lines.pop() + ' ' + line.trim());
    else lines.push(line);
    if (fence) fenced = !fenced;
    open = !fenced && !fence && !/^\s*(?:$|[|#])/.test(line);
  }
  return lines.join('\n');
}

export function releaseNotes(changelog, version) {
  releaseChannel(version); // Reject an unsupported version before looking for it.
  const sections = changelog.split(/^## /m).slice(1)
    .filter(section => section.split('\n', 1)[0].trim() === version);
  const body = sections[0]?.slice(sections[0].indexOf('\n')).trim();
  if (sections.length !== 1 || !body)
    throw new Error(`Add one "## ${version}" section with its changes to runtime/CHANGELOG.md before tagging`);
  // The notes stay on GitHub after files move, so link to the tagged copy.
  const linked = unwrap(body).replace(/\]\(([^\s):#]+)(#[^\s)]*)?\)/g, (_, path, hash = '') => {
    const kind = path.endsWith('/') ? 'tree' : 'blob';
    return `](${repository}/${kind}/v${version}/${posix.join('runtime', path)}${hash})`;
  });
  const python = pythonVersion(version);
  return `${linked}

## Packages

- [libnothing on npm](https://www.npmjs.com/package/${selector}/v/${version}). \`npm install ${selector}@${version}\`
- [libnothing on PyPI](https://pypi.org/project/libnothing/${python}/). \`python -m pip install libnothing==${python}\`
- [${sdk}](https://www.npmjs.com/package/${sdk}/v/${version}) embeds the editor.
`;
}

if (import.meta.main) {
  const { values: { version } } = parseArgs({ options: { version: { type: 'string' } } });
  if (!version) throw new Error('Usage: node notes.mjs --version X.Y.Z');
  const changelog = readFileSync(new URL('../../CHANGELOG.md', import.meta.url), 'utf8');
  process.stdout.write(releaseNotes(changelog, version));
}
