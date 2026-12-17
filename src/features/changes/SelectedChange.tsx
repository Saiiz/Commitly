import { FileSearch, TriangleAlert } from 'lucide-react';
import type { ReactNode, Ref } from 'react';

import { EmptyState } from '@/components/ui/EmptyState';
import { useI18n } from '@/lib/i18n/I18nProvider';

import { LineCounts, StatusBadge } from './StatusBadge';
import { splitPath } from './status';
import type { ChangeRow } from './status';

interface SelectedChangeProps {
  row: ChangeRow | null;
  countsAvailable: boolean;
  /** Receives focus when the user opens a row from the list. */
  headingRef: Ref<HTMLHeadingElement>;
}

/** What Git reports about the selected change. Everything shown here is read from Git. */
export function SelectedChange({ row, countsAvailable, headingRef }: SelectedChangeProps) {
  const { t, locale } = useI18n();
  if (!row) {
    return (
      <EmptyState
        icon={<FileSearch className="size-4" />}
        title={t('details.emptyTitle')}
        description={t('details.emptyBody')}
      />
    );
  }

  const { entry } = row;
  const { name, directory } = splitPath(entry.path);
  const statusName = t(`changes.status.${row.status}`);
  let change = statusName;
  if (row.section === 'staged') change = t('details.stagedChange', { change: statusName });
  if (row.section === 'unstaged' && entry.kind === 'tracked') {
    change = t('details.unstagedChange', { change: statusName });
  }

  const notes: string[] = [];
  if (entry.conflict) notes.push(t(`details.conflict.${entry.conflict}`));
  if (row.section === 'unstaged' && entry.staged) notes.push(t('details.alsoStaged'));
  if (row.section === 'staged' && entry.unstaged) notes.push(t('details.alsoUnstaged'));
  if (entry.kind === 'untrackedDirectory') notes.push(t('details.untrackedFolder'));
  if (entry.submodule?.commitChanged) notes.push(t('details.submoduleCommit'));
  if (entry.fileType === 'submodule') notes.push(t('details.submoduleOpaque'));

  return (
    <div className="w-full max-w-3xl px-6 py-5">
      <div className="flex items-start gap-3">
        <StatusBadge status={row.status} className="mt-1" />
        <div className="min-w-0">
          <h3
            ref={headingRef}
            tabIndex={-1}
            className="selectable rounded-control font-mono text-md font-semibold break-all text-fg focus-visible:outline-offset-1"
          >
            {name}
          </h3>
          <p className="selectable font-mono text-xs break-all text-fg-faint">
            {directory || t('details.root')}
          </p>
        </div>
      </div>

      {entry.hasEscapedCharacters ? (
        <p className="mt-4 flex gap-2.5 text-sm text-fg-muted">
          <TriangleAlert aria-hidden="true" className="mt-0.5 size-4 shrink-0 text-modified" />
          {t('details.escaped')}
        </p>
      ) : null}

      <dl className="mt-5 grid grid-cols-[max-content_minmax(0,1fr)] gap-x-6 gap-y-2.5 text-sm">
        <Fact label={t('details.change')}>{change}</Fact>
        {entry.originalPath !== null ? (
          <Fact label={t('details.previousPath')}>
            <span className="selectable font-mono text-xs break-all">{entry.originalPath}</span>
          </Fact>
        ) : null}
        {entry.similarity !== null ? (
          <Fact label={t('details.similarity')}>
            {new Intl.NumberFormat(locale, { style: 'percent' }).format(entry.similarity / 100)}
          </Fact>
        ) : null}
        <Fact label={t('details.lines')}>
          <Lines row={row} countsAvailable={countsAvailable} />
        </Fact>
        {entry.fileType !== null && entry.fileType !== 'file' ? (
          <Fact label={t('details.fileType')}>{t(`details.fileType.${entry.fileType}`)}</Fact>
        ) : null}
      </dl>

      {notes.length > 0 ? (
        <ul className="mt-5 space-y-1.5 text-sm text-fg-muted">
          {notes.map((note) => (
            <li key={note}>{note}</li>
          ))}
        </ul>
      ) : null}

      <p className="mt-6 text-xs text-fg-faint">{t('details.diffLater')}</p>
    </div>
  );
}

function Fact({ label, children }: { label: string; children: ReactNode }) {
  return (
    <>
      <dt className="text-fg-muted">{label}</dt>
      <dd className="min-w-0 text-fg">{children}</dd>
    </>
  );
}

function Lines({ row, countsAvailable }: { row: ChangeRow; countsAvailable: boolean }) {
  const { t } = useI18n();
  if (row.entry.kind === 'untracked' || row.entry.kind === 'untrackedDirectory') {
    return <span className="text-fg-muted">{t('details.untrackedLines')}</span>;
  }
  if (!countsAvailable || !row.stats) {
    return <span className="text-fg-muted">{t('details.countsUnavailable')}</span>;
  }
  if (row.stats.kind === 'binary') {
    return <span className="text-fg-muted">{t('details.binary')}</span>;
  }
  if (row.stats.added === 0 && row.stats.deleted === 0) {
    return <span className="font-mono text-xs">0</span>;
  }
  return <LineCounts stats={row.stats} />;
}
