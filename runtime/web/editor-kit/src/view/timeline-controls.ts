import { playheadInView } from '../timeline/snap.ts';
import { formatTimelineTime, rulerFrameSpacing } from '../timeline/time.ts';
import type { Clip, FrameRange, TimelineController, TimelineLayout } from '../timeline/index.ts';
import type { TimelineChange } from '../client/types.ts';

function element<K extends keyof HTMLElementTagNameMap>(tag: K, className: string, role?: string) {
  const node = document.createElement(tag);
  node.className = 'nothing-timeline-' + className;
  if (role) node.dataset.role = role;
  return node;
}

export function createTimelineControls(controller: TimelineController, signal: AbortSignal) {
  const root = element('div', 'surface');
  const plot = element('div', 'plot');
  const canvas = element('canvas', 'canvas', 'timeline');
  const playhead = element('div', 'playhead-wrap');
  const skimFrame = element('div', 'skim-frame', 'skim-frame');
  const editSnap = element('div', 'edit-snap', 'edit-snap');
  const skimmer = element('div', 'skimmer', 'skimmer');
  const handle = element('div', 'playhead', 'playhead');
  let changeCue: HTMLDivElement | undefined;

  canvas.tabIndex = 0;
  canvas.setAttribute('role', 'slider');
  canvas.setAttribute('aria-label', 'Timeline playhead');
  canvas.setAttribute('aria-orientation', 'horizontal');
  canvas.setAttribute(
    'aria-description',
    'Drag the ruler to scrub. Double-click a scene or composition to open it. Left and right arrows step a frame.',
  );
  playhead.setAttribute('aria-hidden', 'true');
  skimFrame.hidden = true;
  skimFrame.setAttribute('aria-hidden', 'true');
  editSnap.hidden = true;
  editSnap.setAttribute('aria-hidden', 'true');
  skimmer.hidden = true;
  skimmer.setAttribute('aria-hidden', 'true');
  playhead.append(handle);
  plot.append(canvas, skimFrame, editSnap, skimmer, playhead);
  root.append(plot);

  function positionCue(cue: HTMLElement, view: TimelineLayout) {
    cue.replaceChildren();
    const { bodyTop } = view;
    const rulerTop = bodyTop - view.heights.ruler;
    function add(ranges: FrameRange[], top: number, bottom: number, clip?: Clip) {
      if (bottom <= top) return;
      for (const range of ranges) {
        const bounds = controller.markBounds(range, clip);
        if (!bounds) continue;
        const ring = element('div', 'change-ring');
        ring.style.left = (bounds[0] - view.gutter) + 'px';
        ring.style.width = (bounds[1] - bounds[0]) + 'px';
        ring.style.top = (top - rulerTop) + 'px';
        ring.style.height = (bottom - top) + 'px';
        cue.append(ring);
      }
    }
    add(view.rulerChanges, Math.max(rulerTop, bodyTop - 6), bodyTop);
    for (const row of view.rows) {
      for (const clip of row.clips) {
        add(clip.changedRanges, Math.max(bodyTop, row.top + 3), row.top + row.height - 3, clip);
      }
    }
  }

  function flashChanges(change?: TimelineChange) {
    changeCue?.remove();
    changeCue = undefined;
    if (!change || (change.kind === 'known' && !change.occurrences.length)) return;
    const cue = element('div', 'change-cue');
    cue.setAttribute('aria-hidden', 'true');
    positionCue(cue, controller.layout());
    changeCue = cue;
    cue.addEventListener('animationend', () => {
      cue.remove();
      if (changeCue === cue) changeCue = undefined;
    }, { once: true, signal });
    plot.insertBefore(cue, skimmer);
  }

  function layout(view: TimelineLayout) {
    if (changeCue) positionCue(changeCue, view);
    root.style.setProperty('--nothing-timeline-gutter', view.gutter + 'px');
  }

  function cursor(view: TimelineLayout) {
    const frame = controller.previewFrame;
    const position = controller.playheadPosition;
    const ended = controller.completedPlayback;
    const unit = controller.timeUnit;
    const display = formatTimelineTime(position, controller.fps, unit);
    const spoken = unit === 'frames' ? 'Frame ' + display : display;
    const [first, last] = view.visible;
    playhead.hidden = !playheadInView(position, frame, view);
    playhead.toggleAttribute('data-snapped', !playhead.hidden && (controller.skimSnappedToPlayhead || controller.scrubSnapped));
    playhead.toggleAttribute('data-at-right-edge', ended && position === last);
    playhead.style.transform = `translateX(${controller.frameToX(position) - view.gutter}px)`;
    canvas.setAttribute('aria-valuemin', String(view.source[0]));
    canvas.setAttribute('aria-valuemax', String(view.source[1] - 1));
    canvas.setAttribute('aria-valuenow', String(frame));
    canvas.setAttribute('aria-valuetext', ended ? 'End of film, ' + spoken : spoken);
    const snap = controller.editSnapFrame;
    editSnap.hidden = snap === undefined || snap < first || snap > last;
    if (!editSnap.hidden && snap !== undefined) {
      const right = Math.max(0, view.width - view.gutter - 1);
      const x = Math.min(controller.frameToX(snap) - view.gutter, right);
      editSnap.style.transform = `translateX(${x}px)`;
    }
  }

  function skim(view: TimelineLayout, position: number | null) {
    const [first, last] = view.visible;
    const frame = controller.skimFrame;
    const boundary = controller.skimBoundary;
    const hover = frame === null ? null : Math.max(view.source[0], Math.min(boundary ?? position ?? frame, view.source[1]));
    skimmer.hidden = hover === null || hover < first || hover > last;
    skimmer.toggleAttribute('data-snapped', boundary !== null);
    if (hover !== null) {
      const x = controller.frameToX(hover) - view.gutter;
      const right = Math.max(0, view.width - view.gutter - 1);
      skimmer.style.transform = `translateX(${Math.min(x, right)}px)`;
    }
    const showFrame = !skimmer.hidden && frame !== null && view.pixelsPerFrame >= rulerFrameSpacing;
    skimFrame.hidden = !showFrame;
    if (showFrame) {
      const left = controller.frameToX(Math.max(first, frame)) - view.gutter;
      const right = controller.frameToX(Math.min(last, frame + 1)) - view.gutter;
      skimFrame.style.left = left + 'px';
      skimFrame.style.width = Math.max(0, right - left) + 'px';
    }
  }

  return { root, plot, canvas, handle, layout, cursor, skim, flashChanges };
}
