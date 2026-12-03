import { formatTimelineTime, parseTimelineTime, type TimelineController, type TimelineTimeUnit } from '@n4/host-kit/timeline';
import { SlidersHorizontalIcon, XIcon } from 'lucide-react';
import { useLayoutEffect, useRef, useState, type KeyboardEvent } from 'react';
import { createRoot } from 'react-dom/client';
import { Button } from './ui/button.tsx';
import { InputGroup, InputGroupAddon, InputGroupButton, InputGroupInput } from './ui/input-group.tsx';
import { NativeSelect } from './ui/native-select.tsx';
import { Popover, PopoverContent, PopoverHeader, PopoverTitle, PopoverTrigger } from './ui/popover.tsx';

interface TimerProps {
  timeline: TimelineController;
  actions?: HTMLElement;
  seek(frame: number): void;
  notice(message: string): void;
}

function TimelineTimer({ timeline, actions, seek, notice }: TimerProps) {
  const [units, setUnits] = useState<TimelineTimeUnit>('milliseconds');
  const [open, setOpen] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  const output = useRef<HTMLOutputElement>(null);
  const frames = units === 'frames';
  const describeDuration = () => {
    const [start, end] = timeline.layout().scope;
    const length = end - start;
    return formatTimelineTime(length, timeline.fps, units) + (frames ? ' frames' : '');
  };

  function writePosition(element: HTMLInputElement) {
    const [start, end] = timeline.layout().scope;
    const frame = timeline.skimFrame ?? timeline.cursor;
    const value = frame < start || frame >= end ? '' :
      formatTimelineTime(frame - start, timeline.fps, units);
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

    const [start, end] = timeline.layout().scope;
    element.blur();
    if (end > start) seek(start + Math.min(frame, end - start - 1));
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
            onChange={event => setUnits(event.currentTarget.value === 'frames' ? 'frames' : 'milliseconds')}>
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
        {actions && <div ref={element => { if (element) element.append(actions); }} />}
      </PopoverContent>
    </Popover>
  );
}

export function mountTimelineTimer(container: HTMLElement, timeline: TimelineController, seek: TimerProps['seek'], notice: TimerProps['notice'], actions?: HTMLElement) {
  const root = createRoot(container);
  root.render(<TimelineTimer timeline={timeline} actions={actions} seek={seek} notice={notice} />);
  return () => root.unmount();
}
