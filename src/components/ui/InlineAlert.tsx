import { CircleAlert } from 'lucide-react';
import type { ReactNode } from 'react';

import { cn } from '@/lib/format';

interface InlineAlertProps {
  title: string;
  description: string;
  /** Technical detail, collapsed by default and selectable for copy-paste. */
  details?: string;
  detailsLabel?: string;
  actions?: ReactNode;
  className?: string;
}

export function InlineAlert({
  title,
  description,
  details,
  detailsLabel,
  actions,
  className,
}: InlineAlertProps) {
  return (
    <div
      role="alert"
      className={cn(
        'flex gap-3 rounded-panel border border-deleted/35 bg-deleted/8 px-4 py-3 text-sm',
        className,
      )}
    >
      <CircleAlert aria-hidden="true" className="mt-0.5 size-4 shrink-0 text-deleted" />
      <div className="min-w-0 flex-1 space-y-1.5">
        <p className="font-semibold text-fg">{title}</p>
        <p className="text-fg-muted">{description}</p>
        {details && detailsLabel ? (
          <details className="group/details text-xs">
            <summary className="w-fit cursor-default text-fg-faint hover:text-fg-muted">
              {detailsLabel}
            </summary>
            <pre className="selectable mt-1.5 overflow-x-auto rounded-control bg-canvas px-2.5 py-2 whitespace-pre-wrap text-fg-muted">
              {details}
            </pre>
          </details>
        ) : null}
        {actions ? <div className="flex flex-wrap gap-2 pt-1">{actions}</div> : null}
      </div>
    </div>
  );
}
