import { spawn } from 'node:child_process';
import type { Readable } from 'node:stream';

export function spawnWorker(executable: string, args: string[], signal?: AbortSignal) {
  return spawn(executable, args, { stdio: ['pipe', 'pipe', 'pipe', 'pipe'], signal });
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
