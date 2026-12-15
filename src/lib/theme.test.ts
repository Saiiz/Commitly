import { describe, expect, it } from 'vitest';

import { resolveTheme, schemeOf } from './theme';

describe('resolveTheme', () => {
  it('uses the chosen dark variant when the dark theme is forced', () => {
    expect(resolveTheme('dark', 'midnight', false)).toBe('midnight');
    expect(resolveTheme('dark', 'oled', true)).toBe('oled');
  });

  it('ignores the dark variant when the light theme is forced', () => {
    expect(resolveTheme('light', 'oled', true)).toBe('light');
  });

  it('follows the operating system in system mode', () => {
    expect(resolveTheme('system', 'anthracite', true)).toBe('anthracite');
    expect(resolveTheme('system', 'midnight', false)).toBe('light');
  });
});

describe('schemeOf', () => {
  it('maps every dark variant to the dark scheme', () => {
    expect(schemeOf('anthracite')).toBe('dark');
    expect(schemeOf('midnight')).toBe('dark');
    expect(schemeOf('oled')).toBe('dark');
    expect(schemeOf('light')).toBe('light');
  });
});
