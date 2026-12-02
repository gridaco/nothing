import { createRoot } from 'react-dom/client';
import { NativeSelect } from './ui/native-select.tsx';

const levels = [0.25, 0.5, 1, 2, 4, 8];

export interface ZoomState {
  level: number;
  fitted: boolean;
}

export function mountPreviewZoom(container: HTMLElement, zoom: { fit(): void; to(level: number): void }) {
  const root = createRoot(container);
  return {
    show({ level, fitted }: ZoomState) {
      const value = fitted ? 'fit' : levels.includes(level) ? String(level) : 'other';
      root.render(
        <NativeSelect
          data-role="zoom" data-level={level} aria-label="Preview zoom"
          title="Preview zoom. Shift+1 fits the picture. Shift+0 shows it at true size." aria-keyshortcuts="Shift+1 Shift+0 Shift+Z"
          value={value}
          onChange={event => {
            if (event.currentTarget.value === 'fit') zoom.fit();
            else zoom.to(Number(event.currentTarget.value));
            event.currentTarget.blur();
          }}
        >
          <option value="fit">Fit</option>
          {levels.map(step => <option key={step} value={step}>{Math.round(step * 100)}%</option>)}
          {value === 'other' && <option value="other" hidden>{Math.round(level * 100)}%</option>}
        </NativeSelect>,
      );
    },
    dispose: () => root.unmount(),
  };
}
