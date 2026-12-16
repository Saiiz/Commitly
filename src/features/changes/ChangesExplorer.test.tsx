// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { useMemo, useState } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { I18nProvider } from '@/lib/i18n/I18nProvider';
import type { ChangeEntry, HeadState, RepositoryStatus } from '@/lib/ipc';

import { ChangesExplorer } from './ChangesExplorer';
import { buildSections, resolveSelection, selectionOf } from './status';
import type { Selection } from './status';
import { changeEntry, repositoryStatus } from './testFixtures';
import type { RepositoryStatusState } from './useRepositoryStatus';

afterEach(cleanup);

const branch: HeadState = { kind: 'branch', name: 'main' };

function Harness({
  status,
  head = branch,
  onOpen = () => undefined,
  reload = () => undefined,
}: {
  status: RepositoryStatus | null;
  head?: HeadState;
  onOpen?: () => void;
  reload?: () => void;
}) {
  const sections = useMemo(() => buildSections(status?.entries ?? []), [status]);
  const rows = useMemo(() => sections.flatMap((section) => section.rows), [sections]);
  const [selection, setSelection] = useState<Selection | null>(null);
  const state: RepositoryStatusState = { status, loading: status === null, error: null, reload };
  return (
    <I18nProvider locale="en">
      <ChangesExplorer
        head={head}
        state={state}
        sections={sections}
        rows={rows}
        selected={resolveSelection(selection, rows)}
        onSelect={(row) => {
          setSelection(selectionOf(row));
        }}
        onOpen={onOpen}
      />
    </I18nProvider>
  );
}

const entries: ChangeEntry[] = [
  changeEntry('src/app.ts', {
    staged: 'modified',
    unstaged: 'modified',
    stagedStats: { kind: 'text', added: 3, deleted: 1 },
    unstagedStats: { kind: 'text', added: 2, deleted: 0 },
  }),
  changeEntry('logo.png', { unstaged: 'modified', unstagedStats: { kind: 'binary' } }),
  changeEntry('evil\\u{202E}txt.exe', {
    id: 'u:evil',
    kind: 'untracked',
    unstaged: null,
    unstagedStats: null,
    hasEscapedCharacters: true,
  }),
];

function selectedName(): string | undefined {
  const option = screen
    .getAllByRole('option')
    .find((candidate) => candidate.getAttribute('aria-selected') === 'true');
  return option?.getAttribute('title') ?? undefined;
}

describe('ChangesExplorer', () => {
  it('lists every change in its section, a partially staged file in both', () => {
    render(<Harness status={repositoryStatus(entries)} />);
    const list = screen.getByRole('listbox', { name: 'Changed files' });
    const staged = within(list).getByRole('group', { name: /Staged/ });
    const unstaged = within(list).getByRole('group', { name: /Not staged/ });
    expect(within(staged).getAllByRole('option')).toHaveLength(1);
    expect(within(unstaged).getAllByRole('option')).toHaveLength(3);
    expect(within(staged).getByRole('option').textContent).toContain('Lines added: 3');
    expect(within(unstaged).getAllByRole('option')[1]?.textContent).toContain('Binary');
  });

  it('marks names that contain escaped characters', () => {
    render(<Harness status={repositoryStatus(entries)} />);
    const option = screen.getByTitle('evil\\u{202E}txt.exe');
    expect(option.textContent).toContain('evil\\u{202E}txt.exe');
    expect(within(option).getByTitle(/escape sequences/)).toBeTruthy();
  });

  it('moves the selection with the keyboard and opens it with Enter', () => {
    const onOpen = vi.fn();
    render(<Harness status={repositoryStatus(entries)} onOpen={onOpen} />);
    const list = screen.getByRole('listbox');
    expect(list.getAttribute('aria-activedescendant')).toBeNull();

    fireEvent.keyDown(list, { key: 'ArrowDown' });
    expect(selectedName()).toBe('src/app.ts');
    fireEvent.keyDown(list, { key: 'ArrowDown' });
    fireEvent.keyDown(list, { key: 'ArrowDown' });
    expect(selectedName()).toBe('logo.png');
    fireEvent.keyDown(list, { key: 'End' });
    expect(selectedName()).toBe('evil\\u{202E}txt.exe');
    fireEvent.keyDown(list, { key: 'ArrowDown' });
    expect(selectedName()).toBe('evil\\u{202E}txt.exe');
    fireEvent.keyDown(list, { key: 'Home' });
    expect(selectedName()).toBe('src/app.ts');

    const active = list.getAttribute('aria-activedescendant');
    expect(active).not.toBeNull();
    expect(document.getElementById(active ?? '')?.getAttribute('aria-selected')).toBe('true');

    fireEvent.keyDown(list, { key: 'Enter' });
    expect(onOpen).toHaveBeenCalledTimes(1);
  });

  it('selects a row on click', () => {
    render(<Harness status={repositoryStatus(entries)} />);
    fireEvent.click(screen.getByText('logo.png'));
    expect(selectedName()).toBe('logo.png');
  });

  it('says when nothing changed', () => {
    render(<Harness status={repositoryStatus([])} />);
    expect(screen.getByText('No changes')).toBeTruthy();
    cleanup();
    render(<Harness status={repositoryStatus([])} head={{ kind: 'unborn', name: 'main' }} />);
    expect(screen.getByText('No files yet')).toBeTruthy();
  });

  it('says when the list is incomplete', () => {
    const status: RepositoryStatus = {
      ...repositoryStatus(entries),
      totalEntries: 12_345,
      untrackedCollapsed: true,
      countsAvailable: false,
    };
    render(<Harness status={status} />);
    const notices = screen.getByRole('status');
    expect(notices.textContent).toContain('Showing the first 3 of 12,345 changes');
    expect(notices.textContent).toContain('new folders are shown without their contents');
    expect(notices.textContent).toContain('Line counts are not available');
  });

  it('shows a read error with a retry button', () => {
    const reload = vi.fn();
    function Failed() {
      const state: RepositoryStatusState = {
        status: null,
        loading: false,
        error: { code: 'git_timeout', message: 'timed out' },
        reload,
      };
      return (
        <I18nProvider locale="en">
          <ChangesExplorer
            head={branch}
            state={state}
            sections={[]}
            rows={[]}
            selected={null}
            onSelect={() => undefined}
            onOpen={() => undefined}
          />
        </I18nProvider>
      );
    }
    render(<Failed />);
    expect(screen.getByRole('alert').textContent).toContain('Git took too long to respond');
    fireEvent.click(screen.getByRole('button', { name: 'Try again' }));
    expect(reload).toHaveBeenCalledTimes(1);
  });
});
