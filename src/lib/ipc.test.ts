import { describe, expect, it } from 'vitest';

import errorSource from '../../src-tauri/src/error.rs?raw';

import { APP_ERROR_CODES, closesRepository, readStatus, toAppError } from './ipc';

describe('APP_ERROR_CODES', () => {
  it('lists every code the backend can return', () => {
    const backendCodes = [...errorSource.matchAll(/AppError::\w+(?:\(_\))? => "(\w+)"/g)].map(
      (match) => match[1],
    );
    expect(backendCodes.length).toBeGreaterThan(0);
    const frontendOnly = ['ipc_unavailable'];
    expect([...APP_ERROR_CODES].filter((code) => !frontendOnly.includes(code)).sort()).toEqual(
      backendCodes.sort(),
    );
  });
});

describe('toAppError', () => {
  it('keeps known codes', () => {
    expect(toAppError({ code: 'worktree_outside_repository', message: 'x' })).toEqual({
      code: 'worktree_outside_repository',
      message: 'x',
    });
  });

  it('turns unknown codes into internal errors', () => {
    expect(toAppError({ code: 'something_new', message: 'x' }).code).toBe('internal');
  });
});

describe('closesRepository', () => {
  it('is true only for errors after which the backend closed the repository', () => {
    expect(closesRepository('repository_unavailable')).toBe(true);
    expect(closesRepository('worktree_outside_repository')).toBe(true);
    expect(closesRepository('unsafe_configuration')).toBe(true);
    expect(closesRepository('unsafe_repository')).toBe(true);
    expect(closesRepository('no_repository_open')).toBe(true);
    expect(closesRepository('git_timeout')).toBe(false);
    expect(closesRepository('git_failed')).toBe(false);
  });
});

describe('readStatus', () => {
  it('reports that the desktop runtime is missing instead of throwing', async () => {
    const result = await readStatus();
    expect(result.ok).toBe(false);
    if (!result.ok) expect(result.error.code).toBe('ipc_unavailable');
  });
});
