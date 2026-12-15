import type { DarkVariant, ThemeMode } from '@/features/settings/settings';

export type ResolvedTheme = 'light' | DarkVariant;
export type ColorScheme = 'light' | 'dark';

export function resolveTheme(
  mode: ThemeMode,
  darkVariant: DarkVariant,
  systemPrefersDark: boolean,
): ResolvedTheme {
  const scheme: ColorScheme = mode === 'system' ? (systemPrefersDark ? 'dark' : 'light') : mode;
  return scheme === 'light' ? 'light' : darkVariant;
}

export function schemeOf(theme: ResolvedTheme): ColorScheme {
  return theme === 'light' ? 'light' : 'dark';
}

/** Applies a theme to the document root; CSS tokens are keyed on these attributes. */
export function applyTheme(root: HTMLElement, theme: ResolvedTheme): void {
  root.dataset.theme = theme;
  root.dataset.scheme = schemeOf(theme);
}

export const SYSTEM_DARK_QUERY = '(prefers-color-scheme: dark)';
