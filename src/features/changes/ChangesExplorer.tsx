import { CircleCheck, FilePlus2, Folder, TriangleAlert } from 'lucide-react';
import { useEffect, useId } from 'react';
import type { KeyboardEvent, MouseEvent } from 'react';

import { Button } from '@/components/ui/Button';
import { EmptyState } from '@/components/ui/EmptyState';
import { InlineAlert } from '@/components/ui/InlineAlert';
import { Spinner } from '@/components/ui/Spinner';
import { useI18n } from '@/lib/i18n/I18nProvider';
import type { HeadState } from '@/lib/ipc';

import { LineCounts, StatusBadge } from './StatusBadge';
import { splitPath } from './status';
import type { ChangeRow, ChangeSection } from './status';
import type { RepositoryStatusState } from './useRepositoryStatus';

interface ChangesExplorerProps {
  head: HeadState;
  state: RepositoryStatusState;
  sections: ChangeSection[];
  /** Every row of `sections`, in order. */
  rows: ChangeRow[];
  selected: ChangeRow | null;
  onSelect: (row: ChangeRow) => void;
  /** Enter on a row: move to its details. */
  onOpen: () => void;
}

/**
 * The changed files, grouped by section. One focusable list: arrows, Home and
 * End move the selection, which the details pane follows.
 */
export function ChangesExplorer({
  head,
  state,
  sections,
  rows,
  selected,
  onSelect,
  onOpen,
}: ChangesExplorerProps) {
  const { t } = useI18n();
  const { status, loading, error } = state;

  if (!status) {
    if (error) return <ReadError state={state} />;
    return (
      <div role="status" className="flex items-center gap-2.5 px-4 py-4 text-sm text-fg-muted">
        {loading ? <Spinner /> : null}
        {t('changes.loading')}
      </div>
    );
  }

  return (
    <>
      {error ? <ReadError state={state} /> : null}
      <StatusNotices
        shown={status.entries.length}
        total={status.totalEntries}
        collapsed={status.untrackedCollapsed}
        countsAvailable={status.countsAvailable}
      />
      {rows.length === 0 ? (
        head.kind === 'unborn' ? (
          <EmptyState
            icon={<FilePlus2 className="size-4" />}
            title={t('changes.emptyTitle')}
            description={t('changes.emptyBody')}
          />
        ) : (
          <EmptyState
            icon={<CircleCheck className="size-4" />}
            title={t('changes.cleanTitle')}
            description={t('changes.cleanBody')}
          />
        )
      ) : (
        <ChangeList
          sections={sections}
          rows={rows}
          selected={selected}
          onSelect={onSelect}
          onOpen={onOpen}
        />
      )}
    </>
  );
}

function ReadError({ state }: { state: RepositoryStatusState }) {
  const { t } = useI18n();
  if (!state.error) return null;
  return (
    <div className="border-b border-line p-3">
      <InlineAlert
        title={t('changes.readError')}
        description={t(`error.${state.error.code}`)}
        details={state.error.message}
        detailsLabel={t('error.details')}
        actions={
          <Button size="sm" onClick={state.reload} loading={state.loading}>
            {t('changes.retry')}
          </Button>
        }
      />
    </div>
  );
}

function StatusNotices({
  shown,
  total,
  collapsed,
  countsAvailable,
}: {
  shown: number;
  total: number;
  collapsed: boolean;
  countsAvailable: boolean;
}) {
  const { t, locale } = useI18n();
  const notices: string[] = [];
  if (shown < total) {
    const format = new Intl.NumberFormat(locale);
    notices.push(
      t('changes.truncated', { shown: format.format(shown), total: format.format(total) }),
    );
  }
  if (collapsed) notices.push(t('changes.collapsed'));
  if (!countsAvailable) notices.push(t('changes.countsUnavailable'));
  if (notices.length === 0) return null;

  return (
    <div role="status" className="space-y-1 border-b border-line px-4 py-2.5 text-xs text-fg-muted">
      {notices.map((notice) => (
        <p key={notice} className="flex gap-2">
          <TriangleAlert aria-hidden="true" className="mt-px size-3.5 shrink-0 text-modified" />
          {notice}
        </p>
      ))}
    </div>
  );
}

