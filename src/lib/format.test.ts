import { describe, expect, it } from 'vitest';

import { abbreviateHome, cn, formatRelativeTime } from './format';
import { toAppError } from './ipc';

describe('abbreviateHome', () => {
  it('abbreviates paths inside the home directory', () => {
    expect(abbreviateHome('/home/alice/dev/app', '/home/alice')).toBe('~/dev/app');
    expect(abbreviateHome('/home/alice', '/home/alice/')).toBe('~');
    expect(abbreviateHome('C:\\Users\\Al\\code', 'C:\\Users\\Al')).toBe('~\\code');
  });

  it('leaves other paths untouched', () => {
    expect(abbreviateHome('/home/alicia/app', '/home/alice')).toBe('/home/alicia/app');
    expect(abbreviateHome('/srv/app', '/home/alice')).toBe('/srv/app');
    expect(abbreviateHome('/srv/app', null)).toBe('/srv/app');
  });
});

describe('formatRelativeTime', () => {
  const now = Date.UTC(2026, 11, 15, 12);

  it('uses the largest fitting unit', () => {
    expect(formatRelativeTime(now - 3 * 24 * 3600 * 1000, now, 'en')).toBe('3 days ago');
    expect(formatRelativeTime(now - 2 * 3600 * 1000, now, 'fr')).toBe('il y a 2 heures');
  });

  it('reads as now under a minute', () => {
    expect(formatRelativeTime(now - 10_000, now, 'en')).toBe('now');
  });
});

describe('cn', () => {
  it('skips falsy values', () => {
    expect(cn('a', false, null, undefined, 'b')).toBe('a b');
  });
});

describe('toAppError', () => {
  it('keeps backend errors and rejects unknown codes', () => {
    expect(toAppError({ code: 'not_a_repository', message: 'x' })).toEqual({
      code: 'not_a_repository',
      message: 'x',
    });
    expect(toAppError({ code: 'rm_rf', message: 'x' }).code).toBe('internal');
  });

  it('wraps strings and errors', () => {
    expect(toAppError('denied')).toEqual({ code: 'internal', message: 'denied' });
    expect(toAppError(new Error('boom')).message).toBe('boom');
  });
});
