import type { ExportStatus, RenderPolicy } from '@nothing/host-kit/types';

export interface ExportProject {
  name: string;
  size: [width: number, height: number];
  fps: [numerator: number, denominator: number];
  duration: number;
  revision: number;
  canAddToMedia: boolean;
}

export interface ExportDialogBridge {
  inspect(): Promise<ExportProject>;
  startExport(revision: number, renderPolicy: RenderPolicy): Promise<ExportStatus | null>;
  exportStatus(): Promise<ExportStatus>;
  cancelExport(): Promise<ExportStatus>;
  addToMedia(): Promise<void>;
  requestClose(): Promise<void>;
}
