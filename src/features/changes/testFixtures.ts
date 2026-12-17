import type { ChangeEntry, RepositoryInfo, RepositoryStatus, StatusSnapshot } from '@/lib/ipc';

/** Test data only: a tracked, unstaged modification unless overridden. */
export function changeEntry(path: string, overrides: Partial<ChangeEntry> = {}): ChangeEntry {
  return {
    id: `t:${path}`,
    path,
    originalPath: null,
    hasEscapedCharacters: false,
    kind: 'tracked',
    staged: null,
    unstaged: 'modified',
    conflict: null,
    submodule: null,
    fileType: 'file',
    similarity: null,
    stagedStats: null,
    unstagedStats: { kind: 'text', added: 1, deleted: 0 },
    ...overrides,
  };
}

export function repositoryInfo(root: string): RepositoryInfo {
  return {
    root,
    name: root.split('/').pop() ?? root,
    head: { kind: 'branch', name: 'main' },
    operations: [],
    disabledFilters: [],
  };
}

export function repositoryStatus(entries: ChangeEntry[] = []): RepositoryStatus {
  return {
    branch: { commit: 'abc', head: 'main', upstream: null, ahead: null, behind: null },
    entries,
    totalEntries: entries.length,
    untrackedCollapsed: false,
    countsAvailable: true,
  };
}

export function statusSnapshot(root: string, entries: ChangeEntry[] = []): StatusSnapshot {
  return { repository: repositoryInfo(root), status: repositoryStatus(entries) };
}
