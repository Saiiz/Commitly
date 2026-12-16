import { FileDiff, Files, GitMerge, PenLine, ShieldCheck } from 'lucide-react';

import { Button } from '@/components/ui/Button';
import { EmptyState } from '@/components/ui/EmptyState';
import { InlineAlert } from '@/components/ui/InlineAlert';
import { Pane } from '@/components/ui/Pane';
import type { RepositorySession } from '@/features/repository/useRepositorySession';
import { useI18n } from '@/lib/i18n/I18nProvider';
import type { RepositoryInfo } from '@/lib/ipc';

import { RepoBar } from './RepoBar';

interface WorkspaceViewProps {
  repository: RepositoryInfo;
  session: RepositorySession;
  homeDir: string | null;
}

/**
 * Workbench layout: changes | diff | commit side by side on wide windows;
 * the commit pane moves under the diff when the window is narrower.
 */
export function WorkspaceView({ repository, session, homeDir }: WorkspaceViewProps) {
  const { t } = useI18n();
  const refreshFailure = session.failure?.action === 'refresh' ? session.failure : null;
  const head = repository.head;

  return (
    <div className="flex h-full min-w-0 flex-col">
      <RepoBar
        repository={repository}
        homeDir={homeDir}
        refreshing={session.pending === 'refresh'}
        onRefresh={() => void session.refresh()}
      />

      {refreshFailure ? (
        <div className="border-b border-line bg-surface px-5 py-3">
          <InlineAlert
            title={t('error.title')}
            description={t(`error.${refreshFailure.error.code}`)}
            details={refreshFailure.error.message}
            detailsLabel={t('error.details')}
            actions={
              <Button size="sm" onClick={session.dismissFailure}>
                {t('error.dismiss')}
              </Button>
            }
          />
        </div>
      ) : null}

      <RepositoryNotices repository={repository} />

      <div className="grid min-h-0 flex-1 grid-cols-[minmax(240px,300px)_minmax(0,1fr)] grid-rows-[minmax(0,1fr)_minmax(0,40%)] workbench:grid-cols-[minmax(240px,300px)_minmax(0,1fr)_minmax(300px,380px)] workbench:grid-rows-1">
        <Pane
          title={t('workspace.changes')}
          className="row-span-2 border-r border-line bg-surface workbench:row-span-1"
        >
          <EmptyState
            icon={<Files className="size-4" />}
            title={t('workspace.pending.changesTitle')}
            description={t('workspace.pending.changesBody')}
          />
        </Pane>

        <Pane title={t('workspace.diff')} className="bg-canvas">
          <EmptyState
            icon={<FileDiff className="size-4" />}
            title={t('workspace.pending.diffTitle')}
            description={t('workspace.pending.diffBody')}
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
