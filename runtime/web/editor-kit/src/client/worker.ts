import { spawn } from 'node:child_process';
import { existsSync } from 'node:fs';
import { dirname, isAbsolute, join } from 'node:path';
import type { Readable } from 'node:stream';

export function spawnWorker(executable: string, args: string[], signal?: AbortSignal) {
  const runtime = dirname(executable);
  // A packaged worker runs the media tools shipped alongside it.
  const env: NodeJS.ProcessEnv | undefined =
    isAbsolute(executable) && existsSync(join(runtime, 'nothing-runtime.json'))
      ? { PATH: runtime }
      : undefined;
  if (env && process.platform === 'darwin') {
    // Resolve the user's Final store and the same renderer as the CLI.
    for (const name of ['HOME', 'NOTHING_3D', 'NOTHING_FINAL_STORE', 'NOTHING_FINAL_STORE_GB']) {
      const value = process.env[name];
      if (value !== undefined) env[name] = value;
    }
  }
  if (env && process.platform === 'linux') {
    // SDL and the graphics drivers need the user's desktop session.
    for (const name of [
      'HOME', 'XDG_CONFIG_HOME', 'XDG_RUNTIME_DIR',
      'PULSE_SERVER', 'SDL_AUDIODRIVER', 'DISPLAY', 'WAYLAND_DISPLAY', 'XAUTHORITY',
    ]) {
      const value = process.env[name];
      if (value !== undefined) env[name] = value;
    }
  }
  if (env && process.platform === 'win32') {
    // Keep the Windows runtime and shell folders while limiting PATH to bundled media tools.
    for (const name of [
      'SystemRoot', 'WINDIR', 'USERPROFILE', 'APPDATA', 'LOCALAPPDATA', 'TEMP', 'TMP', 'SDL_AUDIODRIVER',
    ]) {
      const value = process.env[name];
      if (value !== undefined) env[name] = value;
    }
  }
  return spawn(executable, args, { stdio: ['pipe', 'pipe', 'pipe', 'pipe'], signal, env });
}

/**
 * A command as the line that a worker reads. A text in JavaScript can hold half a character,
 * such as one part of an emoji that was cut in two. A worker can't read that, so U+FFFD stands for it.
 */
export function commandLine(command: object): string {
  return JSON.stringify(command, (_, value: unknown) => typeof value === 'string' ? value.toWellFormed() : value) + '\n';
}

/**
 * The messages that a worker writes to a stream, one for each line. Only a line feed ends one.
 * Node's readline also breaks lines at U+2028 and U+2029, which JSON leaves as they are in a text.
 */
export async function* messages(stream: Readable): AsyncGenerator<string> {
  let message = '';
  for await (const chunk of stream.setEncoding('utf8')) {
    const [end, ...starts] = (chunk as string).split('\n');
    message += end;
    for (const start of starts) {
      yield message;
      message = start;
    }
  }
  if (message) yield message;
}

/** fd 3 carries ordered, tightly packed RGBA8; a read can span multiple OS chunks. */
export class PayloadReader {
  private readonly chunks: AsyncIterator<Buffer>;
  private carry = Buffer.alloc(0) as Buffer;
  constructor(stream: Readable) { this.chunks = stream[Symbol.asyncIterator](); }

  async read(bytes: number): Promise<Uint8Array<ArrayBuffer>> {
    const image = new Uint8Array(bytes);
    let offset = 0;
    while (offset < bytes) {
      if (!this.carry.length) {
        const next = await this.chunks.next();
        if (next.done) throw new Error('Truncated native picture');
        this.carry = next.value;
      }
      const count = Math.min(bytes - offset, this.carry.length);
      image.set(this.carry.subarray(0, count), offset);
      this.carry = this.carry.subarray(count);
      offset += count;
    }
    return image;
  }
}
