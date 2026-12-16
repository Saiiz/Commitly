import { GitMerge, PenLine, ShieldCheck } from 'lucide-react';
import { useMemo, useRef, useState } from 'react';

import { EmptyState } from '@/components/ui/EmptyState';
import { Pane } from '@/components/ui/Pane';
import { ChangesExplorer } from '@/features/changes/ChangesExplorer';
import { SelectedChange } from '@/features/changes/SelectedChange';
import { buildSections, resolveSelection, selectionOf } from '@/features/changes/status';
import type { Selection } from '@/features/changes/status';
import type { RepositoryStatusState } from '@/features/changes/useRepositoryStatus';
import { useI18n } from '@/lib/i18n/I18nProvider';
import type { RepositoryInfo } from '@/lib/ipc';

import { RepoBar } from './RepoBar';

interface WorkspaceViewProps {
  repository: RepositoryInfo;
  status: RepositoryStatusState;
  homeDir: string | null;
}

/**
 * Workbench layout: changes | diff | commit side by side on wide windows;
 * the commit pane moves under the diff when the window is narrower.
 */
export function WorkspaceView({ repository, status, homeDir }: WorkspaceViewProps) {
  const { t, locale } = useI18n();
  const head = repository.head;
  const entries = status.status?.entries;
  const sections = useMemo(() => buildSections(entries ?? []), [entries]);
  const rows = useMemo(() => sections.flatMap((section) => section.rows), [sections]);
  // The selection survives reads: it follows the file, not its position.
  const [selection, setSelection] = useState<Selection | null>(null);
  const selected = resolveSelection(selection, rows);
  const detailsHeading = useRef<HTMLHeadingElement>(null);
  const total = status.status?.totalEntries;

  return (
    <div className="flex h-full min-w-0 flex-col">
      <RepoBar
        repository={repository}
        branch={status.status?.branch ?? null}
        homeDir={homeDir}
        refreshing={status.loading}
        onRefresh={status.reload}
      />

      <RepositoryNotices repository={repository} />

      <div className="grid min-h-0 flex-1 grid-cols-[minmax(240px,300px)_minmax(0,1fr)] grid-rows-[minmax(0,1fr)_minmax(0,40%)] workbench:grid-cols-[minmax(240px,300px)_minmax(0,1fr)_minmax(300px,380px)] workbench:grid-rows-1">
        <Pane
          title={t('workspace.changes')}
          meta={
            total ? (
              <span className="ml-auto font-mono text-xs text-fg-faint">
                <span aria-hidden="true">{new Intl.NumberFormat(locale).format(total)}</span>
                <span className="sr-only">{t('changes.count', { count: total })}</span>
              </span>
            ) : null
          }
          className="row-span-2 border-r border-line bg-surface workbench:row-span-1"
        >
          <ChangesExplorer
            head={head}
            state={status}
            sections={sections}
            rows={rows}
            selected={selected}
            onSelect={(row) => {
              setSelection(selectionOf(row));
            }}
            onOpen={() => detailsHeading.current?.focus()}
          />
        </Pane>

        <Pane title={t('workspace.diff')} className="bg-canvas">
          <SelectedChange
            row={selected}
            countsAvailable={status.status?.countsAvailable ?? true}
            headingRef={detailsHeading}
          />
        </Pane>

        <Pane
          title={t('workspace.commit')}
          className="border-t border-line bg-surface workbench:border-t-0 workbench:border-l"
        >
          {head.kind === 'unborn' ? (
            <p className="border-b border-line px-4 py-3 text-sm text-fg-muted">
              {t('repo.unbornHint', { branch: head.name })}
            </p>
          ) : null}
          {head.kind === 'detached' ? (
            <p className="border-b border-line px-4 py-3 text-sm text-fg-muted">
              {t('repo.detachedHint', { commit: head.commit })}
            </p>
          ) : null}
          <EmptyState
            icon={<PenLine className="size-4" />}
            title={t('workspace.pending.commitTitle')}
            description={t('workspace.pending.commitBody')}
          />
        </Pane>
      </div>
    </div>
  );
}

/**
 * Facts about the repository that change what the user sees, without being
 * errors: an operation stopped in the middle, or filters Commitly never runs.
 */
function RepositoryNotices({ repository }: { repository: RepositoryInfo }) {
  const { t } = useI18n();
  const { operations, disabledFilters } = repository;
  if (operations.length === 0 && disabledFilters.length === 0) return null;

  return (
    <div role="status" className="space-y-1.5 border-b border-line bg-surface px-5 py-2.5 text-sm">
      {operations.map((operation) => (
        <p key={operation} className="flex items-start gap-2.5">
          <GitMerge aria-hidden="true" className="mt-0.5 size-4 shrink-0 text-conflict" />
          <span>
            <span className="font-medium text-fg">{t(`repo.operation.${operation}`)}</span>{' '}
            <span className="text-fg-muted">{t('repo.operationHint')}</span>
          </span>
        </p>
      ))}
      {disabledFilters.length > 0 ? (
        <p className="flex items-start gap-2.5">
          <ShieldCheck aria-hidden="true" className="mt-0.5 size-4 shrink-0 text-fg-faint" />
          <span className="text-fg-muted">
            {t('repo.filtersDisabled', { filters: disabledFilters.join(', ') })}
          </span>
        </p>
      ) : null}
    </div>
  );
}
