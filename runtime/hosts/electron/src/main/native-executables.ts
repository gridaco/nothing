import { join } from 'node:path';

export function runtimeExecutable(directory: string, name: 'nothing' | 'nothing-host') {
  const extension = process.platform === 'win32' ? '.exe' : '';
  return join(directory, name + extension);
}
