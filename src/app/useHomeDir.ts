import { isTauri } from '@tauri-apps/api/core';
import { homeDir } from '@tauri-apps/api/path';
import { useEffect, useState } from 'react';

/** The user's home directory, used only to shorten paths for display. */
export function useHomeDir(): string | null {
  const [home, setHome] = useState<string | null>(null);

  useEffect(() => {
    if (!isTauri()) return;
    let active = true;
    homeDir()
      .then((path) => {
        if (active) setHome(path);
      })
      .catch(() => {
        // Paths are then shown in full, which is an acceptable fallback.
      });
    return () => {
      active = false;
    };
  }, []);

  return home;
}
