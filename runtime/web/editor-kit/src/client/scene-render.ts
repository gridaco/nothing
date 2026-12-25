import { stat } from 'node:fs/promises';
import { basename, dirname, extname, join, resolve } from 'node:path';
import { createInterface } from 'node:readline';
import type { Readable } from 'node:stream';
import type { RenderPolicy, RenderResult } from './types.ts';
import { confirmRenderPolicy, renderResult, renderRequestError } from './render-result.ts';
import { PayloadReader, spawnWorker } from './worker.ts';

type Pair = readonly [number, number];
type Reply = { fields: Record<string, unknown>; picture?: ScenePicture };
type Command =
  | { op: 'open'; scene: string; allowShaders?: boolean }
  | { op: 'render'; handle: number; frame: number; bounds: Pair }
  | { op: 'cancel'; request: number }
  | { op: 'close'; handle: number };
type Pending = {
  command: Command;
  resolve(reply: Reply): void;
  reject(error: Error): void;
};

export interface ScenePicture extends RenderResult {
  readonly width: number;
  readonly height: number;
  /** Caller-owned, tightly packed RGBA8, four bytes per pixel. */
  readonly rgba: Uint8Array<ArrayBuffer>;
}

export interface RenderableScene {
  readonly frameRate: Pair;
  readonly frameCount: number;
  renderFrame(frame: number, bounds: Pair, options?: { signal?: AbortSignal }): Promise<ScenePicture>;
  close(): Promise<void>;
}

const maxDimension = 8192;

function positive(value: unknown, max = Number.MAX_SAFE_INTEGER): value is number {
  return typeof value === 'number' && Number.isSafeInteger(value) && value > 0 && value <= max;
}

function cancelled() {
  return new DOMException('Nothing scene render cancelled', 'AbortError');
}

/** Look up the optional cover beside a Nothing project entry without opening the project. */
export async function findProjectCover(projectEntry: string): Promise<string | null> {
  const entry = resolve(projectEntry);
  try {
    const info = await stat(entry);
    if (!info.isDirectory() && (!info.isFile() ||
        (basename(entry) !== 'composition.timeline' && extname(entry) !== '.nothing')))
      throw new Error('Expected a Nothing project entry');
    const cover = join(info.isDirectory() ? entry : dirname(entry), 'thumbnail.nothing');
    if (!(await stat(cover)).isFile()) throw new Error('Expected a cover scene file');
    return cover;
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === 'ENOENT') return null;
    throw error;
  }
}

/** One native render worker serving independent, read-only snapshots of standalone scenes. */
export class SceneRenderClient {
  private readonly executable: string;
  private worker?: { child: ReturnType<typeof spawnWorker>; exited: Promise<void> };
  private readonly pending = new Map<number, Pending>();
  private serial = 0;
  private activeRequests = 0;
  private stopped?: Error;
  private closing?: Promise<void>;

  private readonly renderPolicy?: RenderPolicy;

  constructor(executable: string, renderPolicy?: RenderPolicy) {
    this.executable = executable;
    this.renderPolicy = renderPolicy;
  }

  /** With `allowShaders` the shaders that the scene links may run. A shader is a program. */
  async openScene(scenePath: string, { allowShaders }: { allowShaders?: boolean } = {}): Promise<RenderableScene> {
    const { fields } = await this.request({ op: 'open', scene: resolve(scenePath), ...(allowShaders && { allowShaders }) }).done;
    try {
      confirmRenderPolicy(this.renderPolicy, fields.renderPolicy);
    } catch (error) {
      await this.close();
      throw error;
    }
    const { handle, fps, frames } = fields;
    if (!positive(handle) || !positive(frames, 0xffffffff) || !Array.isArray(fps) ||
        fps.length !== 2 || !positive(fps[0], 0xffffffff) || !positive(fps[1], 0xffffffff)) {
      const error = new Error('Invalid Nothing scene description');
      this.fail(error);
      this.worker?.child.kill();
      throw error;
    }
    let closing: Promise<void> | undefined;
    return {
      frameRate: [fps[0], fps[1]],
      frameCount: frames,
      renderFrame: async (frame, bounds, { signal } = {}) => {
        if (closing) throw new Error('Nothing scene is closed');
        if (signal?.aborted) throw cancelled();
        if (!Number.isSafeInteger(frame) || frame < 0 || frame >= frames)
          throw new RangeError('Nothing scene frame is out of range');
        const [width, height] = bounds;
        if (!positive(width, maxDimension) || !positive(height, maxDimension))
          throw new RangeError('Invalid Nothing scene bounds');

        const request = this.request({ op: 'render', handle, frame, bounds: [width, height] });
        const abort = () => { void this.request({ op: 'cancel', request: request.id }).done.catch(() => {}); };
        signal?.addEventListener('abort', abort, { once: true });
        try {
          const { picture } = await request.done;
          if (!picture) throw new Error('Missing Nothing scene picture');
          return picture;
        } finally { signal?.removeEventListener('abort', abort); }
      },
      close: () => closing ??= this.stopped
        ? Promise.resolve()
        : this.request({ op: 'close', handle }).done.then(() => {}),
    };
  }

