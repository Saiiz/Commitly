import type { ReactNode } from 'react';

import { cn } from '@/lib/format';

interface EmptyStateProps {
  icon: ReactNode;
  title: string;
  description: string;
  children?: ReactNode;
  className?: string;
}

export function EmptyState({ icon, title, description, children, className }: EmptyStateProps) {
  return (
    <div
      className={cn(
        'flex flex-1 flex-col items-center px-8 pt-[min(24cqh,180px)] pb-8 text-center',
        className,
      )}
    >
      <div
        aria-hidden="true"
        className="mb-4 flex size-10 items-center justify-center rounded-full border border-dashed border-line-strong text-fg-faint"
      >
        {icon}
      </div>
      <p className="text-base font-medium text-fg">{title}</p>
      <p className="mt-1 max-w-[34ch] text-sm text-fg-muted">{description}</p>
      {children ? <div className="mt-5">{children}</div> : null}
    </div>
  );
}
