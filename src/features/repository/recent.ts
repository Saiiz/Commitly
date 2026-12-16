import type { KeyValueStore } from '@/lib/storage';
import { isRecord, readJson, writeJson } from '@/lib/storage';

export interface RecentRepository {
  /** Canonical repository root returned by the backend. */
  path: string;
  name: string;
  /** Unix epoch in milliseconds. */
  lastOpenedAt: number;
}

export const RECENT_STORAGE_KEY = 'commitly.recentRepositories';
export const MAX_RECENT_REPOSITORIES = 8;

function isRecentRepository(value: unknown): value is RecentRepository {
  return (
    isRecord(value) &&
    typeof value.path === 'string' &&
    value.path.length > 0 &&
    typeof value.name === 'string' &&
    typeof value.lastOpenedAt === 'number' &&
    Number.isFinite(value.lastOpenedAt)
  );
}

/** Keeps valid entries only, newest first, without duplicates, capped. */
export function parseRecentRepositories(raw: unknown): RecentRepository[] {
  if (!Array.isArray(raw)) return [];
  const valid = raw.filter(isRecentRepository);
  valid.sort((a, b) => b.lastOpenedAt - a.lastOpenedAt);
  const seen = new Set<string>();
  const unique: RecentRepository[] = [];
  for (const entry of valid) {
    if (seen.has(entry.path)) continue;
    seen.add(entry.path);
    unique.push({ path: entry.path, name: entry.name, lastOpenedAt: entry.lastOpenedAt });
  }
  return unique.slice(0, MAX_RECENT_REPOSITORIES);
}

export function addRecentRepository(
  list: readonly RecentRepository[],
  entry: RecentRepository,
): RecentRepository[] {
  return [entry, ...list.filter((item) => item.path !== entry.path)].slice(
    0,
    MAX_RECENT_REPOSITORIES,
  );
}

export function removeRecentRepository(
  list: readonly RecentRepository[],
  path: string,
): RecentRepository[] {
  return list.filter((item) => item.path !== path);
}

export function loadRecentRepositories(store: KeyValueStore): RecentRepository[] {
  return parseRecentRepositories(readJson(store, RECENT_STORAGE_KEY));
}

export function saveRecentRepositories(
  store: KeyValueStore,
  list: readonly RecentRepository[],
): boolean {
  return writeJson(store, RECENT_STORAGE_KEY, list);
}