  close(): Promise<void> {
    return this.closing ??= (async () => {
      this.fail(new Error('Nothing scene renderer is closed'));
      if (!this.worker) return;
      const { child, exited } = this.worker;
      const watchdog = setTimeout(() => child.kill('SIGKILL'), 1000);
      watchdog.unref();
      try {
        child.stdin?.end();
        await exited;
      } finally { clearTimeout(watchdog); }
    })();
  }

  private start() {
    const child = spawnWorker(this.executable, ['--home-preview', ...(this.renderPolicy === 'strict' ? ['--strict'] : [])]);
    let diagnostic = '';
    child.stderr!.setEncoding('utf8').on('data', data => { diagnostic = (diagnostic + data).slice(-4096); });
    child.once('error', error => this.fail(error));
    child.stdin!.on('error', error => { this.fail(error); child.kill(); });
    const exited = new Promise<void>(done => child.once('close', (code, signal) => {
      this.fail(new Error('Nothing scene renderer stopped (' + (signal ?? code) + ') ' + diagnostic.trim()));
      done();
    }));
    void this.receive(child).catch(error => { this.fail(error); child.kill(); });
    return { child, exited };
  }

  private fail(error: Error) {
    this.stopped ??= error;
    for (const waiter of this.pending.values()) waiter.reject(this.stopped);
    this.pending.clear();
    this.activeRequests = 0;
  }

  private request(command: Command) {
    const id = ++this.serial;
    const done = new Promise<Reply>((resolve, reject) => {
      if (this.stopped) throw this.stopped;
      const active = command.op === 'render' || command.op === 'open';
      if (active && this.activeRequests >= 16) throw new Error('Nothing scene renderer queue full');
      const { child } = this.worker ??= this.start();
      this.pending.set(id, { command, resolve, reject });
      if (active) this.activeRequests++;
      child.stdin!.write(JSON.stringify({ id, ...command }) + '\n');
    });
    return { id, done };
  }

  private async receive(child: ReturnType<typeof spawnWorker>) {
    const payload = new PayloadReader(child.stdio[3] as Readable);
    for await (const line of createInterface({ input: child.stdout!, crlfDelay: Infinity })) {
      if (this.stopped) return;
      const fields: Record<string, unknown> = JSON.parse(line);
      const id = fields?.id;
      if (!positive(id) || typeof fields.ok !== 'boolean') throw new Error('Unexpected Nothing scene response');
      const waiter = this.pending.get(id);
      if (!waiter) throw new Error('Unknown Nothing scene response id');
      const { command } = waiter;
      let picture: ScenePicture | undefined;
      const { width, height, bytes } = fields;
      if (fields.ok && command.op === 'render' && fields.cancelled !== true) {
        if (!positive(width, command.bounds[0]) || !positive(height, command.bounds[1]) ||
            bytes !== width * height * 4 || fields.frame !== command.frame)
          throw new Error('Invalid Nothing scene picture');
        picture = { width, height, rgba: await payload.read(bytes as number), ...renderResult(fields) };
      } else if (bytes !== undefined && bytes !== 0) {
        throw new Error('Unexpected Nothing scene picture');
      }
      if (this.stopped) return;
      if (!fields.ok) waiter.reject(renderRequestError(fields));
      else if (fields.cancelled === true) waiter.reject(cancelled());
      else waiter.resolve({ fields, picture });
      this.pending.delete(id);
      if (command.op === 'render' || command.op === 'open') this.activeRequests--;
    }
  }
}
