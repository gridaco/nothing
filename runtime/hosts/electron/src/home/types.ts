import type { RenderFailureReply } from '@nothing/host-kit/viewer';
import type { RenderResult } from '@nothing/host-kit/types';

export interface RecentProject {
  id: string;
  path: string;
  name: string;
}

export interface CoverPicture extends RenderResult {
  width: number;
  height: number;
  rgba: Uint8Array<ArrayBuffer>;
}

export const coverTicksPerSecond = 12;

export interface HomeBridge {
  recent(): Promise<RecentProject[]>;
  open(): Promise<void>;
  create(): Promise<void>;
  openRecent(id: string): Promise<void>;
  openPreview(id: string): Promise<number | RenderFailureReply>;
  previewFrame(id: string, tick: number): Promise<CoverPicture | null | RenderFailureReply>;
  cancelPreview(id: string): Promise<void>;
}
