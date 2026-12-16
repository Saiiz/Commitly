import { ArrowDown, ArrowUp, GitBranch, GitCommitHorizontal, RefreshCw } from 'lucide-react';

import { Badge } from '@/components/ui/Badge';
import { IconButton } from '@/components/ui/IconButton';
import { abbreviateHome } from '@/lib/format';
import { useI18n } from '@/lib/i18n/I18nProvider';
import type { BranchStatus, HeadState, RepositoryInfo } from '@/lib/ipc';

interface RepoBarProps {
  repository: RepositoryInfo;
  /** From the last status read, when there is one. */
  branch: BranchStatus | null;
  homeDir: string | null;
  refreshing: boolean;
  onRefresh: () => void;
}

export function RepoBar({ repository, branch, homeDir, refreshing, onRefresh }: RepoBarProps) {
  const { t } = useI18n();
  return (
    <header className="flex h-14 shrink-0 items-center gap-4 border-b border-line bg-surface px-5">
      <div className="flex min-w-0 flex-1 flex-col justify-center">
        <div className="flex min-w-0 items-center gap-2.5">
          <h1 className="truncate text-md leading-6 font-semibold text-fg">{repository.name}</h1>
          <HeadIndicator head={repository.head} />
          {branch ? <UpstreamIndicator branch={branch} /> : null}
        </div>
        <p className="selectable truncate font-mono text-xs text-fg-faint" title={repository.root}>
          <span className="sr-only">{t('repo.location')}: </span>
          {abbreviateHome(repository.root, homeDir)}
        </p>
      </div>
      <IconButton
        label={t('repo.refresh')}
        shortcutKey="R"
        loading={refreshing}
        onClick={onRefresh}
      >
        <RefreshCw aria-hidden="true" className="size-4" />
      </IconButton>
    </header>
  );
}

function HeadIndicator({ head }: { head: HeadState }) {
  const { t } = useI18n();

  if (head.kind === 'detached') {
    return (
      <>
        <span className="inline-flex shrink-0 items-center gap-1 font-mono text-xs text-fg-muted">
          <GitCommitHorizontal aria-hidden="true" className="size-3.5" />
          {head.commit}
        </span>
        <Badge tone="warning">{t('repo.detached')}</Badge>
      </>
    );
  }

  return (
    <>
      <span className="inline-flex min-w-0 items-center gap-1 font-mono text-xs text-fg-muted">
        <GitBranch aria-hidden="true" className="size-3.5 shrink-0" />
        <span className="sr-only">{t('repo.branch')}: </span>
        <span className="truncate">{head.name}</span>
      </span>
      {head.kind === 'unborn' ? <Badge tone="accent">{t('repo.unborn')}</Badge> : null}
    </>
  );
}

/** Commits ahead of and behind the upstream branch, from local references only. */
function UpstreamIndicator({ branch }: { branch: BranchStatus }) {
  const { t } = useI18n();
  const { upstream, ahead, behind } = branch;
  if (upstream === null || ahead === null || behind === null) return null;
  return (
    <span
      title={upstream}
      className="inline-flex shrink-0 items-center gap-1.5 font-mono text-xs text-fg-muted"
    >
      <span className="sr-only">{t('repo.upstream', { upstream, ahead, behind })}</span>
      <span aria-hidden="true" className="inline-flex items-center">
        <ArrowUp className="size-3" />
        {ahead}
      </span>
      <span aria-hidden="true" className="inline-flex items-center">
        <ArrowDown className="size-3" />
        {behind}
      </span>
    </span>
  );
}
