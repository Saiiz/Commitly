import type { ReactNode } from 'react';

import { cn } from '@/lib/format';

export type BadgeTone = 'neutral' | 'accent' | 'warning';

const tones: Record<BadgeTone, string> = {
  neutral: 'border-line text-fg-muted',
  accent: 'border-accent/30 bg-accent-soft text-accent-text',
  warning: 'border-modified/30 text-modified',
};

export function Badge({
  tone = 'neutral',
  children,
  className,
}: {
  tone?: BadgeTone;
  children: ReactNode;
  className?: string;
}) {
  return (
    <span
      className={cn(
        'inline-flex h-6 shrink-0 items-center gap-1.5 rounded-control border px-2 text-xs font-medium whitespace-nowrap',
        tones[tone],
        className,
      )}
    >
      {children}
    </span>
  );
}
