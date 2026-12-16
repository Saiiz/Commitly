import { isTauri } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { useEffect, useLayoutEffect, useSyncExternalStore } from 'react';

import type { DarkVariant, ThemeMode } from '@/features/settings/settings';
import { SYSTEM_DARK_QUERY, applyTheme, resolveTheme, schemeOf } from '@/lib/theme';
import type { ResolvedTheme } from '@/lib/theme';

function subscribe(onChange: () => void): () => void {
  const query = window.matchMedia(SYSTEM_DARK_QUERY);
  query.addEventListener('change', onChange);
  return () => {
    query.removeEventListener('change', onChange);
  };
}

function systemPrefersDark(): boolean {
  return window.matchMedia(SYSTEM_DARK_QUERY).matches;
}

/** Applies the resolved theme to the document and to the native window chrome. */
export function useThemeSync(mode: ThemeMode, darkVariant: DarkVariant): ResolvedTheme {
  const prefersDark = useSyncExternalStore(subscribe, systemPrefersDark);
  const theme = resolveTheme(mode, darkVariant, prefersDark);

  useLayoutEffect(() => {
    applyTheme(document.documentElement, theme);
  }, [theme]);

  useEffect(() => {
    if (!isTauri()) return;
    // `null` lets the native title bar follow the operating system again.
    const nativeTheme = mode === 'system' ? null : schemeOf(theme);
    getCurrentWindow()
      .setTheme(nativeTheme)
      .catch((error: unknown) => {
        console.warn('Could not sync the native window theme', error);
      });
  }, [mode, theme]);

  return theme;
}
