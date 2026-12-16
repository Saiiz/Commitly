import { describe, expect, it } from 'vitest';

import { detectLocale } from './locales';
import { en } from './messages/en';
import { fr } from './messages/fr';
import { createTranslator, interpolate, placeholdersOf } from './translate';
import type { MessageKey } from './translate';

const keys = Object.keys(en) as MessageKey[];

describe('catalogues', () => {
  it('French defines exactly the English keys', () => {
    expect(Object.keys(fr).sort()).toEqual([...keys].sort());
  });

  it.each(keys)('"%s" uses the same placeholders in every locale', (key) => {
    expect(placeholdersOf(fr[key])).toEqual(placeholdersOf(en[key]));
  });

  it('has no empty translation', () => {
    for (const key of keys) {
      expect(en[key].trim(), key).not.toBe('');
      expect(fr[key].trim(), key).not.toBe('');
    }
  });
});

describe('interpolate', () => {
  it('replaces known placeholders and keeps unknown ones visible', () => {
    expect(interpolate('Open {name} on {branch}', { name: 'api' })).toBe('Open api on {branch}');
  });

  it('does not re-interpret replacement values', () => {
    expect(interpolate('{a}', { a: '{b}', b: 'x' })).toBe('{b}');
    expect(interpolate('{a}', { a: '$&' })).toBe('$&');
  });
});

describe('createTranslator', () => {
  it('translates with variables', () => {
    expect(createTranslator('fr')('welcome.recentOpen', { name: 'commitly' })).toBe(
      'Ouvrir commitly',
    );
  });
});

describe('detectLocale', () => {
  it('picks the first supported language', () => {
    expect(detectLocale(['de-DE', 'fr-CA', 'en'])).toBe('fr');
    expect(detectLocale(['EN-us'])).toBe('en');
  });

  it('falls back to English', () => {
    expect(detectLocale([])).toBe('en');
    expect(detectLocale(['ja-JP'])).toBe('en');
  });
});
