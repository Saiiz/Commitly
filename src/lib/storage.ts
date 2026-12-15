/**
 * Minimal key/value interface satisfied by `window.localStorage`.
 * Injected everywhere so persistence logic stays testable without a DOM.
 */
export interface KeyValueStore {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
}

/** Reads and parses a JSON value. Returns `undefined` when missing or corrupted. */
export function readJson(store: KeyValueStore, key: string): unknown {
  try {
    const raw = store.getItem(key);
    if (raw === null) return undefined;
    const parsed: unknown = JSON.parse(raw);
    return parsed;
  } catch {
    return undefined;
  }
}

/** Serializes and writes a JSON value. Returns `false` if storage is unavailable or full. */
export function writeJson(store: KeyValueStore, key: string, value: unknown): boolean {
  try {
    store.setItem(key, JSON.stringify(value));
    return true;
  } catch {
    return false;
  }
}

/** Returns the browser store, or an in-memory fallback when localStorage is blocked. */
export function getBrowserStore(): KeyValueStore {
  try {
    const store = window.localStorage;
    // Accessing localStorage can throw in hardened webviews; probe once.
    store.getItem('commitly.probe');
    return store;
  } catch {
    return createMemoryStore();
  }
}

export function createMemoryStore(initial: Record<string, string> = {}): KeyValueStore {
  const data = new Map<string, string>(Object.entries(initial));
  return {
    getItem: (key) => data.get(key) ?? null,
    setItem: (key, value) => {
      data.set(key, value);
    },
  };
}

export function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

/** Returns `value` if it is one of `allowed`, otherwise `fallback`. */
export function pickOneOf<T extends string>(value: unknown, allowed: readonly T[], fallback: T): T {
  return typeof value === 'string' && (allowed as readonly string[]).includes(value)
    ? (value as T)
    : fallback;
}
