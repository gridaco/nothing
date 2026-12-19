import { formatTimelineTime, parseTimelineTime, type TimelineController } from '@nothing/host-kit/timeline';
import type { TimelineMarker } from '@nothing/host-kit/types';
import type { Editor } from '@nothing/host-kit/viewer';
import { SlidersHorizontalIcon, XIcon } from 'lucide-react';
import { useCallback, useLayoutEffect, useRef, useState, useSyncExternalStore, type KeyboardEvent } from 'react';
import { createRoot } from 'react-dom/client';
import { Button } from './ui/button.tsx';
import { InputGroup, InputGroupAddon, InputGroupButton, InputGroupInput } from './ui/input-group.tsx';
import { NativeSelect } from './ui/native-select.tsx';
import { Popover, PopoverContent, PopoverHeader, PopoverTitle, PopoverTrigger } from './ui/popover.tsx';

interface TimerProps {
  timeline: TimelineController;
  editor: Editor;
  notice(message: string): void;
  onError(error: unknown): void;
}

const noMarkers: readonly TimelineMarker[] = [];

function TimelineTimer({ timeline, editor, notice, onError }: TimerProps) {
  const subscribeTimeline = useCallback((changed: () => void) => timeline.subscribe(changed), [timeline]);
  const units = useSyncExternalStore(subscribeTimeline, () => timeline.timeUnit);
  const markers = useSyncExternalStore(subscribeTimeline, () => {
    const current = timeline.markers;
    return timeline.canSetMarker && current.length ? current : noMarkers;
  });
  const directMarkers = markers.filter(marker => !marker.projected);
  const useLabel = useSyncExternalStore(subscribeTimeline, () => {
    const use = timeline.scopeNavigation.currentUse;
    return use ? 'Use ' + use.index + '/' + use.count : '';
  });
  const [open, setOpen] = useState(false);
  const [loopPending, setLoopPending] = useState(false);
  const subscribe = useCallback((changed: () => void) => editor.subscribeState(changed), [editor]);
  const loopPlayback = useSyncExternalStore(subscribe, () => editor.state.loopPlayback);
  const input = useRef<HTMLInputElement>(null);
  const output = useRef<HTMLOutputElement>(null);
  const frames = units === 'frames';
  const describeDuration = () => {
    const [start, end] = timeline.layout().source;
    const length = end - start;
    return formatTimelineTime(length, timeline.fps, units) + (frames ? ' frames' : '');
  };

  function writePosition(element: HTMLInputElement) {
    const { source: [origin, end] } = timeline.layout();
    const skim = timeline.skimFrame;
    const frame = skim ?? timeline.previewFrame;
    const position = skim ?? timeline.playheadPosition;
    const value = frame < origin || frame >= end ? '' :
      formatTimelineTime(position - origin, timeline.fps, units);
    if (element.value !== value) element.value = value;
  }

  function sync() {
    if (input.current && document.activeElement !== input.current) writePosition(input.current);
    if (output.current) {
      const text = describeDuration();
      if (output.current.value !== text) output.current.value = text;
    }
  }

  useLayoutEffect(() => {
    sync();
    return timeline.subscribe(sync);
  }, [units, timeline]);

  function handleKey(event: KeyboardEvent<HTMLInputElement>) {
    if (event.nativeEvent.isComposing || (event.key !== 'Enter' && event.key !== 'Escape')) return;
    event.preventDefault();
    event.stopPropagation();
    const element = event.currentTarget;
    if (event.key === 'Escape') {
      writePosition(element);
      element.blur();
      return;
    }

    const frame = parseTimelineTime(element.value, timeline.fps, units);
    if (frame === undefined) {
      notice(frames ? 'Enter a nonnegative frame number.' : 'Enter a time such as 0:01.500 or 1500 milliseconds.');
      element.select();
      return;
    }

    const { source: [origin, end] } = timeline.layout();
    element.blur();
    if (end > origin) editor.seek(Math.min(end - 1, origin + frame));
  }

  return (
    <Popover open={open} onOpenChange={setOpen}>
      <InputGroup aria-label="Timeline timer">
        <InputGroupInput
          ref={input} autoComplete="off" spellCheck={false} aria-label="Timeline position"
          data-role="timecode" placeholder="—"
          className="w-[15ch] font-mono tabular-nums"
          inputMode={frames ? 'numeric' : 'text'}
          title={frames ? 'Enter a frame and press Enter' : 'Enter a time such as 0:01.500 or 1500 ms, then press Enter'}
          onFocus={event => event.currentTarget.select()}
          onBlur={event => writePosition(event.currentTarget)} onKeyDown={handleKey}
        />
        <InputGroupAddon align="inline-end">
          <PopoverTrigger render={<InputGroupButton size="icon-xs" />}
            data-role="timeline-properties-toggle" aria-label="Timeline properties" title="Timeline properties">
            <SlidersHorizontalIcon aria-hidden="true" />
          </PopoverTrigger>
        </InputGroupAddon>
      </InputGroup>
      <PopoverContent side="top" data-role="timeline-properties">
        <PopoverHeader className="flex-row items-center justify-between">
          <PopoverTitle>Timeline properties</PopoverTitle>
          <Button size="icon-sm" variant="ghost" aria-label="Close timeline properties" onClick={() => setOpen(false)}>
            <XIcon aria-hidden="true" />
          </Button>
        </PopoverHeader>
        <div className="flex items-center justify-between gap-2 text-muted-foreground">
          <label htmlFor="timeline-timer-units">Units</label>
          <NativeSelect id="timeline-timer-units" value={units} data-role="timeline-timer-units"
            onChange={event => timeline.setTimeUnit(event.currentTarget.value === 'frames' ? 'frames' : 'milliseconds')}>
            <option value="milliseconds">Milliseconds</option>
            <option value="frames">Frames</option>
          </NativeSelect>
        </div>
        <div className="flex items-center justify-between gap-2 text-muted-foreground">
          <span id="timeline-duration-label">Duration</span>
          <output ref={element => {
            output.current = element;
            if (element) element.value = describeDuration();
          }} data-role="timeline-duration" aria-labelledby="timeline-duration-label" aria-live="off"
            className="text-popover-foreground tabular-nums" />
        </div>
        {loopPlayback !== undefined && (
          <label className="flex items-center justify-between gap-2 text-muted-foreground" htmlFor="loop-playback">
            Loop Playback
            <input id="loop-playback" data-role="loop-playback" type="checkbox"
              className="size-4 accent-primary aria-disabled:opacity-50"
              checked={loopPlayback} aria-disabled={loopPending}
              onChange={event => {
                if (loopPending) {
                  event.preventDefault();
                  return;
                }
                setLoopPending(true);
                void editor.setLoopPlayback(event.currentTarget.checked).catch(onError)
                  .finally(() => setLoopPending(false));
              }} />
          </label>
        )}
        <div className="flex items-center gap-1" role="group" aria-label="Timeline view">
          <Button variant="outline" size="sm" aria-label="Zoom timeline out" onClick={() => timeline.navigate('wider')}>−</Button>
          <Button variant="outline" size="sm" aria-label="Zoom timeline in" onClick={() => timeline.navigate('closer')}>+</Button>
          <Button variant="outline" size="sm" data-timeline-action="fit" onClick={() => timeline.navigate('fit')}>Fit</Button>
          {useLabel && <Button variant="outline" size="sm" title="Next use of this sequence"
            onClick={() => timeline.navigate('nextUse')}>{useLabel}</Button>}
        </div>
        {directMarkers.length > 0 && (
          <NativeSelect aria-label="Find a marker" data-role="timeline-find-marker" value="" onChange={event => {
            const marker = directMarkers[event.currentTarget.selectedIndex - 1];
            if (marker) {
              setOpen(false);
              editor.openMarkerDetails(marker);
            }
          }}>
            <option value="">Find marker…</option>
            {directMarkers.map((marker, index) => <option key={JSON.stringify([marker.file, marker.id])} value={index}>
              {(marker.label || 'Marker') + ' · ' + formatTimelineTime(marker.start - timeline.scopeZero, timeline.fps, units)}
            </option>)}
          </NativeSelect>
        )}
      </PopoverContent>
    </Popover>
  );
}

export function mountTimelineTimer(container: HTMLElement, props: TimerProps) {
  const root = createRoot(container);
  root.render(<TimelineTimer {...props} />);
  return () => root.unmount();
}
