// @vitest-environment happy-dom
import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';

import { I18nProvider } from '@/lib/i18n/I18nProvider';
import type { ChangeEntry } from '@/lib/ipc';

import { SelectedChange } from './SelectedChange';
import { buildSections } from './status';
import type { SectionId } from './status';
import { changeEntry } from './testFixtures';

afterEach(cleanup);

function show(entry: ChangeEntry, section: SectionId, countsAvailable = true) {
  const row = buildSections([entry])
    .flatMap((candidate) => candidate.rows)
    .find((candidate) => candidate.section === section);
  if (!row) throw new Error(`no ${section} row`);
  render(
    <I18nProvider locale="en">
      <SelectedChange row={row} countsAvailable={countsAvailable} headingRef={null} />
    </I18nProvider>,
  );
  return document.body.textContent;
}

describe('SelectedChange', () => {
  it('invites a selection when nothing is selected', () => {
    render(
      <I18nProvider locale="en">
        <SelectedChange row={null} countsAvailable headingRef={null} />
      </I18nProvider>,
    );
    expect(screen.getByText('Select a file')).toBeTruthy();
  });

  it('describes a rename and its other side', () => {
    const text = show(
      changeEntry('src/new.ts', {
        originalPath: 'src/old.ts',
        similarity: 87,
        staged: 'renamed',
        unstaged: 'modified',
        stagedStats: { kind: 'text', added: 0, deleted: 0 },
      }),
      'staged',
    );
    expect(screen.getByRole('heading', { name: 'new.ts' })).toBeTruthy();
    expect(text).toContain('Renamed, staged');
    expect(text).toContain('src/old.ts');
    expect(text).toContain('87%');
    expect(text).toContain('This file also has changes that are not staged.');
  });

  it('explains conflicts, escaped names and missing counts', () => {
    const text = show(
      changeEntry('a\\nb.txt', {
        kind: 'conflicted',
        conflict: 'deletedByThem',
        unstaged: null,
        unstagedStats: null,
        hasEscapedCharacters: true,
      }),
      'conflicts',
    );
    expect(text).toContain('Modified on this branch and deleted on the other side.');
    expect(text).toContain('escape sequences');
    expect(text).toContain('Not available');
  });

  it('never counts untracked files and keeps submodules opaque', () => {
    expect(
      show(
        changeEntry('new/', { id: 'u:new', kind: 'untrackedDirectory', unstaged: null }),
        'unstaged',
      ),
    ).toContain('Untracked folder. Its contents are not listed.');
    cleanup();
    const text = show(
      changeEntry('lib', {
        fileType: 'submodule',
        submodule: { commitChanged: true, trackedChanges: false, untrackedChanges: false },
      }),
      'unstaged',
    );
    expect(text).toContain('Submodule');
    expect(text).toContain('points to a different commit');
    expect(text).toContain('only checks which commit it points to');
  });
});
