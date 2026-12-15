import { createDefaultSettings, loadSettings } from '@/features/settings/settings';
import type { Settings } from '@/features/settings/settings';
import { detectLocale } from '@/lib/i18n/locales';
import { getBrowserStore } from '@/lib/storage';
import type { KeyValueStore } from '@/lib/storage';
import { SYSTEM_DARK_QUERY, applyTheme, resolveTheme } from '@/lib/theme';

export interface Bootstrap {
  store: KeyValueStore;
  settings: Settings;
}

/**
 * Runs before the first React render: loads settings and applies the theme
 * synchronously so the first painted frame already uses the right colours.
 */
export function bootstrap(): Bootstrap {
  const store = getBrowserStore();
  const settings = loadSettings(store, createDefaultSettings(detectLocale(navigator.languages)));
  const prefersDark = window.matchMedia(SYSTEM_DARK_QUERY).matches;
  applyTheme(
    document.documentElement,
    resolveTheme(settings.themeMode, settings.darkVariant, prefersDark),
  );
  document.documentElement.lang = settings.interfaceLanguage;
  return { store, settings };
}
