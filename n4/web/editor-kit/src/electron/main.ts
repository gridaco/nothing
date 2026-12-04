import type { WebContents, IpcMainInvokeEvent } from 'electron';
import { NativeSession } from '../client/index.ts';
import type { EditorCommand, ExportStatus, HudView, PictureTargetRequest, RenderPolicy } from '../client/types.ts';
import { renderFailureReply } from '../client/render-result.ts';
import { ViewerExport, type ChooseExportPath } from './export.ts';

export interface BindingOptions {
  executable: string;
  project: string;
  rendererURL: string;
  editor?: boolean;
  renderPolicy?: RenderPolicy;
  chooseExportPath?: ChooseExportPath;
}

function pictureTargetRequest(value: object): PictureTargetRequest {
  const { pictureTarget, pictureTargetGeneration } = value as Partial<PictureTargetRequest>;
  if (!Number.isSafeInteger(pictureTargetGeneration) || Number(pictureTargetGeneration) <= 0 ||
      !pictureTarget || (pictureTarget.kind !== 'native' && (pictureTarget.kind !== 'fit' ||
        ![pictureTarget.width, pictureTarget.height].every(side => Number.isSafeInteger(side) && side > 0 && side <= 8192))))
    throw new Error('Invalid viewer picture target');
  return { pictureTarget, pictureTargetGeneration: Number(pictureTargetGeneration) };
}

