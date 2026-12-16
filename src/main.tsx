import './styles/globals.css';

import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';

import { App } from './app/App';
import { bootstrap } from './app/bootstrap';
import { SettingsProvider, useSettings } from './features/settings/SettingsProvider';
import { I18nProvider } from './lib/i18n/I18nProvider';
import type { KeyValueStore } from './lib/storage';

const { store, settings } = bootstrap();

function LocalizedApp({ store }: { store: KeyValueStore }) {
  const { settings } = useSettings();
  return (
    <I18nProvider locale={settings.interfaceLanguage}>
      <App store={store} />
    </I18nProvider>
  );
}

const container = document.getElementById('root');
if (!container) throw new Error('Missing #root element');

createRoot(container).render(
  <StrictMode>
    <SettingsProvider store={store} initialSettings={settings}>
      <LocalizedApp store={store} />
    </SettingsProvider>
  </StrictMode>,
);
