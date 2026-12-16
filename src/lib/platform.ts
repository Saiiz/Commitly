export const isMacOS =
  typeof navigator !== 'undefined' && /Mac|iPhone|iPad/.test(navigator.userAgent);

/** The platform's command modifier: ⌘ on macOS, Ctrl elsewhere. */
export function hasModifier(event: KeyboardEvent): boolean {
  return isMacOS ? event.metaKey && !event.ctrlKey : event.ctrlKey && !event.metaKey;
}

/** Value for `aria-keyshortcuts`, which expects standard key names. */
export function ariaKeyShortcut(key: string): string {
  return `${isMacOS ? 'Meta' : 'Control'}+${key.length === 1 ? key.toUpperCase() : key}`;
}

/** Human-readable shortcut, as displayed in tooltips and buttons. */
export function formatShortcut(key: string): string {
  const label = key.length === 1 ? key.toUpperCase() : key;
  return isMacOS ? `⌘${label}` : `Ctrl+${label}`;
}
