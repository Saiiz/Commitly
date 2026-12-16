import { cn } from '@/lib/format';

/**
 * The Commitly mark: a branch line with a past commit and the next commit to
 * make. Decorative wherever the product name is already present in text.
 */
export function CommitlyMark({ className }: { className?: string }) {
  return (
    <svg aria-hidden="true" viewBox="0 0 24 24" className={cn('size-6', className)}>
      <line x1="12" y1="0" x2="12" y2="10" stroke="var(--line-strong)" strokeWidth="1.75" />
      <circle cx="12" cy="5.5" r="2" fill="var(--fg-faint)" />
      <circle cx="12" cy="15" r="5" fill="none" stroke="var(--accent)" strokeWidth="2.25" />
    </svg>
  );
}
