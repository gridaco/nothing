export interface RecentProject {
  id: string;
  path: string;
  name: string;
}

export interface CoverPicture {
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
  openPreview(id: string): Promise<number>;
  previewFrame(id: string, tick: number): Promise<CoverPicture | null>;
  cancelPreview(id: string): Promise<void>;
}
