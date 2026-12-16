import { FolderGit2, GitCommitVertical, Settings2 } from 'lucide-react';
import { useState } from 'react';

import { NavRail } from '@/components/layout/NavRail';
import type { NavItem } from '@/components/layout/NavRail';
import { useRepositoryStatus } from '@/features/changes/useRepositoryStatus';
import { RepositoriesView } from '@/features/repository/RepositoriesView';
import { useRepositorySession } from '@/features/repository/useRepositorySession';
import { SettingsView } from '@/features/settings/SettingsView';
import { useSettings } from '@/features/settings/SettingsProvider';
import { WorkspaceView } from '@/features/workspace/WorkspaceView';
import { useI18n } from '@/lib/i18n/I18nProvider';
import type { KeyValueStore } from '@/lib/storage';

import { useHomeDir } from './useHomeDir';
import { useHotkeys } from './useHotkeys';
import { useThemeSync } from './useThemeSync';

type View = 'repositories' | 'workspace' | 'settings';

export function App({ store }: { store: KeyValueStore }) {
  const { t } = useI18n();
  const { settings } = useSettings();
  useThemeSync(settings.themeMode, settings.darkVariant);

  const session = useRepositorySession(store);
  const homeDir = useHomeDir();
  const [view, setView] = useState<View>('repositories');
  const { repository } = session;
  // The workspace only exists once a repository is open.
  const currentView: View = view === 'workspace' && !repository ? 'repositories' : view;
  const status = useRepositoryStatus(session, currentView === 'workspace');

  const openRepository = () => {
    void session.pickAndOpen(t('welcome.pickerTitle')).then((opened) => {
      if (opened) setView('workspace');
    });
  };

  const openRecent = (path: string) => {
    void session.open(path).then((opened) => {
      if (opened) setView('workspace');
    });
  };

  useHotkeys({
    o: openRepository,
    ',': () => {
      setView('settings');
    },
    r: () => {
      if (currentView === 'workspace') status.reload();
    },
  });

  const items: NavItem<View>[] = [
    {
      id: 'repositories',
      label: t('nav.repositories'),
      icon: FolderGit2,
      shortcutKey: 'O',
    },
  ];
  if (repository) {
    items.push({ id: 'workspace', label: t('nav.workspace'), icon: GitCommitVertical });
  }
  const footerItems: NavItem<View>[] = [
    { id: 'settings', label: t('nav.settings'), icon: Settings2, shortcutKey: ',' },
  ];

  return (
    <div className="flex h-full bg-canvas text-fg">
      <NavRail
        label={t('nav.label')}
        items={items}
        footerItems={footerItems}
        current={currentView}
        onNavigate={setView}
      />
      <main className="min-w-0 flex-1">
        {currentView === 'repositories' ? (
          <RepositoriesView
            session={session}
            homeDir={homeDir}
            onOpenRepository={openRepository}
            onOpenRecent={openRecent}
          />
        ) : null}
        {currentView === 'workspace' && repository ? (
          <WorkspaceView
            key={repository.root}
            repository={repository}
            status={status}
            homeDir={homeDir}
          />
        ) : null}
        {currentView === 'settings' ? <SettingsView /> : null}
      </main>
    </div>
  );
}