function ChangeList({
  sections,
  rows,
  selected,
  onSelect,
  onOpen,
}: Pick<ChangesExplorerProps, 'sections' | 'rows' | 'selected' | 'onSelect' | 'onOpen'>) {
  const { t } = useI18n();
  const baseId = useId();
  const optionId = (row: ChangeRow) => `${baseId}-${row.key}`;
  const activeId = selected ? optionId(selected) : undefined;

  useEffect(() => {
    if (activeId) document.getElementById(activeId)?.scrollIntoView({ block: 'nearest' });
  }, [activeId]);

  function onKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    const index = selected ? rows.findIndex((row) => row.key === selected.key) : -1;
    let next: number;
    switch (event.key) {
      case 'ArrowDown':
        next = index === -1 ? 0 : index + 1;
        break;
      case 'ArrowUp':
        next = index === -1 ? rows.length - 1 : index - 1;
        break;
      case 'Home':
        next = 0;
        break;
      case 'End':
        next = rows.length - 1;
        break;
      case 'Enter':
        if (selected) {
          event.preventDefault();
          onOpen();
        }
        return;
      default:
        return;
    }
    event.preventDefault();
    const row = rows[Math.min(Math.max(next, 0), rows.length - 1)];
    if (row) onSelect(row);
  }

  // One handler for every row: rows are options of the list, which owns
  // keyboard focus (`aria-activedescendant`).
  function onClick(event: MouseEvent<HTMLDivElement>) {
    if (!(event.target instanceof Element)) return;
    const key = event.target.closest<HTMLElement>('[role="option"]')?.dataset.key;
    const row = rows.find((candidate) => candidate.key === key);
    if (row) onSelect(row);
  }

  return (
    <div
      role="listbox"
      tabIndex={0}
      aria-label={t('changes.listLabel')}
      aria-activedescendant={activeId}
      onKeyDown={onKeyDown}
      onClick={onClick}
      // With an active row, focus is drawn on that row (sticky section headers
      // would hide part of an outline around the whole list).
      className="group/list flex-1 pb-2 focus-visible:outline-offset-[-2px] [&[aria-activedescendant]]:outline-none"
    >
      {sections.map((section) => {
        const labelId = `${baseId}-${section.id}`;
        return (
          <div key={section.id} role="group" aria-labelledby={labelId}>
            <div
              id={labelId}
              className="sticky top-0 z-10 flex h-8 items-center gap-2 bg-surface px-4 text-xs font-medium text-fg-muted"
            >
              {t(`changes.section.${section.id}`)}
              <span className="font-mono text-fg-faint">{section.rows.length}</span>
            </div>
            {section.rows.map((row) => (
              <ChangeRowView
                key={row.key}
                id={optionId(row)}
                row={row}
                selected={row.key === selected?.key}
              />
            ))}
          </div>
        );
      })}
    </div>
  );
}

function ChangeRowView({ id, row, selected }: { id: string; row: ChangeRow; selected: boolean }) {
  const { t } = useI18n();
  const { entry } = row;
  const { name, directory } = splitPath(entry.path);
  return (
    <div
      id={id}
      role="option"
      aria-selected={selected}
      data-key={row.key}
      title={entry.originalPath ? `${entry.originalPath} → ${entry.path}` : entry.path}
      className="flex h-8 items-center gap-2.5 px-4 [contain-intrinsic-size:auto_2rem] [content-visibility:auto] group-focus-visible/list:aria-selected:outline-2 group-focus-visible/list:aria-selected:-outline-offset-2 group-focus-visible/list:aria-selected:outline-accent hover:bg-raised aria-selected:bg-accent-soft"
    >
      <StatusBadge status={row.status} />
      {entry.kind === 'untrackedDirectory' ? (
        <Folder aria-hidden="true" className="size-3.5 shrink-0 text-fg-faint" />
      ) : null}
      <span className="flex min-w-0 flex-1 items-baseline gap-2">
        <span className="truncate text-fg">{name}</span>
        {directory ? (
          <span className="min-w-0 truncate font-mono text-xs text-fg-faint">{directory}</span>
        ) : null}
      </span>
      {entry.hasEscapedCharacters ? (
        <span title={t('changes.escapedName')} className="shrink-0 text-modified">
          <TriangleAlert aria-hidden="true" className="size-3.5" />
          <span className="sr-only">{t('changes.escapedName')}</span>
        </span>
      ) : null}
      {row.stats ? <LineCounts stats={row.stats} className="shrink-0" /> : null}
    </div>
  );
}
