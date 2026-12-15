/**
 * English source catalogue. Every other locale must provide exactly these keys
 * (enforced by the type of `fr` and by `i18n.test.ts`).
 * Placeholders use `{name}` and must match across locales.
 */
export const en = {
  'app.tagline': 'Understand your changes. Commit with confidence.',

  'nav.label': 'Main navigation',
  'nav.repositories': 'Repositories',
  'nav.workspace': 'Changes',
  'nav.settings': 'Settings',

  'welcome.intro': 'Open a Git repository to review what changed and write a clear commit message.',
  'welcome.open': 'Open repository',
  'welcome.opening': 'Opening repository',
  'welcome.pickerTitle': 'Choose a Git repository',
  'welcome.stepsTitle': 'How it works',
  'welcome.step1': 'Open a repository and review its changes',
  'welcome.step2': 'Choose a suggested message, or write your own',
  'welcome.step3': 'Confirm the commit',
  'welcome.recentTitle': 'Recent repositories',
  'welcome.recentOpen': 'Open {name}',
  'welcome.recentRemove': 'Remove {name} from recent repositories',
  'welcome.privacy':
    'Commitly runs entirely on this computer. It never commits or pushes without your confirmation.',

  'repo.branch': 'Branch',
  'repo.location': 'Location',
  'repo.unborn': 'No commits yet',
  'repo.unbornHint':
    'This repository has no commits. Your first commit will start the {branch} branch.',
  'repo.detached': 'Detached HEAD',
  'repo.detachedHint': 'HEAD points to commit {commit}, not to a branch.',
  'repo.refresh': 'Refresh repository',
  'repo.refreshed': 'Repository refreshed',

  'workspace.changes': 'Changes',
  'workspace.diff': 'Diff',
  'workspace.commit': 'Commit',
  'workspace.pending.changesTitle': 'Changed files will be listed here',
  'workspace.pending.changesBody':
    'Detecting modified, added, deleted, renamed and untracked files is the next development phase.',
  'workspace.pending.diffTitle': 'Line-by-line diffs will appear here',
  'workspace.pending.diffBody': 'The diff viewer arrives together with change detection.',
  'workspace.pending.commitTitle': 'Commit messages will be written here',
  'workspace.pending.commitBody':
    'Suggestions and commit creation are built in later development phases.',

  'settings.title': 'Settings',
  'settings.autosave': 'Changes are saved automatically.',
  'settings.appearance': 'Appearance',
  'settings.theme': 'Theme',
  'settings.themeHint': 'System follows the light or dark preference of your operating system.',
  'settings.theme.system': 'System',
  'settings.theme.light': 'Light',
  'settings.theme.dark': 'Dark',
  'settings.darkVariant': 'Dark theme',
  'settings.darkVariantHint': 'Used whenever the dark theme is active.',
  'settings.variant.anthracite': 'Anthracite',
  'settings.variant.anthraciteHint': 'Soft graphite, the default',
  'settings.variant.midnight': 'Midnight',
  'settings.variant.midnightHint': 'Deep blue for night sessions',
  'settings.variant.oled': 'OLED',
  'settings.variant.oledHint': 'True black for OLED screens',
  'settings.language': 'Language',
  'settings.interfaceLanguage': 'Interface language',
  'settings.commitLanguage': 'Commit message language',
  'settings.commitLanguageHint':
    'Suggested messages are written in this language, whatever the interface language.',
  'settings.commits': 'Commit messages',
  'settings.convention': 'Default convention',
  'settings.convention.conventional': 'Conventional Commits',
  'settings.convention.simple': 'Simple',
  'settings.conventionHint': 'Conventional Commits prefix the subject with a type and a scope.',
  'settings.style': 'Default style',
  'settings.style.short': 'Short',
  'settings.style.standard': 'Standard',
  'settings.style.detailed': 'Detailed',
  'settings.styleHint':
    'Short keeps a single subject line. Detailed adds a body that lists each change.',
  'settings.preferencesNote': 'These defaults are applied when commit suggestions are generated.',
  'settings.about': 'About',
  'settings.version': 'Version',
  'settings.engine': 'Message engine',
  'settings.engineValue':
    'Local rules. No AI model is connected and your code never leaves this computer.',
  'settings.license': 'License',
  'settings.source': 'Source code',

  'error.title': 'This folder could not be opened',
  'error.details': 'Technical details',
  'error.dismiss': 'Dismiss',
  'error.removeRecent': 'Remove from list',
  'error.invalid_path': 'This path cannot be used. Choose a folder on this computer.',
  'error.path_not_found': 'This folder no longer exists. It may have been moved or deleted.',
  'error.not_a_directory': 'This path is a file. Choose the folder of a Git repository.',
  'error.not_a_repository':
    'This folder is not a Git repository. Choose a folder that contains a .git directory, or run git init in it first.',
  'error.bare_repository':
    'This is a bare repository: it has no working files to commit. Open a regular clone instead.',
  'error.unsafe_repository':
    'Git refused to open this folder because it belongs to another user. If you trust it, add it to safe.directory in your Git configuration.',
  'error.git_not_found':
    'Git is not installed or not on your PATH. Install Git, then restart Commitly.',
  'error.git_timeout': 'Git took too long to respond. Try again.',
  'error.git_failed': 'Git returned an error.',
  'error.output_too_large': 'Git returned more data than Commitly can display.',
  'error.io': 'The file system returned an error.',
  'error.internal': 'Something went wrong inside Commitly.',
  'error.ipc_unavailable':
    'The Commitly desktop runtime is not available. Start the app with npm run tauri dev.',

  'shortcut.label': 'Shortcut: {keys}',
} as const;

export type MessageKey = keyof typeof en;
