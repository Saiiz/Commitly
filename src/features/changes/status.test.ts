import { describe, expect, it } from 'vitest';

import { buildSections, resolveSelection, selectionOf, splitPath } from './status';
import { changeEntry } from './testFixtures';

describe('buildSections', () => {
  it('groups conflicts, staged and unstaged changes, in that order', () => {
    const sections = buildSections([
      changeEntry('c.txt', { kind: 'conflicted', conflict: 'bothModified', unstaged: null }),
      changeEntry('both.txt', { staged: 'modified', unstaged: 'modified' }),
      changeEntry('index.txt', { staged: 'added', unstaged: null }),
      changeEntry('new.txt', { id: 'u:new', kind: 'untracked', unstaged: null }),
      changeEntry('dir/', { id: 'u:dir', kind: 'untrackedDirectory', unstaged: null }),
    ]);
    expect(sections.map((section) => section.id)).toEqual(['conflicts', 'staged', 'unstaged']);
    expect(sections.map((section) => section.rows.map((row) => row.entry.path))).toEqual([
      ['c.txt'],
      ['both.txt', 'index.txt'],
      ['both.txt', 'new.txt', 'dir/'],
    ]);
    expect(sections[0]?.rows[0]?.status).toBe('conflicted');
    expect(sections[2]?.rows[1]?.status).toBe('untracked');
  });

  it('gives a partially staged file one row per side, each with its own counts', () => {
    const entry = changeEntry('both.txt', {
      staged: 'added',
      unstaged: 'modified',
      stagedStats: { kind: 'text', added: 5, deleted: 0 },
      unstagedStats: { kind: 'binary' },
    });
    const rows = buildSections([entry]).flatMap((section) => section.rows);
    expect(rows.map((row) => [row.section, row.status, row.stats])).toEqual([
      ['staged', 'added', { kind: 'text', added: 5, deleted: 0 }],
      ['unstaged', 'modified', { kind: 'binary' }],
    ]);
    expect(new Set(rows.map((row) => row.key)).size).toBe(2);
  });

  it('leaves out empty sections', () => {
    expect(buildSections([])).toEqual([]);
    expect(buildSections([changeEntry('a.txt')]).map((section) => section.id)).toEqual([
      'unstaged',
    ]);
  });
});

describe('splitPath', () => {
  it('separates the name from its folder', () => {
    expect(splitPath('src/app/main.ts')).toEqual({ name: 'main.ts', directory: 'src/app' });
    expect(splitPath('README.md')).toEqual({ name: 'README.md', directory: '' });
  });

  it('keeps the final slash of an untracked folder', () => {
    expect(splitPath('vendor/lib/')).toEqual({ name: 'lib/', directory: 'vendor' });
    expect(splitPath('nested/')).toEqual({ name: 'nested/', directory: '' });
  });

  it('keeps escape sequences as they are', () => {
    expect(splitPath('dir/new\\nline.txt')).toEqual({ name: 'new\\nline.txt', directory: 'dir' });
  });
});

describe('resolveSelection', () => {
  const partial = changeEntry('both.txt', { staged: 'modified', unstaged: 'modified' });
  const rows = buildSections([partial, changeEntry('other.txt')]).flatMap(
    (section) => section.rows,
  );

  it('keeps the same row', () => {
    const unstaged = rows.find((row) => row.section === 'unstaged');
    expect(unstaged).toBeDefined();
    if (!unstaged) return;
    expect(resolveSelection(selectionOf(unstaged), rows)).toBe(unstaged);
  });

  it('follows a file into another section', () => {
    const stagedOnly = buildSections([
      changeEntry('both.txt', { staged: 'modified', unstaged: null }),
    ]).flatMap((section) => section.rows);
    const selection = { key: 'unstaged/t:both.txt', id: 't:both.txt', path: 'both.txt' };
    expect(resolveSelection(selection, stagedOnly)?.section).toBe('staged');
  });

  it('follows an untracked file once it is tracked', () => {
    const selection = { key: 'unstaged/u:other.txt', id: 'u:other.txt', path: 'other.txt' };
    expect(resolveSelection(selection, rows)?.entry.id).toBe('t:other.txt');
  });

  it('drops a file that is gone', () => {
    expect(resolveSelection({ key: 'x', id: 'x', path: 'gone.txt' }, rows)).toBeNull();
    expect(resolveSelection(null, rows)).toBeNull();
  });
});
