import { createContext, use, useCallback, useMemo, useState } from 'react';
import type { ReactNode } from 'react';

import type { KeyValueStore } from '@/lib/storage';

import { saveSettings } from './settings';
import type { Settings } from './settings';

interface SettingsContextValue {
  settings: Settings;
  updateSettings: (patch: Partial<Settings>) => void;
}

const SettingsContext = createContext<SettingsContextValue | null>(null);

interface SettingsProviderProps {
  store: KeyValueStore;
  initialSettings: Settings;
  children: ReactNode;
}

export function SettingsProvider({ store, initialSettings, children }: SettingsProviderProps) {
  const [settings, setSettings] = useState(initialSettings);

  const updateSettings = useCallback(
    (patch: Partial<Settings>) => {
      const next = { ...settings, ...patch };
      setSettings(next);
      saveSettings(store, next);
    },
    [settings, store],
  );

  const value = useMemo(() => ({ settings, updateSettings }), [settings, updateSettings]);
  return <SettingsContext value={value}>{children}</SettingsContext>;
}

export function useSettings(): SettingsContextValue {
  const context = use(SettingsContext);
  if (!context) throw new Error('useSettings must be used inside <SettingsProvider>');
  return context;
}
