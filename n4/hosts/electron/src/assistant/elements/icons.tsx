import { Check, ChevronDown, ChevronRight, LoaderCircle, X, type IconNode } from 'lucide';
import { createElement } from 'react';

function icon(nodes: IconNode) {
  return function Icon({ className }: { className?: string }) {
    return (
      <svg aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor"
        strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" className={className}>
        {nodes.map(([tag, attributes], index) => createElement(tag, { ...attributes, key: index }))}
      </svg>
    );
  };
}

export const CheckIcon = icon(Check);
export const ChevronDownIcon = icon(ChevronDown);
export const ChevronRightIcon = icon(ChevronRight);
export const Loader2Icon = icon(LoaderCircle);
export const XIcon = icon(X);
