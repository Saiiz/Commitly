import { useI18n } from '@/lib/i18n/I18nProvider';
import type { LineStats } from '@/lib/ipc';
import { cn } from '@/lib/format';

import { STATUS_LETTERS } from './status';
import type { RowStatus } from './status';

const TONES: Record<RowStatus, string> = {
  added: 'text-added',
  modified: 'text-modified',
  deleted: 'text-deleted',
  renamed: 'text-renamed',
  copied: 'text-renamed',
  typeChanged: 'text-modified',
  untracked: 'text-untracked',
  conflicted: 'text-conflict',
};

/** One-letter status, as in `git status --short`, with its name for screen readers. */
export function StatusBadge({ status, className }: { status: RowStatus; className?: string }) {
  const { t } = useI18n();
  return (
    <span
      className={cn(
        'inline-flex w-4 shrink-0 justify-center font-mono text-xs font-semibold',
        TONES[status],
        className,
      )}
    >
      <span aria-hidden="true">{STATUS_LETTERS[status]}</span>
      <span className="sr-only">{t(`changes.status.${status}`)}</span>
    </span>
  );
}

/** `+12 −3`, or "Binary". Nothing for a change without line changes. */
export function LineCounts({ stats, className }: { stats: LineStats; className?: string }) {
  const { t, locale } = useI18n();
  if (stats.kind === 'binary') {
    return <span className={cn('text-xs text-fg-faint', className)}>{t('changes.binary')}</span>;
  }
  const format = new Intl.NumberFormat(locale);
  return (
    <span className={cn('inline-flex gap-1.5 font-mono text-xs tabular-nums', className)}>
      {stats.added > 0 ? (
        <span className="text-added">
          <span aria-hidden="true">+{format.format(stats.added)}</span>
          <span className="sr-only">{t('changes.linesAdded', { count: stats.added })}</span>
        </span>
      ) : null}
      {stats.deleted > 0 ? (
        <span className="text-deleted">
          <span aria-hidden="true">−{format.format(stats.deleted)}</span>
          <span className="sr-only">{t('changes.linesDeleted', { count: stats.deleted })}</span>
        </span>
      ) : null}
    </span>
  );
}
