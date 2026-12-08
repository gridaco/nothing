import { headerHeight } from '../timeline/index.ts';
import { playheadInView } from '../timeline/snap.ts';
import { formatElapsedTime, formatTimelineTime, rulerFrameSpacing } from '../timeline/time.ts';
import type { Clip, FrameRange, Row, TimelineAction, TimelineController, TimelineLayout } from '../timeline/index.ts';
import type { TimelineChange } from '../client/types.ts';

function element<K extends keyof HTMLElementTagNameMap>(tag: K, className: string, role?: string) {
  const node = document.createElement(tag);
  node.className = 'n4-timeline-' + className;
  if (role) node.dataset.role = role;
  return node;
}

function rowLabel(row: Row) {
  if (row.kind !== 'lane') return row.label;
  const track = /^([VA])(\d+)$/.exec(row.label);
  if (!track) return row.label;
  return (track[1] === 'V' ? 'Video ' : 'Audio ') + track[2];
}

// Shapes from Lucide (ISC licence), drawn on a 24-unit grid.
const speaker = 'M11 4.702a.705.705 0 0 0-1.203-.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997.413l3.383 3.384A.705.705 0 0 0 11 19.298z';
const icons = {
  shown: ['M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0',
    'M15 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0'],
  hidden: ['M10.733 5.076a10.744 10.744 0 0 1 11.205 6.575 1 1 0 0 1 0 .696 10.747 10.747 0 0 1-1.444 2.49',
    'M14.084 14.158a3 3 0 0 1-4.242-4.242', 'M17.479 17.499a10.75 10.75 0 0 1-15.417-5.151 1 1 0 0 1 0-.696 10.75 10.75 0 0 1 4.446-5.143',
    'm2 2 20 20'],
  heard: [speaker, 'M16 9a5 5 0 0 1 0 6', 'M19.364 18.364a9 9 0 0 0 0-12.728'],
  muted: [speaker, 'm22 9-6 6', 'm16 9 6 6'],
};

function icon(paths: string[]) {
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  svg.setAttribute('viewBox', '0 0 24 24');
  svg.setAttribute('aria-hidden', 'true');
  for (const d of paths) {
    const path = document.createElementNS('http://www.w3.org/2000/svg', 'path');
    path.setAttribute('d', d);
    svg.append(path);
  }
  return svg;
}

