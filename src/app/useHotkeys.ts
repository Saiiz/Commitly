import { useEffect, useRef } from 'react';

import { hasModifier } from '@/lib/platform';

/** Map of lower-case keys pressed together with ⌘ (macOS) or Ctrl (others). */
export type HotkeyMap = Partial<Record<string, () => void>>;

/**
 * Registers application shortcuts. ⌘/Ctrl+R is always captured so the
 * webview never reloads and silently discards the current state.
 */
export function useHotkeys(handlers: HotkeyMap): void {
  const handlersRef = useRef(handlers);

  useEffect(() => {
    handlersRef.current = handlers;
  });

  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      if (!hasModifier(event) || event.altKey || event.repeat) return;
      const key = event.key.toLowerCase();
      const handler = handlersRef.current[key];
      if (handler || key === 'r') event.preventDefault();
      handler?.();
    }
    window.addEventListener('keydown', onKeyDown);
    return () => {
      window.removeEventListener('keydown', onKeyDown);
    };
  }, []);
}
