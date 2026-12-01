import { randomUUID } from 'node:crypto';
import { mkdirSync, readFileSync, realpathSync, renameSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { basename, extname, isAbsolute, join } from 'node:path';
import type { RecentProject } from '../home/types.ts';

const recentLimit = 12;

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

  list(): RecentProject[] {
    return this.read().map(path => ({ path, name: basename(path) || path }));
  }

  record(path: string): void {
    const directory = projectPath(path);
    if (!directory) return;

    const paths = [directory, ...this.read().filter(entry => entry !== directory)].slice(0, recentLimit);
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

  private read(): string[] {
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
