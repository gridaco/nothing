// Adapted from https://r.assistant-ui.com/elements-reasoning-panel.json (MIT, see LICENSE).
import { useId, useState } from 'react';
import { ChevronDownIcon } from './icons.tsx';
import { cn } from './styles.ts';

export function ReasoningPanel({ text, streaming }: { text: string; streaming: boolean }) {
  const id = useId();
  const [manualOpen, setManualOpen] = useState<boolean>();
  const open = manualOpen ?? streaming;

  return (
    <div data-slot="reasoning-panel" className="w-full">
      <button type="button" aria-expanded={open} aria-controls={id} onClick={() => setManualOpen(!open)}
        className="text-muted-foreground hover:text-foreground/90 flex items-center gap-1.5 py-1 text-[13.5px] transition-colors">
        {streaming ? 'Thinking…' : 'Done thinking'}
        <ChevronDownIcon className={cn(
          'size-3.5 shrink-0 opacity-60 transition-transform duration-200 motion-reduce:transition-none',
          open && 'rotate-180',
        )} />
      </button>
      <div id={id} hidden={!open} aria-busy={streaming}>
        <div className="flex max-h-40 gap-3 overflow-y-auto overscroll-contain pt-2 pb-1">
          <span aria-hidden="true" className={cn(
            'mt-[7px] size-[5px] shrink-0 rounded-full transition-colors duration-300',
            streaming ? 'animate-pulse bg-blue-500 dark:bg-blue-400 motion-reduce:animate-none' : 'bg-foreground/20',
          )} />
          <p className="text-muted-foreground text-[13px] leading-relaxed whitespace-pre-wrap wrap-anywhere">{text}</p>
        </div>
      </div>
    </div>
  );
}
