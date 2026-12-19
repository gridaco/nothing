import type { Inspection, TimelineController } from '@nothing/host-kit/timeline';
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
  navigation: HTMLElement,
  timeline: TimelineController,
  getSnapshot: () => Inspection,
) {
  const root = createRoot(container);
  const open = new Set(['root']);
  const lastChild = new Map<string, string>();
  const back = navigation.querySelector<HTMLButtonElement>('[data-role=timeline-back]')!;
  const forward = navigation.querySelector<HTMLButtonElement>('[data-role=timeline-forward]')!;
  const scopeName = navigation.querySelector<HTMLElement>('[data-role=timeline-scope-name]')!;
  let snapshot: Inspection | undefined;
  let active: string | undefined;
  let pending = false;
  let disposed = false;
  const enter = (scope: string) => timeline.enter(scope === 'root' ? '' : scope);

  function showDestination(button: HTMLButtonElement, direction: string, destination: ScopeTab | undefined) {
    button.disabled = !destination;
    button.title = destination ? direction + ' to ' + destination.name : direction;
    button.setAttribute('aria-label', button.title);
    button.onclick = destination ? () => { enter(destination.scope); } : null;
  }

  function sync() {
    active = timeline.shownScope;
    snapshot = getSnapshot();
    const { ancestors } = timeline.scopeNavigation;
    for (let i = 1; i < ancestors.length; i++) lastChild.set(ancestors[i - 1].scope, ancestors[i].scope);
    const child = lastChild.get(active);
    const next = child ? timeline.describeTarget({ kind: 'placement', occurrence: child }) : undefined;
    if (child && !next) lastChild.delete(active);
    showDestination(back, 'Back', ancestors.at(-2));
    showDestination(forward, 'Forward', child && next ? { scope: child, name: next.name } : undefined);
    const title = ancestors.at(-1)?.name ?? snapshot.name;
    scopeName.textContent = title;
    scopeName.title = title;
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
  return () => {
    disposed = true;
    unsubscribe();
    back.onclick = forward.onclick = null;
    root.unmount();
  };
}
