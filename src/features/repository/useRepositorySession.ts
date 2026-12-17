import { useCallback, useEffect, useRef, useState } from 'react';

import { openRepository, pickDirectory } from '@/lib/ipc';
import type { AppError, RepositoryInfo, Result } from '@/lib/ipc';
import type { KeyValueStore } from '@/lib/storage';

import {
  addRecentRepository,
  loadRecentRepositories,
  removeRecentRepository,
  saveRecentRepositories,
} from './recent';
import type { RecentRepository } from './recent';

export type PendingAction = 'pick' | 'open';

export interface SessionFailure {
  /**
   * What failed, so the error can be shown in the right place. `refresh`: the
   * backend closed the repository while reading it again.
   */
  action: PendingAction | 'refresh';
  error: AppError;
  /** Path that failed to open, when known (used to offer "Remove from list"). */
  path: string | null;
}

export interface RepositorySession {
  repository: RepositoryInfo | null;
  recent: RecentRepository[];
  pending: PendingAction | null;
  failure: SessionFailure | null;
  pickAndOpen: (dialogTitle: string) => Promise<boolean>;
  open: (path: string) => Promise<boolean>;
  /** Takes the repository as revalidated by a later read (same root only). */
  update: (info: RepositoryInfo) => void;
  /** The backend closed the repository after `error`. */
  close: (root: string, error: AppError) => void;
  removeRecent: (path: string) => void;
  dismissFailure: () => void;
}

export function useRepositorySession(store: KeyValueStore): RepositorySession {
  const [repository, setRepository] = useState<RepositoryInfo | null>(null);
  const [recent, setRecent] = useState(() => loadRecentRepositories(store));
  const [pending, setPending] = useState<PendingAction | null>(null);
  const [failure, setFailure] = useState<SessionFailure | null>(null);
  // Ignores results of requests that were superseded by a newer one.
  const requestId = useRef(0);

  useEffect(() => {
    saveRecentRepositories(store, recent);
  }, [store, recent]);

  const load = useCallback(
    async (
      action: PendingAction,
      path: string,
      request: () => Promise<Result<RepositoryInfo>>,
    ): Promise<boolean> => {
      const id = ++requestId.current;
      setPending(action);
      setFailure(null);
      const result = await request();
      if (id !== requestId.current) return false;
      setPending(null);
      if (!result.ok) {
        // A failed open keeps the current repository.
        setFailure({ action, error: result.error, path });
        return false;
      }
      const info = result.value;
      setRepository(info);
      setRecent((list) =>
        addRecentRepository(list, { path: info.root, name: info.name, lastOpenedAt: Date.now() }),
      );
      return true;
    },
    [],
  );

  const open = useCallback(
    (path: string) => load('open', path, () => openRepository(path)),
    [load],
  );

  const update = useCallback((info: RepositoryInfo) => {
    setRepository((current) => (current?.root === info.root ? info : current));
  }, []);

  // Callers pass results for the current repository only (stale ones are
  // dropped before), so the failure always describes the closed repository.
  const close = useCallback((root: string, error: AppError) => {
    setRepository((current) => (current?.root === root ? null : current));
    setFailure({ action: 'refresh', error, path: root });
  }, []);

  const pickAndOpen = useCallback(
    async (dialogTitle: string) => {
      setPending('pick');
      const picked = await pickDirectory(dialogTitle);
      setPending(null);
      if (!picked.ok) {
        setFailure({ action: 'pick', error: picked.error, path: null });
        return false;
      }
      return picked.value === null ? false : open(picked.value);
    },
    [open],
  );

  const removeRecent = useCallback((path: string) => {
    setRecent((list) => removeRecentRepository(list, path));
    setFailure((current) => (current?.path === path ? null : current));
  }, []);

  const dismissFailure = useCallback(() => {
    setFailure(null);
  }, []);

  return {
    repository,
    recent,
    pending,
    failure,
    pickAndOpen,
    open,
    update,
    close,
    removeRecent,
    dismissFailure,
  };
}
