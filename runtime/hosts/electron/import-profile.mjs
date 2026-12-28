// Run once with the editor closed. The selected profile includes decisions
// about which projects can run shaders, so never discover one automatically.
import { copyFileSync, lstatSync, mkdirSync, mkdtempSync, readdirSync, renameSync, rmSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';

export function importProfile(source) {
  const previous = resolve(source);
  const parent = dirname(previous);
  const target = join(parent, 'Nothing');
  const info = path => lstatSync(path, { throwIfNoEntry: false });
  if (!info(previous)?.isDirectory()) throw new Error('Select a profile directory, not a link.');
  if (info(target)) throw new Error(`Profile already exists at ${target}. No files changed.`);
  if (info(join(previous, 'SingletonLock'))) throw new Error('Quit the previous editor first.');

  const files = [];
  function file(path) {
    const entry = info(join(previous, path));
    if (!entry) return;
    if (!entry.isFile()) throw new Error(`Expected a regular file at ${path}.`);
    files.push(path);
  }
  function folder(path, accept) {
    const directory = join(previous, path);
    const entry = info(directory);
    if (!entry) return;
    if (!entry.isDirectory()) throw new Error(`Expected a directory at ${path}.`);
    for (const name of readdirSync(directory)) {
      if (accept.test(name)) file(join(path, name));
    }
  }

  for (const path of ['recent-projects.json', 'shader-consents.json', 'assistant-agent']) file(path);
  folder('assistant-chats', /^[a-f0-9]{64}\.json$/);
  // Chromium keeps the timeline height here. Do not copy cookies, credentials,
  // process locks, HTTP caches or GPU caches.
  const storage = info(join(previous, 'Local Storage'));
  if (storage && !storage.isDirectory()) throw new Error('Expected a Local Storage directory.');
  folder(join('Local Storage', 'leveldb'), /^(CURRENT|MANIFEST-\d+|\d+\.(log|ldb|sst))$/);
  if (!files.length) throw new Error('No saved editor state found.');

  const staging = mkdtempSync(join(parent, '.nothing-import-'));
  try {
    for (const path of files) {
      const destination = join(staging, path);
      mkdirSync(dirname(destination), { recursive: true, mode: 0o700 });
      copyFileSync(join(previous, path), destination);
    }
    renameSync(staging, target);
  } catch (error) {
    rmSync(staging, { recursive: true, force: true });
    throw error;
  }
  return target;
}

if (import.meta.main) {
  if (process.argv.length !== 3) throw new Error('Usage: node import-profile.mjs <trusted-previous-profile>');
  console.log(`Imported editor state into ${importProfile(process.argv[2])}`);
}
