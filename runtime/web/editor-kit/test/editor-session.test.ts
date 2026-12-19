import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { ViewerBridge, ViewerDocument } from '../src/client/types.ts';
import { Editor, type ViewerOptions } from '../src/view/viewer.ts';

test('close releases the connection while a view is waiting for editor state', { timeout: 1000 }, async () => {
  const document: ViewerDocument = {
    sessionId: 'project', revision: 0, size: [1, 1], editable: true, waveforms: {},
    snapshot: { name: 'project', duration: 1, fps: [24, 1], placements: [], definitions: {}, fontReport: { missingFamilies: [] } },
  };
  const started = Promise.withResolvers<void>();
  const blocked = Promise.withResolvers<never>();
  let closes = 0;
  const bridge = {
    inspect: async () => document,
    editor() {
      started.resolve();
      return blocked.promise;
    },
    async close() {
      closes++;
      blocked.reject(new Error('Worker closed'));
    },
  } as unknown as ViewerBridge;
  const editor = await Editor.open(bridge);
  // The pending state is interrupted before the view touches either surface.
  const mounting = assert.rejects(editor.mountViewer({} as ViewerOptions), /Worker closed/);
  await started.promise;
  const closing = editor.close();
  assert.equal(editor.close(), closing);
  await Promise.all([mounting, closing]);
  assert.equal(closes, 1);
});
