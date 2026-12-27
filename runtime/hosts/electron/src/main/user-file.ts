import { randomUUID } from 'node:crypto';
import { mkdirSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';

/** Replace a file of this user as a whole, so that nobody ever reads half of one. */
export function saveUserFile(file: string, value: unknown): void {
  const pending = `${file}.${randomUUID()}.tmp`;
  try {
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(pending, JSON.stringify(value), { flag: 'wx', mode: 0o600 });
    renameSync(pending, file);
  } catch (error) {
    console.warn(`Could not save ${file}.`, error);
    try {
      rmSync(pending, { force: true });
    } catch {
      // Keep a failed cleanup from blocking the editor.
    }
  }
}
