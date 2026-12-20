import { link, lstat, mkdtemp, rename, rm } from 'node:fs/promises';
import { dirname, isAbsolute, join } from 'node:path';
import { setTimeout as wait } from 'node:timers/promises';
import type { NativeSession } from '../client/index.ts';
import type { ExportStatus, RenderPolicy } from '../client/types.ts';

export type ChooseExportPath = (suggestedName: string) => Promise<string | null>;

export interface ExportDestination {
  path: string;
  /** The host has approval to replace a file at this exact MP4 path. */
  replaceExisting?: boolean;
}

export type ChooseExportDestination = (suggestedName: string) => Promise<ExportDestination | null>;
type ChooseDestination = (suggestedName: string) => Promise<ExportDestination | string | null>;

function destinationStat(path: string) {
  return lstat(path, { bigint: true }).catch((error: NodeJS.ErrnoException) => {
    if (error.code === 'ENOENT') return undefined;
    throw error;
  });
}

function suggestedName(name: string) {
  const basename = name.replace(/[/\\:*?<>|"\u0000-\u001f]/g, '-').replace(/[. ]+$/g, '').trim();
  return (basename || 'Untitled') + '.mp4';
}

/** Each renderer grant owns one export and its private staging directory. */
export class ViewerExport {
  status: ExportStatus = { state: 'idle' };
  private revoked = false;
  private choosing = false;
  private cancelBeforeStart = false;
  private session?: NativeSession;
  private completion?: Promise<void>;
  private readonly chooseDestination?: ChooseDestination;

  constructor(chooseDestination?: ChooseDestination) {
    this.chooseDestination = chooseDestination;
  }

  async start(session: NativeSession, revision: number, renderPolicy?: RenderPolicy): Promise<ExportStatus | null> {
    if (!this.chooseDestination) throw new Error('Export is unavailable in this window.');
    if (this.revoked || revision !== session.document.revision) throw new Error('The selected project revision is no longer open.');
    if (this.choosing || this.completion) throw new Error('An export is already in progress.');
    this.choosing = true;
    this.cancelBeforeStart = false;
    try {
      const selected = await this.chooseDestination(suggestedName(session.document.snapshot.name));
      if (this.revoked) throw new Error('Viewer document closed.');
      if (!selected || this.cancelBeforeStart) return null;
      const path = typeof selected === 'string' ? selected : selected.path;
      if (!isAbsolute(path)) throw new Error('Choose an absolute path for the MP4 export.');
      const isMp4 = /\.mp4$/i.test(path);
      const destination = {
        path: isMp4 ? path : path + '.mp4',
        replaceExisting: isMp4 && typeof selected !== 'string' && selected.replaceExisting === true,
      };
      const started = Promise.withResolvers<ExportStatus>();
      this.completion = Promise.resolve().then(() => this.run(session, revision, destination, started, renderPolicy));
      return await started.promise;
    } finally {
      this.choosing = false;
    }
  }

  private async run(
    session: NativeSession,
    revision: number,
    { path: destination, replaceExisting }: ExportDestination,
    started: ReturnType<typeof Promise.withResolvers<ExportStatus>>,
    renderPolicy?: RenderPolicy,
  ) {
    let directory: string | undefined;
    let terminal: ExportStatus = { state: 'cancelled' };
    try {
      const existing = await destinationStat(destination);
      if (this.revoked || this.cancelBeforeStart) return;
      if (existing && (!replaceExisting || !existing.isFile()))
        throw new Error('That file already exists. Choose a new filename.');
      directory = await mkdtemp(join(dirname(destination), '.nothing-export-'));
      if (this.revoked || this.cancelBeforeStart) return;
      const staged = join(directory, 'video.mp4');
      this.session = session;
      let native = await session.startExport(staged, revision, renderPolicy);
      while (!this.revoked && (native.state === 'running' || native.state === 'cancelling')) {
        if (native.state === 'cancelling' || this.status.state !== 'cancelling') this.status = native;
        started.resolve(this.status);
        await wait(100);
        if (!this.revoked) native = await session.exportStatus();
      }
      if (!this.revoked) {
        switch (native.state) {
          case 'completed':
            if (existing) {
              const current = await destinationStat(destination);
              if (this.revoked || this.cancelBeforeStart) return;
              if (!current?.isFile() || current.dev !== existing.dev || current.ino !== existing.ino ||
                  current.ctimeNs !== existing.ctimeNs || current.mtimeNs !== existing.mtimeNs ||
                  current.size !== existing.size)
                throw new Error('The export destination changed. Choose it again.');
              // Commit the completed MP4 atomically. The previous file stays in place until here.
              await rename(staged, destination);
            } else {
              await link(staged, destination).catch((error: NodeJS.ErrnoException) => {
                if (error.code === 'EEXIST') throw new Error('That file already exists. Choose a new filename.');
                throw error;
              });
            }
            terminal = { ...native, path: destination };
            break;
          case 'failed':
          case 'cancelled':
            terminal = native;
            break;
          default:
            throw new Error('The native export ended without a movie.');
        }
      }
    } catch (error) {
      terminal = { state: 'failed', error: error instanceof Error ? error.message : String(error) };
    } finally {
      if (directory) {
        await rm(directory, { recursive: true, force: true }).catch(error => {
          console.warn('Could not remove export staging directory:', error);
        });
      }
      this.status = terminal;
      this.session = undefined;
      this.completion = undefined;
      started.resolve(this.status);
    }
  }

  async cancel(): Promise<ExportStatus> {
    const { session, completion } = this;
    if (!session) {
      if (this.choosing) {
        this.cancelBeforeStart = true;
        this.status = { state: 'cancelled' };
        await completion;
      }
      return this.status;
    }
    const native = await session.cancelExport();
    if (native.state === 'cancelling' && completion === this.completion) this.status = native;
    else await completion;
    return this.status;
  }

  revoke() {
    this.revoked = true;
    return this.completion;
  }
}
