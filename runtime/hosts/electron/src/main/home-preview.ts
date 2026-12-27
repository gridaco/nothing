import { findProjectCover, SceneRenderClient, type RenderableScene } from '@nothing/host-kit/client';
import { coverTicksPerSecond, type CoverPicture } from '../home/types.ts';
import type { ShaderConsents } from './shader-consents.ts';

const bounds = [320, 180] as const;

interface Hover {
  readonly controller: AbortController;
  readonly nextFrame: number;
}

/** Window-owned cover policy shared by the recent project cards. */
export class HomePreview {
  private readonly renderer: SceneRenderClient;
  private readonly consents: ShaderConsents;
  private readonly covers = new Map<string, Promise<RenderableScene | null>>();
  private readonly hovered = new Map<string, Hover>();

  constructor(executable: string, consents: ShaderConsents) {
    this.renderer = new SceneRenderClient(executable);
    this.consents = consents;
  }

  open(id: string, path: string): Promise<number> {
    let cover = this.covers.get(id);
    if (!cover) {
      const allowShaders = this.consents.answer(path);
      cover = findProjectCover(path).then(scene => scene ? this.renderer.openScene(scene, { allowShaders }) : null);
      this.covers.set(id, cover);
    }
    return cover.then(scene => scene?.frameCount ?? 0);
  }

  async frame(id: string, tick: number): Promise<CoverPicture | null> {
    const cover = await this.covers.get(id);
    if (!cover) return null;
    if (tick === 0) return cover.renderFrame(0, bounds);

    const [numerator, denominator] = cover.frameRate;
    const clock = coverTicksPerSecond * denominator;
    const previous = this.hovered.get(id);
    // Step sub-tick loops through their frames even if a render spans several hover ticks.
    const shortLoop = numerator >= clock * cover.frameCount;
    const sample = shortLoop ? previous?.nextFrame ?? 1 : Math.floor(tick * numerator / clock);
    const frame = sample % cover.frameCount;
    previous?.controller.abort();
    const controller = new AbortController();
    this.hovered.set(id, { controller, nextFrame: (frame + 1) % cover.frameCount });
    try {
      return await cover.renderFrame(frame, bounds, { signal: controller.signal });
    } catch (error) {
      if (error instanceof Error && error.name === 'AbortError') return null;
      throw error;
    }
  }

  cancel(id: string): void {
    this.hovered.get(id)?.controller.abort();
    this.hovered.delete(id);
  }

  close(): void {
    for (const { controller } of this.hovered.values()) controller.abort();
    this.hovered.clear();
    this.covers.clear();
    void this.renderer.close();
  }
}
