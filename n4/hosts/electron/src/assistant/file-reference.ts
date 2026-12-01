import { stat } from 'node:fs/promises';
import { basename, isAbsolute, resolve, sep } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import type { AssistantAttachmentResolution, AssistantFileReference } from './types.ts';

function isLocalPath(value: unknown): value is string {
  return typeof value === 'string' && isAbsolute(value) && !value.includes('\0');
}

function reference(path: string, kind: AssistantFileReference['kind']): AssistantFileReference {
  const normal = resolve(path);
  return { kind, path: normal, name: basename(normal) || normal };
}

export function readFileReferences(value: unknown): AssistantFileReference[] {
  if (!Array.isArray(value)) throw new Error('Invalid chat attachments.');
  return value.map(item => {
    if (!item || !isLocalPath(item.path) || (item.kind !== 'file' && item.kind !== 'folder'))
      throw new Error('Invalid chat attachment.');
    return reference(item.path, item.kind);
  });
}

export async function resolveFileReferences(paths: unknown): Promise<AssistantAttachmentResolution> {
  if (!Array.isArray(paths)) throw new Error('Invalid drop.');
  const items = await Promise.all([...new Set(paths)].map(async path => {
    if (!isLocalPath(path)) return 'This item has no local path. Drop a file or folder from your file browser.';
    try {
      const info = await stat(path);
      if (info.isDirectory()) return reference(path, 'folder');
      if (info.isFile()) return reference(path, 'file');
      return `“${basename(path) || path}” is not a file or folder.`;
    } catch {
      return `Could not open “${basename(path) || path}”.`;
    }
  }));
  const result: AssistantAttachmentResolution = { attachments: [], errors: [] };
  for (const item of items) {
    if (typeof item === 'string') result.errors.push(item);
    else result.attachments.push(item);
  }
  return result;
}

export function fileReferenceURI(attachment: AssistantFileReference): string {
  const { path, kind } = attachment;
  // Folder links retain their kind in replay even when an adapter stores only the URI.
  const target = kind === 'folder' && !path.endsWith(sep) ? path + sep : path;
  return pathToFileURL(target).href.replaceAll('(', '%28').replaceAll(')', '%29');
}

export function fileReferenceFromURI(uri: string): AssistantFileReference | undefined {
  if (!uri.startsWith('file://')) return undefined;
  try {
    return reference(fileURLToPath(uri), uri.endsWith('/') ? 'folder' : 'file');
  } catch {
    return undefined;
  }
}
