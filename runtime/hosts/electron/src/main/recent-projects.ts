import { execFile } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { mkdirSync, readFileSync, realpathSync, renameSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { basename, extname, isAbsolute, join } from 'node:path';
import { promisify } from 'node:util';

const recentLimit = 12;
const runNative = promisify(execFile);

function projectPath(path: string): string | undefined {
  if (!isAbsolute(path)) return;
  try {
    const resolved = realpathSync(path);
    const stats = statSync(resolved);
    if (stats.isFile() && extname(resolved) === '.nothing') return resolved;
    if (stats.isDirectory() && statSync(join(resolved, 'composition.timeline'), { throwIfNoEntry: false })?.isFile()) {
      return resolved;
    }
  } catch {
    // A removed, moved, or inaccessible project should disappear from the list.
  }
}

export class RecentProjects {
  private readonly userData: string;
  private readonly file: string;

  constructor(userData: string) {
    this.userData = userData;
    this.file = join(userData, 'recent-projects.json');
  }

  async list(executable: string) {
    const paths = this.paths();
    if (!paths.length) return [];
    let names: (string | null)[] = [];
    try {
      const { stdout } = await runNative(executable, ['--timeline-names', ...paths]);
      const result: unknown = JSON.parse(stdout);
      if (Array.isArray(result) && result.length === paths.length &&
          result.every(name => name === null || typeof name === 'string')) names = result;
    } catch {
      // Keep a project reachable by its usual label if the native reader is unavailable.
    }
    return paths.map((path, i) => ({ path, name: names[i] ?? (basename(path) || path) }));
  }

  record(path: string): void {
    const directory = projectPath(path);
    if (!directory) return;

    const paths = [directory, ...this.paths().filter(entry => entry !== directory)].slice(0, recentLimit);
    const pending = `${this.file}.${randomUUID()}.tmp`;
    try {
      mkdirSync(this.userData, { recursive: true });
      writeFileSync(pending, JSON.stringify(paths), { flag: 'wx', mode: 0o600 });
      renameSync(pending, this.file);
    } catch (error) {
      console.warn('Could not save recent projects.', error);
      try {
        rmSync(pending, { force: true });
      } catch {
        // Keep a failed cleanup from blocking the editor.
      }
    }
  }

  paths(): string[] {
    try {
      const entries: unknown = JSON.parse(readFileSync(this.file, 'utf8'));
      if (!Array.isArray(entries)) return [];

      const paths = new Set<string>();
      for (const entry of entries) {
        if (typeof entry !== 'string') continue;
        const directory = projectPath(entry);
        if (directory) paths.add(directory);
        if (paths.size === recentLimit) break;
      }
      return [...paths];
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code !== 'ENOENT') {
        console.warn('Could not read recent projects.', error);
      }
      return [];
    }
  }
}
