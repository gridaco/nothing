import type { Picture, PictureTarget, PictureTargetRequest, TransformPicture, ViewerBridge, ViewerDocument } from '../client/types.ts';

export function imageData(picture: Pick<Picture, 'rgba' | 'width' | 'height'>) {
  const { rgba, width, height } = picture;
  return new ImageData(new Uint8ClampedArray(rgba.buffer as ArrayBuffer, rgba.byteOffset, rgba.byteLength), width, height);
}

export interface PreviewEvents {
  rendered?(picture: Picture): void;
  picture(frame: number, playing: boolean, revision: number): void;
  playback(playing: boolean, startFrame?: number, ended?: true): void;
  seeking?(active: boolean): void;
  error(error: unknown, origin?: 'parkedPicture'): void;
}

const generations = new WeakMap<ViewerBridge, number>();
const targetGenerations = new WeakMap<ViewerBridge, number>();
const auditionSequences = new WeakMap<ViewerBridge, number>();

/** Coalesces pointer samples and keeps the parked picture available during a skim. */
export class PreviewController {
  private present: (picture: Picture, tentative?: TransformPicture, clipDrag?: boolean) => void;
  private wait: () => Promise<void>;
  private bridge: ViewerBridge;
  private revision: number;
  private pictureRevision: number;
  private duration: number;
  private events: PreviewEvents;
  private generation = 0;
  private epoch = 0;
  private seeking = false;
  private target?: { frame: number; epoch: number; skim: boolean };
  private presentation?: PictureTargetRequest;
  private paneVisible = true;
  private requestedPicture = false;
  private skimFrame?: number;
  private supportsAudioSkim: boolean;
  private audioSkimming = true;
  private audioSkim?: { frame: number; pending: boolean };
  private sendingAudioSkim = false;
  private parkedFrame?: number;
  private parkedPicture?: Picture;
  private acceptedPicture?: Picture;
  private showingTentative = false;
  private clipDrag = false;
  private playing = false;
  private playbackDone?: PromiseWithResolvers<void>;
  private stopping?: Promise<void>;
  private disposed = false;

  constructor(bridge: ViewerBridge, doc: ViewerDocument, events: PreviewEvents,
              present: (picture: Picture, tentative?: TransformPicture, clipDrag?: boolean) => void, wait: () => Promise<void>) {
    this.bridge = bridge; this.events = events; this.present = present; this.wait = wait;
    this.revision = this.pictureRevision = doc.revision; this.duration = doc.snapshot.duration;
    this.supportsAudioSkim = doc.supportsAudioSkim === true;
  }

  private advance() {
    this.generation = (generations.get(this.bridge) ?? 0) + 1;
    generations.set(this.bridge, this.generation);
    return this.generation;
  }

  private draw(picture: Picture) {
    this.acceptedPicture = picture;
    this.showingTentative = false;
    if (!this.clipDrag) this.present(picture);
    this.events.picture(picture.frame, this.playing, picture.revision);
  }

  /** Whether this payload belongs to the current measured presentation. */
  matchesTarget(picture: Picture) {
    return !this.presentation || picture.pictureTargetGeneration === this.presentation.pictureTargetGeneration;
  }

  get pictureTargetGeneration() { return this.presentation?.pictureTargetGeneration; }

  setPictureTarget(pictureTarget?: PictureTarget) {
    if (!this.bridge.setPictureTarget || this.disposed) return;
    this.paneVisible = pictureTarget !== undefined;
    if (!pictureTarget) {
      void this.cancelAudioSkim();
      return;
    }
    const before = this.presentation?.pictureTarget;
    if (before?.kind === pictureTarget.kind && (pictureTarget.kind === 'native' ||
        before.kind === 'fit' && before.width === pictureTarget.width && before.height === pictureTarget.height)) {
      void this.drain();
      return;
    }
    const pictureTargetGeneration = (targetGenerations.get(this.bridge) ?? 0) + 1;
    targetGenerations.set(this.bridge, pictureTargetGeneration);
    const request = this.presentation = { pictureTarget, pictureTargetGeneration };
    if (!this.requestedPicture) {
      // The first seek carries the measured bounds and produces the first raster.
      void this.drain();
      return;
    }
    const epoch = this.epoch;
    void this.bridge.setPictureTarget(request).then(result => {
      if (result === undefined || this.disposed || request !== this.presentation || this.playing || epoch !== this.epoch) return;
      const picture = this.currentPicture(result);
      const frame = this.skimFrame ?? this.parkedFrame;
      if (picture && this.matchesTarget(picture) && picture.frame === frame) {
        if (this.skimFrame === undefined) this.parkedPicture = picture;
        if (this.showingTentative) this.acceptedPicture = picture;
        else this.draw(picture);
      } else if (frame !== undefined) {
        this.queue(frame, this.skimFrame !== undefined);
      }
    }).catch(error => {
      if (!this.disposed && request === this.presentation) this.events.error(error);
    });
    void this.drain();
  }

