import { spawn, type ChildProcess } from 'node:child_process';
import { createInterface } from 'node:readline';
import type { Readable } from 'node:stream';
import { coverTicksPerSecond, type CoverPicture } from '../home/types.ts';

const bounds = [320, 180] as const;

interface Reply {
  id: number;
  ok: boolean;
  available?: boolean;
  handle?: number;
  fps?: [number, number];
  frames?: number;
  cancelled?: boolean;
  width?: number;
  height?: number;
  bytes?: number;
  error?: string;
}

interface Cover {
  handle: number;
  fps: [number, number];
  frames: number;
}

interface Hover {
  request?: number;
  nextFrame: number;
}

/** One native render instance shared by all covers in a home window. */
export class HomePreview {
  private readonly executable: string;
  private child?: ChildProcess;
  private serial = 0;
  private stopped = false;
  private readonly pending = new Map<number, PromiseWithResolvers<{ reply: Reply; picture: CoverPicture | null }>>();
  private readonly covers = new Map<string, Promise<Cover | null>>();
  private readonly hovered = new Map<string, Hover>();

  constructor(executable: string) {
    this.executable = executable;
  }

  open(id: string, path: string): Promise<number> {
    let cover = this.covers.get(id);
    if (!cover) {
      cover = this.request('open', { project: path }).done.then(({ reply }) => {
        if (!reply.available) return null;
        if (!positive(reply.handle) || !positive(reply.frames) ||
            !reply.fps || !positive(reply.fps[0]) || !positive(reply.fps[1])) {
          throw new Error('Invalid N4 cover description');
        }
        return { handle: reply.handle, fps: reply.fps, frames: reply.frames };
      });
      this.covers.set(id, cover);
    }
    return cover.then(description => description?.frames ?? 0);
  }

  async frame(id: string, tick: number): Promise<CoverPicture | null> {
    const cover = await this.covers.get(id);
    if (!cover || this.stopped) return null;
    const [numerator, denominator] = cover.fps;
    const clock = coverTicksPerSecond * denominator;
    const preview = tick > 0;
    // Step sub-tick loops through their frames even if a render spans several hover ticks.
    const shortLoop = preview && numerator >= clock * cover.frames;
    const sample = shortLoop ? this.hovered.get(id)?.nextFrame ?? 1 : Math.floor(tick * numerator / clock);
    const frame = sample % cover.frames;
    const request = this.request('render', { handle: cover.handle, frame, bounds, preview });
    const hover: Hover = { request: request.id, nextFrame: (frame + 1) % cover.frames };
    if (preview) this.hovered.set(id, hover);
    try {
      return (await request.done).picture;
    } finally {
      hover.request = undefined;
    }
  }

  async cancel(id: string): Promise<void> {
    const request = this.hovered.get(id)?.request;
    this.hovered.delete(id);
    if (request !== undefined && !this.stopped) {
      await this.request('cancel', { request }).done;
    }
  }

  close(): void {
    if (this.stopped) return;
    this.fail(new Error('Project preview closed'));
    const child = this.child;
    if (!child) return;
    child.stdin?.end();
    const watchdog = setTimeout(() => child.kill(), 1000);
    watchdog.unref();
    child.once('close', () => clearTimeout(watchdog));
  }

  private start(): ChildProcess {
    const child = spawn(this.executable, ['--home-preview'], { stdio: ['pipe', 'pipe', 'pipe', 'pipe'] });
    let diagnostic = '';
    child.stderr!.setEncoding('utf8').on('data', chunk => { diagnostic = (diagnostic + chunk).slice(-2048); });
    child.on('error', error => this.fail(error));
    child.stdin!.on('error', error => {
      this.fail(error);
      child.kill();
    });
    child.on('close', () => this.fail(new Error(diagnostic.trim() || 'Native project preview stopped')));
    void this.receive(child).catch(error => {
      this.fail(error);
      child.kill();
    });
    return child;
  }

  private fail(error: Error) {
    this.stopped = true;
    for (const waiter of this.pending.values()) waiter.reject(error);
    this.pending.clear();
    this.hovered.clear();
    this.covers.clear();
  }

  private request(op: string, fields: Record<string, unknown>) {
    if (this.stopped) throw new Error('Project preview closed');
    if (this.pending.size >= 16 && op !== 'cancel') throw new Error('Project preview queue full');
    const child = this.child ??= this.start();
    const id = ++this.serial;
    const waiter = Promise.withResolvers<{ reply: Reply; picture: CoverPicture | null }>();
    this.pending.set(id, waiter);
    child.stdin!.write(JSON.stringify({ id, op, ...fields }) + '\n');
    return { id, done: waiter.promise };
  }

  private async receive(child: ChildProcess) {
    const payload = (child.stdio[3] as Readable)[Symbol.asyncIterator]();
    let chunk = Buffer.alloc(0);
    for await (const line of createInterface({ input: child.stdout!, crlfDelay: Infinity })) {
      const reply = JSON.parse(line) as Reply;
      const waiter = this.pending.get(reply.id);
      if (!waiter || typeof reply.ok !== 'boolean') throw new Error('Unexpected N4 cover reply');
      if (!reply.ok) {
        waiter.reject(new Error(reply.error || 'Could not render project preview'));
      } else if (reply.bytes) {
        const { width, height, bytes } = reply;
        if (!positive(width) || !positive(height) || width > bounds[0] || height > bounds[1] ||
            bytes !== width * height * 4) throw new Error('Invalid N4 cover dimensions');
        const rgba = new Uint8Array(bytes);
        for (let offset = 0; offset < bytes;) {
          if (!chunk.length) {
            const next = await payload.next();
            if (next.done) throw new Error('Truncated N4 cover');
            chunk = next.value;
          }
          const count = Math.min(bytes - offset, chunk.length);
          rgba.set(chunk.subarray(0, count), offset);
          chunk = chunk.subarray(count);
          offset += count;
        }
        waiter.resolve({ reply, picture: { width, height, rgba } });
      } else {
        waiter.resolve({ reply, picture: null });
      }
      this.pending.delete(reply.id);
    }
  }
}

function positive(value: unknown): value is number {
  return typeof value === 'number' && Number.isSafeInteger(value) && value > 0;
}
