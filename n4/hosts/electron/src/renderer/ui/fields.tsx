import type { ComponentProps } from 'react';

const field = 'w-full min-w-0 rounded-md border border-input bg-transparent px-2 py-1.5 text-xs outline-none transition-colors placeholder:text-muted-foreground focus-visible:border-ring focus-visible:ring-2 focus-visible:ring-ring/40';

export function Input(props: ComponentProps<'input'>) {
  return <input data-slot="input" className={field} {...props} />;
}

export function Textarea(props: ComponentProps<'textarea'>) {
  return <textarea data-slot="textarea" className={field + ' resize-y'} {...props} />;
}
