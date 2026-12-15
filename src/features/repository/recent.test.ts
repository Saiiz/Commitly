import { describe, expect, it } from 'vitest';

import { createMemoryStore } from '@/lib/storage';

import {
  MAX_RECENT_REPOSITORIES,
  addRecentRepository,
  loadRecentRepositories,
  parseRecentRepositories,
  removeRecentRepository,
  saveRecentRepositories,
} from './recent';
import type { RecentRepository } from './recent';

const repo = (path: string, lastOpenedAt: number): RecentRepository => ({
  path,
  name: path.split('/').pop() ?? path,
  lastOpenedAt,
});

describe('parseRecentRepositories', () => {
  it('drops invalid entries and sorts newest first', () => {
    const parsed = parseRecentRepositories([
      repo('/a', 1),
      { path: '', name: 'x', lastOpenedAt: 3 },
      { path: '/b', name: 'b', lastOpenedAt: 'yesterday' },
      null,
      repo('/c', 5),
    ]);
    expect(parsed.map((entry) => entry.path)).toEqual(['/c', '/a']);
  });

  it('removes duplicates, keeping the most recent', () => {
    const parsed = parseRecentRepositories([repo('/a', 1), repo('/a', 9)]);
    expect(parsed).toEqual([repo('/a', 9)]);
  });

  it('strips unexpected properties', () => {
    const parsed = parseRecentRepositories([{ ...repo('/a', 1), extra: '<script>' }]);
    expect(parsed[0]).toEqual(repo('/a', 1));
  });

  it('returns an empty list for non-arrays', () => {
    expect(parseRecentRepositories({ path: '/a' })).toEqual([]);
  });
});

describe('addRecentRepository', () => {
  it('moves an existing entry to the top', () => {
    const list = [repo('/a', 2), repo('/b', 1)];
    expect(addRecentRepository(list, repo('/b', 3)).map((entry) => entry.path)).toEqual([
      '/b',
      '/a',
    ]);
  });

  it('caps the list', () => {
    let list: RecentRepository[] = [];
    for (let i = 0; i < MAX_RECENT_REPOSITORIES + 3; i += 1) {
      list = addRecentRepository(list, repo(`/r${i}`, i));
    }
    expect(list).toHaveLength(MAX_RECENT_REPOSITORIES);
    expect(list[0]?.path).toBe(`/r${MAX_RECENT_REPOSITORIES + 2}`);
  });
});

describe('removeRecentRepository', () => {
  it('removes by path', () => {
    expect(removeRecentRepository([repo('/a', 1), repo('/b', 2)], '/a')).toEqual([repo('/b', 2)]);
  });
});

describe('persistence', () => {
  it('round-trips through the store', () => {
    const store = createMemoryStore();
    const list = [repo('/b', 2), repo('/a', 1)];
    saveRecentRepositories(store, list);
    expect(loadRecentRepositories(store)).toEqual(list);
  });
});
