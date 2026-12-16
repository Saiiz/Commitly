import { useId } from 'react';
import type { ReactNode } from 'react';

import { cn } from '@/lib/format';

interface PaneProps {
  title: string;
  /** Extra header content, such as a count or actions. */
  meta?: ReactNode;
  children: ReactNode;
  className?: string;
}

/** A titled region of the workspace. Panes are separated by hairlines, not cards. */
export function Pane({ title, meta, children, className }: PaneProps) {
  const headingId = useId();
  return (
    <section aria-labelledby={headingId} className={cn('flex min-h-0 min-w-0 flex-col', className)}>
      <header className="flex h-10 shrink-0 items-center gap-2 border-b border-line px-4">
        <h2 id={headingId} className="text-sm font-semibold text-fg">
          {title}
        </h2>
        {meta}
      </header>
      <div className="flex min-h-0 flex-1 flex-col overflow-auto [container-type:size]">
        {children}
      </div>
    </section>
  );
}
