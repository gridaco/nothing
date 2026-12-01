import { nativeTheme, type BrowserWindow } from 'electron';

/**
 * The colour a window shows before its page paints, in the system's light or
 * dark appearance. It is the background of viewer.css, so a window opens and
 * resizes without a flash of the other scheme.
 */
export function windowBackground() {
  return nativeTheme.shouldUseDarkColors ? '#121212' : '#fbfbfb';
}

/** Keeps a window's background in the system's appearance as the system switches. */
export function followAppearance(win: BrowserWindow) {
  const update = () => {
    if (!win.isDestroyed()) win.setBackgroundColor(windowBackground());
  };
  nativeTheme.on('updated', update);
  win.once('closed', () => nativeTheme.off('updated', update));
}