/** Bind the one document granted by the parent. Each window owns its own IPC handlers. */
export function bindViewer(contents: WebContents, options: BindingOptions) {
  let opening: Promise<NativeSession> | undefined;
  let activeSession: NativeSession | undefined;
  let childLifetime: AbortController | undefined;
  let exporting = new ViewerExport(options.chooseExportPath);
  let shutdown = Promise.resolve();
  let disposal: Promise<void> | undefined;
  function release() {
    const active = activeSession;
    const lifetime = childLifetime;
    const completion = exporting.revoke();
    opening = undefined;
    activeSession = undefined;
    childLifetime = undefined;
    exporting = new ViewerExport(options.chooseExportPath);
    const cleanup = (async () => {
      if (active) {
        // A graceful close releases the accepted mix and cancels any encoder.
        // NativeSession times out and terminates a worker that fails to respond.
        await active.close().catch(() => {});
      }
      lifetime?.abort();
      await completion;
    })();
    shutdown = Promise.all([shutdown, cleanup]).then(() => {});
    return shutdown;
  }
  function reset() { void release(); }
  contents.on('render-process-gone', reset);
  // Full-document navigation invalidates the old renderer's outstanding work.
  contents.on('did-navigate', reset);
  async function currentSession() {
    const grant = opening;
    if (!grant) throw new Error('Viewer process stopped. Reopen the project.');
    const session = await grant;
    if (disposal || grant !== opening) throw new Error('Viewer document closed');
    return session;
  }

  const operations = ['inspect', 'inspectCurrent', 'close', 'seek', 'clearSkim', 'setPictureTarget', 'thumbnail', 'play', 'next', 'pause', 'presented', 'reopen', 'editor', 'editorPreview', 'hud', 'mediaPicture'] as const;
  for (const op of operations) {
    contents.ipc.handle('n4.viewer.' + op, (event: IpcMainInvokeEvent, ...args: unknown[]) => renderFailureReply(async () => {
      if (!event.senderFrame || event.senderFrame !== contents.mainFrame ||
          event.senderFrame.url !== options.rendererURL) throw new Error('Unknown viewer origin');
      if ((op === 'editor' || op === 'editorPreview' || op === 'hud' || op === 'mediaPicture') &&
          !options.editor) throw new Error('Editor session is unavailable');
      const tail = args.at(-1);
      const supportsTarget = op === 'setPictureTarget' || op === 'seek' || op === 'play';
      const target = supportsTarget && typeof tail === 'object' && tail !== null
        ? pictureTargetRequest(args.pop() as object) : undefined;
      if (op === 'setPictureTarget' && !target) throw new Error('Missing viewer picture target');
      const last = args[2];
      const placement = op === 'thumbnail' && args.length === 3 && typeof last === 'string' && last.length > 0
        ? last : undefined;
      const previewOnly = op === 'seek' && args.length === 3 && typeof last === 'boolean' ? last : undefined;
      // The native session checks the numbers of a view. Only its shape is checked here.
      const view = op === 'hud' && args.length === 3 && typeof last === 'object' && last !== null
        ? last as HudView : undefined;
      const measure = op === 'editorPreview' && args.length === 5 && typeof args[4] === 'boolean' ? args[4] : undefined;
      const numbers = measure !== undefined ? args.slice(0, 4) :
        placement === undefined && previewOnly === undefined && view === undefined ? args : args.slice(0, 2);
      const arity = op === 'editorPreview' ? 4 :
        op === 'seek' || op === 'play' || op === 'presented' || op === 'thumbnail' || op === 'hud' ? 2 :
        op === 'next' || op === 'pause' || op === 'clearSkim' ? 1 : 0;
      if (op === 'mediaPicture') {
        if (args.length !== 3 || typeof args[0] !== 'string' ||
            args.slice(1).some(v => !Number.isSafeInteger(v) || Number(v) < 0))
          throw new Error('Invalid media picture arguments');
      } else if (op === 'editor') {
        const command = args[0];
        if (args.length !== 1 || typeof command !== 'object' || command === null ||
            typeof (command as Record<string, unknown>).op !== 'string')
          throw new Error('Invalid editor command');
      } else if ((op === 'reopen' ? numbers.length > 1 : numbers.length !== arity) ||
          numbers.some(v => !Number.isSafeInteger(v) || Number(v) < 0)) {
        throw new Error('Invalid viewer arguments');
      }
      if (op === 'close') return disposal ?? release();
      if (disposal) throw new Error('Viewer document closed');
      if (op === 'inspectCurrent') return activeSession?.inspectCurrent();
      if (!opening) {
        if (op !== 'inspect' && op !== 'reopen') throw new Error('Viewer process stopped. Reopen the project.');
        childLifetime = new AbortController();
        const { signal } = childLifetime;
        const pending = shutdown.then(() => {
          signal.throwIfAborted();
          return NativeSession.open(options.executable, options.project, signal, { editor: options.editor, renderPolicy: options.renderPolicy });
        });
        opening = pending;
        void pending.then(session => {
          if (opening === pending) {
            activeSession = session;
            session.onProjectChange(() => {
              if (opening === pending && !contents.isDestroyed() && contents.mainFrame.url === options.rendererURL)
                contents.send('n4.viewer.inputsChanged');
            });
          }
          return session.closed;
        }, () => {}).then(() => {
          if (opening === pending) {
            opening = undefined;
            activeSession = undefined;
          }
        });
      }
      const grant = opening, session = await currentSession();
      switch (op) {
        case 'inspect': return session.document;
        case 'editor': return session.editor(args[0] as EditorCommand);
        case 'editorPreview': return session.editorPreview(Number(args[0]), Number(args[1]), Number(args[2]), Number(args[3]), measure);
        case 'hud':
          try {
            return await session.hud(Number(args[0]), Number(args[1]), view);
          } catch (error) {
            // An edit replaced the picture while the outline was asked for. The
            // outline of the new picture is asked for next, so this one has nothing to show.
            if (error instanceof Error && /^stale revision/.test(error.message)) return { hudVersion: -1, tile: null };
            throw error;
          }
        case 'mediaPicture': return session.mediaPicture(String(args[0]), Number(args[1]), Number(args[2]));
        case 'seek': return session.seek(Number(args[0]), Number(args[1]), previewOnly, target);
        case 'clearSkim': return session.clearSkim(Number(args[0]));
        case 'setPictureTarget': return session.setPictureTarget(target!);
        case 'thumbnail': {
          const lifetime = childLifetime;
          try {
            return await session.thumbnail(Number(args[0]), Number(args[1]), placement);
          } catch (error) {
            if (grant !== opening || lifetime?.signal.aborted ||
                (error instanceof Error && /^(thumbnail superseded|stale revision)/.test(error.message))) return null;
            throw error;
          }
        }
        case 'reopen': return session.reopen(args.length ? Number(args[0]) : undefined);
        case 'play': return session.play(Number(args[0]), Number(args[1]), target);
        case 'next': return session.next(Number(args[0]));
        case 'pause': return session.pause(Number(args[0]));
        default: return session[op](Number(args[0]), Number(args[1]));
      }
    }));
  }
  const dispose = ({ closingWindow = false } = {}) => {
    if (disposal) return disposal;
    disposal = release().then(() => {
      if (!closingWindow && !contents.isDestroyed()) {
        for (const op of operations) contents.ipc.removeHandler('n4.viewer.' + op);
      }
    });
    if (!contents.isDestroyed()) {
      contents.off('did-navigate', reset);
      contents.off('render-process-gone', reset);
      contents.off('destroyed', onDestroyed);
    }
    return disposal;
  };
  function onDestroyed() { void dispose({ closingWindow: true }); }
  contents.once('destroyed', onDestroyed);
  return Object.assign(dispose, {
    async inspectForExport() { return (await currentSession()).document; },
    async startExport(revision: number, renderPolicy?: RenderPolicy) {
      const owner = exporting, session = await currentSession();
      return owner.start(session, revision, renderPolicy);
    },
    exportStatus(): ExportStatus { return disposal ? { state: 'cancelled' } : exporting.status; },
    async cancelExport(): Promise<ExportStatus> {
      return disposal ? { state: 'cancelled' } : exporting.cancel();
    },
  });
}
