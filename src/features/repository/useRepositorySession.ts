import { useCallback, useEffect, useRef, useState } from 'react';

import { closesRepository, openRepository, pickDirectory, refreshRepository } from '@/lib/ipc';
import type { AppError, RepositoryInfo, Result } from '@/lib/ipc';
import type { KeyValueStore } from '@/lib/storage';

import {
  addRecentRepository,
  loadRecentRepositories,
  removeRecentRepository,
  saveRecentRepositories,
} from './recent';
import type { RecentRepository } from './recent';

export type PendingAction = 'pick' | 'open' | 'refresh';

export interface SessionFailure {
  /** What the user tried to do, so the error can be shown in the right place. */
  action: PendingAction;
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
  refresh: () => Promise<boolean>;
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
        // A failed open keeps the current repository; a failed refresh may
        // mean the backend closed it (deleted, moved or now unsafe).
        if (action === 'refresh' && closesRepository(result.error.code)) setRepository(null);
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

  const refresh = useCallback(
    () =>
      repository ? load('refresh', repository.root, refreshRepository) : Promise.resolve(false),
    [load, repository],
  );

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
    refresh,
    removeRecent,
    dismissFailure,
  };
}