export function createTimelineControls(controller: TimelineController, signal: AbortSignal) {
  const root = element('div', 'surface');
  const header = element('div', 'header');
  const breadcrumb = element('div', 'breadcrumb');
  const actions = element('div', 'actions');
  const sidebar = element('div', 'sidebar', 'timeline-sidebar');
  const time = element('output', 'time', 'timeline-time');
  const labels = element('div', 'labels');
  const trackControls = element('div', 'track-controls');
  const plot = element('div', 'plot');
  const canvas = element('canvas', 'canvas', 'timeline');
  const playhead = element('div', 'playhead-wrap');
  const skimFrame = element('div', 'skim-frame', 'skim-frame');
  const editSnap = element('div', 'edit-snap', 'edit-snap');
  const skimmer = element('div', 'skimmer', 'skimmer');
  const handle = element('div', 'playhead', 'playhead');
  const rows = new Map<string, HTMLButtonElement>();
  // One switch for each lane the editor can turn off.
  const toggles = new Map<string, HTMLButtonElement>();
  let changeCue: HTMLDivElement | undefined;

  const up = element('button', 'action');
  up.textContent = '‹';
  up.setAttribute('aria-label', 'Back to parent timeline');
  up.title = 'Back to parent timeline';
  function bindAction(button: HTMLButtonElement, action: TimelineAction) {
    button.type = 'button';
    button.dataset.timelineAction = action;
    button.addEventListener('click', () => controller.navigate(action), { signal });
  }
  bindAction(up, 'up');
  const buttons = new Map<TimelineAction, HTMLButtonElement>();
  for (const [action, name] of [
    ['nextUse', 'Next use of this sequence'],
    ['wider', 'Zoom out'],
    ['closer', 'Zoom in'],
    ['fit', 'Fit timeline'],
  ] as const) {
    const button = element('button', 'action');
    button.setAttribute('aria-label', name);
    button.title = name;
    bindAction(button, action);
    buttons.set(action, button);
    actions.append(button);
  }
  time.setAttribute('aria-label', 'Project time');
  time.setAttribute('aria-live', 'off');
  canvas.tabIndex = 0;
  canvas.setAttribute('role', 'slider');
  canvas.setAttribute('aria-label', 'Timeline playhead');
  canvas.setAttribute('aria-orientation', 'horizontal');
  canvas.setAttribute(
    'aria-description',
    'Drag the ruler to scrub. Double-click a clip to open it. Left and right arrows step a frame.',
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
  sidebar.append(time, labels, trackControls);
  header.append(up, breadcrumb, actions);
  root.append(header, sidebar, plot);

  function positionCue(cue: HTMLElement, view: TimelineLayout) {
    cue.replaceChildren();
    const { bodyTop } = view;
    function add(ranges: FrameRange[], top: number, bottom: number, clip?: Clip) {
      if (bottom <= top) return;
      for (const range of ranges) {
        const bounds = controller.markBounds(range, clip);
        if (!bounds) continue;
        const ring = element('div', 'change-ring');
        ring.style.left = (bounds[0] - view.gutter) + 'px';
        ring.style.width = (bounds[1] - bounds[0]) + 'px';
        ring.style.top = (top - headerHeight) + 'px';
        ring.style.height = (bottom - top) + 'px';
        cue.append(ring);
      }
    }
    add(view.rulerChanges, Math.max(headerHeight, bodyTop - 6), bodyTop);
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
    const { bodyTop } = view;
    if (changeCue) positionCue(changeCue, view);
    root.style.setProperty('--n4-timeline-gutter', view.gutter + 'px');
    root.style.setProperty('--n4-timeline-header', headerHeight + 'px');
    root.style.setProperty('--n4-timeline-ruler-height', view.heights.ruler + 'px');
    up.hidden = !view.scopePath;
    breadcrumb.textContent = view.breadcrumb;
    breadcrumb.title = view.breadcrumb;
    for (const [action, button] of buttons) {
      const item = view.buttons.find((candidate) => candidate.action === action);
      button.hidden = !item;
      if (!item) continue;
      button.textContent = item.label;
      button.style.width = item.width + 'px';
    }
    const focused = document.activeElement;
    const switched = new Set<string>();
    for (const lane of view.rows) {
      if (!lane.track?.editable) continue;
      switched.add(lane.id);
      let toggle = toggles.get(lane.id);
      if (!toggle) {
        toggle = element('button', 'track-toggle', 'timeline-track-toggle');
        toggle.type = 'button';
        toggle.addEventListener('click', () => controller.toggleTrack(lane.id), { signal });
        toggles.set(lane.id, toggle);
        trackControls.append(toggle);
      }
      const { enabled, track } = lane.track;
      toggle.dataset.track = track;
      const toggleHeight = Math.min(lane.height, 24);
      toggle.style.height = toggleHeight + 'px';
      toggle.style.top = lane.top - bodyTop + (lane.height - toggleHeight) / 2 + 'px';
      // A picture track is shown or hidden, a sound track heard or muted.
      const picture = track.startsWith('V');
      const state = picture ? (enabled ? 'shown' : 'hidden') : (enabled ? 'heard' : 'muted');
      if (toggle.dataset.state !== state) {
        toggle.dataset.state = state;
        toggle.replaceChildren(icon(icons[state]));
      }
      const name = rowLabel(lane);
      toggle.title = (picture ? (enabled ? 'Hide ' : 'Show ') : (enabled ? 'Mute ' : 'Unmute ')) + name;
      toggle.setAttribute('aria-label', name + (picture ? ' visible' : ' audible'));
      toggle.setAttribute('aria-pressed', String(enabled));
    }
    for (const [id, toggle] of toggles) {
      if (switched.has(id)) continue;
      if (toggle === focused) canvas.focus({ preventScroll: true });
      toggles.delete(id);
      toggle.remove();
    }
    const visible = new Set(view.rows.map((row) => row.id));
    for (const [id, button] of rows) {
      if (visible.has(id)) continue;
      if (button === focused) canvas.focus({ preventScroll: true });
      rows.delete(id);
      button.remove();
    }
    let previous: HTMLButtonElement | undefined;
    for (const row of view.rows) {
      let button = rows.get(row.id);
      if (!button) {
        button = element('button', 'row', 'timeline-row');
        button.type = 'button';
        button.addEventListener('click', () => controller.selectRow(row.id), { signal });
        rows.set(row.id, button);
      }
      // Keep focused buttons in place. Reinsert only when the order changes.
      const next = previous ? previous.nextElementSibling : labels.firstElementChild;
      if (next !== button) labels.insertBefore(button, next);
      previous = button;
      button.style.top = (row.top - bodyTop) + 'px';
      button.style.height = row.height + 'px';
      button.style.paddingLeft = (10 + 12 * row.depth) + 'px';
      button.dataset.kind = row.kind;
      // The frames its key marks are drawn at, for a test and for a reader that cannot see the plot.
      if (row.kind === 'property') button.dataset.keys = row.keys.map(key => key.at ?? key.frame).join(' ');
      button.dataset.trackEditable = String(!!row.track?.editable);
      button.dataset.trackDisabled = String(row.track?.enabled === false);
      if (row.expandable) button.setAttribute('aria-expanded', String(row.expanded));
      else button.removeAttribute('aria-expanded');
      const label = rowLabel(row);
      if (button.textContent !== label) button.textContent = label;
      const edits = row.clips.filter(clip => clip.changedRanges.length).map(clip =>
        clip.placement.name + ' ' + clip.changedRanges.map(([start, end]) =>
          formatElapsedTime(start, controller.fps) + '–' + formatElapsedTime(end, controller.fps)).join(', '));
      button.title = label;
      if (edits.length) button.setAttribute('aria-description', 'Changed in last save: ' + edits.join(', '));
      else button.removeAttribute('aria-description');
    }
    // Moving a DOM node can drop focus even when the row is still visible.
    if (focused instanceof HTMLButtonElement && document.activeElement !== focused &&
        labels.contains(focused)) focused.focus({ preventScroll: true });
  }

  function selection() {
    for (const row of controller.layout().rows) {
      rows.get(row.id)?.setAttribute('aria-pressed', String(row.selected || controller.selection?.id === row.id));
    }
  }

  function cursor(view: TimelineLayout) {
    const frame = controller.cursor;
    const position = controller.playheadPosition;
    const ended = position !== frame;
    const unit = controller.timeUnit;
    const display = formatTimelineTime(position, controller.fps, unit);
    const spoken = unit === 'frames' ? 'Frame ' + display : display;
    time.value = display;
    const [first, last] = view.visible;
    playhead.hidden = !playheadInView(position, frame, view);
    playhead.toggleAttribute('data-snapped', !playhead.hidden && (controller.skimSnappedToPlayhead || controller.scrubSnapped));
    playhead.toggleAttribute('data-at-right-edge', ended && position === last);
    playhead.style.transform = `translateX(${controller.frameToX(position) - view.gutter}px)`;
    canvas.setAttribute('aria-valuemin', '0');
    canvas.setAttribute('aria-valuemax', String(controller.duration - 1));
    canvas.setAttribute('aria-valuenow', String(frame));
    canvas.setAttribute('aria-valuetext', ended ? 'End of film, ' + spoken : spoken);
    const snap = controller.placementSnapFrame;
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
    const hover = frame === null ? null : Math.min(boundary ?? position ?? frame, view.scope[1]);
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

  return { root, plot, canvas, handle, layout, selection, cursor, skim, flashChanges };
}
