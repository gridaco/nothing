import type { Inspection, TimelineController } from '@n4/host-kit/timeline';
import { useLayoutEffect, useRef } from 'react';
import { createRoot } from 'react-dom/client';
import { Tabs, TabsList, TabsTrigger } from './ui/tabs.tsx';

interface ScopeTab {
  scope: string;
  name: string;
}

function ScopeTabs({ tabs, active, panel, onChange }: {
  tabs: ScopeTab[];
  active: string;
  panel: HTMLElement;
  onChange(scope: string): void;
}) {
  const selected = useRef<HTMLButtonElement>(null);
  useLayoutEffect(() => {
    const tab = selected.current;
    if (!tab) return;
    panel.setAttribute('aria-labelledby', tab.id);
    tab.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  }, [active, panel]);

  return (
    <Tabs value={active} onValueChange={value => { if (typeof value === 'string') onChange(value); }}
      className="min-w-0">
      <TabsList activateOnFocus={false} aria-label="Open compositions" className="max-w-full justify-start overflow-x-auto [scrollbar-width:none]">
        {tabs.map(({ scope, name }) => (
          <TabsTrigger key={scope} value={scope} ref={scope === active ? selected : undefined}
            aria-controls={panel.id} title={name} className="block max-w-44 flex-none truncate">
            {name}
          </TabsTrigger>
        ))}
      </TabsList>
    </Tabs>
  );
}

export function mountScopeTabs(
  container: HTMLElement,
  panel: HTMLElement,
  timeline: TimelineController,
  getSnapshot: () => Inspection,
) {
  const root = createRoot(container);
  const open = new Set(['root']);
  let snapshot: Inspection | undefined;
  let active: string | undefined;
  let pending = false;
  let disposed = false;
  const enter = (scope: string) => timeline.enter(scope === 'root' ? '' : scope);

  function sync() {
    active = timeline.shownScope;
    snapshot = getSnapshot();
    open.add(active);
    const tabs: ScopeTab[] = [];
    for (const scope of open) {
      const name = scope === 'root' ? snapshot.name : timeline.describeTarget({ kind: 'placement', occurrence: scope })?.name;
      if (name !== undefined) tabs.push({ scope, name });
      else open.delete(scope);
    }
    root.render(<ScopeTabs tabs={tabs} active={active} panel={panel} onChange={enter} />);
  }

  sync();
  const unsubscribe = timeline.subscribe(() => {
    // Scope and placement changes can arrive separately while a snapshot is installed.
    if (pending || (timeline.shownScope === active && getSnapshot() === snapshot)) return;
    pending = true;
    queueMicrotask(() => {
      pending = false;
      if (!disposed) sync();
    });
  });
  return () => { disposed = true; unsubscribe(); root.unmount(); };
}