  private currentPicture(picture?: Picture | null) {
    if (!picture || picture.revision < this.pictureRevision || picture.revision > this.revision) return undefined;
    return picture.revision === this.revision ? picture : { ...picture, revision: this.revision };
  }

  /** The accepted picture shown in the film canvas, when there is no tentative pose over it. */
  get displayedPicture() {
    return this.showingTentative || this.clipDrag ? undefined : this.acceptedPicture;
  }

  get showingClipDrag() { return this.clipDrag; }

  /** Show an isolated drag sample while keeping the accepted film picture ready to restore. */
  showClipDrag(picture?: Picture) {
    if (this.disposed) return;
    if (picture) {
      this.clipDrag = true;
      this.showingTentative = false;
      this.present(picture, undefined, true);
    } else if (this.clipDrag) {
      this.clipDrag = false;
      if (this.acceptedPicture && this.matchesTarget(this.acceptedPicture)) this.present(this.acceptedPicture);
      else if (this.parkedFrame !== undefined) this.queue(this.parkedFrame, false);
    }
  }

  /** Temporary pixels leave the accepted picture, timeline and playback untouched. */
  drawTentative(picture: TransformPicture) {
    if (this.disposed || this.playing || this.clipDrag || !this.matchesTarget(picture) || picture.revision !== this.revision ||
        this.acceptedPicture?.frame !== picture.frame) return false;
    this.showingTentative = true;
    this.present(picture, picture);
    return true;
  }

  clearTentative() {
    if (!this.showingTentative || !this.acceptedPicture || this.disposed) return;
    this.showingTentative = false;
    if (this.matchesTarget(this.acceptedPicture)) this.present(this.acceptedPicture);
    else if (this.parkedFrame !== undefined) this.queue(this.parkedFrame, false);
  }

  private clampFrame(frame: number) {
    return Math.max(0, Math.min(this.duration - 1, frame));
  }

  private queue(frame: number, skim: boolean) {
    this.target = { frame, skim, epoch: this.epoch };
    void this.drain();
  }

  private invalidateSeeks() {
    this.epoch++;
    this.target = undefined;
    this.skimFrame = undefined;
  }

  private cachedParkedPicture() {
    if (this.parkedPicture && this.parkedPicture.frame === this.parkedFrame && this.matchesTarget(this.parkedPicture))
      return this.parkedPicture;
  }

  setAudioSkimming(enabled: boolean) {
    if (this.disposed) return;
    this.audioSkimming = enabled;
    if (!enabled) void this.cancelAudioSkim();
  }

  private async sendAudioSkim(frame: number | null) {
    if (!this.bridge.audition) return;
    const sequence = (auditionSequences.get(this.bridge) ?? 0) + 1;
    auditionSequences.set(this.bridge, sequence);
    const revision = this.revision;
    try {
      await this.bridge.audition(frame === null ? { frame, sequence } : { frame, sequence, revision });
    } catch (error) {
      if (!this.disposed && sequence === auditionSequences.get(this.bridge) && revision === this.revision &&
          !(error instanceof Error && /stale (?:audio )?revision/.test(error.message))) this.events.error(error);
    }
  }

  private async drainAudioSkim() {
    if (this.sendingAudioSkim) return;
    this.sendingAudioSkim = true;
    try {
      while (this.audioSkim?.pending) {
        const cue = this.audioSkim;
        cue.pending = false;
        await this.sendAudioSkim(cue.frame);
      }
    } finally {
      this.sendingAudioSkim = false;
    }
  }

