import { formatElapsedTime, type TimelineController, type TimelineRow } from '@nothing/host-kit/timeline';
import type { LayerRef } from '@nothing/host-kit/types';
import { createElement, Eye, EyeOff, Volume2, VolumeX } from 'lucide';

function button(className: string) {
  const element = document.createElement('button');
  element.type = 'button';
  element.className = className;
  return element;
}

function displayName(row: TimelineRow) {
  const track = row.kind === 'lane' && /^([VA])(\d+)$/.exec(row.label);
  return track ? (track[1] === 'V' ? 'Video ' : 'Audio ') + track[2] : row.label;
}

function createTrackRow(timeline: TimelineController, initial: TimelineRow, hover: (layer: LayerRef | null) => void) {
  const container = document.createElement('div');
  container.className = 'viewer-track-row';
  const label = button('viewer-track-label');
  label.dataset.role = 'timeline-row';
  const disclosure = button('viewer-track-disclosure');
  const toggle = button('viewer-track-toggle');
  toggle.dataset.role = 'timeline-track-toggle';
  container.append(disclosure, label, toggle);
  let row = initial;
  container.onpointerenter = event => {
    if (event.pointerType !== 'touch' && !event.buttons && row.kind === 'layer' && row.target?.kind === 'layer')
      hover(row.target);
  };
  container.onpointerleave = () => hover(null);
  label.onclick = () => {
    if (row.target) timeline.selectTarget(row.target);
    else timeline.selectRow(row.id);
  };
  disclosure.onclick = () => timeline.setRowExpanded(row.id, !row.expanded);
  toggle.onclick = () => { if (row.track) timeline.setTrackEnabled(row.track, !row.track.enabled); };

  return {
    container,
    show(next: TimelineRow, top: number) {
      row = next;
      const name = displayName(row);
      container.style.top = top + 'px';
      container.style.height = row.height + 'px';
      container.style.setProperty('--track-depth', String(row.depth));
      label.dataset.kind = row.kind;
      if (label.textContent !== name) label.textContent = name;
      label.setAttribute('aria-pressed', String(row.selected));
      container.toggleAttribute('data-disabled-track', row.track?.enabled === false);
      const frames = row.keys.map(key => key.at ?? key.frame);
      if (frames.length) {
        label.dataset.keys = frames.join(' ');
        label.setAttribute('aria-label', name + ', keyframes ' + frames.join(', '));
      } else {
        delete label.dataset.keys;
        label.removeAttribute('aria-label');
      }
      const changes = row.clips.flatMap(clip => clip.changedRanges.map(([start, end]) =>
        clip.name + ' ' + formatElapsedTime(start, timeline.fps) + '–' + formatElapsedTime(end, timeline.fps)));
      label.title = [name, ...changes].join('\n');
      if (changes.length) label.setAttribute('aria-description', 'Changed in last save: ' + changes.join(', '));
      else label.removeAttribute('aria-description');
      disclosure.hidden = !row.expandable;
      disclosure.setAttribute('aria-expanded', String(row.expanded));
      disclosure.setAttribute('aria-label', (row.expanded ? 'Collapse ' : 'Expand ') + name);
      toggle.hidden = !row.track?.editable;
      if (row.track?.editable) {
        const { track, enabled } = row.track;
        const video = track.startsWith('V');
        const state = video ? (enabled ? 'shown' : 'hidden') : (enabled ? 'heard' : 'muted');
        if (toggle.dataset.state !== state) {
          const icon = video ? (enabled ? Eye : EyeOff) : (enabled ? Volume2 : VolumeX);
          toggle.replaceChildren(createElement(icon, { 'aria-hidden': 'true' }));
          toggle.dataset.state = state;
        }
        toggle.dataset.track = track;
        toggle.setAttribute('aria-pressed', String(enabled));
        toggle.setAttribute('aria-label', name + (video ? ' visible' : ' audible'));
        toggle.title = (video ? (enabled ? 'Hide ' : 'Show ') : (enabled ? 'Mute ' : 'Unmute ')) + name;
      }
    },
  };
}

export function mountTimelineTracks(panel: HTMLElement, timeline: TimelineController, setHover: (layer: LayerRef | null) => void) {
  const root = panel.querySelector<HTMLElement>('[data-role=timeline-tracks]')!;
  const abort = new AbortController();
  const { signal } = abort;
  let previous: ReturnType<TimelineController['rowLayout']> | undefined;
  const mounted = new Map<string, ReturnType<typeof createTrackRow>>();
  let hovered: string | undefined;

  function hoverRow(id: string, layer: LayerRef | null) {
    if (layer) {
      hovered = id;
      setHover(layer);
    } else if (id === hovered) {
      hovered = undefined;
      setHover(null);
    }
  }

  function update() {
    const layout = timeline.rowLayout();
    if (layout === previous) return;
    previous = layout;
    const active = document.activeElement;
    const focused = active instanceof HTMLButtonElement && root.contains(active) ? active : undefined;
    panel.style.setProperty('--timeline-ruler-height', layout.rulerHeight + 'px');
    const visible = new Set<string>();
    for (const row of layout.rows) {
      const top = row.top - layout.scrollTop;
      if (top >= layout.viewportHeight) break;
      if (top + row.height <= 0) continue;
      const id = JSON.stringify([layout.scope, row.id]);
      visible.add(id);
      let entry = mounted.get(id);
      if (!entry) {
        entry = createTrackRow(timeline, row, layer => hoverRow(id, layer));
        mounted.set(id, entry);
      }
      entry.show(row, top);
    }
    for (const [id, { container }] of mounted) {
      if (visible.has(id)) continue;
      hoverRow(id, null);
      container.remove();
      mounted.delete(id);
    }
    let after: Element | null = null;
    for (const id of visible) {
      const { container } = mounted.get(id)!;
      const next: Element | null = after ? after.nextElementSibling : root.firstElementChild;
      if (container !== next) root.insertBefore(container, next);
      after = container;
    }
    if (focused) {
      const focus = root.contains(focused) && !focused.hidden ? focused : root;
      if (focus !== document.activeElement) focus.focus({ preventScroll: true });
    }
  }

  root.addEventListener('wheel', event => {
    if (event.ctrlKey || event.metaKey || event.shiftKey || Math.abs(event.deltaX) > Math.abs(event.deltaY)) return;
    event.preventDefault();
    const unit = event.deltaMode === WheelEvent.DOM_DELTA_LINE ? timeline.layout().heights.row :
      event.deltaMode === WheelEvent.DOM_DELTA_PAGE ? root.clientHeight : 1;
    timeline.scrollRows(event.deltaY * unit);
  }, { passive: false, signal });
  root.addEventListener('keydown', event => {
    if (event.defaultPrevented || (event.key === 'Enter' && event.target instanceof HTMLButtonElement)) return;
    if (timeline.keyboard(event.key, event.shiftKey, event.metaKey)) event.preventDefault();
  }, { signal });
  update();
  const unsubscribe = timeline.subscribe(update);
  return () => {
    if (hovered !== undefined) hoverRow(hovered, null);
    abort.abort();
    unsubscribe();
    root.replaceChildren();
  };
}
