import type { ReactNode } from 'react';

import { cn } from '@/lib/format';

import { Kbd } from './Kbd';

interface TooltipProps {
  label: string;
  shortcut?: string;
  side?: 'right' | 'bottom';
  children: ReactNode;
}

const placement = {
  right: 'left-full top-1/2 ml-2.5 -translate-y-1/2',
  bottom: 'top-full right-0 mt-2',
} as const;

/**
 * Visual hint for icon-only controls. It is hidden from assistive technologies
 * because the control itself carries the same text as its aria-label.
 */
export function Tooltip({ label, shortcut, side = 'bottom', children }: TooltipProps) {
  return (
    <span className="group/tooltip relative inline-flex">
      {children}
      <span
        aria-hidden="true"
        className={cn(
          'pointer-events-none absolute z-50 flex items-center gap-2 rounded-control border border-line bg-raised px-2 py-1 text-xs whitespace-nowrap text-fg shadow-overlay',
          'opacity-0 transition-opacity duration-150',
          'group-hover/tooltip:opacity-100 group-hover/tooltip:delay-300 group-has-focus-visible/tooltip:opacity-100',
          placement[side],
        )}
      >
        {label}
        {shortcut ? <Kbd>{shortcut}</Kbd> : null}
      </span>
    </span>
  );
}