  private cancelAudioSkim() {
    if (!this.audioSkim) return;
    this.audioSkim = undefined;
    // Stop immediately even if an earlier cue has yet to be acknowledged.
    return this.sendAudioSkim(null);
  }

  seek(frame: number, phase: 'scrub' | 'exact') {
    if (this.disposed) return;
    void this.cancelAudioSkim();
    if (this.playing) this.stop();
    if (phase === 'exact' || this.skimFrame !== undefined) this.invalidateSeeks();
    this.parkedFrame = this.clampFrame(frame);
    this.queue(this.parkedFrame, false);
  }

  skim(frame: number) {
    if (this.disposed || this.playing) return;
    const target = this.clampFrame(frame);
    const canAudition = this.audioSkimming && this.supportsAudioSkim && this.paneVisible && this.bridge.audition !== undefined;
    // With no parked raster to restore, a hover at the playhead can still
    // request its picture. A committed seek here would cut off the audition.
    const restoreParked = target === this.parkedFrame &&
      (!canAudition || this.skimFrame === undefined || this.cachedParkedPicture() !== undefined);
    if (restoreParked) this.clearPictureSkim();
    if (canAudition && this.audioSkim?.frame !== target) {
      this.audioSkim = { frame: target, pending: true };
      void this.drainAudioSkim();
    }
    if (restoreParked || target === this.skimFrame) return;
    if (this.skimFrame === undefined) this.invalidateSeeks();
    this.skimFrame = target;
    this.queue(target, true);
  }

  clearSkim() {
    if (this.disposed) return;
    void this.cancelAudioSkim();
    this.clearPictureSkim();
  }

  private clearPictureSkim() {
    if (this.skimFrame === undefined) return;
    this.invalidateSeeks();
    const epoch = this.epoch;
    void this.bridge.clearSkim?.(this.generation).catch(error => {
      if (!this.disposed && epoch === this.epoch) this.events.error(error);
    });
    const parked = this.cachedParkedPicture();
    if (parked) this.draw(parked);
    else if (this.parkedFrame !== undefined) this.queue(this.parkedFrame, false);
  }

  private async drain() {
    if (this.seeking || !this.target || !this.paneVisible) return;
    this.seeking = true;
    try {
      this.events.seeking?.(true);
      while (this.target && !this.disposed && this.paneVisible) {
        const target = this.target;
        this.target = undefined;
        const g = this.advance();
        const presentation = this.presentation;
        this.requestedPicture = true;
        try {
          const picture = this.currentPicture(await this.bridge.seek(target.frame, g, target.skim, presentation));
          if (this.disposed || target.epoch !== this.epoch || !picture || !this.matchesTarget(picture)) continue;
          if (!target.skim) this.parkedPicture = picture;
          this.draw(picture);
        } catch (error) {
          if (!this.disposed && target.epoch === this.epoch && presentation === this.presentation) {
            this.events.error(error, !target.skim && !this.target ? 'parkedPicture' : undefined);
          }
        }
      }
    } finally {
      this.seeking = false;
      if (!this.disposed) this.events.seeking?.(false);
    }
  }

  async play(frame: number, skimFrame = this.skimFrame) {
    if (this.playing || this.disposed || !this.paneVisible) return;
    const start = skimFrame ?? (frame >= this.duration - 1 ? 0 : frame);
    const done = this.playbackDone = Promise.withResolvers<void>();
    void this.runPlayback(start, true);
    await done.promise;
  }

  jump(frame: number) {
    if (this.playing) void this.runPlayback(this.clampFrame(frame), false);
    else this.seek(frame, 'exact');
  }

