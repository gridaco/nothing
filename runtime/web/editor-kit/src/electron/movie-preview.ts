import { link, mkdtemp, realpath, rm, stat, symlink, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { dirname, extname, isAbsolute, join, relative, resolve, sep } from 'node:path';
import { NativeSession } from '../client/index.ts';
import type { RenderPolicy } from '../client/types.ts';

interface MoviePreviewOptions {
  executable: string;
  project: string;
  fps: readonly [number, number];
  renderPolicy?: RenderPolicy;
}

/** Source movies use the native sampler in a separate process, on the film's clock. */
export class MoviePreview {
  private readonly options: MoviePreviewOptions;
  private readonly lifetime = new AbortController();
  private opened?: Promise<{ directory: string; session: NativeSession }>;
  private readonly aliases = new Map<string, { stamp: string; filename: string }>();
  private nextAlias = 0;
  private pending = Promise.resolve<unknown>(undefined);

  constructor(options: MoviePreviewOptions) { this.options = options; }

  matches(fps: readonly [number, number]) {
    return this.options.fps[0] === fps[0] && this.options.fps[1] === fps[1];
  }

  private async open() {
    const directory = await mkdtemp(join(tmpdir(), 'nothing-movie-preview-'));
    try {
      const { executable, fps: [rate, scale], renderPolicy } = this.options;
      await writeFile(join(directory, 'composition.timeline'),
        `composition fps ${rate}/${scale} size 16x16\n[0,1) V1 blank.nothing\n`);
      await writeFile(join(directory, 'blank.nothing'), '<scene/>');
      this.lifetime.signal.throwIfAborted();
      const session = await NativeSession.open(executable, directory, this.lifetime.signal, { editor: true, renderPolicy });
      return { directory, session };
    } catch (error) {
      await rm(directory, { recursive: true, force: true });
      throw error;
    }
  }

  picture(source: string, frame: number, width: number) {
    const next = this.pending.then(async () => {
      this.lifetime.signal.throwIfAborted();
      const { project } = this.options;
      const root = (await stat(project)).isDirectory() ? project : dirname(project);
      const path = resolve(root, source);
      const within = relative(root, path);
      if (isAbsolute(source) || !within || within === '..' || within.startsWith('..' + sep) || isAbsolute(within))
        throw new Error('Movie preview source is outside the project');
      // The editor's media catalog can include assets deliberately linked into the project.
      const file = await realpath(path);
      const info = await stat(file, { bigint: true });
      if (!info.isFile()) throw new Error('Movie preview source is unavailable');
      const stamp = `${file}:${info.dev}:${info.ino}:${info.size}:${info.mtimeNs}`;
      const { directory, session } = await (this.opened ??= this.open().catch(error => {
        this.opened = undefined;
        throw error;
      }));
      this.lifetime.signal.throwIfAborted();
      let alias = this.aliases.get(source);
      if (!alias || alias.stamp !== stamp) {
        const filename = `movie-${this.nextAlias++}${extname(source)}`;
        const destination = join(directory, filename);
        if (process.platform === 'win32') {
          // Windows can require elevated privileges to create symlinks.
          await link(file, destination).catch(() => symlink(file, destination, 'file'));
        } else {
          // A hard link changes inode ctime and invalidates the worker's accepted movie index.
          await symlink(file, destination, 'file');
        }
        alias = { filename, stamp };
        this.aliases.set(source, alias);
      }
      return session.mediaPicture(alias.filename, frame, width);
    });
    this.pending = next.catch(() => {});
    return next;
  }

  async close() {
    this.lifetime.abort();
    await this.pending;
    const worker = await this.opened?.catch(() => undefined);
    if (!worker) return;
    await worker.session.closed;
    await rm(worker.directory, { recursive: true, force: true });
  }
}
