import { existsSync } from 'node:fs';
import { join } from 'node:path';

export function runtimeExecutable(directory: string, name: 'nothing' | 'nothing-host') {
  const extension = process.platform === 'win32' ? '.exe' : '';
  const current = join(directory, name + extension);
  const legacy = name === 'nothing' ? 'n4' : 'n4-host';
  return existsSync(current) ? current : join(directory, legacy + extension);
}