  private async runPlayback(start: number, announce: boolean) {
    void this.cancelAudioSkim();
    this.invalidateSeeks();
    const g = this.advance();
    this.parkedFrame = start;
    this.playing = true;
    if (announce) this.events.playback(true, start);
    let ended: true | undefined;
    try {
      this.requestedPicture = true;
      await this.bridge.play(start, g, this.presentation);
      while (this.playing && g === this.generation && !this.disposed) {
        const sample = await this.bridge.next(g);
        if (g !== this.generation || this.disposed) break;
        const picture = this.currentPicture(sample.picture);
        if (picture && this.matchesTarget(picture)) {
          this.parkedFrame = picture.frame;
          this.parkedPicture = picture;
          this.draw(picture);
        }
        // Even obsolete target pixels occupy a playback slot once delivered.
        if (sample.picture && (this.presentation || picture)) await this.bridge.presented(sample.picture.frame, g);
        else if (!sample.playing) {
          // The last picture accepted in this run has already been acknowledged.
          if (sample.ended === true && !sample.picture && this.parkedPicture?.generation === g &&
              this.parkedPicture.frame === this.duration - 1) ended = true;
          break;
        } else await this.wait();
      }
    } catch (error) {
      if (!this.disposed && g === this.generation) this.events.error(error);
    } finally {
      if (this.generation === g) this.parkPlayback(ended);
    }
  }

  private stop(ended?: true) {
    void this.cancelAudioSkim();
    this.invalidateSeeks();
    if (!this.playing) return;
    this.playing = false;
    this.playbackDone?.resolve();
    this.playbackDone = undefined;
    if (ended) this.events.playback(false, undefined, ended);
    else this.events.playback(false);
    this.stopping = this.bridge.pause(this.advance()).catch(error => {
      if (!this.disposed) this.events.error(error);
    });
  }

  pause() {
    if (this.skimFrame !== undefined || this.audioSkim) {
      this.clearSkim();
      return;
    }
    this.parkPlayback();
  }

  private parkPlayback(ended?: true) {
    if (!this.playing) return;
    this.stop(ended);
    // A pause before the first playback picture still lands on the start frame.
    if (this.parkedFrame !== undefined && !this.cachedParkedPicture())
      this.queue(this.parkedFrame, false);
  }

  replace(doc: ViewerDocument, parked?: Picture) {
    if (parked && (parked.revision !== doc.revision || parked.frame >= doc.snapshot.duration))
      throw new Error('Cannot install parked picture from another document');
    this.stop(); this.revision = this.pictureRevision = doc.revision; this.duration = doc.snapshot.duration;
    this.supportsAudioSkim = doc.supportsAudioSkim === true;
    this.parkedFrame = parked?.frame;
    this.parkedPicture = parked && this.matchesTarget(parked) ? parked : undefined;
    this.acceptedPicture = undefined;
    this.showingTentative = false;
    if (this.parkedPicture && !this.disposed) this.draw(this.parkedPicture);
    else if (parked && !this.disposed) this.queue(parked.frame, false);
  }

  advanceMetadata(revision: number) {
    this.revision = revision;
    this.parkedPicture = this.currentPicture(this.parkedPicture);
    this.acceptedPicture = this.currentPicture(this.acceptedPicture);
  }

  dispose() {
    this.disposed = true;
    const cancellingAudio = this.cancelAudioSkim();
    this.stop();
    this.parkedPicture = undefined;
    this.acceptedPicture = undefined;
    return cancellingAudio ? Promise.all([cancellingAudio, this.stopping]).then(() => {}) : this.stopping;
  }
}

export function mountPreview(canvas: HTMLCanvasElement, bridge: ViewerBridge, doc: ViewerDocument, events: PreviewEvents) {
  const context = canvas.getContext('2d', { alpha: true });
  if (!context) throw new Error('Preview canvas unavailable');
  return new PreviewController(bridge, doc, events, (picture, tentative, clipDrag) => {
    if (canvas.width !== picture.width) canvas.width = picture.width;
    if (canvas.height !== picture.height) canvas.height = picture.height;
    context.putImageData(imageData(picture), 0, 0);
    if (clipDrag) {
      canvas.dataset.clipDragFrame = String(picture.frame);
      return;
    }
    delete canvas.dataset.clipDragFrame;
    events.rendered?.(picture);
    if (picture.pictureTargetGeneration !== undefined)
      canvas.dataset.pictureTargetGeneration = String(picture.pictureTargetGeneration);
    if (tentative) {
      canvas.dataset.previewGesture = String(tentative.gesture);
      canvas.dataset.previewSequence = String(tentative.sequence);
    } else {
      canvas.dataset.frame = String(picture.frame);
      canvas.dataset.revision = String(picture.revision);
      delete canvas.dataset.previewGesture;
      delete canvas.dataset.previewSequence;
    }
  }, () => new Promise(resolve => requestAnimationFrame(() => resolve())));
}
