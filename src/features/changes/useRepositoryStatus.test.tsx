// @vitest-environment happy-dom
import { act, cleanup, renderHook } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { readStatus } from '@/lib/ipc';
import type * as ipc from '@/lib/ipc';
import type { AppError, Result, StatusSnapshot } from '@/lib/ipc';

import { changeEntry, repositoryInfo, statusSnapshot } from './testFixtures';
import { FOCUS_REFRESH_INTERVAL_MS, useRepositoryStatus } from './useRepositoryStatus';

vi.mock('@/lib/ipc', async (importOriginal) => {
  const actual = await importOriginal<typeof ipc>();
  return { ...actual, readStatus: vi.fn() };
});

const read = vi.mocked(readStatus);

/** A read the test finishes when it chooses. */
function pendingRead() {
  let finish: (result: Result<StatusSnapshot>) => void = () => undefined;
  const promise = new Promise<Result<StatusSnapshot>>((resolve) => {
    finish = resolve;
  });
  read.mockImplementationOnce(() => promise);
  return async (result: Result<StatusSnapshot>) => {
    await act(async () => {
      finish(result);
      await promise;
    });
  };
}

function ok(root: string, paths: string[] = []): Result<StatusSnapshot> {
  return {
    ok: true,
    value: statusSnapshot(
      root,
      paths.map((path) => changeEntry(path)),
    ),
  };
}

function failure(code: AppError['code']): Result<StatusSnapshot> {
  return { ok: false, error: { code, message: 'detail' } };
}

function session(root: string | null) {
  return { repository: root ? repositoryInfo(root) : null, update: vi.fn(), close: vi.fn() };
}

function render(initial: ReturnType<typeof session>, active = true) {
  return renderHook(
    ({ link, isActive }: { link: ReturnType<typeof session>; isActive: boolean }) =>
      useRepositoryStatus(link, isActive),
    { initialProps: { link: initial, isActive: active } },
  );
}

beforeEach(() => {
  read.mockReset();
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

describe('useRepositoryStatus', () => {
  it('reads the repository once it is open', async () => {
    const finish = pendingRead();
    const link = session('/repo');
    const { result } = render(link);
    expect(result.current.loading).toBe(true);
    expect(result.current.status).toBeNull();

    await finish(ok('/repo', ['a.txt']));
    expect(result.current.loading).toBe(false);
    expect(result.current.status?.entries.map((entry) => entry.path)).toEqual(['a.txt']);
    expect(link.update).toHaveBeenCalledWith(repositoryInfo('/repo'));
    expect(read).toHaveBeenCalledTimes(1);
  });

  it('never runs two reads at once and serves requests made meanwhile with one read', async () => {
    const finishFirst = pendingRead();
    const { result } = render(session('/repo'));
    const finishSecond = pendingRead();
    act(() => {
      result.current.reload();
      result.current.reload();
    });
    expect(read).toHaveBeenCalledTimes(1);

    await finishFirst(ok('/repo', ['old.txt']));
    expect(read).toHaveBeenCalledTimes(2);
    expect(result.current.loading).toBe(true);

    await finishSecond(ok('/repo', ['new.txt']));
    expect(read).toHaveBeenCalledTimes(2);
    expect(result.current.loading).toBe(false);
    expect(result.current.status?.entries.map((entry) => entry.path)).toEqual(['new.txt']);
  });

  it('drops the result of a repository that is no longer open', async () => {
    const finishFirst = pendingRead();
    const first = session('/first');
    const { result, rerender } = render(first);
    const finishSecond = pendingRead();
    const second = session('/second');
    rerender({ link: second, isActive: true });

    await finishFirst(ok('/first', ['first.txt']));
    expect(result.current.status).toBeNull();
    expect(first.update).not.toHaveBeenCalled();
    expect(second.update).not.toHaveBeenCalled();

    await finishSecond(ok('/second', ['second.txt']));
    expect(result.current.status?.entries.map((entry) => entry.path)).toEqual(['second.txt']);
    expect(second.update).toHaveBeenCalledTimes(1);
  });

  it('hands errors that closed the repository to the session', async () => {
    const finish = pendingRead();
    const link = session('/repo');
    render(link);
    await finish(failure('repository_unavailable'));
    expect(link.close).toHaveBeenCalledWith('/repo', {
      code: 'repository_unavailable',
      message: 'detail',
    });
  });

  it('keeps the last status when a read fails without closing the repository', async () => {
    const finishFirst = pendingRead();
    const link = session('/repo');
    const { result } = render(link);
    await finishFirst(ok('/repo', ['a.txt']));

    const finishSecond = pendingRead();
    act(() => {
      result.current.reload();
    });
    await finishSecond(failure('git_timeout'));
    expect(result.current.error?.code).toBe('git_timeout');
    expect(result.current.status?.entries).toHaveLength(1);
    expect(link.close).not.toHaveBeenCalled();

    const finishThird = pendingRead();
    act(() => {
      result.current.reload();
    });
    await finishThird(ok('/repo'));
    expect(result.current.error).toBeNull();
  });

  it('reads again when the window comes back, at most every few seconds', async () => {
    let now = 1_000_000;
    vi.spyOn(Date, 'now').mockImplementation(() => now);
    const finishFirst = pendingRead();
    const { rerender } = render(session('/repo'));
    await finishFirst(ok('/repo'));

    act(() => {
      window.dispatchEvent(new Event('focus'));
    });
    expect(read).toHaveBeenCalledTimes(1);

    now += FOCUS_REFRESH_INTERVAL_MS + 1;
    const finishSecond = pendingRead();
    act(() => {
      window.dispatchEvent(new Event('focus'));
    });
    expect(read).toHaveBeenCalledTimes(2);
    await finishSecond(ok('/repo'));

    // Not while another view is shown.
    now += FOCUS_REFRESH_INTERVAL_MS + 1;
    rerender({ link: session('/repo'), isActive: false });
    act(() => {
      window.dispatchEvent(new Event('focus'));
    });
    expect(read).toHaveBeenCalledTimes(2);
  });

  it('does nothing without a repository', () => {
    const { result } = render(session(null));
    expect(result.current.loading).toBe(false);
    expect(result.current.status).toBeNull();
    expect(read).not.toHaveBeenCalled();
  });
});
