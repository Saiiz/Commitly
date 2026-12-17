import { useCallback, useEffect, useRef, useState } from 'react';

import type { RepositorySession } from '@/features/repository/useRepositorySession';
import { closesRepository, readStatus } from '@/lib/ipc';
import type { AppError, RepositoryStatus } from '@/lib/ipc';

/** Coming back to the window re-reads the status at most this often. */
export const FOCUS_REFRESH_INTERVAL_MS = 2000;

export interface RepositoryStatusState {
  /** Last status read for the current repository; kept while a new read runs. */
  status: RepositoryStatus | null;
  /** A read is in progress. */
  loading: boolean;
  /** The last read failed (the repository stayed open). */
  error: AppError | null;
  /** Reads again. A request made during a read runs once that read ends. */
  reload: () => void;
}

interface State {
  root: string | null;
  status: RepositoryStatus | null;
  loading: boolean;
  error: AppError | null;
}

/** Reads and clears a flag. */
function takeFlag(flag: { current: boolean }): boolean {
  const value = flag.current;
  flag.current = false;
  return value;
}

function initial(root: string | null): State {
  return { root, status: null, loading: root !== null, error: null };
}

type SessionLink = Pick<RepositorySession, 'repository' | 'update' | 'close'>;

/**
 * The changes of the open repository. Reads when a repository is opened, on
 * demand, and when the window regains focus while `active`. Reads never
 * overlap, and a result for a repository that is no longer open is dropped.
 */
export function useRepositoryStatus(session: SessionLink, active: boolean): RepositoryStatusState {
  const root = session.repository?.root ?? null;
  const [state, setState] = useState<State>(() => initial(root));
  // A new repository starts from an empty state (adjusted during render).
  if (state.root !== root) setState(initial(root));
  const current = state.root === root ? state : initial(root);

  const sessionRef = useRef(session);
  const rootRef = useRef(root);
  const reading = useRef(false);
  const queued = useRef(false);
  const lastRead = useRef(0);

  useEffect(() => {
    sessionRef.current = session;
  });

  const run = useCallback(async () => {
    if (reading.current) {
      queued.current = true;
      return;
    }
    reading.current = true;
    try {
      do {
        const requested = rootRef.current;
        if (requested === null) break;
        setState((previous) =>
          previous.root === requested ? { ...previous, loading: true } : previous,
        );
        const result = await readStatus();
        lastRead.current = Date.now();
        // Another repository was opened meanwhile: drop this result.
        if (rootRef.current !== requested) continue;
        if (result.ok) {
          if (result.value.repository.root !== requested) continue;
          sessionRef.current.update(result.value.repository);
          setState({ root: requested, status: result.value.status, loading: false, error: null });
        } else if (closesRepository(result.error.code)) {
          sessionRef.current.close(requested, result.error);
        } else {
          const { error } = result;
          setState((previous) =>
            previous.root === requested ? { ...previous, loading: false, error } : previous,
          );
        }
        // Requests made during this read are served by one more read.
      } while (takeFlag(queued));
    } finally {
      reading.current = false;
    }
  }, []);

  useEffect(() => {
    rootRef.current = root;
    if (root !== null) void run();
  }, [root, run]);

  useEffect(() => {
    if (!active || root === null) return;
    const onReturn = () => {
      if (document.visibilityState === 'hidden' || reading.current) return;
      if (Date.now() - lastRead.current < FOCUS_REFRESH_INTERVAL_MS) return;
      void run();
    };
    // Coming back to the workspace counts as a return as well.
    onReturn();
    window.addEventListener('focus', onReturn);
    document.addEventListener('visibilitychange', onReturn);
    return () => {
      window.removeEventListener('focus', onReturn);
      document.removeEventListener('visibilitychange', onReturn);
    };
  }, [active, root, run]);

  const reload = useCallback(() => {
    void run();
  }, [run]);

  return { status: current.status, loading: current.loading, error: current.error, reload };
}
