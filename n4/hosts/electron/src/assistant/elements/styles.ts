// Surface and type styles from https://r.assistant-ui.com/elements-surfaces.json (MIT, see LICENSE).
export const paper = 'bg-background border border-border/60 dark:bg-popover';
export const mono = 'font-mono text-[11px] tracking-tight';

export function cn(...classes: (string | false | undefined)[]) {
  return classes.filter(Boolean).join(' ');
}
