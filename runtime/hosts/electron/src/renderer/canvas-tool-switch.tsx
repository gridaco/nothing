import { MessageSquareIcon, MousePointer2Icon } from 'lucide-react';
import { createRoot } from 'react-dom/client';
import { ToggleGroup, ToggleGroupItem } from './ui/toggle-group.tsx';

export function mountCanvasToolSwitch(container: HTMLElement, change: (comment: boolean) => void) {
  const root = createRoot(container);
  function show(comment: boolean) {
    root.render(
      <ToggleGroup value={[comment ? 'comment' : 'cursor']} aria-label="Canvas mode"
        onValueChange={value => { if (value.length) change(value[0] === 'comment'); }}>
        <ToggleGroupItem value="cursor" data-role="cursor-tool" aria-label="Cursor" aria-keyshortcuts="V" title="Cursor (V)">
          <MousePointer2Icon aria-hidden="true" />
        </ToggleGroupItem>
        <ToggleGroupItem value="comment" data-role="comment-tool" aria-label="Comment" aria-keyshortcuts="C" title="Comment (C)">
          <MessageSquareIcon aria-hidden="true" />
        </ToggleGroupItem>
      </ToggleGroup>,
    );
  }
  show(false);
  return { show, dispose: () => root.unmount() };
}
