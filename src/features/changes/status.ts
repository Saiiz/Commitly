import type { ChangeEntry, ChangeType, LineStats } from '@/lib/ipc';

/** Sections of the explorer, in display order. */
export type SectionId = 'conflicts' | 'staged' | 'unstaged';

/** What a row's badge shows. */
export type RowStatus = ChangeType | 'untracked' | 'conflicted';

/**
 * One line of the explorer: an entry seen from one section. A partially
 * staged file has two rows, one in each section.
 */
export interface ChangeRow {
  /** Unique in the list. */
  key: string;
  section: SectionId;
  entry: ChangeEntry;
  status: RowStatus;
  /** Line counts of this side of the change, when known. */
  stats: LineStats | null;
}

export interface ChangeSection {
  id: SectionId;
  rows: ChangeRow[];
}

function row(
  section: SectionId,
  entry: ChangeEntry,
  status: RowStatus,
  stats: LineStats | null,
): ChangeRow {
  return { key: `${section}/${entry.id}`, section, entry, status, stats };
}

/** Groups entries by section, keeping the backend's order inside each one. */
export function buildSections(entries: readonly ChangeEntry[]): ChangeSection[] {
  const conflicts: ChangeRow[] = [];
  const staged: ChangeRow[] = [];
  const unstaged: ChangeRow[] = [];
  for (const entry of entries) {
    switch (entry.kind) {
      case 'conflicted':
        conflicts.push(row('conflicts', entry, 'conflicted', null));
        break;
      case 'untracked':
      case 'untrackedDirectory':
        unstaged.push(row('unstaged', entry, 'untracked', null));
        break;
      case 'tracked':
        if (entry.staged) staged.push(row('staged', entry, entry.staged, entry.stagedStats));
        if (entry.unstaged) {
          unstaged.push(row('unstaged', entry, entry.unstaged, entry.unstagedStats));
        }
        break;
    }
  }
  const sections: ChangeSection[] = [
    { id: 'conflicts', rows: conflicts },
    { id: 'staged', rows: staged },
    { id: 'unstaged', rows: unstaged },
  ];
  return sections.filter((section) => section.rows.length > 0);
}

/** File name and containing folder. An untracked folder keeps its final `/`. */
export function splitPath(path: string): { name: string; directory: string } {
  const folder = path.endsWith('/');
  const body = folder ? path.slice(0, -1) : path;
  const slash = body.lastIndexOf('/');
  return {
    name: `${body.slice(slash + 1)}${folder ? '/' : ''}`,
    directory: slash === -1 ? '' : body.slice(0, slash),
  };
}

export const STATUS_LETTERS: Record<RowStatus, string> = {
  added: 'A',
  modified: 'M',
  deleted: 'D',
  renamed: 'R',
  copied: 'C',
  typeChanged: 'T',
  untracked: 'U',
  conflicted: '!',
};

/** What the user selected, kept across reads. */
export interface Selection {
  key: string;
  id: string;
  path: string;
}

export function selectionOf(row: ChangeRow): Selection {
  return { key: row.key, id: row.entry.id, path: row.entry.path };
}

/**
 * Finds the selected row in a new list: the same row, else the same entry in
 * another section (its changes were staged, for example), else the same path
 * (an untracked file that is now tracked). `null` once the file is gone.
 */
export function resolveSelection(
  selection: Selection | null,
  rows: readonly ChangeRow[],
): ChangeRow | null {
  if (!selection) return null;
  return (
    rows.find((candidate) => candidate.key === selection.key) ??
    rows.find((candidate) => candidate.entry.id === selection.id) ??
    rows.find((candidate) => candidate.entry.path === selection.path) ??
    null
  );
}
