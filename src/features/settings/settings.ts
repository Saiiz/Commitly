import type { Locale } from '@/lib/i18n/locales';
import { LOCALES } from '@/lib/i18n/locales';
import type { KeyValueStore } from '@/lib/storage';
import { isRecord, pickOneOf, readJson, writeJson } from '@/lib/storage';

export const THEME_MODES = ['system', 'light', 'dark'] as const;
export type ThemeMode = (typeof THEME_MODES)[number];

export const DARK_VARIANTS = ['anthracite', 'midnight', 'oled'] as const;
export type DarkVariant = (typeof DARK_VARIANTS)[number];

export const COMMIT_CONVENTIONS = ['conventional', 'simple'] as const;
export type CommitConvention = (typeof COMMIT_CONVENTIONS)[number];

export const COMMIT_STYLES = ['short', 'standard', 'detailed'] as const;
export type CommitStyle = (typeof COMMIT_STYLES)[number];

export interface Settings {
  themeMode: ThemeMode;
  darkVariant: DarkVariant;
  interfaceLanguage: Locale;
  /** Language of generated commit messages, independent from the interface. */
  commitLanguage: Locale;
  commitConvention: CommitConvention;
  commitStyle: CommitStyle;
}

export const SETTINGS_STORAGE_KEY = 'commitly.settings';
const SETTINGS_SCHEMA_VERSION = 1;

export function createDefaultSettings(locale: Locale): Settings {
  return {
    themeMode: 'system',
    darkVariant: 'anthracite',
    interfaceLanguage: locale,
    commitLanguage: 'en',
    commitConvention: 'conventional',
    commitStyle: 'standard',
  };
}

/**
 * Validates persisted settings field by field. Unknown or invalid values fall
 * back to the defaults, so a corrupted store never breaks the app.
 */
export function parseSettings(raw: unknown, defaults: Settings): Settings {
  if (!isRecord(raw) || raw.version !== SETTINGS_SCHEMA_VERSION || !isRecord(raw.values)) {
    return defaults;
  }
  const values = raw.values;
  return {
    themeMode: pickOneOf(values.themeMode, THEME_MODES, defaults.themeMode),
    darkVariant: pickOneOf(values.darkVariant, DARK_VARIANTS, defaults.darkVariant),
    interfaceLanguage: pickOneOf(values.interfaceLanguage, LOCALES, defaults.interfaceLanguage),
    commitLanguage: pickOneOf(values.commitLanguage, LOCALES, defaults.commitLanguage),
    commitConvention: pickOneOf(
      values.commitConvention,
      COMMIT_CONVENTIONS,
      defaults.commitConvention,
    ),
    commitStyle: pickOneOf(values.commitStyle, COMMIT_STYLES, defaults.commitStyle),
  };
}

export function loadSettings(store: KeyValueStore, defaults: Settings): Settings {
  return parseSettings(readJson(store, SETTINGS_STORAGE_KEY), defaults);
}

export function saveSettings(store: KeyValueStore, settings: Settings): boolean {
  return writeJson(store, SETTINGS_STORAGE_KEY, {
    version: SETTINGS_SCHEMA_VERSION,
    values: settings,
  });
}
