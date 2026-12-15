import { describe, expect, it } from 'vitest';

import { createMemoryStore } from '@/lib/storage';

import {
  SETTINGS_STORAGE_KEY,
  createDefaultSettings,
  loadSettings,
  parseSettings,
  saveSettings,
} from './settings';

const defaults = createDefaultSettings('fr');

describe('createDefaultSettings', () => {
  it('follows the system theme and uses the detected interface language', () => {
    expect(defaults.themeMode).toBe('system');
    expect(defaults.darkVariant).toBe('anthracite');
    expect(defaults.interfaceLanguage).toBe('fr');
  });

  it('keeps the commit language independent from the interface language', () => {
    expect(defaults.commitLanguage).toBe('en');
  });
});

describe('parseSettings', () => {
  it('returns defaults for missing or malformed data', () => {
    expect(parseSettings(undefined, defaults)).toEqual(defaults);
    expect(parseSettings('oops', defaults)).toEqual(defaults);
    expect(parseSettings([], defaults)).toEqual(defaults);
    expect(parseSettings({ version: 99, values: {} }, defaults)).toEqual(defaults);
    expect(parseSettings({ version: 1, values: null }, defaults)).toEqual(defaults);
  });

  it('keeps valid values and replaces invalid ones field by field', () => {
    const parsed = parseSettings(
      {
        version: 1,
        values: {
          themeMode: 'dark',
          darkVariant: 'oled',
          interfaceLanguage: 'de',
          commitLanguage: 'fr',
          commitConvention: 42,
          commitStyle: 'detailed',
        },
      },
      defaults,
    );
    expect(parsed).toEqual({
      themeMode: 'dark',
      darkVariant: 'oled',
      interfaceLanguage: 'fr',
      commitLanguage: 'fr',
      commitConvention: 'conventional',
      commitStyle: 'detailed',
    });
  });

  it('ignores unknown keys such as prototype pollution attempts', () => {
    const raw: unknown = JSON.parse(
      '{"version":1,"values":{"themeMode":"light","__proto__":{"polluted":true}}}',
    );
    const parsed = parseSettings(raw, defaults);
    expect(parsed.themeMode).toBe('light');
    expect(Object.keys(parsed)).not.toContain('__proto__');
    expect(({} as Record<string, unknown>).polluted).toBeUndefined();
  });
});

describe('loadSettings / saveSettings', () => {
  it('round-trips through the store', () => {
    const store = createMemoryStore();
    const settings = { ...defaults, themeMode: 'light' as const, commitStyle: 'short' as const };
    expect(saveSettings(store, settings)).toBe(true);
    expect(loadSettings(store, defaults)).toEqual(settings);
  });

  it('recovers from corrupted JSON', () => {
    const store = createMemoryStore({ [SETTINGS_STORAGE_KEY]: '{not json' });
    expect(loadSettings(store, defaults)).toEqual(defaults);
  });

  it('reports a failed write instead of throwing', () => {
    const store = {
      getItem: () => null,
      setItem: () => {
        throw new Error('QuotaExceededError');
      },
    };
    expect(saveSettings(store, defaults)).toBe(false);
  });
});
