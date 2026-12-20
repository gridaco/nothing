import { execFileSync } from 'node:child_process';
import { dirname, join } from 'node:path';

export function execNpm(args, options) {
  if (process.platform !== 'win32') return execFileSync('npm', args, options);
  // Run Node directly on Windows so paths and arguments do not go through npm.cmd.
  const cli = process.env.NOTHING_NPM_CLI ?? join(dirname(process.execPath), 'node_modules', 'npm', 'bin', 'npm-cli.js');
  return execFileSync(process.execPath, [cli, ...args], options);
}
